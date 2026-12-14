//! Compliance-check exclusion bodies and the list path. Pure but for reading
//! `--data` from a file or stdin.

use crate::cli::{ComplianceCheckExclusionExpand, ComplianceCheckType};
use crate::data::{self, DataSource, Flags};
use crate::query::{QueryPath, wire_name};
use eyre::{Result, bail, eyre};
use serde_json::Value;

/// The spec's `maxItems` on `targetIds`.
pub const MAX_TARGETS: usize = 500;

/// The spec's `maxLength` on `reason`.
const MAX_REASON: usize = 30000;

/// Personnel IDs: the spec's `^[1-9]\d*$`.
fn check_target_ids(ids: &[String]) -> Result<()> {
    if ids.is_empty() || ids.len() > MAX_TARGETS {
        bail!("--target-id takes 1 to {MAX_TARGETS} personnel IDs, got {}", ids.len());
    }
    if let Some(bad) = ids
        .iter()
        .find(|id| id.is_empty() || id.starts_with('0') || !id.bytes().all(|b| b.is_ascii_digit()))
    {
        bail!("--target-id `{bad}` is not a personnel ID (a positive whole number)");
    }
    Ok(())
}

/// The body's `targetIds`, checked as personnel IDs.
fn check_body_targets(body: &Value) -> Result<()> {
    let ids = body
        .get("targetIds")
        .and_then(Value::as_array)
        .ok_or_else(|| eyre!("requires --target-id (or `targetIds` in --data)"))?;
    let ids: Vec<String> = ids
        .iter()
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
        .collect();
    check_target_ids(&ids)
}

/// The body's `complianceCheckTypes`: a non-empty array.
fn check_body_types(body: &Value) -> Result<()> {
    if body
        .get("complianceCheckTypes")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty)
    {
        bail!("requires --compliance-check (or `complianceCheckTypes` in --data)");
    }
    Ok(())
}

/// The flags both bodies share, as body keys, when given.
fn target_flags(target_ids: &[String], checks: &[ComplianceCheckType]) -> Flags {
    let mut flags = Flags::new();
    if !target_ids.is_empty() {
        flags.set("targetIds", target_ids.to_vec());
    }
    if !checks.is_empty() {
        flags.set("complianceCheckTypes", checks.iter().map(wire_name).collect::<Vec<_>>());
    }
    flags
}

/// The given create flags. `endDate` is sent only when given (omitted means
/// open-ended); `--clear-end-date` sends `null`.
#[derive(Debug, Default)]
pub struct CreateFlags<'a> {
    pub target_ids: &'a [String],
    pub checks: &'a [ComplianceCheckType],
    pub reason: Option<&'a str>,
    pub start_date: Option<&'a str>,
    pub end_date: Option<&'a str>,
    pub clear_end_date: bool,
}

/// `POST .../compliance-check-exclusions` body: `--data` merged with the
/// given flags. `targetIds`, `complianceCheckTypes`, `reason` and `startDate`
/// are required in the merged body.
pub fn build_create_body(flags: &CreateFlags<'_>, data: Option<&str>) -> Result<Value> {
    let mut given = target_flags(flags.target_ids, flags.checks);
    given
        .set_opt("reason", flags.reason)
        .set_opt("startDate", flags.start_date)
        .set_opt("endDate", flags.end_date)
        .set_if("endDate", flags.clear_end_date, Value::Null);
    let body = data::merge(data, DataSource::Any, given)?;
    check_body_targets(&body)?;
    check_body_types(&body)?;
    data::require(&body, "reason", "--reason")?;
    if body["reason"].as_str().is_some_and(|r| r.chars().count() > MAX_REASON) {
        bail!("--reason takes at most {MAX_REASON} characters");
    }
    data::require(&body, "startDate", "--start-date")?;
    Ok(body)
}

/// `POST .../action-delete` body: `--data` merged with the given flags.
pub fn build_delete_body(target_ids: &[String], checks: &[ComplianceCheckType], data: Option<&str>) -> Result<Value> {
    let body = data::merge(data, DataSource::Any, target_flags(target_ids, checks))?;
    check_body_targets(&body)?;
    check_body_types(&body)?;
    Ok(body)
}

/// `GET .../compliance-check-exclusions` with the `complianceCheck` and
/// `expand[]` filters.
pub fn list_path(
    workspace_id: &str,
    check: Option<&ComplianceCheckType>,
    expand: &[ComplianceCheckExclusionExpand],
) -> Result<String> {
    let mut q = QueryPath::new(super::collection_path(workspace_id)?);
    q.push_opt("complianceCheck", check.map(wire_name))
        .push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

#[cfg(test)]
mod tests;
