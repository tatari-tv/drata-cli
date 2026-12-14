//! `drata personnel run-action`: `POST /personnel/actions`.
//!
//! `reset-sync` resets the IdP/HRIS sync status of the given personnel;
//! `reset-sync-all` resets it for every personnel record in the account. The
//! spec requires `personnelIds` with `reset-sync` and forbids it with
//! `reset-sync-all`; both rules run on the merged body before the confirm.
//! `reset-sync-all` prints an account-wide preamble on stderr (also under
//! `--yes`) between `require_writes` and the confirm.

use crate::UsageError;
use crate::backend::Backend;
use crate::cli::PersonnelActionKind;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::query::wire_name;
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

pub const ACTIONS: &str = "/personnel/actions";

fn usage(msg: impl Into<String>) -> eyre::Report {
    eyre::Report::new(UsageError(msg.into()))
}

/// The `run-action` body: `--data` merged with `--action` and
/// `--personnel-id`. `action` is required; `reset-sync` needs a non-empty
/// `personnelIds` and `reset-sync-all` takes none (the spec's rules). Every
/// miss is a `UsageError`, exit 2. Pure.
pub fn build_body(action: Option<&PersonnelActionKind>, personnel_ids: &[u64], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("action", action.map(wire_name));
    if !personnel_ids.is_empty() {
        flags.set("personnelIds", personnel_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "action", "--action").map_err(|e| usage(e.to_string()))?;
    let ids = body.get("personnelIds").filter(|v| !v.is_null());
    let has_ids = ids.and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    match body.get("action").and_then(Value::as_str) {
        Some("reset-sync") if !has_ids => Err(usage(
            "reset-sync requires --personnel-id (or `personnelIds` in --data)",
        )),
        Some("reset-sync-all") if ids.is_some() => Err(usage(
            "reset-sync-all resets every personnel record and takes no --personnel-id (or `personnelIds` in --data)",
        )),
        _ => Ok(body),
    }
}

/// The stderr preamble of a body whose `action` is `reset-sync-all`, `None`
/// for any other action. Pure.
pub fn preamble(body: &Value) -> Option<&'static str> {
    (body.get("action").and_then(Value::as_str) == Some(wire_name(&PersonnelActionKind::ResetSyncAll).as_str()))
        .then_some(
            "reset-sync-all: resetting the IdP/HRIS sync status of every personnel record in the account \
         (account-wide, irreversible)",
        )
}

/// The `--example` skeleton of `run-action`.
pub fn example() -> Result<String> {
    spec::example_for_operation(Backend::Drata, "POST", ACTIONS)?
        .ok_or_else(|| eyre::eyre!("operation `POST {ACTIONS}` has no JSON request body"))
}

#[instrument(skip_all)]
pub async fn run(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    action: Option<&PersonnelActionKind>,
    personnel_ids: &[u64],
    data: Option<&str>,
) -> Result<()> {
    debug!(?action, ids = personnel_ids.len(), "personnel run-action");
    client.require_writes("POST", ACTIONS)?;
    let body = build_body(action, personnel_ids, data)?;
    if let Some(line) = preamble(&body) {
        eprintln!("{line}");
    }
    if !confirm("POST", ACTIONS)? {
        bail!("aborted");
    }
    let result = client.post(ACTIONS, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
