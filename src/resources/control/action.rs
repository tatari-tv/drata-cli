//! `drata control run-action | reset-mappings | workspace-group`.
//!
//! | Command | Method | Path | Body |
//! |---------|--------|------|------|
//! | `run-action` | POST | `/workspaces/{w}/controls/{c}/actions` | `action`, `rationale` |
//! | `reset-mappings` | POST | `/workspaces/{w}/controls/action-reset-mappings` | `controlIds` |
//! | `workspace-group` | GET | `/workspaces/{w}/controls/{c}/workspace-group` | none |
//!
//! `reset-mappings` answers one result per control under `results`; every row is
//! printed and the command exits 1 when any row's `success` is false.

use super::{skeleton, write};
use crate::UsageError;
use crate::cli::{ControlAction, ControlActionKind};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::wire_name;
use crate::resources::bulk::{self, RESET};
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const ACTIONS: &str = "/workspaces/{workspaceId}/controls/{controlId}/actions";
const RESET_MAPPINGS: &str = "/workspaces/{workspaceId}/controls/action-reset-mappings";
const WORKSPACE_GROUP: &str = "/workspaces/{workspaceId}/controls/{controlId}/workspace-group";

/// The `--example` skeleton of `run-action` or `reset-mappings`, `None` otherwise.
pub fn example_if_requested(action: &ControlAction) -> Option<Result<String>> {
    match action {
        ControlAction::RunAction { example: true, .. } => Some(skeleton("POST", ACTIONS)),
        ControlAction::ResetMappings { example: true, .. } => Some(skeleton("POST", RESET_MAPPINGS)),
        _ => None,
    }
}

/// The `run-action` body: `--data` merged with the flags, `action` required,
/// and `rationale` required for `markOutOfScope` (the spec's "required when").
/// A missing flag is a `UsageError`, exit 2. Pure.
pub fn build_run_action(
    action: Option<&ControlActionKind>,
    rationale: Option<&str>,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("action", action.map(wire_name))
        .set_opt("rationale", rationale);
    let body = data::merge(data, DataSource::Any, flags)?;
    let usage = |e: eyre::Report| eyre::Report::new(UsageError(e.to_string()));
    data::require(&body, "action", "--action").map_err(usage)?;
    if body["action"].as_str() == Some("markOutOfScope") {
        data::require(&body, "rationale", "--rationale with markOutOfScope").map_err(usage)?;
    }
    Ok(body)
}

/// The `reset-mappings` body: `--data` merged with `--control-id`. Pure.
pub fn build_reset(control_ids: &[u64], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !control_ids.is_empty() {
        flags.set("controlIds", control_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "controlIds", "--control-id")?;
    Ok(body)
}

#[instrument(skip_all)]
pub async fn run_action(
    action: &ControlAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    let ControlAction::RunAction {
        workspace_id,
        control_id,
        action,
        rationale,
        data,
        ..
    } = action
    else {
        bail!("internal: run_action called with another action");
    };
    let (Some(workspace_id), Some(control_id)) = (workspace_id.as_deref(), control_id.as_deref()) else {
        bail!("`control run-action` requires <WORKSPACE_ID> and <CONTROL_ID>");
    };
    let path = path::build(ACTIONS, &[&workspace_id, &control_id])?;
    let body = build_run_action(action.as_ref(), rationale.as_deref(), data.as_deref())?;
    write(client, config, confirm, "POST", &path, Some(body)).await
}

#[instrument(skip_all)]
pub async fn reset_mappings(
    action: &ControlAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    let ControlAction::ResetMappings {
        workspace_id,
        control_id,
        data,
        ..
    } = action
    else {
        bail!("internal: reset_mappings called with another action");
    };
    let workspace_id = workspace_id
        .as_deref()
        .ok_or_else(|| eyre!("`control reset-mappings` requires <WORKSPACE_ID>"))?;
    let path = path::build(RESET_MAPPINGS, &[&workspace_id])?;
    let body = build_reset(control_id, data.as_deref())?;
    debug!(path, "control reset-mappings");
    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }
    bulk::post(client, config, &path, body, RESET).await
}

#[instrument(skip(client, config))]
pub async fn workspace_group(
    client: &DrataClient,
    config: &Config,
    workspace_id: &str,
    control_id: &str,
) -> Result<()> {
    let path = path::build(WORKSPACE_GROUP, &[&workspace_id, &control_id])?;
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}
