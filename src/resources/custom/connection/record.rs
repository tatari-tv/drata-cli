//! `drata custom-connection record ...`: the custom data records of a custom
//! connection's resource.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/custom-connections/{connectionId}/resources/{resourceId}/records` |
//! | `upsert` | POST | `.../records` (one record or an array) |
//! | `update` | PUT | `.../records/{recordId}` |
//! | `remove` | DELETE | `.../records/{recordId}` |
//!
//! `upsert` (and `session upsert`, which shares `build_upsert`) answers 200
//! with a bulk array of rows, or one object for a single record. Every row
//! prints, and the command fails when any row failed or its outcome is unknown
//! (`bulk::CUSTOM_DATA`), or when the response holds fewer rows than records
//! sent (`bulk::check_accounted`).

use super::send;
use crate::UsageError;
use crate::backend::Backend;
use crate::cli::CustomRecordAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{DataSource, read_data};
use crate::path;
use crate::query::QueryPath;
use crate::resources::bulk;
use crate::resources::list::print_list;
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const RECORDS: &str = "/custom-connections/{connectionId}/resources/{resourceId}/records";
const RECORD: &str = "/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}";

fn usage(message: String) -> eyre::Report {
    eyre::Report::new(UsageError(message))
}

/// A positional id clap leaves optional only so `--example` parses alone.
pub(super) fn need<'a>(id: &'a Option<String>, name: &str, verb: &str) -> Result<&'a str> {
    id.as_deref()
        .ok_or_else(|| eyre!("`drata custom-connection {verb}` requires <{name}> (or use --example)"))
}

/// `METHOD .../records`, each id one encoded segment. The two ops on this
/// template type the ids differently: GET (list) takes positive integers only,
/// POST (upsert) also takes `name:<clientAlias>` and `name:<resource name>`.
pub fn records_path(method: &str, connection_id: &str, resource_id: &str) -> Result<String> {
    path::build_for(method, RECORDS, &[&connection_id, &resource_id])
}

/// `.../records/{recordId}`, the connection and resource ids positive integers.
pub fn record_path(connection_id: &str, resource_id: &str, record_id: &str) -> Result<String> {
    path::build(RECORD, &[&connection_id, &resource_id, &record_id])
}

/// `GET .../records` with the `sessionId` filter.
pub fn list_path(connection_id: &str, resource_id: &str, session_id: Option<&str>) -> Result<String> {
    let mut q = QueryPath::new(records_path("GET", connection_id, resource_id)?);
    q.push_opt("sessionId", session_id);
    Ok(q.finish())
}

/// Check an upsert body: an object whose `data` is one record (an object) or
/// a non-empty array of records (objects), the spec's two forms. An empty
/// array is refused: it uploads nothing, and in a session a following
/// `complete` would delete every record. A miss is a `UsageError` (exit 2,
/// nothing sent). Returns the record count. Pure.
pub fn check_upsert(body: &Value) -> Result<usize> {
    let Some(data) = body.as_object().and_then(|b| b.get("data")) else {
        return Err(usage(
            "--data is the request body, an object with `data`: {\"data\": {...}} or {\"data\": [{...}, ...]}"
                .to_string(),
        ));
    };
    match data {
        Value::Object(_) => Ok(1),
        Value::Array(records) if records.is_empty() => Err(usage(
            "`data` is an empty array: there are no records to upsert".to_string(),
        )),
        Value::Array(records) => match records.iter().position(|r| !r.is_object()) {
            Some(i) => Err(usage(format!("`data` record {i} is not a JSON object"))),
            None => Ok(records.len()),
        },
        _ => Err(usage(
            "`data` is one record (a JSON object) or an array of records".to_string(),
        )),
    }
}

/// The upsert body: `--data` taken whole, checked by `check_upsert`. Returns
/// the body and its record count.
pub fn build_upsert(data: &str) -> Result<(Value, usize)> {
    let body = read_data(data, DataSource::Any)?;
    let records = check_upsert(&body)?;
    Ok((body, records))
}

/// The update body: `--data` taken whole, an object whose `data` is an object
/// (the record's new data). A miss is a `UsageError` (exit 2, nothing sent).
pub fn build_update(data: &str) -> Result<Value> {
    let body = read_data(data, DataSource::Any)?;
    if !body.get("data").is_some_and(Value::is_object) {
        return Err(usage(
            "--data is the request body, an object whose `data` is the record: {\"data\": {...}}".to_string(),
        ));
    }
    Ok(body)
}

/// `require_writes`, then one confirm for the batch naming the path and the
/// record count, then the POST through `bulk::CUSTOM_DATA`: every row prints,
/// and any failed or unknown row, or fewer rows than records sent, fails the
/// command.
pub(super) async fn upsert(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    path: &str,
    data: &str,
) -> Result<()> {
    client.require_writes("POST", path)?;
    let (body, records) = build_upsert(data)?;
    debug!(path, records, "custom data upsert");
    if !confirm("POST", &format!("{path} ({records} records)"))? {
        bail!("aborted");
    }
    bulk::post_upsert(client, config, path, body, bulk::CUSTOM_DATA, records).await
}

/// The `--example` skeleton of `method template`'s JSON request body.
pub(super) fn example(method: &str, template: &str) -> Result<String> {
    spec::example_for_operation(Backend::Drata, method, template)?
        .ok_or_else(|| eyre!("operation `{method} {template}` has no JSON request body"))
}

/// The `--example` skeleton of a body verb, `None` otherwise.
pub fn example_if_requested(action: &CustomRecordAction) -> Option<Result<String>> {
    match action {
        CustomRecordAction::Upsert { example: true, .. } => Some(example("POST", RECORDS)),
        CustomRecordAction::Update { example: true, .. } => Some(example("PUT", RECORD)),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle(
    action: &CustomRecordAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        CustomRecordAction::List {
            connection_id,
            resource_id,
            session_id,
            list,
        } => {
            let path = list_path(connection_id, resource_id, session_id.as_deref())?;
            debug!(path, "custom-connection record list");
            print_list(client, config, &path, list).await
        }
        CustomRecordAction::Upsert {
            connection_id,
            resource_id,
            data,
            example: _,
        } => {
            let verb = "record upsert";
            let path = records_path(
                "POST",
                need(connection_id, "CONNECTION_ID", verb)?,
                need(resource_id, "RESOURCE_ID", verb)?,
            )?;
            upsert(client, config, confirm, &path, need(data, "--data", verb)?).await
        }
        CustomRecordAction::Update {
            connection_id,
            resource_id,
            record_id,
            data,
            example: _,
        } => {
            let verb = "record update";
            let path = record_path(
                need(connection_id, "CONNECTION_ID", verb)?,
                need(resource_id, "RESOURCE_ID", verb)?,
                need(record_id, "RECORD_ID", verb)?,
            )?;
            client.require_writes("PUT", &path)?;
            let body = build_update(need(data, "--data", verb)?)?;
            send(client, config, confirm, "PUT", &path, Some(body)).await
        }
        CustomRecordAction::Remove {
            connection_id,
            resource_id,
            record_id,
        } => {
            let path = record_path(connection_id, resource_id, record_id)?;
            send(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

#[cfg(test)]
mod tests;
