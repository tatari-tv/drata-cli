//! `drata evidence ...` - evidence library items in a workspace.
//!
//! All paths are workspace-scoped: `/workspaces/{workspaceId}/evidence-library/...`.
//! Confirmed camelCase from spec: `evidenceLibraryId`, `renewalScheduleType`,
//! `implementationGuidance`, `evidenceTemplateCode`.
//! Enum field promoted to `clap::ValueEnum`: `renewalScheduleType`
//! (ONE_MONTH/TWO_MONTHS/THREE_MONTHS/SIX_MONTHS/ONE_YEAR/CUSTOM/NONE).
//!
//! Phase 4 adds: `--all` NDJSON streaming, `--expand`, confirm-on-mutation,
//! and `--file` multipart upload on create and update.
//!
//! Create takes one artifact source: `--file` (multipart) or `--file-key` (a
//! pre-uploaded S3 key, JSON). Either source requires `--filed-at`,
//! `--owner-id` and `--renewal-schedule-type`; clap enforces that pairing.

pub mod item;

use crate::cli::{EvidenceAction, RenewalScheduleType};
use crate::client::{CURSOR_SIZE_MAX, DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::expand::append_expand;
use crate::output::print_value;
use crate::path;
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
use std::io;
use tracing::{debug, instrument};

pub fn example_if_requested(action: &EvidenceAction) -> Option<Result<String>> {
    match action {
        EvidenceAction::Create { example: true, .. } => {
            Some(example_skeleton("POST", "/workspaces/{workspaceId}/evidence-library"))
        }
        _ => None,
    }
}

fn example_skeleton(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))
}

pub async fn handle(action: &EvidenceAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        EvidenceAction::List {
            workspace_id,
            all,
            expand,
        } => list(client, config, workspace_id, *all, expand).await,
        EvidenceAction::Get {
            workspace_id,
            evidence_id,
            expand,
        } => get(client, config, workspace_id, evidence_id, expand).await,
        EvidenceAction::Create {
            workspace_id,
            name,
            description,
            renewal_schedule_type,
            filed_at,
            owner_id,
            file,
            file_key,
            example: _,
        } => {
            let fields = CreateFields {
                description: description.as_deref(),
                renewal_schedule_type: renewal_schedule_type.as_ref(),
                filed_at: filed_at.as_deref(),
                owner_id: *owner_id,
            };
            create(
                client,
                config,
                confirm,
                workspace_id.as_deref(),
                name.as_deref(),
                &fields,
                file.as_deref(),
                file_key.as_deref(),
            )
            .await
        }
        EvidenceAction::Update {
            workspace_id,
            evidence_id,
            name,
            description,
            renewal_schedule_type,
            file,
        } => {
            update(
                client,
                config,
                confirm,
                workspace_id,
                evidence_id,
                name.as_deref(),
                description.as_deref(),
                renewal_schedule_type.as_ref(),
                file.as_deref(),
            )
            .await
        }
        EvidenceAction::Remove {
            workspace_id,
            evidence_id,
        } => remove(client, config, confirm, workspace_id, evidence_id).await,
        EvidenceAction::GetVersion {
            workspace_id,
            evidence_id,
            version_id,
            expand,
        } => get_version(client, config, workspace_id, evidence_id, version_id, expand).await,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

/// `/workspaces/{w}/evidence-library`. Pure.
fn library_path(workspace_id: &str) -> Result<String> {
    path::build("/workspaces/{workspaceId}/evidence-library", &[&workspace_id])
}

/// `/workspaces/{w}/evidence-library/{id}`. Pure.
fn item_path(workspace_id: &str, evidence_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}",
        &[&workspace_id, &evidence_id],
    )
}

#[instrument(skip(client, config))]
async fn list(client: &DrataClient, config: &Config, workspace_id: &str, all: bool, expand: &[String]) -> Result<()> {
    debug!(workspace_id, all, expand_len = expand.len(), "evidence list");
    let base = append_expand(&library_path(workspace_id)?, expand);
    if all {
        let mut stdout = io::stdout();
        client.stream_all(&base, CURSOR_SIZE_MAX, &mut stdout).await?;
    } else {
        let items = client.get_all(&base, CURSOR_SIZE_MAX).await?;
        let result = json!({ "data": items });
        print_value(&result, &config.output_format);
    }
    Ok(())
}

#[instrument(skip(client, config))]
async fn get(
    client: &DrataClient,
    config: &Config,
    workspace_id: &str,
    evidence_id: &str,
    expand: &[String],
) -> Result<()> {
    debug!(workspace_id, evidence_id, expand_len = expand.len(), "evidence get");
    let path = append_expand(&item_path(workspace_id, evidence_id)?, expand);
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

/// The optional scalar fields `evidence create` sends in either body shape.
#[derive(Debug)]
struct CreateFields<'a> {
    description: Option<&'a str>,
    renewal_schedule_type: Option<&'a RenewalScheduleType>,
    filed_at: Option<&'a str>,
    owner_id: Option<u64>,
}

