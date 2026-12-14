//! Tickets linked to a control, risk or monitoring test.
//!
//! One implementation, parameterized by the parent (`<parent>`, e.g.
//! `/workspaces/{workspaceId}/controls/{controlId}`); every path is a spec
//! template filled by `path::build`:
//!
//! | Verb | Method | Path |
//! |------|--------|------|
//! | `list` | GET | `<parent>/tickets` |
//! | `get` | GET | `<parent>/tickets/{ticketId}` (monitoring tests only) |
//! | `link` | POST | `<parent>/ticket-links` |
//! | `unlink` | DELETE | `<parent>/tickets/{ticketId}` |
//! | `create` | POST | `<parent>/tickets` |
//!
//! The live API moved linking to `ticket-links` and made `POST <parent>/tickets`
//! "Create Ticket" for all three parents; the old `action-create` ticket ops
//! are gone. A monitoring test's `{ticketId}` may be `externalTicketId:<KEY>`;
//! control and risk ticket ids are numbers. A 503 (ticketing system
//! unavailable) or 422 prints the server's message through `format_api_error`.

use crate::cli::{ControlTicketAction, ListArgs, MonitorTicketAction, RiskTicketAction, TicketCreateArgs};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::QueryPath;
use crate::resources::list::print_list;
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
use tracing::{debug, instrument};

pub mod connection;

/// Spec `TicketFieldTypePublicV2Enum`: the types `--field` accepts.
pub const FIELD_TYPES: &[&str] = &[
    "datetime",
    "date",
    "label",
    "labels",
    "user",
    "priority",
    "string",
    "text",
    "textarea",
    "number",
    "boolean",
    "array",
    "multiple",
    "multiselect",
    "option",
    "dropdown",
];

/// Which parent a ticket hangs off: each is a spec path prefix with two ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentKind {
    Control,
    Risk,
    Monitor,
}

impl ParentKind {
    /// The parent's spec path; every ticket template extends it.
    fn base(self) -> &'static str {
        match self {
            ParentKind::Control => "/workspaces/{workspaceId}/controls/{controlId}",
            ParentKind::Risk => "/risk-registers/{riskRegisterId}/risks/{riskId}",
            ParentKind::Monitor => "/workspaces/{workspaceId}/monitoring-tests/{testId}",
        }
    }
}

/// A ticket's parent: its kind and its two ids. Every path is built from a
/// spec template through `path::build`, so each id is checked against the
/// type the ticket op (not the parent op) gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parent<'a> {
    pub kind: ParentKind,
    pub ids: [&'a str; 2],
}

impl Parent<'_> {
    /// `<parent><suffix>` (`/tickets`, `/ticket-links`).
    pub fn path(&self, suffix: &str) -> Result<String> {
        path::build(&[self.kind.base(), suffix].concat(), &[&self.ids[0], &self.ids[1]])
    }

    /// `<parent>/tickets/{ticketId}`: get and unlink. A monitoring test's
    /// ticket id may be `externalTicketId:ENG-1`; it keeps its `:`.
    pub fn ticket_path(&self, ticket_id: &str) -> Result<String> {
        path::build(
            &[self.kind.base(), "/tickets/{ticketId}"].concat(),
            &[&self.ids[0], &self.ids[1], &ticket_id],
        )
    }
}

/// One ticket verb.
#[derive(Debug)]
pub enum TicketOp<'a> {
    List {
        done: Option<bool>,
        list: &'a ListArgs,
    },
    Get {
        ticket_id: &'a str,
    },
    Link {
        ticket_url: Option<&'a str>,
        data: Option<&'a str>,
    },
    Unlink {
        ticket_id: &'a str,
    },
    Create(&'a TicketCreateArgs),
}

impl TicketOp<'_> {
    /// The verb name, for logs: `Create` carries the `--data` body, so the op
    /// itself is never a log field.
    pub fn verb(&self) -> &'static str {
        match self {
            TicketOp::List { .. } => "list",
            TicketOp::Get { .. } => "get",
            TicketOp::Link { .. } => "link",
            TicketOp::Unlink { .. } => "unlink",
            TicketOp::Create(_) => "create",
        }
    }
}

fn control<'a>(workspace_id: &'a str, control_id: &'a str) -> Parent<'a> {
    Parent {
        kind: ParentKind::Control,
        ids: [workspace_id, control_id],
    }
}

