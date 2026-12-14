//! `drata risk library list | get | copy`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/risk-registers/{r}/risk-library` |
//! | `get` | GET | `/risk-registers/{r}/risk-library/{riskLibraryId}` |
//! | `copy` | POST | `/risk-library/action-copy` |
//!
//! `copy` is irreversible and one POST, so there is nothing to roll back. Its
//! four required body fields, and their types (numeric `registerId`, string
//! arrays for `riskIds` and `riskGroups`), are checked on the merged body
//! before the confirm.

use super::{example_skeleton, write};
use crate::UsageError;
use crate::cli::{RiskLibraryAction, RiskLibraryCopyType, RiskLibraryExpand, RiskLibraryGroup};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use clap::ValueEnum;
use eyre::Result;
use serde_json::{Value, json};
use tracing::{debug, instrument};

const LIBRARY: &str = "/risk-registers/{riskRegisterId}/risk-library";
const ITEM: &str = "/risk-registers/{riskRegisterId}/risk-library/{riskLibraryId}";
const COPY: &str = "/risk-library/action-copy";

/// The `--example` skeleton of `copy`, `None` otherwise.
pub fn example_if_requested(action: &RiskLibraryAction) -> Option<Result<String>> {
    match action {
        RiskLibraryAction::Copy { example: true, .. } => Some(example_skeleton("POST", COPY)),
        _ => None,
    }
}

fn usage(msg: String) -> eyre::Report {
    eyre::Report::new(UsageError(msg))
}

/// The `copy` body: `--data` merged with the flags. `bulkActionType` and
/// `registerId` are required; the list the type selects (`riskIds` for
/// COPY_BY_IDS, `riskGroups` for COPY_BY_GROUPS) must be non-empty, and the
/// other defaults to `[]` so the body carries all four required keys. A miss is
/// a `UsageError`, exit 2, before the confirm. Pure.
pub fn build_copy(
    bulk_action_type: Option<&RiskLibraryCopyType>,
    register_id: Option<u64>,
    risk_ids: &[String],
    risk_groups: &[RiskLibraryGroup],
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("bulkActionType", bulk_action_type.map(wire_name))
        .set_opt("registerId", register_id);
    if !risk_ids.is_empty() {
        flags.set("riskIds", risk_ids.to_vec());
    }
    if !risk_groups.is_empty() {
        flags.set("riskGroups", risk_groups.iter().map(wire_name).collect::<Vec<_>>());
    }
    let mut body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "bulkActionType", "--bulk-action-type").map_err(|e| usage(e.to_string()))?;
    data::require(&body, "registerId", "--register-id").map_err(|e| usage(e.to_string()))?;
    let (selected, selected_flag, other) = match body["bulkActionType"].as_str() {
        Some("COPY_BY_IDS") => ("riskIds", "--risk-id", "riskGroups"),
        Some("COPY_BY_GROUPS") => ("riskGroups", "--risk-group", "riskIds"),
        _ => {
            return Err(usage(format!(
                "`bulkActionType` must be COPY_BY_IDS or COPY_BY_GROUPS, got {}",
                body["bulkActionType"]
            )));
        }
    };
    if body[selected].as_array().is_none_or(Vec::is_empty) {
        return Err(usage(format!(
            "{} needs {selected_flag} (or a non-empty `{selected}` in --data)",
            body["bulkActionType"].as_str().unwrap_or_default()
        )));
    }
    if body.get(other).is_none_or(Value::is_null) {
        body[other] = json!([]);
    }
    check_copy_types(&body)?;
    Ok(body)
}

/// The merged `copy` body's types, per the spec: `registerId` a positive
/// integer, `riskIds` an array of strings, `riskGroups` an array of the
/// spec's group values. A miss is a `UsageError` (exit 2), before the confirm
/// of an irreversible POST. Pure.
fn check_copy_types(body: &Value) -> Result<()> {
    let register = &body["registerId"];
    if !register.as_u64().is_some_and(|n| n >= 1) {
        return Err(usage(format!(
            "`registerId` must be a positive integer, got {register}"
        )));
    }
    let ids = &body["riskIds"];
    if !ids.as_array().is_some_and(|a| a.iter().all(Value::is_string)) {
        return Err(usage(format!("`riskIds` must be an array of strings, got {ids}")));
    }
    let groups = &body["riskGroups"];
    let allowed: Vec<String> = RiskLibraryGroup::value_variants().iter().map(wire_name).collect();
    let valid = groups.as_array().is_some_and(|a| {
        a.iter()
            .all(|g| g.as_str().is_some_and(|g| allowed.iter().any(|v| v == g)))
    });
    if !valid {
        return Err(usage(format!(
            "`riskGroups` must be an array of {}, got {groups}",
            allowed.join(" | ")
        )));
    }
    Ok(())
}

/// `GET .../risk-library` with its filters and `expand[]`. Pure past path building.
pub fn list_path(
    register_id: &str,
    risk_id: Option<&str>,
    title: Option<&str>,
    description: Option<&str>,
    expand: &[RiskLibraryExpand],
) -> Result<String> {
    let mut q = QueryPath::new(path::build(LIBRARY, &[&register_id])?);
    q.push_opt("riskId", risk_id)
        .push_opt("title", title)
        .push_opt("description", description)
        .push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

#[instrument(skip_all)]
pub async fn handle(
    action: &RiskLibraryAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        RiskLibraryAction::List {
            register_id,
            risk_id,
            title,
            description,
            expand,
            list,
        } => {
            debug!(register_id, "risk library list");
            let path = list_path(
                register_id,
                risk_id.as_deref(),
                title.as_deref(),
                description.as_deref(),
                expand,
            )?;
            print_list(client, config, &path, list).await
        }
        RiskLibraryAction::Get {
            register_id,
            library_id,
            expand,
        } => {
            let mut q = QueryPath::new(path::build(ITEM, &[register_id, library_id])?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            let resp = client.get(&q.finish()).await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
        RiskLibraryAction::Copy {
            bulk_action_type,
            register_id,
            risk_ids,
            risk_groups,
            data,
            example: _,
        } => {
            let body = build_copy(
                bulk_action_type.as_ref(),
                *register_id,
                risk_ids,
                risk_groups,
                data.as_deref(),
            )?;
            write(client, config, confirm, "POST", COPY, Some(body)).await
        }
    }
}
