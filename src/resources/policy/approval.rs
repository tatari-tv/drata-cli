//! `drata policy run-action`, `policy approval-configuration` and `policy owner`.
//!
//! | Command | Method | Path | Body |
//! |---------|--------|------|------|
//! | `run-action` | POST | `/policies/{policyId}/actions` | `action`, `reason`, `overrideReason` |
//! | `approval-configuration get` | GET | `/policies/{policyId}/approval-configuration` | none |
//! | `approval-configuration add` | POST | `/policies/{policyId}/approval-configuration` | tier |
//! | `approval-configuration update` | PUT | `.../approval-configuration/{approvalConfigurationTier}` | tier |
//! | `approval-configuration remove` | DELETE | `.../approval-configuration/{approvalConfigurationTier}` | none |
//! | `owner set` | PUT | `/policies/{policyId}/owner` | `userId` |
//!
//! Every write runs `require_writes` first, then builds and checks its body, then the
//! confirm, then sends. A 422 on `add` or `update` surfaces through the
//! client's error formatter, which prints the server's message.

use crate::cli::{PolicyActionKind, PolicyApprovalConfigurationAction, PolicyOwnerAction, ReviewGroupArgs};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::wire_name;
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const ACTIONS: &str = "/policies/{policyId}/actions";
const APPROVAL: &str = "/policies/{policyId}/approval-configuration";
const APPROVAL_TIER: &str = "/policies/{policyId}/approval-configuration/{approvalConfigurationTier}";
const OWNER: &str = "/policies/{policyId}/owner";

/// The skeleton of `POST` or `PUT` `template` from the spec's examples.
fn skeleton(method: &str, template: &str) -> Result<String> {
    let text = spec::example_for_operation(crate::backend::Backend::Drata, method, template)?
        .ok_or_else(|| eyre!("operation `{method} {template}` has no JSON request body"))?;
    let value: Value = serde_json::from_str(&text)?;
    Ok(format!("{}\n", serde_json::to_string_pretty(&value)?))
}

/// The `--example` skeleton for `run-action`: the spec's example with the two
/// reason fields dropped, because each belongs to one action and the example's
/// `SubmitForApproval` needs neither.
pub fn run_action_example() -> Result<String> {
    let text = spec::example_for_operation(crate::backend::Backend::Drata, "POST", ACTIONS)?
        .ok_or_else(|| eyre!("operation `POST {ACTIONS}` has no JSON request body"))?;
    let mut value: Value = serde_json::from_str(&text)?;
    if let Some(map) = value.as_object_mut() {
        map.remove("reason");
        map.remove("overrideReason");
    }
    Ok(format!("{}\n", serde_json::to_string_pretty(&value)?))
}

pub fn approval_example(add: bool) -> Result<String> {
    if add { skeleton("POST", APPROVAL) } else { skeleton("PUT", APPROVAL_TIER) }
}

pub fn owner_example() -> Result<String> {
    skeleton("PUT", OWNER)
}

/// The `run-action` body: `--data` merged with the flags, `action` required,
/// and the reason the spec requires for `RequestChanges` and `OverrideApprove`.
/// Pure.
pub fn build_run_action(
    action: Option<&PolicyActionKind>,
    reason: Option<&str>,
    override_reason: Option<&str>,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("action", action.map(wire_name))
        .set_opt("reason", reason)
        .set_opt("overrideReason", override_reason);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "action", "--action")?;
    match body["action"].as_str() {
        Some("RequestChanges") => data::require(&body, "reason", "--reason with RequestChanges")?,
        Some("OverrideApprove") => data::require(&body, "overrideReason", "--override-reason with OverrideApprove")?,
        _ => {}
    }
    Ok(body)
}

/// The tier body shared by `add` and `update`: `--data` merged with the flags,
/// all four spec-required fields present. Pure.
pub fn build_tier(args: &ReviewGroupArgs) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("name", args.name.as_deref())
        .set_opt("consensusRule", args.consensus_rule.as_ref().map(wire_name))
        .set_opt("timeline", args.timeline);
    if !args.user_ids.is_empty() {
        flags.set("userIds", args.user_ids.clone());
    }
    let body = data::merge(args.data.as_deref(), DataSource::Any, flags)?;
    for (key, flag) in [
        ("name", "--name"),
        ("userIds", "--user-id"),
        ("consensusRule", "--consensus-rule"),
        ("timeline", "--timeline"),
    ] {
        data::require(&body, key, flag)?;
    }
    if body["timeline"].as_f64().is_some_and(|t| t < 1.0) {
        bail!("--timeline must be at least 1 day");
    }
    Ok(body)
}

