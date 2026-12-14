//! Per-item results inside one response: bulk ops answer `{"data": [row, ...]}`
//! with one row per requested item, each carrying its own outcome. Two ops
//! answer other shapes: HRIS identity upsert returns a top-level array
//! (`Rows::TopLevelArray`), and custom-data record and session upsert return a
//! bulk array or one object for a single item (`Rows::ArrayOrSingleObject`).
//!
//! `audit request dcf-suggestion generate` and `audit request
//! evaluate-evidence` answer 202 with a `STARTED | SKIPPED | FAILED` row per
//! request (`start_status_failed`).
//!
//! One op answers one item per request: `user assigned-policy acknowledge`
//! sends one POST per policy (`post_each`), and each request's outcome becomes
//! a row under `data` (rule `EACH`).
//!
//! The rule (plan Overview): print every row, then exit 1 if any row reports a
//! failure status. The three upserts (HRIS identity, custom data record,
//! session) also exit 1 when the response accounts for fewer rows than the
//! records sent (`check_accounted`). Some bulk ops answer a non-2xx (409, 422, 500) when no item
//! succeeded, still with every row; those rows print too, and the command fails
//! naming the HTTP status.

use crate::client::{ApiError, DrataClient};
use crate::config::Config;
use crate::output::print_value;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

/// Decides whether one result row failed.
pub type FailedFn = fn(&Value) -> bool;

/// Where a per-item response keeps its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rows {
    /// An array under this top-level key of an object body.
    Key(&'static str),
    /// The body itself is the array of rows.
    TopLevelArray,
    /// The body is the array of rows, or one object that is the only row.
    ArrayOrSingleObject,
}

impl std::fmt::Display for Rows {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Rows::Key(key) => write!(f, "under `{key}`"),
            Rows::TopLevelArray => write!(f, "as a top-level array"),
            Rows::ArrayOrSingleObject => write!(f, "as a top-level array or one object"),
        }
    }
}

/// Where a bulk op keeps its rows and what makes one fail.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub rows: Rows,
    pub failed: FailedFn,
}

/// Monitoring-test exclusions: rows under `data`, each with a per-item `statusCode`.
pub const STATUS_CODE: Rule = Rule {
    rows: Rows::Key("data"),
    failed: status_code_failed,
};

/// Compliance-check exclusions: rows under `results`, each with an `outcome`.
pub const OUTCOME: Rule = Rule {
    rows: Rows::Key("results"),
    failed: outcome_failed,
};

/// DCF suggestion generation: rows under `data`, each with a `status` of
/// `STARTED`, `SKIPPED` or `FAILED`.
pub const GENERATE_STATUS: Rule = Rule {
    rows: Rows::Key("data"),
    failed: start_status_failed,
};

/// Audit request evidence evaluation: rows under `data`, each with a `status`
/// of `STARTED`, `SKIPPED` or `FAILED`, the same rule as `GENERATE_STATUS`.
pub const EVALUATE_STATUS: Rule = Rule {
    rows: Rows::Key("data"),
    failed: start_status_failed,
};

/// DCF suggestion acceptance: rows under `data`, each with an `error` that is
/// null when the request was processed.
pub const ACCEPT_ERROR: Rule = Rule {
    rows: Rows::Key("data"),
    failed: error_failed,
};

/// One POST per item (`post_each`): rows under `data`, each with an `error`
/// that is null when its request succeeded.
pub const EACH: Rule = Rule {
    rows: Rows::Key("data"),
    failed: error_failed,
};

/// HRIS identity upsert: the body is the array of rows, each with a per-item
/// `statusCode`.
pub const HRIS: Rule = Rule {
    rows: Rows::TopLevelArray,
    failed: status_code_not_2xx,
};

/// Custom data record upsert and session upsert: a bulk array of rows, or
/// one object for a single record. A row fails on a non-2xx `statusCode` or a
/// set `error`; a row with neither and no `id` is an unknown outcome and fails
/// too (`custom_data_failed`).
pub const CUSTOM_DATA: Rule = Rule {
    rows: Rows::ArrayOrSingleObject,
    failed: custom_data_failed,
};

/// Control requirement-mapping reset: rows under `results`, each with a
/// `success` flag.
pub const RESET: Rule = Rule {
    rows: Rows::Key("results"),
    failed: success_failed,
};

/// A row whose `success` is not `true` failed; one without `success` failed
/// too, since the spec requires the key. Pure.
pub fn success_failed(row: &Value) -> bool {
    row.get("success").and_then(Value::as_bool) != Some(true)
}