/// Multipart body for create with a `--file` artifact. Pure.
fn build_create_form(file: &std::path::Path, name: &str, fields: &CreateFields) -> Multipart {
    let mut form = Multipart::single("file", file);
    form.add_field("name", name)
        .add_opt_field("description", fields.description)
        .add_opt_field(
            "renewalScheduleType",
            fields.renewal_schedule_type.map(renewal_schedule_type_str),
        )
        .add_opt_field("filedAt", fields.filed_at)
        .add_opt_field("ownerId", fields.owner_id.map(|id| id.to_string()));
    form
}

/// JSON body for create without a file: optional `fileKey` artifact source plus
/// the scalar fields. Pure.
fn build_create_body(name: &str, fields: &CreateFields, file_key: Option<&str>) -> Value {
    let mut body = json!({ "name": name });
    set_opt(&mut body, "description", fields.description);
    if let Some(rst) = fields.renewal_schedule_type {
        body["renewalScheduleType"] = json!(renewal_schedule_type_str(rst));
    }
    set_opt(&mut body, "filedAt", fields.filed_at);
    if let Some(id) = fields.owner_id {
        body["ownerId"] = json!(id);
    }
    set_opt(&mut body, "fileKey", file_key);
    body
}

#[allow(clippy::too_many_arguments)]
#[instrument(skip(client, config, confirm, fields))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    workspace_id: Option<&str>,
    name: Option<&str>,
    fields: &CreateFields<'_>,
    file: Option<&std::path::Path>,
    file_key: Option<&str>,
) -> Result<()> {
    // workspace_id is clap-required unless --example (which never reaches here).
    let workspace_id = workspace_id
        .ok_or_else(|| eyre::eyre!("`drata evidence create` requires <workspace_id> (or use --example)"))?;
    debug!(
        workspace_id,
        has_file = file.is_some(),
        has_file_key = file_key.is_some(),
        "evidence create"
    );
    // Spec requires `name` for both the JSON and multipart shapes.
    let name = name.ok_or_else(|| eyre::eyre!("`drata evidence create` requires --name (or use --example)"))?;
    let path = library_path(workspace_id)?;
    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }
    if let Some(f) = file {
        let form = build_create_form(f, name, fields);
        let result = client.post_multipart(&path, &form).await?;
        print_value(&result, &config.output_format);
        return Ok(());
    }
    let body = build_create_body(name, fields, file_key);
    let result = client.post(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[instrument(skip(client, config, confirm))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    workspace_id: &str,
    evidence_id: &str,
    name: Option<&str>,
    description: Option<&str>,
    renewal_schedule_type: Option<&RenewalScheduleType>,
    file: Option<&std::path::Path>,
) -> Result<()> {
    debug!(workspace_id, evidence_id, has_file = file.is_some(), "evidence update");
    let path = item_path(workspace_id, evidence_id)?;
    client.require_writes("PUT", &path)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    if let Some(f) = file {
        // The spec specifies PUT multipart/form-data for evidence update
        // (PUT /workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}).
        // Carry any provided scalar fields alongside the file.
        let mut form = Multipart::single("file", f);
        form.add_opt_field("name", name)
            .add_opt_field("description", description)
            .add_opt_field(
                "renewalScheduleType",
                renewal_schedule_type.map(renewal_schedule_type_str),
            );
        let result = client.put_multipart(&path, &form).await?;
        print_value(&result, &config.output_format);
        return Ok(());
    }
    let mut body = json!({});
    set_opt(&mut body, "name", name);
    set_opt(&mut body, "description", description);
    if let Some(rst) = renewal_schedule_type {
        body["renewalScheduleType"] = json!(renewal_schedule_type_str(rst));
    }
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn remove(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    workspace_id: &str,
    evidence_id: &str,
) -> Result<()> {
    debug!(workspace_id, evidence_id, "evidence remove");
    let path = item_path(workspace_id, evidence_id)?;
    client.require_writes("DELETE", &path)?;
    if !confirm("DELETE", &path)? {
        bail!("aborted");
    }
    let result = client.delete(&path, None).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config))]
async fn get_version(
    client: &DrataClient,
    config: &Config,
    workspace_id: &str,
    evidence_id: &str,
    version_id: &str,
    expand: &[String],
) -> Result<()> {
    debug!(
        workspace_id,
        evidence_id,
        version_id,
        expand_len = expand.len(),
        "evidence get-version"
    );
    let template = "/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}/versions/{versionId}";
    let path = append_expand(
        &path::build(template, &[&workspace_id, &evidence_id, &version_id])?,
        expand,
    );
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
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

fn renewal_schedule_type_str(rst: &RenewalScheduleType) -> &'static str {
    match rst {
        RenewalScheduleType::OneMonth => "ONE_MONTH",
        RenewalScheduleType::TwoMonths => "TWO_MONTHS",
        RenewalScheduleType::ThreeMonths => "THREE_MONTHS",
        RenewalScheduleType::SixMonths => "SIX_MONTHS",
        RenewalScheduleType::OneYear => "ONE_YEAR",
        RenewalScheduleType::Custom => "CUSTOM",
        RenewalScheduleType::None => "NONE",
    }
}

#[cfg(test)]
mod tests;