/// The `owner set` body: `--data` merged with the positional user ID. Pure.
pub fn build_owner(user_id: Option<u64>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("userId", user_id);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "userId", "<USER_ID>")?;
    Ok(body)
}

/// `--example` for any of the three, `None` when it was not asked for.
pub fn example_if_requested(
    run_action: Option<bool>,
    approval: Option<&PolicyApprovalConfigurationAction>,
    owner: Option<&PolicyOwnerAction>,
) -> Option<Result<String>> {
    if run_action == Some(true) {
        return Some(run_action_example());
    }
    match approval {
        Some(PolicyApprovalConfigurationAction::Add { tier, .. }) if tier.example => {
            return Some(approval_example(true));
        }
        Some(PolicyApprovalConfigurationAction::Update { tier, .. }) if tier.example => {
            return Some(approval_example(false));
        }
        _ => {}
    }
    match owner {
        Some(PolicyOwnerAction::Set { example: true, .. }) => Some(owner_example()),
        _ => None,
    }
}

/// `POST /policies/{policyId}/actions`.
#[instrument(skip_all)]
pub async fn run_action(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    policy_id: &str,
    body: Value,
) -> Result<()> {
    let path = path::build(ACTIONS, &[&policy_id])?;
    debug!(path, "policy run-action");
    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }
    let result = client.post(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

pub async fn approval_configuration(
    action: &PolicyApprovalConfigurationAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        PolicyApprovalConfigurationAction::Get { policy_id } => {
            let result = client.get(&path::build(APPROVAL, &[&policy_id])?).await?;
            print_value(&result, &config.output_format);
            Ok(())
        }
        PolicyApprovalConfigurationAction::Add { policy_id, tier } => {
            let policy_id = policy_id
                .as_deref()
                .ok_or_else(|| eyre!("`add` requires <POLICY_ID>"))?;
            let path = path::build(APPROVAL, &[&policy_id])?;
            client.require_writes("POST", &path)?;
            write(client, config, confirm, "POST", &path, Some(build_tier(tier)?)).await
        }
        PolicyApprovalConfigurationAction::Update {
            policy_id,
            tier_number,
            tier,
        } => {
            let (Some(policy_id), Some(tier_number)) = (policy_id.as_deref(), tier_number.as_deref()) else {
                bail!("`update` requires <POLICY_ID> and <TIER_NUMBER>");
            };
            let path = path::build(APPROVAL_TIER, &[&policy_id, &tier_number])?;
            client.require_writes("PUT", &path)?;
            write(client, config, confirm, "PUT", &path, Some(build_tier(tier)?)).await
        }
        PolicyApprovalConfigurationAction::Remove { policy_id, tier_number } => {
            let path = path::build(APPROVAL_TIER, &[&policy_id, &tier_number])?;
            write(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

pub async fn owner(
    action: &PolicyOwnerAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    let PolicyOwnerAction::Set {
        policy_id,
        user_id,
        data,
        ..
    } = action;
    let policy_id = policy_id
        .as_deref()
        .ok_or_else(|| eyre!("`owner set` requires <POLICY_ID>"))?;
    let path = path::build(OWNER, &[&policy_id])?;
    client.require_writes("PUT", &path)?;
    write(
        client,
        config,
        confirm,
        "PUT",
        &path,
        Some(build_owner(*user_id, data.as_deref())?),
    )
    .await
}

/// `require_writes`, confirm, send, print: the one write path of this module.
/// The body is built by the caller first, so a bad body sends and asks nothing.
#[instrument(skip(client, config, confirm, body))]
async fn write(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<()> {
    debug!(method, path, "policy write");
    client.require_writes(method, path)?;
    if !confirm(method, path)? {
        bail!("aborted");
    }
    let result = match (method, body) {
        ("POST", Some(b)) => client.post(path, b).await?,
        ("PUT", Some(b)) => client.put(path, b).await?,
        ("DELETE", None) => client.delete(path, None).await?,
        (m, _) => bail!("internal: unsupported write {m}"),
    };
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