/// A row of an op that starts work per item: one whose `status` is `FAILED`
/// failed; one without a `status` failed too. `SKIPPED` (a run is already
/// going, or nothing to do) is not a failure. Pure.
pub fn start_status_failed(row: &Value) -> bool {
    row.get("status")
        .and_then(Value::as_str)
        .is_none_or(|status| status == "FAILED")
}

/// A row with a non-null `error` failed; a row with no `error` key failed too,
/// since the spec requires the key. Pure.
pub fn error_failed(row: &Value) -> bool {
    row.get("error").is_none_or(|error| !error.is_null())
}

/// A row whose `outcome` is `FAILED_*` failed; one without an `outcome` failed
/// too. `SKIPPED_*` is not a failure: the server reports an item it left
/// unchanged (already excluded, no such exclusion, outside the scope) next to
/// the ones it changed, and does not fail the batch for it. Pure.
pub fn outcome_failed(row: &Value) -> bool {
    row.get("outcome")
        .and_then(Value::as_str)
        .is_none_or(|outcome| outcome.starts_with("FAILED_"))
}

/// A row whose per-item HTTP `statusCode` is 400 or above failed. The
/// monitoring-test exclusion ops count a skip (already excluded, no such
/// exclusion) as 409 or 422, the same as the whole-request status the server
/// answers when every item is skipped.
pub fn status_code_failed(row: &Value) -> bool {
    row.get("statusCode")
        .and_then(Value::as_u64)
        .is_none_or(|code| code >= 400)
}

/// A row whose per-item `statusCode` is not 2xx failed; one without a numeric
/// `statusCode` failed too, since the spec requires the key. A 200 with `data:
/// null` (nothing changed) is a success. Pure.
pub fn status_code_not_2xx(row: &Value) -> bool {
    row.get("statusCode")
        .and_then(Value::as_u64)
        .is_none_or(|code| !(200..300).contains(&code))
}

/// A custom data upsert row failed when its `error` is set (not null) or its
/// `statusCode` is present and not a 2xx number. A row with no `statusCode`,
/// no `error` and no `id` says nothing about what happened to the record, so
/// it counts as failed: a script must never complete a session after an
/// unclear upsert. A row with an `id` and neither of the others is the saved
/// record. Pure.
pub fn custom_data_failed(row: &Value) -> bool {
    if row.get("error").is_some_and(|error| !error.is_null()) {
        return true;
    }
    match row.get("statusCode") {
        Some(code) => code.as_u64().is_none_or(|code| !(200..300).contains(&code)),
        None => row.get("id").is_none_or(Value::is_null),
    }
}

/// The rows of a per-item response, in the rule's shape. Anything else is a
/// loud error: an empty result would hide what happened to each item. Pure.
pub fn rows<'a>(value: &'a Value, rule: &Rule) -> Result<Vec<&'a Value>> {
    let found = match (rule.rows, value) {
        (Rows::Key(key), _) => value.get(key).and_then(Value::as_array).map(|a| a.iter().collect()),
        (Rows::TopLevelArray | Rows::ArrayOrSingleObject, Value::Array(a)) => Some(a.iter().collect()),
        (Rows::ArrayOrSingleObject, Value::Object(_)) => Some(vec![value]),
        _ => None,
    };
    match found {
        Some(rows) => Ok(rows),
        None => bail!("expected per-item results {}, got: {}", rule.rows, value),
    }
}

/// `Err` naming how many rows failed, `Ok` when none did. `http_status` is the
/// non-2xx the rows arrived with, if any; it fails the command even if no row
/// reports a failure. Pure.
pub fn check(value: &Value, rule: &Rule, http_status: Option<u16>) -> Result<()> {
    let rows = rows(value, rule)?;
    let failures = rows.iter().filter(|r| (rule.failed)(r)).count();
    match (failures, http_status) {
        (0, None) => Ok(()),
        (n, None) => bail!("{n} of {} items failed", rows.len()),
        (n, Some(status)) => bail!("HTTP {status}: {n} of {} items failed", rows.len()),
    }
}

