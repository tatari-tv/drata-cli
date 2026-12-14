//! `drata user assigned-policy ...`: the policies assigned to one user.
//!
//! | Verb | Method | Path |
//! |------|--------|------|
//! | `list` | GET | `/users/{userId}/assigned-policies` (cursor list) |
//! | `acknowledge` | POST | `/users/{userId}/assigned-policies/{policyId}/action-acknowledge`, once per policy |
//!
//! `acknowledge` writes on another user's behalf and cannot be undone, so it
//! runs `require_writes`, then a stderr preamble naming the user, the policies
//! and `acceptedAt` (printed under `--yes` too), then one confirm for the
//! batch. Each POST's outcome is a row of one per-item result (`bulk.rs`): a
//! failure does not stop the rest, and the command exits 1 if any failed.

use crate::cli::{AssignedPolicyAction, UserPolicyExpand};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::path::{self, PathIdFormError};
use crate::query::{QueryPath, wire_name};
use crate::resources::bulk;
use crate::resources::list::{Output, print_list_as};
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const LIST_TEMPLATE: &str = "/users/{userId}/assigned-policies";
const ACKNOWLEDGE_TEMPLATE: &str = "/users/{userId}/assigned-policies/{policyId}/action-acknowledge";

/// The prefix of the email form of a `<USER>`.
const EMAIL_PREFIX: &str = "email:";

pub fn example_if_requested(action: &AssignedPolicyAction) -> Option<Result<String>> {
    match action {
        AssignedPolicyAction::Acknowledge { example: true, .. } => Some(
            spec::example_for_operation(crate::backend::Backend::Drata, "POST", ACKNOWLEDGE_TEMPLATE).and_then(|s| {
                s.ok_or_else(|| eyre!("operation `POST {ACKNOWLEDGE_TEMPLATE}` has no JSON request body"))
            }),
        ),
        _ => None,
    }
}

/// Check a `<USER>` against the two forms the spec accepts: a positive integer
/// id, or `email:` and a non-empty address. A `%` is refused: an address never
/// holds one unencoded, so it can only be a pre-encoded value that
/// `encode_path_segment` would encode a second time. Whether the address is a
/// well-formed email is the server's rule. A refusal is a `PathIdFormError`
/// (exit 2). Pure.
pub fn check_user(user: &str) -> Result<()> {
    let refuse = |message: String| Err(PathIdFormError { message }.into());
    if !user.is_empty() && user.bytes().all(|b| b.is_ascii_digit()) {
        if user.bytes().all(|b| b == b'0') {
            return refuse(format!("<USER> takes a positive integer id, got `{user}`"));
        }
        return Ok(());
    }
    match user.strip_prefix(EMAIL_PREFIX) {
        Some(address) if !address.is_empty() && !address.contains('%') => Ok(()),
        Some(address) if address.contains('%') => refuse(format!(
            "<USER>: pass the email unencoded (drata percent-encodes it itself), got `{user}`"
        )),
        _ => refuse(format!(
            "<USER> takes a numeric user id or `{EMAIL_PREFIX}<address>`, got `{user}`"
        )),
    }
}

/// `GET /users/{userId}/assigned-policies` with `expand[]`, the user checked.
pub fn list_path(user: &str, expand: &[UserPolicyExpand]) -> Result<String> {
    check_user(user)?;
    let mut q = QueryPath::new(path::build(LIST_TEMPLATE, &[&user])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// One acknowledge path per policy id, in order. Every id is checked before
/// any is used, so one bad id sends nothing.
pub fn acknowledge_paths(user: &str, policy_ids: &[String]) -> Result<Vec<String>> {
    check_user(user)?;
    if policy_ids.is_empty() {
        bail!("acknowledge needs at least one <POLICY_ID>");
    }
    policy_ids
        .iter()
        .map(|id| path::build(ACKNOWLEDGE_TEMPLATE, &[&user, id]))
        .collect()
}

/// The acknowledge body: `--data`, then `acceptedAt` and `details` when given.
/// `acceptedAt` is required on the merged body.
pub fn acknowledge_body(accepted_at: Option<&str>, details: Option<&str>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("acceptedAt", accepted_at).set_opt("details", details);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "acceptedAt", "--accepted-at")?;
    Ok(body)
}

/// The stderr line printed before the confirm. Pure.
pub fn preamble(user: &str, policy_ids: &[String], body: &Value) -> String {
    let accepted_at = match body.get("acceptedAt") {
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => "(none)".to_string(),
    };
    format!(
        "acknowledging policies {} on behalf of user {user}, acceptedAt {accepted_at}",
        policy_ids.join(" ")
    )
}

/// What the one confirm for the batch names: the first path and the count. Pure.
pub fn confirm_target(paths: &[String]) -> String {
    let first = paths.first().map(String::as_str).unwrap_or_default();
    match paths.len() {
        1 => first.to_string(),
        n => format!("{first} (first of {n} policies)"),
    }
}

pub async fn handle(
    action: &AssignedPolicyAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        AssignedPolicyAction::List {
            user,
            expand,
            all,
            list,
        } => {
            debug!(user, all, "user assigned-policy list");
            let path = list_path(user, expand)?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        AssignedPolicyAction::Acknowledge {
            user,
            policy_id,
            accepted_at,
            details,
            data,
            example: _,
        } => {
            let user = user
                .as_deref()
                .ok_or_else(|| eyre!("acknowledge needs <USER> unless --example"))?;
            acknowledge(
                client,
                config,
                confirm,
                user,
                policy_id,
                accepted_at.as_deref(),
                details.as_deref(),
                data.as_deref(),
            )
            .await
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[instrument(skip(client, config, confirm, data))]
async fn acknowledge(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    user: &str,
    policy_ids: &[String],
    accepted_at: Option<&str>,
    details: Option<&str>,
    data: Option<&str>,
) -> Result<()> {
    let paths = acknowledge_paths(user, policy_ids)?;
    for path in &paths {
        client.require_writes("POST", path)?;
    }
    let body = acknowledge_body(accepted_at, details, data)?;
    eprintln!("{}", preamble(user, policy_ids, &body));
    if !confirm("POST", &confirm_target(&paths))? {
        bail!("aborted");
    }
    let items: Vec<(Value, String)> = policy_ids
        .iter()
        .zip(paths)
        .map(|(id, path)| (item_key(id), path))
        .collect();
    debug!(count = items.len(), "acknowledging policies");
    bulk::post_each(client, config, "policyId", &items, &body).await
}

/// A policy id as its result row names it: a number when it parses as one. Pure.
fn item_key(id: &str) -> Value {
    id.parse::<u64>()
        .map_or_else(|_| Value::String(id.to_string()), Value::from)
}

#[cfg(test)]
mod tests;
