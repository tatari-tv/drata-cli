//! `drata infrastructure-identity ...` and `drata version-control-identity ...`.
//! One implementation, parameterized by `Kind`: the two specs differ only in
//! the path prefix and the action list.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/workspaces/{w}/<kind>-user-identities` |
//! | `get` | GET | `/workspaces/{w}/<kind>-user-identities/{id}` |
//! | `actions` | GET | `/workspaces/{w}/<kind>-user-identities/{id}/actions` |
//! | `run-action` | POST | `/workspaces/{w}/<kind>-user-identities/{id}/actions` |

use crate::cli::{
    IdentityBodyArgs, IdentityGetArgs, IdentityListArgs, IdentityRef, InfrastructureIdentityAction,
    VersionControlIdentityAction,
};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::{Table, print_value, print_value_as};
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
use tracing::{debug, instrument};

/// The spec's `maxLength` on `reason`.
const MAX_REASON: usize = 30000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Infrastructure,
    VersionControl,
}

impl Kind {
    /// The spec path template of the collection.
    fn collection_template(self) -> &'static str {
        match self {
            Kind::Infrastructure => "/workspaces/{workspaceId}/infrastructure-user-identities",
            Kind::VersionControl => "/workspaces/{workspaceId}/version-control-user-identities",
        }
    }

    /// The spec path template of one identity.
    fn item_template(self) -> &'static str {
        match self {
            Kind::Infrastructure => "/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}",
            Kind::VersionControl => "/workspaces/{workspaceId}/version-control-user-identities/{identityId}",
        }
    }

    /// The command noun, for error messages.
    fn noun(self) -> &'static str {
        match self {
            Kind::Infrastructure => "infrastructure-identity",
            Kind::VersionControl => "version-control-identity",
        }
    }

    /// The spec path template of the actions op (list, run, `--example`).
    fn actions_template(self) -> &'static str {
        match self {
            Kind::Infrastructure => "/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}/actions",
            Kind::VersionControl => "/workspaces/{workspaceId}/version-control-user-identities/{identityId}/actions",
        }
    }
}

/// `/workspaces/{w}/<kind>-user-identities`. Pure.
pub fn collection_path(kind: Kind, workspace_id: &str) -> Result<String> {
    path::build(kind.collection_template(), &[&workspace_id])
}

/// `.../{identityId}`. Pure.
pub fn item_path(kind: Kind, target: &IdentityRef) -> Result<String> {
    path::build(kind.item_template(), &[&target.workspace_id, &target.identity_id])
}

/// `.../{identityId}/actions`, the list and the run path. Pure.
pub fn actions_path(kind: Kind, target: &IdentityRef) -> Result<String> {
    path::build(kind.actions_template(), &[&target.workspace_id, &target.identity_id])
}

/// `GET` collection with every filter the op takes. Pure.
pub fn list_path(kind: Kind, args: &IdentityListArgs) -> Result<String> {
    let mut q = QueryPath::new(collection_path(kind, &args.workspace_id)?);
    q.push_opt("identityId", args.identity_id.as_deref())
        .push_opt("username", args.username.as_deref())
        .push_opt("email", args.email.as_deref())
        .push_opt("clientType", args.client_type.as_deref())
        .push_opt("connectionId", args.connection_id)
        .push_each("expand[]", args.expand.iter().map(wire_name));
    Ok(q.finish())
}

/// `GET` one identity with `expand[]`. Pure.
pub fn get_path(kind: Kind, args: &IdentityGetArgs) -> Result<String> {
    let mut q = QueryPath::new(item_path(kind, &args.target)?);
    q.push_each("expand[]", args.expand.iter().map(wire_name));
    Ok(q.finish())
}

/// The `run-action` body from flags. The spec requires `userId` with `linkUser`
/// and `reason` with `markServiceAccount`; a field paired with any other action
/// is rejected here, before the confirm and the request. Pure.
pub fn build_run_action_body(action: &str, user_id: Option<u64>, reason: Option<&str>) -> Result<Value> {
    let mut body = json!({ "action": action });
    match (action, user_id) {
        ("linkUser", Some(id)) => body["userId"] = json!(id),
        ("linkUser", None) => bail!("--action linkUser requires --user-id"),
        (_, Some(_)) => bail!("--user-id is only valid with --action linkUser"),
        (_, None) => {}
    }
    match (action, reason) {
        ("markServiceAccount", Some(r)) => {
            if r.chars().count() > MAX_REASON {
                bail!("--reason takes at most {MAX_REASON} characters");
            }
            body["reason"] = json!(r);
        }
        ("markServiceAccount", None) => bail!("--action markServiceAccount requires --reason"),
        (_, Some(_)) => bail!("--reason is only valid with --action markServiceAccount"),
        (_, None) => {}
    }
    Ok(body)
}

