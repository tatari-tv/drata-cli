//! `drata personnel ...` - personnel records.
//!
//! Paths: `/personnel` (list), `/personnel/{personnelId}` (get/update),
//! `/personnel/actions` (`run-action`, `action.rs`). `background.rs` holds
//! `drata background-check create`. Confirmed camelCase from spec:
//! `employmentStatus`, `startedAt`, `separatedAt`, `notHumanReason`.
//! Enum field promoted to `clap::ValueEnum`: `employmentStatus`.
//!
//! `search` reads `/personnel-search` or `/workspaces/{workspaceId}/personnel-search`
//! (`search.rs`); `group` is the workspace personnel scope (`scope.rs`, beta).
//!
//! `update` requires `notHumanReason` in the merged body when
//! `employmentStatus` is `OUT_OF_SCOPE` (the spec's rule); `customFields` goes
//! in `--data`.

pub mod action;
pub mod background;
pub mod group;
pub mod scope;
pub mod search;

use crate::cli::{EmploymentStatus, PersonnelAction, PersonnelExpand};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use eyre::{Result, bail};
use tracing::{debug, instrument};

pub async fn handle(
    action: &PersonnelAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        PersonnelAction::List {
            all,
            employment_status,
            compliance_status,
            expand,
            list: list_args,
        } => {
            debug!(all, expand_len = expand.len(), "personnel list");
            let mut q = QueryPath::new("/personnel");
            q.push_each("employmentStatus[]", employment_status.iter().map(wire_name))
                .push_each("complianceStatus[]", compliance_status.iter().map(wire_name))
                .push_each("expand[]", expand.iter().map(wire_name));
            print_list_as(
                client,
                config,
                &q.finish(),
                list_args,
                Output { all: *all, limit: None },
            )
            .await
        }
        PersonnelAction::Get { personnel_id, expand } => get(client, config, personnel_id, expand).await,
        PersonnelAction::Search(args) => {
            let (query, facets) = search::build_search(args)?;
            crate::resources::search::run(client, config, query, &facets, args.list.count).await
        }
        PersonnelAction::Group { action } => scope::handle(action, client, config, confirm).await,
        PersonnelAction::RunAction {
            action,
            personnel_id,
            data,
            example: _,
        } => action::run(client, config, confirm, action.as_ref(), personnel_id, data.as_deref()).await,
        PersonnelAction::Update {
            personnel_id,
            employment_status,
            started_at,
            separated_at,
            not_human_reason,
            data,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt(
                    "employmentStatus",
                    employment_status.as_ref().map(employment_status_str),
                )
                .set_opt("startedAt", started_at.as_deref())
                .set_opt("separatedAt", separated_at.as_deref())
                .set_opt("notHumanReason", not_human_reason.as_deref());
            update(client, config, confirm, personnel_id, flags, data.as_deref()).await
        }
    }
}

/// The `--example` skeleton of `run-action`, `None` otherwise.
pub fn example_if_requested(action: &PersonnelAction) -> Option<Result<String>> {
    match action {
        PersonnelAction::RunAction { example: true, .. } => Some(action::example()),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, personnel_id: &str, expand: &[PersonnelExpand]) -> Result<()> {
    debug!(personnel_id, expand_len = expand.len(), "personnel get");
    let mut q = QueryPath::new(path::build("/personnel/{personnelId}", &[&personnel_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let resp = client.get(&q.finish()).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    personnel_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(personnel_id, "personnel update");
    let path = path::build("/personnel/{personnelId}", &[&personnel_id])?;
    client.require_writes("PUT", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    check_update_body(&body)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The spec's conditional requirement on the merged update body: an
/// `OUT_OF_SCOPE` employment status needs a non-empty `notHumanReason`. Pure.
pub fn check_update_body(body: &serde_json::Value) -> Result<()> {
    if body.get("employmentStatus").and_then(serde_json::Value::as_str) == Some("OUT_OF_SCOPE")
        && body
            .get("notHumanReason")
            .and_then(serde_json::Value::as_str)
            .is_none_or(str::is_empty)
    {
        bail!("--employment-status OUT_OF_SCOPE requires --not-human-reason (or `notHumanReason` in --data)");
    }
    Ok(())
}

fn employment_status_str(es: &EmploymentStatus) -> &'static str {
    match es {
        EmploymentStatus::CurrentEmployee => "CURRENT_EMPLOYEE",
        EmploymentStatus::FormerEmployee => "FORMER_EMPLOYEE",
        EmploymentStatus::CurrentContractor => "CURRENT_CONTRACTOR",
        EmploymentStatus::FormerContractor => "FORMER_CONTRACTOR",
        EmploymentStatus::OutOfScope => "OUT_OF_SCOPE",
        EmploymentStatus::Unknown => "UNKNOWN",
        EmploymentStatus::SpecialFormerEmployee => "SPECIAL_FORMER_EMPLOYEE",
        EmploymentStatus::SpecialFormerContractor => "SPECIAL_FORMER_CONTRACTOR",
        EmploymentStatus::FutureHire => "FUTURE_HIRE",
        EmploymentStatus::ServiceAccount => "SERVICE_ACCOUNT",
    }
}

#[cfg(test)]
mod tests;
