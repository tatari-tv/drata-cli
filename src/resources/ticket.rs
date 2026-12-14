//! Tickets linked to a control, risk or monitoring test.
//!
//! One implementation, parameterized by the parent's path (`<parent>`, e.g.
//! `/workspaces/1/controls/2`):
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
//! are gone. A monitoring test's `{ticketId}` may be `externalTicketId:<KEY>`,
//! so the ticket id is encoded as one path segment. A 503 (ticketing system
//! unavailable) or 422 prints the server's message through `format_api_error`.

use crate::cli::{ControlTicketAction, MonitorTicketAction, RiskTicketAction, TicketCreateArgs};
use crate::client::{CURSOR_SIZE_MAX, DrataClient, encode_path_segment};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{DataSource, read_data};
use crate::output::print_value;
use crate::path;
use crate::query::QueryPath;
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

/// One ticket verb, with the ids already folded into the parent path.
#[derive(Debug)]
pub enum TicketOp<'a> {
    List { done: Option<bool> },
    Get { ticket_id: &'a str },
    Link { ticket_url: &'a str },
    Unlink { ticket_id: &'a str },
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

/// `(<parent>, op)` for a control. `create` without ids (only legal with
/// `--example`, which never reaches a handler) is an error.
pub fn control_target(action: &ControlTicketAction) -> Result<(String, TicketOp<'_>)> {
    Ok(match action {
        ControlTicketAction::List {
            workspace_id,
            control_id,
            done,
        } => (
            control_parent(workspace_id, control_id)?,
            TicketOp::List { done: *done },
        ),
        ControlTicketAction::Link {
            workspace_id,
            control_id,
            ticket_url,
        } => (control_parent(workspace_id, control_id)?, TicketOp::Link { ticket_url }),
        ControlTicketAction::Unlink {
            workspace_id,
            control_id,
            ticket_id,
        } => (
            control_parent(workspace_id, control_id)?,
            TicketOp::Unlink { ticket_id },
        ),
        ControlTicketAction::Create {
            workspace_id,
            control_id,
            args,
        } => {
            let (Some(workspace_id), Some(control_id)) = (workspace_id, control_id) else {
                bail!("`drata control ticket create` requires <workspace_id> <control_id> (or use --example)");
            };
            (control_parent(workspace_id, control_id)?, TicketOp::Create(args))
        }
    })
}

/// `(<parent>, op)` for a risk. `create` without ids is an error.
pub fn risk_target(action: &RiskTicketAction) -> Result<(String, TicketOp<'_>)> {
    Ok(match action {
        RiskTicketAction::List {
            register_id,
            risk_id,
            done,
        } => (risk_parent(register_id, risk_id)?, TicketOp::List { done: *done }),
        RiskTicketAction::Link {
            register_id,
            risk_id,
            ticket_url,
        } => (risk_parent(register_id, risk_id)?, TicketOp::Link { ticket_url }),
        RiskTicketAction::Unlink {
            register_id,
            risk_id,
            ticket_id,
        } => (risk_parent(register_id, risk_id)?, TicketOp::Unlink { ticket_id }),
        RiskTicketAction::Create {
            register_id,
            risk_id,
            args,
        } => {
            let (Some(register_id), Some(risk_id)) = (register_id, risk_id) else {
                bail!("`drata risk ticket create` requires <register_id> <risk_id> (or use --example)");
            };
            (risk_parent(register_id, risk_id)?, TicketOp::Create(args))
        }
    })
}

/// `(<parent>, op)` for a monitoring test. `create` without ids is an error.
pub fn monitor_target(action: &MonitorTicketAction) -> Result<(String, TicketOp<'_>)> {
    Ok(match action {
        MonitorTicketAction::List {
            workspace_id,
            test_id,
            done,
        } => (monitor_parent(workspace_id, test_id)?, TicketOp::List { done: *done }),
        MonitorTicketAction::Get {
            workspace_id,
            test_id,
            ticket_id,
        } => (monitor_parent(workspace_id, test_id)?, TicketOp::Get { ticket_id }),
        MonitorTicketAction::Link {
            workspace_id,
            test_id,
            ticket_url,
        } => (monitor_parent(workspace_id, test_id)?, TicketOp::Link { ticket_url }),
        MonitorTicketAction::Unlink {
            workspace_id,
            test_id,
            ticket_id,
        } => (monitor_parent(workspace_id, test_id)?, TicketOp::Unlink { ticket_id }),
        MonitorTicketAction::Create {
            workspace_id,
            test_id,
            args,
        } => {
            let (Some(workspace_id), Some(test_id)) = (workspace_id, test_id) else {
                bail!("`drata monitor ticket create` requires <workspace_id> <test_id> (or use --example)");
            };
            (monitor_parent(workspace_id, test_id)?, TicketOp::Create(args))
        }
    })
}

fn control_parent(workspace_id: &str, control_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/controls/{controlId}",
        &[&workspace_id, &control_id],
    )
}

fn risk_parent(register_id: &str, risk_id: &str) -> Result<String> {
    path::build(
        "/risk-registers/{riskRegisterId}/risks/{riskId}",
        &[&register_id, &risk_id],
    )
}

fn monitor_parent(workspace_id: &str, test_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/monitoring-tests/{testId}",
        &[&workspace_id, &test_id],
    )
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

/// `<parent>/tickets`: list and create. Pure.
fn tickets_path(parent: &str) -> String {
    format!("{}/tickets", parent)
}

/// `<parent>/ticket-links`: link an existing ticket by URL. Pure.
fn links_path(parent: &str) -> String {
    format!("{}/ticket-links", parent)
}

/// `<parent>/tickets/{ticketId}`: get and unlink, the id one encoded segment
/// (`externalTicketId:ENG-1` keeps its `:`). Pure.
fn ticket_path(parent: &str, ticket_id: &str) -> String {
    format!("{}/tickets/{}", parent, encode_path_segment(ticket_id))
}

/// `GET <parent>/tickets` path with the optional `isDone` filter. Pure.
fn build_list_path(parent: &str, done: Option<bool>) -> String {
    let mut q = QueryPath::new(tickets_path(parent));
    q.push_opt("isDone", done);
    q.finish()
}

/// `POST <parent>/ticket-links` body: the ticket URL. Pure.
fn build_link_body(ticket_url: &str) -> Value {
    json!({ "ticketUrl": ticket_url })
}

/// Build the create body from flags. Pure. `connectionId` and at least one
/// field are required by the spec; each `--field` is `<field> <type> <value>`
/// with the type checked against the spec enum.
fn build_create_body(args: &TicketCreateArgs) -> Result<Value> {
    let connection_id = args
        .connection_id
        .ok_or_else(|| eyre::eyre!("ticket create requires --connection-id (or use --data/--example)"))?;
    if args.fields.is_empty() {
        bail!("ticket create requires at least one --field <field> <type> <value> (or use --data/--example)");
    }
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
    let mut body = json!({ "connectionId": connection_id, "fields": fields });
    for (key, value) in [
        ("projectId", &args.project_id),
        ("issueTypeId", &args.issue_type_id),
        ("listId", &args.list_id),
        ("teamId", &args.team_id),
    ] {
        if let Some(v) = value {
            body[key] = json!(v);
        }
    }
    if args.use_rich_content {
        body["useRichContent"] = json!(true);
    }
    Ok(body)
}

/// Run one ticket verb against the parent at `parent`.
#[instrument(skip(client, config, confirm, op))]
pub async fn handle(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    parent: &str,
    op: TicketOp<'_>,
) -> Result<()> {
    debug!(parent, verb = op.verb(), "ticket");
    match op {
        TicketOp::List { done } => {
            let items = client.get_all(&build_list_path(parent, done), CURSOR_SIZE_MAX).await?;
            print_value(&json!({ "data": items }), &config.output_format);
        }
        TicketOp::Get { ticket_id } => {
            let result = client.get(&ticket_path(parent, ticket_id)).await?;
            print_value(&result, &config.output_format);
        }
        TicketOp::Link { ticket_url } => {
            let path = links_path(parent);
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let result = client.post(&path, build_link_body(ticket_url)).await?;
            print_value(&result, &config.output_format);
        }
        TicketOp::Unlink { ticket_id } => {
            let path = ticket_path(parent, ticket_id);
            client.require_writes("DELETE", &path)?;
            if !confirm("DELETE", &path)? {
                bail!("aborted");
            }
            let result = client.delete(&path, None).await?;
            print_value(&result, &config.output_format);
        }
        TicketOp::Create(args) => {
            let body = match &args.data {
                Some(raw) => read_data(raw, DataSource::Any)?,
                None => build_create_body(args)?,
            };
            let path = tickets_path(parent);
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