/// One verb, kind-independent: both clap enums map onto this.
enum Verb<'a> {
    List(&'a IdentityListArgs),
    Get(&'a IdentityGetArgs),
    Actions(&'a IdentityRef),
    RunAction {
        target: (Option<&'a str>, Option<&'a str>),
        action: Option<String>,
        body: &'a IdentityBodyArgs,
    },
}

/// The spec's `reason` belongs to `markServiceAccount` alone, so the skeleton
/// (the spec's per-property examples merged) drops it: what remains is a valid
/// `linkUser` request, accepted by the same rules the flags apply.
fn example(kind: Kind) -> Result<String> {
    let template = kind.actions_template();
    let skeleton = spec::example_for_operation(crate::backend::Backend::Drata, "POST", template)?
        .ok_or_else(|| eyre::eyre!("operation `POST {template}` has no JSON request body"))?;
    let mut body: Value = serde_json::from_str(&skeleton)?;
    if let Some(object) = body.as_object_mut() {
        object.remove("reason");
    }
    Ok(format!("{}\n", serde_json::to_string_pretty(&body)?))
}

/// The action rules on the merged body, so a body from `--data` meets the same
/// rules as the flags. Pure.
fn check_merged(payload: &Value) -> Result<()> {
    let action = payload.get("action").and_then(Value::as_str).unwrap_or_default();
    let user_id = payload.get("userId").filter(|v| !v.is_null());
    let reason = payload.get("reason").filter(|v| !v.is_null());
    if action == "linkUser" && user_id.is_none() {
        bail!("--action linkUser requires --user-id");
    }
    if action != "linkUser" && user_id.is_some() {
        bail!("userId is only valid with action linkUser");
    }
    if action == "markServiceAccount" && reason.is_none() {
        bail!("--action markServiceAccount requires --reason");
    }
    if action != "markServiceAccount" && reason.is_some() {
        bail!("reason is only valid with action markServiceAccount");
    }
    Ok(())
}

pub fn example_if_requested_infrastructure(action: &InfrastructureIdentityAction) -> Option<Result<String>> {
    match action {
        InfrastructureIdentityAction::RunAction { body, .. } if body.example => Some(example(Kind::Infrastructure)),
        _ => None,
    }
}

pub fn example_if_requested_version_control(action: &VersionControlIdentityAction) -> Option<Result<String>> {
    match action {
        VersionControlIdentityAction::RunAction { body, .. } if body.example => Some(example(Kind::VersionControl)),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle_infrastructure(
    action: &InfrastructureIdentityAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    let verb = match action {
        InfrastructureIdentityAction::List(args) => Verb::List(args),
        InfrastructureIdentityAction::Get(args) => Verb::Get(args),
        InfrastructureIdentityAction::Actions(target) => Verb::Actions(target),
        InfrastructureIdentityAction::RunAction { target, action, body } => Verb::RunAction {
            target: (target.workspace_id.as_deref(), target.identity_id.as_deref()),
            action: action.as_ref().map(wire_name),
            body,
        },
    };
    handle(Kind::Infrastructure, verb, client, config, confirm).await
}

#[instrument(skip_all)]
pub async fn handle_version_control(
    action: &VersionControlIdentityAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    let verb = match action {
        VersionControlIdentityAction::List(args) => Verb::List(args),
        VersionControlIdentityAction::Get(args) => Verb::Get(args),
        VersionControlIdentityAction::Actions(target) => Verb::Actions(target),
        VersionControlIdentityAction::RunAction { target, action, body } => Verb::RunAction {
            target: (target.workspace_id.as_deref(), target.identity_id.as_deref()),
            action: action.as_ref().map(wire_name),
            body,
        },
    };
    handle(Kind::VersionControl, verb, client, config, confirm).await
}

async fn handle(kind: Kind, verb: Verb<'_>, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match verb {
        Verb::List(args) => {
            let path = list_path(kind, args)?;
            debug!(path, noun = kind.noun(), "identity list");
            print_list(client, config, &path, &args.list).await?;
        }
        Verb::Get(args) => {
            let path = get_path(kind, args)?;
            debug!(path, noun = kind.noun(), "identity get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        Verb::Actions(target) => {
            let path = actions_path(kind, target)?;
            debug!(path, noun = kind.noun(), "identity actions");
            print_value_as(&client.get(&path).await?, &config.output_format, Table::IdentityActions);
        }
        Verb::RunAction { target, action, body } => {
            let (Some(workspace_id), Some(identity_id)) = target else {
                bail!(
                    "`{} run-action` requires <workspace_id> <identity_id>; use --example to print the body skeleton",
                    kind.noun()
                );
            };
            let path = actions_path(
                kind,
                &IdentityRef {
                    workspace_id: workspace_id.to_string(),
                    identity_id: identity_id.to_string(),
                },
            )?;
            client.require_writes("POST", &path)?;
            let flags = match action {
                Some(action) => build_run_action_body(&action, body.user_id, body.reason.as_deref())?,
                None if body.user_id.is_some() || body.reason.is_some() => {
                    bail!("--user-id and --reason need --action")
                }
                None => json!({}),
            };
            let payload = data::merge(
                body.data.as_deref(),
                DataSource::Any,
                Flags::from(flags.as_object().cloned().unwrap_or_default()),
            )?;
            data::require(&payload, "action", "--action")?;
            check_merged(&payload)?;
            debug!(path, noun = kind.noun(), "identity run-action");
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            print_value(&client.post(&path, payload).await?, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
