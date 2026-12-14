//! `drata framework ...` - frameworks in a workspace.
//!
//! Paths: `/workspaces/{workspaceId}/frameworks` (list/create),
//! `/workspaces/{workspaceId}/frameworks/{frameworkId}` (update),
//! `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements` (list/create).
//! The legacy `/workspaces/{workspaceId}/framework-requirements` endpoints are
//! left to `raw` (they lack a framework-scoped path and are marked legacy in the spec).
//! Confirmed camelCase: `shortName`, `frameworkId`, `requirementId`.
//! No enum body fields for the create/update operations.
//!
//! Phase 4 adds: confirm-on-mutation.

use crate::cli::{FrameworkAction, FrameworkBodyArgs, FrameworkRequirementAction};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use crate::spec;
use eyre::{Result, bail};
use tracing::{debug, instrument};

pub fn example_if_requested(action: &FrameworkAction) -> Option<Result<String>> {
    match action {
        FrameworkAction::Create { example: true, .. } => {
            Some(example_skeleton("POST", "/workspaces/{workspaceId}/frameworks"))
        }
        _ => None,
    }
}

fn example_skeleton(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))
}

pub async fn handle(
    action: &FrameworkAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        FrameworkAction::List {
            workspace_id,
            name,
            exclude_id,
            ready,
            enabled,
            list,
        } => {
            let mut q = QueryPath::new(frameworks_path(workspace_id)?);
            q.push_opt("name", name.as_deref())
                .push_each("excludeIds", exclude_id)
                .push_opt("isReady", *ready)
                .push_opt("isEnabled", *enabled);
            print_list(client, config, &q.finish(), list).await
        }
        FrameworkAction::Create {
            workspace_id,
            body,
            data,
            example: _,
        } => {
            // workspace_id is clap-required unless --example (which never reaches here).
            let workspace_id = workspace_id
                .as_deref()
                .ok_or_else(|| eyre::eyre!("`drata framework create` requires <workspace_id> (or use --example)"))?;
            create(client, config, confirm, workspace_id, body_flags(body), data.as_deref()).await
        }
        FrameworkAction::Update {
            workspace_id,
            framework_id,
            body,
            data,
        } => {
            let flags = body_flags(body);
            update(
                client,
                config,
                confirm,
                workspace_id,
                framework_id,
                flags,
                data.as_deref(),
            )
            .await
        }
        FrameworkAction::Requirements {
            workspace_id,
            framework_id,
            expand,
            ready,
            in_scope,
            exclude_id,
            list,
        } => {
            let mut q = QueryPath::new(path::build(
                "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements",
                &[&workspace_id, &framework_id],
            )?);
            q.push_each("expand[]", expand.iter().map(wire_name))
                .push_opt("isReady", *ready)
                .push_opt("isInScope", *in_scope)
                .push_each("excludeIds", exclude_id);
            print_list(client, config, &q.finish(), list).await
        }
        FrameworkAction::Requirement {
            action:
                FrameworkRequirementAction::Controls {
                    workspace_id,
                    framework_id,
                    requirement_id,
                    list,
                },
        } => {
            let path = requirement_controls_path(workspace_id, framework_id, requirement_id)?;
            print_list(client, config, &path, list).await
        }
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config, confirm, flags, data))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    workspace_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(workspace_id, "framework create");
    let path = frameworks_path(workspace_id)?;
    client.require_writes("POST", &path)?;
    // Spec requires name, shortName, description.
    let body = data::merge(data, DataSource::Any, flags)?;
    for (key, flag) in [
        ("name", "--name"),
        ("shortName", "--short-name"),
        ("description", "--description"),
    ] {
        data::require(&body, key, flag)?;
    }
    if !confirm("POST", &path)? {
        bail!("aborted");
    }
    let result = client.post(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    workspace_id: &str,
    framework_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(workspace_id, framework_id, "framework update");
    let path = path::build(
        "/workspaces/{workspaceId}/frameworks/{frameworkId}",
        &[&workspace_id, &framework_id],
    )?;
    client.require_writes("PUT", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

/// The body flags the user gave, as body keys (create and update). Pure.
pub fn body_flags(body: &FrameworkBodyArgs) -> Flags {
    let mut flags = Flags::new();
    flags
        .set_opt("name", body.name.as_deref())
        .set_opt("shortName", body.short_name.as_deref())
        .set_opt("description", body.description.as_deref());
    flags
}

fn requirement_controls_path(workspace_id: &str, framework_id: &str, requirement_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}/controls",
        &[&workspace_id, &framework_id, &requirement_id],
    )
}

/// `/workspaces/{w}/frameworks`. Pure.
fn frameworks_path(workspace_id: &str) -> Result<String> {
    path::build("/workspaces/{workspaceId}/frameworks", &[&workspace_id])
}

#[cfg(test)]
mod tests;
