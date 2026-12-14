//! Monitoring-test exclusions and codebase exclusions: the bulk create and
//! `action-delete` bodies (each `--data` merged with the given flags) and the
//! codebase list path.

use crate::cli::CodebaseExclusionExpand;
use crate::data::{self, DataSource, Flags};
use crate::query::{QueryPath, wire_name};
use eyre::{Result, bail};
use serde_json::{Value, json};

/// The spec's `maxItems` on every exclusion request list.
pub const MAX_ITEMS: usize = 300;

fn check_count(flag: &str, n: usize) -> Result<()> {
    if n == 0 || n > MAX_ITEMS {
        bail!("{flag} takes 1 to {MAX_ITEMS} items, got {n}");
    }
    Ok(())
}

/// The merged body's list at `key`: 1 to `MAX_ITEMS` items, named by `flag`.
fn check_list(body: &Value, key: &str, flag: &str) -> Result<()> {
    let n = body.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    check_count(flag, n)
}

/// One `--failure <id> <connection-id>` pair as a `MonitorExclusionTargetRequestPublicV2Dto`.
/// `connectionId` is required and nullable: `null` sends JSON null.
fn failure_target(id: &str, connection_id: &str) -> Result<Value> {
    let connection_id = if connection_id.eq_ignore_ascii_case("null") {
        Value::Null
    } else {
        match connection_id.parse::<u64>() {
            Ok(n) => json!(n),
            Err(_) => bail!("--failure {id} {connection_id}: the connection ID must be a number or `null`"),
        }
    };
    Ok(json!({ "id": id, "connectionId": connection_id }))
}

/// `POST .../exclusions` body: `--data` merged with `--reason` and the flat
/// `--failure` pairs (clap collects `num_args = 2` values in order).
pub fn build_create_body(reason: Option<&str>, failures: &[String], data: Option<&str>) -> Result<Value> {
    if !failures.len().is_multiple_of(2) {
        bail!("--failure takes two values: <id> <connection-id>");
    }
    let mut flags = Flags::new();
    flags.set_opt("reason", reason);
    if !failures.is_empty() {
        let exclusions = failures
            .chunks(2)
            .map(|pair| failure_target(&pair[0], &pair[1]))
            .collect::<Result<Vec<_>>>()?;
        flags.set("exclusions", exclusions);
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "reason", "--reason")?;
    check_list(&body, "exclusions", "--failure")?;
    Ok(body)
}

/// `POST .../codebase-exclusions` body: `--data` merged with the given flags.
pub fn build_codebase_create_body(reason: Option<&str>, finding_ids: &[String], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("reason", reason);
    if !finding_ids.is_empty() {
        flags.set("findingIds", finding_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "reason", "--reason")?;
    check_list(&body, "findingIds", "--finding-id")?;
    Ok(body)
}

/// `POST .../action-delete` body, shared by exclusions and codebase exclusions
/// (both take `MonitorExclusionsDeleteRequestPublicV2Dto`): `--data` merged
/// with `--exclusion-id`.
pub fn build_delete_body(exclusion_ids: &[u64], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !exclusion_ids.is_empty() {
        flags.set("exclusionIds", exclusion_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    check_list(&body, "exclusionIds", "--exclusion-id")?;
    Ok(body)
}

/// `GET .../codebase-exclusions` with the `repositoryName` and `expand[]` filters.
pub fn build_codebase_list_path(
    collection: &str,
    repository_name: Option<&str>,
    expand: &[CodebaseExclusionExpand],
) -> String {
    let mut q = QueryPath::new(collection);
    q.push_opt("repositoryName", repository_name)
        .push_each("expand[]", expand.iter().map(wire_name));
    q.finish()
}
