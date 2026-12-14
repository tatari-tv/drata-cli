//! `drata custom-connection session ...`: batch uploads of a custom
//! connection resource's records.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/custom-connections/{connectionId}/resources/{resourceId}/sessions` |
//! | `upsert` | POST | `.../sessions/{sessionId}` (one record or an array) |
//! | `run-action` | POST | `.../sessions/{sessionId}/actions` |
//!
//! `upsert` uploads records that stay inactive until the session completes; it
//! shares the per-item rule of `record upsert` (`bulk::CUSTOM_DATA`).
//! `run-action --action complete` activates them and permanently deletes every
//! record of the resource not in the session, so it prints a preamble saying
//! so (also under `--yes`) before the confirm.

use super::record::{example, need, upsert};
use super::send;
use crate::cli::{CustomSessionAction, CustomSessionActionKind, CustomSessionStatus};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use eyre::Result;
use serde_json::Value;
use tracing::{debug, instrument};

const SESSIONS: &str = "/custom-connections/{connectionId}/resources/{resourceId}/sessions";
const SESSION: &str = "/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}";
const ACTIONS: &str = "/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}/actions";

/// `GET .../sessions` with the `status` filter.
pub fn list_path(connection_id: &str, resource_id: &str, status: Option<&CustomSessionStatus>) -> Result<String> {
    let mut q = QueryPath::new(path::build(SESSIONS, &[&connection_id, &resource_id])?);
    q.push_opt("status", status.map(wire_name));
    Ok(q.finish())
}

/// `.../sessions/{sessionId}`, the session id one encoded segment.
pub fn session_path(connection_id: &str, resource_id: &str, session_id: &str) -> Result<String> {
    path::build(SESSION, &[&connection_id, &resource_id, &session_id])
}

/// `.../sessions/{sessionId}/actions`.
pub fn actions_path(connection_id: &str, resource_id: &str, session_id: &str) -> Result<String> {
    path::build(ACTIONS, &[&connection_id, &resource_id, &session_id])
}

/// The `run-action` body: `--data` merged with `--action`; `action` required.
/// Pure.
pub fn build_action(action: Option<&CustomSessionActionKind>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("action", action.map(wire_name));
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "action", "--action")?;
    Ok(body)
}

/// The stderr preamble of a `run-action` body whose `action` is `complete`
/// (from the flag or from `--data`), `None` for any other action. Pure.
pub fn preamble(connection_id: &str, resource_id: &str, session_id: &str, body: &Value) -> Option<String> {
    let complete = wire_name(&CustomSessionActionKind::Complete);
    (body.get("action").and_then(Value::as_str) == Some(complete.as_str())).then(|| {
        format!(
            "completing session {session_id} of custom connection {connection_id}, resource {resource_id}: \
             this activates the session's records and permanently deletes every record of the resource \
             that is not in the session (irreversible)"
        )
    })
}

/// The `--example` skeleton of a body verb, `None` otherwise.
pub fn example_if_requested(action: &CustomSessionAction) -> Option<Result<String>> {
    match action {
        CustomSessionAction::Upsert { example: true, .. } => Some(example("POST", SESSION)),
        CustomSessionAction::RunAction { example: true, .. } => Some(example("POST", ACTIONS)),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle(
    action: &CustomSessionAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        CustomSessionAction::List {
            connection_id,
            resource_id,
            status,
            all,
            list,
        } => {
            let path = list_path(connection_id, resource_id, status.as_ref())?;
            debug!(path, "custom-connection session list");
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        CustomSessionAction::Upsert {
            connection_id,
            resource_id,
            session_id,
            data,
            example: _,
        } => {
            let verb = "session upsert";
            let path = session_path(
                need(connection_id, "CONNECTION_ID", verb)?,
                need(resource_id, "RESOURCE_ID", verb)?,
                need(session_id, "SESSION_ID", verb)?,
            )?;
            upsert(client, config, confirm, &path, need(data, "--data", verb)?).await
        }
        CustomSessionAction::RunAction {
            connection_id,
            resource_id,
            session_id,
            action,
            data,
            example: _,
        } => {
            let verb = "session run-action";
            let (connection_id, resource_id, session_id) = (
                need(connection_id, "CONNECTION_ID", verb)?,
                need(resource_id, "RESOURCE_ID", verb)?,
                need(session_id, "SESSION_ID", verb)?,
            );
            let path = actions_path(connection_id, resource_id, session_id)?;
            client.require_writes("POST", &path)?;
            let body = build_action(action.as_ref(), data.as_deref())?;
            if let Some(line) = preamble(connection_id, resource_id, session_id, &body) {
                eprintln!("{line}");
            }
            send(client, config, confirm, "POST", &path, Some(body)).await
        }
    }
}

#[cfg(test)]
mod tests;
