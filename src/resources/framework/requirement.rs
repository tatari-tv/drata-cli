//! `drata framework requirement controls | list | create | update | update-legacy`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `controls` | GET | `/workspaces/{w}/frameworks/{f}/requirements/{r}/controls` |
//! | `list` | GET | `/workspaces/{w}/framework-requirements` (legacy, workspace-wide) |
//! | `create` | POST | `/workspaces/{w}/frameworks/{f}/requirements` |
//! | `update` | PUT | `/workspaces/{w}/frameworks/{f}/requirements/{r}` |
//! | `update-legacy` | PUT | `/workspaces/{w}/framework-requirements/{r}` (legacy) |
//!
//! `framework requirements <w> <f>` (one framework's list) lives in the parent
//! module and is unchanged.

use crate::UsageError;
use crate::cli::{FrameworkRequirementAction, RequirementBodyArgs};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list, print_list_as};
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::{Value, json};
use tracing::{debug, instrument};

const CONTROLS: &str = "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}/controls";
const LEGACY_LIST: &str = "/workspaces/{workspaceId}/framework-requirements";
const CREATE: &str = "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements";
const UPDATE: &str = "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}";
const LEGACY_UPDATE: &str = "/workspaces/{workspaceId}/framework-requirements/{frameworkRequirementId}";

/// The `--example` skeleton of `create`, `update` or `update-legacy`, `None` otherwise.
pub fn example_if_requested(action: &FrameworkRequirementAction) -> Option<Result<String>> {
    use FrameworkRequirementAction as A;
    match action {
        A::Create { example: true, .. } => Some(skeleton("POST", CREATE)),
        A::Update { example: true, .. } => Some(skeleton("PUT", UPDATE)),
        A::UpdateLegacy { example: true, .. } => Some(skeleton("PUT", LEGACY_UPDATE)),
        _ => None,
    }
}

fn skeleton(method: &str, template: &str) -> Result<String> {
    let text = spec::example_for_operation(crate::backend::Backend::Drata, method, template)?
        .ok_or_else(|| eyre!("operation `{method} {template}` has no JSON request body"))?;
    let value: Value = serde_json::from_str(&text)?;
    Ok(format!("{}\n", serde_json::to_string_pretty(&value)?))
}

fn usage(e: eyre::Report) -> eyre::Report {
    eyre::Report::new(UsageError(e.to_string()))
}

/// The requirement flags the user gave, as body keys. Pure.
fn requirement_flags(body: &RequirementBodyArgs, control_id: &Option<Vec<u64>>) -> Flags {
    let mut flags = Flags::new();
    flags
        .set_opt("code", body.code.as_deref())
        .set_opt("name", body.name.as_deref())
        .set_opt("description", body.description.as_deref())
        .set_opt("category", body.category.as_deref())
        .set_opt("additionalInfo", body.additional_info.as_deref())
        .set_opt("controlIds", control_id.clone());
    flags
}

/// The `create` body: `--data` whole, or `{"data": [item]}` from the flags.
/// Every item needs `code` and `name`. A missing one is a `UsageError`, exit 2.
/// Pure.
pub fn build_create(body: &RequirementBodyArgs, control_id: &Option<Vec<u64>>, data: Option<&str>) -> Result<Value> {
    let body = match data {
        Some(raw) => data::read_data(raw, DataSource::Any)?,
        None => {
            let item = data::merge_value(None, requirement_flags(body, control_id))?;
            json!({ "data": [item] })
        }
    };
    let items = body
        .get("data")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| {
            usage(eyre!(
                "requires --code and --name (or a non-empty `data` array in --data)"
            ))
        })?;
    for item in items {
        data::require(item, "code", "--code").map_err(usage)?;
        data::require(item, "name", "--name").map_err(usage)?;
    }
    Ok(body)
}

/// The `update` body: `--data` merged with the flags; something to change. Pure.
pub fn build_update(body: &RequirementBodyArgs, control_id: &Option<Vec<u64>>, data: Option<&str>) -> Result<Value> {
    let merged = data::merge(data, DataSource::Any, requirement_flags(body, control_id))?;
    data::require_any(&merged, "at least one field to change").map_err(usage)?;
    Ok(merged)
}