fn risk<'a>(register_id: &'a str, risk_id: &'a str) -> Parent<'a> {
    Parent {
        kind: ParentKind::Risk,
        ids: [register_id, risk_id],
    }
}

fn monitor<'a>(workspace_id: &'a str, test_id: &'a str) -> Parent<'a> {
    Parent {
        kind: ParentKind::Monitor,
        ids: [workspace_id, test_id],
    }
}

/// `(parent, op)` for a control. `create` without ids (only legal with
/// `--example`, which never reaches a handler) is an error.
pub fn control_target(action: &ControlTicketAction) -> Result<(Parent<'_>, TicketOp<'_>)> {
    Ok(match action {
        ControlTicketAction::List {
            workspace_id,
            control_id,
            done,
            list,
        } => (control(workspace_id, control_id), TicketOp::List { done: *done, list }),
        ControlTicketAction::Link {
            workspace_id,
            control_id,
            ticket_url,
            data,
        } => (
            control(workspace_id, control_id),
            TicketOp::Link {
                ticket_url: ticket_url.as_deref(),
                data: data.as_deref(),
            },
        ),
        ControlTicketAction::Unlink {
            workspace_id,
            control_id,
            ticket_id,
        } => (control(workspace_id, control_id), TicketOp::Unlink { ticket_id }),
        ControlTicketAction::Create {
            workspace_id,
            control_id,
            args,
        } => {
            let (Some(workspace_id), Some(control_id)) = (workspace_id, control_id) else {
                bail!("`drata control ticket create` requires <workspace_id> <control_id> (or use --example)");
            };
            (control(workspace_id, control_id), TicketOp::Create(args))
        }
    })
}

/// `(parent, op)` for a risk. `create` without ids is an error.
pub fn risk_target(action: &RiskTicketAction) -> Result<(Parent<'_>, TicketOp<'_>)> {
    Ok(match action {
        RiskTicketAction::List {
            register_id,
            risk_id,
            done,
            list,
        } => (risk(register_id, risk_id), TicketOp::List { done: *done, list }),
        RiskTicketAction::Link {
            register_id,
            risk_id,
            ticket_url,
            data,
        } => (
            risk(register_id, risk_id),
            TicketOp::Link {
                ticket_url: ticket_url.as_deref(),
                data: data.as_deref(),
            },
        ),
        RiskTicketAction::Unlink {
            register_id,
            risk_id,
            ticket_id,
        } => (risk(register_id, risk_id), TicketOp::Unlink { ticket_id }),
        RiskTicketAction::Create {
            register_id,
            risk_id,
            args,
        } => {
            let (Some(register_id), Some(risk_id)) = (register_id, risk_id) else {
                bail!("`drata risk ticket create` requires <register_id> <risk_id> (or use --example)");
            };
            (risk(register_id, risk_id), TicketOp::Create(args))
        }
    })
}

/// `(parent, op)` for a monitoring test. `create` without ids is an error.
pub fn monitor_target(action: &MonitorTicketAction) -> Result<(Parent<'_>, TicketOp<'_>)> {
    Ok(match action {
        MonitorTicketAction::List {
            workspace_id,
            test_id,
            done,
            list,
        } => (monitor(workspace_id, test_id), TicketOp::List { done: *done, list }),
        MonitorTicketAction::Get {
            workspace_id,
            test_id,
            ticket_id,
        } => (monitor(workspace_id, test_id), TicketOp::Get { ticket_id }),
        MonitorTicketAction::Link {
            workspace_id,
            test_id,
            ticket_url,
            data,
        } => (
            monitor(workspace_id, test_id),
            TicketOp::Link {
                ticket_url: ticket_url.as_deref(),
                data: data.as_deref(),
            },
        ),
        MonitorTicketAction::Unlink {
            workspace_id,
            test_id,
            ticket_id,
        } => (monitor(workspace_id, test_id), TicketOp::Unlink { ticket_id }),
        MonitorTicketAction::Create {
            workspace_id,
            test_id,
            args,
        } => {
            let (Some(workspace_id), Some(test_id)) = (workspace_id, test_id) else {
                bail!("`drata monitor ticket create` requires <workspace_id> <test_id> (or use --example)");
            };
            (monitor(workspace_id, test_id), TicketOp::Create(args))
        }
    })
}

