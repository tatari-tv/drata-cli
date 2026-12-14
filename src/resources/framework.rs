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

use crate::cli::{FrameworkAction, FrameworkRequirementAction};
use crate::client::{CURSOR_SIZE_MAX, DrataClient};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::output::print_value;
use crate::path;
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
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
        FrameworkAction::List { workspace_id } => list(client, config, workspace_id).await,
        FrameworkAction::Create {
            workspace_id,
            name,
            short_name,
            description,
            example: _,
        } => {
            create(
                client,
                config,
                confirm,
                workspace_id.as_deref(),
                name.as_deref(),
                short_name.as_deref(),
                description.as_deref(),
            )
            .await
        }
        FrameworkAction::Update {
            workspace_id,
            framework_id,
            name,
            description,
        } => {
            update(
                client,
                config,
                confirm,
                workspace_id,
                framework_id,
                name.as_deref(),
                description.as_deref(),
            )
            .await
        }
        FrameworkAction::Requirements {
            workspace_id,
            framework_id,
        } => requirements(client, config, workspace_id, framework_id).await,
        FrameworkAction::Requirement {
            action:
                FrameworkRequirementAction::Controls {
                    workspace_id,
                    framework_id,
                    requirement_id,
                },
        } => requirement_controls(client, config, workspace_id, framework_id, requirement_id).await,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn list(client: &DrataClient, config: &Config, workspace_id: &str) -> Result<()> {
    debug!(workspace_id, "framework list");
    let all = client.get_all(&frameworks_path(workspace_id)?, CURSOR_SIZE_MAX).await?;
    let result = json!({ "data": all });
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    workspace_id: Option<&str>,
    name: Option<&str>,
    short_name: Option<&str>,
    description: Option<&str>,
) -> Result<()> {
    // workspace_id is clap-required unless --example (which never reaches here).
    let workspace_id = workspace_id
        .ok_or_else(|| eyre::eyre!("`drata framework create` requires <workspace_id> (or use --example)"))?;
    debug!(workspace_id, "framework create");
    // Spec requires name, shortName, description.
    let name = name.ok_or_else(|| eyre::eyre!("`drata framework create` requires --name (or use --example)"))?;
    let short_name =
        short_name.ok_or_else(|| eyre::eyre!("`drata framework create` requires --short-name (or use --example)"))?;
    let description =
        description.ok_or_else(|| eyre::eyre!("`drata framework create` requires --description (or use --example)"))?;
    let path = frameworks_path(workspace_id)?;
    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }
    let body = json!({ "name": name, "shortName": short_name, "description": description });
    let result = client.post(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    workspace_id: &str,
    framework_id: &str,
    name: Option<&str>,
    description: Option<&str>,
) -> Result<()> {
    debug!(workspace_id, framework_id, "framework update");
    let path = path::build(
        "/workspaces/{workspaceId}/frameworks/{frameworkId}",
        &[&workspace_id, &framework_id],
    )?;
    client.require_writes("PUT", &path)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    let mut body = json!({});
    set_opt(&mut body, "name", name);
    set_opt(&mut body, "description", description);
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config))]
async fn requirements(client: &DrataClient, config: &Config, workspace_id: &str, framework_id: &str) -> Result<()> {
    debug!(workspace_id, framework_id, "framework requirements");
    let all = client
        .get_all(
            &path::build(
                "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements",
                &[&workspace_id, &framework_id],
            )?,
            CURSOR_SIZE_MAX,
        )
        .await?;
    let result = json!({ "data": all });
    print_value(&result, &config.output_format);
    Ok(())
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

#[instrument(skip(client, config))]
async fn requirement_controls(
    client: &DrataClient,
    config: &Config,
    workspace_id: &str,
    framework_id: &str,
    requirement_id: &str,
) -> Result<()> {
    debug!(
        workspace_id,
        framework_id, requirement_id, "framework requirement controls"
    );
    let all = client
        .get_all(
            &requirement_controls_path(workspace_id, framework_id, requirement_id)?,
            CURSOR_SIZE_MAX,
        )
        .await?;
    print_value(&json!({ "data": all }), &config.output_format);
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn set_opt(body: &mut Value, key: &str, value: Option<&str>) {
    if let Some(v) = value {
        body[key] = json!(v);
    }
}

#[cfg(test)]
mod tests;
