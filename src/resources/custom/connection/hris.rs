//! `drata custom-connection hris-identity ...`: the HR user identities of a
//! custom HRIS connection.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/custom-connections/{connectionId}/hris-user-identities` |
//! | `get` | GET | `.../hris-user-identities/{userIdentityId}` |
//! | `upsert` | POST | `.../hris-user-identities` (a top-level array, 1 to 1000 records) |
//! | `remove` | DELETE | `.../hris-user-identities/{userIdentityId}` |
//!
//! `upsert` answers 200, 201 or 207 with one row per record, each carrying its
//! own `statusCode`: every row prints, and the command fails when any row's
//! `statusCode` is not 2xx (`bulk::HRIS`), or when fewer rows come back than
//! records were sent (`bulk::check_accounted`).

use super::send;
use crate::UsageError;
use crate::backend::Backend;
use crate::cli::{HrisIdentityAction, HrisIdentityItemArgs};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{DataSource, Flags, merge_value, read_data};
use crate::output::print_value;
use crate::path::{self, PathIdFormError};
use crate::resources::bulk;
use crate::resources::list::{Output, print_list_as};
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const IDENTITIES: &str = "/custom-connections/{connectionId}/hris-user-identities";
const IDENTITY: &str = "/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}";

/// The spec's `prefixed with 'identity-id:'` form of `{userIdentityId}`.
const IDENTITY_PREFIX: &str = "identity-id:";

/// The spec's `maxItems` on the upsert body.
pub const MAX_RECORDS: usize = 1000;

/// Check a `{userIdentityId}`: Drata's positive numeric id, or
/// `identity-id:` and a non-empty id. A `%` is refused: it can only be a
/// pre-encoded value the path builder would encode a second time. A refusal is
/// a `PathIdFormError` (exit 2). Pure.
pub fn check_identity_id(user_identity_id: &str) -> Result<()> {
    if user_identity_id.parse::<u64>().is_ok_and(|n| n > 0) {
        return Ok(());
    }
    match user_identity_id.strip_prefix(IDENTITY_PREFIX) {
        Some(id) if !id.is_empty() && !id.contains('%') => Ok(()),
        _ => Err(PathIdFormError {
            message: format!(
                "an HRIS user identity is a positive numeric id or `{IDENTITY_PREFIX}<your id>` \
                 (unencoded), got `{user_identity_id}`"
            ),
        }
        .into()),
    }
}

/// `.../hris-user-identities`, the connection id a positive integer.
pub fn list_path(connection_id: &str) -> Result<String> {
    path::build(IDENTITIES, &[&connection_id])
}

/// `.../hris-user-identities/{userIdentityId}`, both ids checked and encoded.
pub fn item_path(connection_id: &str, user_identity_id: &str) -> Result<String> {
    check_identity_id(user_identity_id)?;
    path::build(IDENTITY, &[&connection_id, &user_identity_id])
}

/// The one record the item flags describe, every given flag a key. Pure.
fn item(args: &HrisIdentityItemArgs) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("identityId", args.identity_id.as_deref())
        .set_opt("email", args.email.as_deref())
        .set_if("email", args.clear_email, Value::Null)
        .set_opt("firstName", args.first_name.as_deref())
        .set_if("firstName", args.clear_first_name, Value::Null)
        .set_opt("lastName", args.last_name.as_deref())
        .set_if("lastName", args.clear_last_name, Value::Null)
        .set_opt("jobTitle", args.job_title.as_deref())
        .set_if("jobTitle", args.clear_job_title, Value::Null)
        .set_opt("startedAt", args.started_at.as_deref())
        .set_if("startedAt", args.clear_started_at, Value::Null)
        .set_opt("separatedAt", args.separated_at.as_deref())
        .set_if("separatedAt", args.clear_separated_at, Value::Null);
    merge_value(None, flags)
}

/// Check an upsert body: an array of 1 to `MAX_RECORDS` objects, each with a
/// non-empty string `identityId` (the spec's one required key). A miss is a
/// `UsageError` (exit 2, nothing sent). Pure.
pub fn check_records(body: &Value) -> Result<usize> {
    let usage = |msg: String| eyre::Report::new(UsageError(msg));
    let Some(records) = body.as_array() else {
        return Err(usage("the upsert body is a JSON array of records".to_string()));
    };
    if records.is_empty() || records.len() > MAX_RECORDS {
        return Err(usage(format!(
            "the upsert body takes 1 to {MAX_RECORDS} records, got {}",
            records.len()
        )));
    }
    for (i, record) in records.iter().enumerate() {
        let id = record.get("identityId").and_then(Value::as_str);
        if !record.is_object() || id.is_none_or(str::is_empty) {
            return Err(usage(format!(
                "record {i} needs a non-empty string `identityId` (--identity-id)"
            )));
        }
    }
    Ok(records.len())
}

/// The upsert body: `--data` taken whole (the item flags conflict with it in
/// clap), else the one record the item flags describe, as a one-element array.
/// Checked by `check_records`.
pub fn build_upsert(args: &HrisIdentityItemArgs, data: Option<&str>) -> Result<Value> {
    let body = match data {
        Some(d) => read_data(d, DataSource::Any)?,
        None => Value::Array(vec![item(args)?]),
    };
    check_records(&body)?;
    Ok(body)
}

/// The `--example` skeleton of `upsert`, `None` otherwise.
pub fn example_if_requested(action: &HrisIdentityAction) -> Option<Result<String>> {
    match action {
        HrisIdentityAction::Upsert { example: true, .. } => Some(
            spec::example_for_operation(Backend::Drata, "POST", IDENTITIES)
                .and_then(|s| s.ok_or_else(|| eyre!("operation `POST {IDENTITIES}` has no JSON request body"))),
        ),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle(
    action: &HrisIdentityAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        HrisIdentityAction::List {
            connection_id,
            all,
            list,
        } => {
            let path = list_path(connection_id)?;
            debug!(path, "custom-connection hris-identity list");
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        HrisIdentityAction::Get {
            connection_id,
            user_identity_id,
        } => {
            let path = item_path(connection_id, user_identity_id)?;
            debug!(path, "custom-connection hris-identity get");
            print_value(&client.get(&path).await?, &config.output_format);
            Ok(())
        }
        HrisIdentityAction::Upsert {
            connection_id,
            item,
            data,
            example: _,
        } => {
            let connection_id = super::required(connection_id, "hris-identity upsert")?;
            let path = list_path(connection_id)?;
            client.require_writes("POST", &path)?;
            let body = build_upsert(item, data.as_deref())?;
            let records = body.as_array().map_or(0, Vec::len);
            debug!(path, records, "custom-connection hris-identity upsert");
            if !confirm("POST", &format!("{path} ({records} records)"))? {
                bail!("aborted");
            }
            bulk::post_upsert(client, config, &path, body, bulk::HRIS, records).await
        }
        HrisIdentityAction::Remove {
            connection_id,
            user_identity_id,
        } => {
            let path = item_path(connection_id, user_identity_id)?;
            send(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

#[cfg(test)]
mod tests;