/// The `update-legacy` body: `--data`, which must carry `customFields`. Pure.
pub fn build_legacy(data: Option<&str>) -> Result<Value> {
    let body = data::merge(data, DataSource::Any, Flags::new())?;
    data::require(&body, "customFields", "--data with `customFields`").map_err(usage)?;
    Ok(body)
}

/// `GET .../requirements/{requirementId}/controls`. Pure past path building.
fn controls_path(workspace_id: &str, framework_id: &str, requirement_id: &str) -> Result<String> {
    path::build(CONTROLS, &[&workspace_id, &framework_id, &requirement_id])
}

/// The ids clap leaves optional so `--example` can stand alone.
fn need<'a>(id: &'a Option<String>, name: &str, verb: &str) -> Result<&'a str> {
    id.as_deref()
        .ok_or_else(|| eyre!("`framework requirement {verb}` requires <{name}>"))
}

#[instrument(skip_all)]
pub async fn handle(
    action: &FrameworkRequirementAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    use FrameworkRequirementAction as A;
    match action {
        A::Controls {
            workspace_id,
            framework_id,
            requirement_id,
            list,
        } => {
            let path = controls_path(workspace_id, framework_id, requirement_id)?;
            print_list(client, config, &path, list).await
        }
        A::List {
            workspace_id,
            all,
            expand,
            ready,
            in_scope,
            framework_tag,
            exclude_id,
            framework_slug,
            list,
        } => {
            debug!(workspace_id, "framework requirement list");
            let mut q = QueryPath::new(path::build(LEGACY_LIST, &[workspace_id])?);
            q.push_each("expand[]", expand.iter().map(wire_name))
                .push_opt("isReady", *ready)
                .push_opt("isInScope", *in_scope)
                .push_each("frameworkTag", framework_tag.iter().map(wire_name))
                .push_each("excludeIds", exclude_id)
                .push_opt("frameworkSlug", framework_slug.as_deref());
            print_list_as(client, config, &q.finish(), list, Output { all: *all, limit: None }).await
        }
        A::Create {
            workspace_id,
            framework_id,
            body,
            control_id,
            data,
            example: _,
        } => {
            let path = path::build(
                CREATE,
                &[
                    &need(workspace_id, "WORKSPACE_ID", "create")?,
                    &need(framework_id, "FRAMEWORK_ID", "create")?,
                ],
            )?;
            let body = build_create(body, control_id, data.as_deref())?;
            write(client, config, confirm, "POST", &path, body).await
        }
        A::Update {
            workspace_id,
            framework_id,
            requirement_id,
            body,
            control_id,
            data,
            example: _,
        } => {
            let path = path::build(
                UPDATE,
                &[
                    &need(workspace_id, "WORKSPACE_ID", "update")?,
                    &need(framework_id, "FRAMEWORK_ID", "update")?,
                    &need(requirement_id, "REQUIREMENT_ID", "update")?,
                ],
            )?;
            let body = build_update(body, control_id, data.as_deref())?;
            write(client, config, confirm, "PUT", &path, body).await
        }
        A::UpdateLegacy {
            workspace_id,
            requirement_id,
            data,
            example: _,
        } => {
            let path = path::build(
                LEGACY_UPDATE,
                &[
                    &need(workspace_id, "WORKSPACE_ID", "update-legacy")?,
                    &need(requirement_id, "REQUIREMENT_ID", "update-legacy")?,
                ],
            )?;
            let body = build_legacy(data.as_deref())?;
            write(client, config, confirm, "PUT", &path, body).await
        }
    }
}

/// `require_writes`, confirm, send, print. The caller built and checked the
/// body first, so a bad body sends and asks nothing.
#[instrument(skip(client, config, confirm, body))]
async fn write(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    body: Value,
) -> Result<()> {
    client.require_writes(method, path)?;
    if !confirm(method, path)? {
        bail!("aborted");
    }
    let result = match method {
        "POST" => client.post(path, body).await?,
        "PUT" => client.put(path, body).await?,
        m => bail!("internal: unsupported write {m}"),
    };
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