/// `check`, plus the count rule for ops whose rows answer the items sent
/// (the upserts): a response that accounts for fewer rows than the `sent`
/// items (`[]` included) fails naming both counts, even when every returned
/// row succeeded. The missing items have no outcome, and a script must never
/// run `session run-action --action complete` (which deletes every record not
/// in the session) after an upsert it cannot account for. Pure.
pub fn check_accounted(value: &Value, rule: &Rule, http_status: Option<u16>, sent: usize) -> Result<()> {
    let rows = rows(value, rule)?;
    let returned = rows.len();
    if returned < sent {
        let status = http_status.map(|s| format!("HTTP {s}: ")).unwrap_or_default();
        let failures = rows.iter().filter(|r| (rule.failed)(r)).count();
        let failed = match failures {
            0 => String::new(),
            n => format!("; {n} of {returned} items failed"),
        };
        bail!(
            "{status}sent {sent} items, the response accounts for {returned}: {} items have no outcome{failed}",
            sent - returned
        );
    }
    check(value, rule, http_status)
}

/// The per-item body of a non-2xx answer, when it carries one. Under
/// `ArrayOrSingleObject` only an array counts: a single object on a non-2xx is
/// the server's error body, which `format_api_error` reports.
fn rows_of_error(err: &eyre::Report, rule: &Rule) -> Option<(u16, Value)> {
    let api = err.downcast_ref::<ApiError>()?;
    let body: Value = serde_json::from_str(&api.body).ok()?;
    if rule.rows == Rows::ArrayOrSingleObject && !body.is_array() {
        return None;
    }
    rows(&body, rule).ok()?;
    Some((api.status.as_u16(), body))
}

/// POST a bulk body, print every result row, then fail if any row failed.
pub async fn post(client: &DrataClient, config: &Config, path: &str, body: Value, rule: Rule) -> Result<()> {
    post_inner(client, config, path, body, rule, None).await
}

/// `post` for an upsert of `sent` items: also fails when the response
/// accounts for fewer rows than were sent (`check_accounted`).
pub async fn post_upsert(
    client: &DrataClient,
    config: &Config,
    path: &str,
    body: Value,
    rule: Rule,
    sent: usize,
) -> Result<()> {
    post_inner(client, config, path, body, rule, Some(sent)).await
}

#[instrument(skip(client, config, body))]
async fn post_inner(
    client: &DrataClient,
    config: &Config,
    path: &str,
    body: Value,
    rule: Rule,
    sent: Option<usize>,
) -> Result<()> {
    debug!(path, ?sent, "bulk post");
    let (value, http_status) = match client.post(path, body).await {
        Ok(value) => (value, None),
        Err(err) => match rows_of_error(&err, &rule) {
            Some((status, value)) => (value, Some(status)),
            None => return Err(err),
        },
    };
    print_value(&value, &config.output_format);
    let result = match sent {
        Some(sent) => check_accounted(&value, &rule, http_status, sent),
        None => check(&value, &rule, http_status),
    };
    debug!(path, ok = result.is_ok(), "bulk post complete");
    result
}

/// The result row of one item's request: `{<key_name>: key, "result": body,
/// "error": null}` on success; on failure the HTTP `status` (when the server
/// answered) and `error`, the formatted message carrying the server's own. Pure.
pub fn item_row(key_name: &str, key: &Value, outcome: &Result<Value>) -> Value {
    let mut row = serde_json::Map::new();
    row.insert(key_name.to_string(), key.clone());
    match outcome {
        Ok(body) => {
            row.insert("result".to_string(), body.clone());
            row.insert("error".to_string(), Value::Null);
        }
        Err(err) => {
            if let Some(api) = err.downcast_ref::<ApiError>() {
                row.insert("status".to_string(), Value::from(api.status.as_u16()));
            }
            row.insert("error".to_string(), Value::String(format!("{err:#}")));
        }
    }
    Value::Object(row)
}

/// POST `body` to each item's path, in order, one request per item. A failed
/// request does not stop the rest. Prints `{"data": [row, ...]}` (`item_row`),
/// then fails naming how many items failed (rule `EACH`).
#[instrument(skip(client, config, items, body))]
pub async fn post_each(
    client: &DrataClient,
    config: &Config,
    key_name: &str,
    items: &[(Value, String)],
    body: &Value,
) -> Result<()> {
    let mut rows = Vec::with_capacity(items.len());
    for (key, path) in items {
        let outcome = client.post(path, body.clone()).await;
        debug!(path, ok = outcome.is_ok(), "per-item post");
        rows.push(item_row(key_name, key, &outcome));
    }
    let value = serde_json::json!({ "data": rows });
    print_value(&value, &config.output_format);
    check(&value, &EACH, None)
}

#[cfg(test)]
mod tests;