/// The `--example` skeleton for a `create` action, if that is what was asked.
pub fn create_example(args: &TicketCreateArgs, spec_path: &str) -> Option<Result<String>> {
    if !args.example {
        return None;
    }
    Some(
        spec::example_for_operation(crate::backend::Backend::Drata, "POST", spec_path)
            .and_then(|s| s.ok_or_else(|| eyre::eyre!("operation `POST {}` has no JSON request body", spec_path))),
    )
}

pub const CONTROL_CREATE_SPEC_PATH: &str = "/workspaces/{workspaceId}/controls/{controlId}/tickets";
pub const RISK_CREATE_SPEC_PATH: &str = "/risk-registers/{riskRegisterId}/risks/{riskId}/tickets";
pub const MONITOR_CREATE_SPEC_PATH: &str = "/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets";

/// `GET <parent>/tickets` path with the optional `isDone` filter.
fn build_list_path(parent: &Parent<'_>, done: Option<bool>) -> Result<String> {
    let mut q = QueryPath::new(parent.path("/tickets")?);
    q.push_opt("isDone", done);
    Ok(q.finish())
}

/// `POST <parent>/ticket-links` body: `--data` merged with the URL, which is
/// required in the merged body.
fn build_link_body(ticket_url: Option<&str>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("ticketUrl", ticket_url);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "ticketUrl", "<TICKET_URL>")?;
    Ok(body)
}

/// The create body: `--data` merged with the given flags. `connectionId` and
/// at least one field are required in the merged body; each `--field` is
/// `<field> <type> <value>` with the type checked against the spec enum.
fn build_create_body(args: &TicketCreateArgs) -> Result<Value> {
    let mut fields = Vec::new();
    for triple in args.fields.chunks(3) {
        let [field, kind, value] = triple else {
            bail!("--field takes exactly three values: <field> <type> <value>");
        };
        if !FIELD_TYPES.contains(&kind.as_str()) {
            bail!("--field type `{}` is not one of: {}", kind, FIELD_TYPES.join(", "));
        }
        fields.push(json!({ "field": field, "type": kind, "value": value }));
    }
    let mut flags = Flags::new();
    flags
        .set_opt("connectionId", args.connection_id)
        .set_opt("projectId", args.project_id.as_deref())
        .set_opt("issueTypeId", args.issue_type_id.as_deref())
        .set_opt("listId", args.list_id.as_deref())
        .set_opt("teamId", args.team_id.as_deref())
        .set_if("useRichContent", args.use_rich_content, true);
    if !fields.is_empty() {
        flags.set("fields", fields);
    }
    let body = data::merge(args.data.as_deref(), DataSource::Any, flags)?;
    data::require(&body, "connectionId", "--connection-id")?;
    if body.get("fields").and_then(Value::as_array).is_none_or(Vec::is_empty) {
        bail!("ticket create requires at least one --field <field> <type> <value> (or `fields` in --data)");
    }
    Ok(body)
}

/// Run one ticket verb against `parent`.
#[instrument(skip(client, config, confirm, op))]
pub async fn handle(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    parent: Parent<'_>,
    op: TicketOp<'_>,
) -> Result<()> {
    debug!(?parent, verb = op.verb(), "ticket");
    match op {
        TicketOp::List { done, list } => {
            print_list(client, config, &build_list_path(&parent, done)?, list).await?;
        }
        TicketOp::Get { ticket_id } => {
            let result = client.get(&parent.ticket_path(ticket_id)?).await?;
            print_value(&result, &config.output_format);
        }
        TicketOp::Link { ticket_url, data } => {
            let path = parent.path("/ticket-links")?;
            let body = build_link_body(ticket_url, data)?;
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let result = client.post(&path, body).await?;
            print_value(&result, &config.output_format);
        }
        TicketOp::Unlink { ticket_id } => {
            let path = parent.ticket_path(ticket_id)?;
            client.require_writes("DELETE", &path)?;
            if !confirm("DELETE", &path)? {
                bail!("aborted");
            }
            let result = client.delete(&path, None).await?;
            print_value(&result, &config.output_format);
        }
        TicketOp::Create(args) => {
            let body = build_create_body(args)?;
            let path = parent.path("/tickets")?;
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let result = client.post(&path, body).await?;
            print_value(&result, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
