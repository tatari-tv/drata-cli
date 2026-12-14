//! `drata control ...` - controls in a workspace.
//!
//! All paths are workspace-scoped: `/workspaces/{workspaceId}/controls/...`.
//! No enum body fields - the spec uses free-text for control fields.
//! Confirmed camelCase: `controlId`, `workspaceId`.
//!
//! Phase 4 adds: `--all` NDJSON streaming, `--expand`, confirm-on-mutation.
//! Control create sends JSON. The spec requires `externalEvidenceMetadata` and
//! `base64Files`, both JSON arrays carried as strings; they default to `"[]"`.

use crate::cli::{ControlAction, ControlTicketAction, RequiredApprovals};
use crate::client::{DrataClient, encode_query};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::expand::append_expand;
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list, print_list_as};
use crate::resources::ticket;
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
use tracing::{debug, instrument};

pub fn example_if_requested(action: &ControlAction) -> Option<Result<String>> {
    match action {
        ControlAction::Create { example: true, .. } => {
            Some(example_skeleton("POST", "/workspaces/{workspaceId}/controls"))
        }
        ControlAction::Ticket {
            action: ControlTicketAction::Create { args, .. },
        } => ticket::create_example(args, ticket::CONTROL_CREATE_SPEC_PATH),
        _ => None,
    }
}

fn example_skeleton(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))
}

pub async fn handle(action: &ControlAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        ControlAction::List {
            workspace_id,
            all,
            expand,
            required_approvals,
            list,
        } => {
            let path = build_list_path(workspace_id, required_approvals.as_ref(), expand)?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        ControlAction::Get {
            workspace_id,
            control_id,
            expand,
        } => get(client, config, workspace_id, control_id, expand).await,
        ControlAction::Create {
            workspace_id,
            name,
            description,
            code,
            question,
            activity,
            external_evidence_metadata,
            base64_files,
            data,
            example: _,
        } => {
            let workspace_id = workspace_id
                .as_deref()
                .ok_or_else(|| eyre::eyre!("`drata control create` requires <workspace_id> (or use --example)"))?;
            let flags = create_flags(
                name.as_deref(),
                description.as_deref(),
                code.as_deref(),
                question.as_deref(),
                activity.as_deref(),
                external_evidence_metadata.as_deref(),
                base64_files.as_deref(),
            )?;
            create(client, config, confirm, workspace_id, flags, data.as_deref()).await
        }
        ControlAction::Update {
            workspace_id,
            control_id,
            name,
            description,
            question,
            activity,
            data,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt("description", description.as_deref())
                .set_opt("question", question.as_deref())
                .set_opt("activity", activity.as_deref());
            update(
                client,
                config,
                confirm,
                workspace_id,
                control_id,
                flags,
                data.as_deref(),
            )
            .await
        }
        ControlAction::Requirements {
            workspace_id,
            control_id,
            list,
        } => {
            let path = path::build(
                "/workspaces/{workspaceId}/controls/{controlId}/requirements",
                &[&workspace_id, &control_id],
            )?;
            print_list(client, config, &path, list).await
        }
        ControlAction::Compare {
            workspace_id,
            control_ids,
        } => compare(client, config, workspace_id, control_ids).await,
        ControlAction::Ticket { action } => {
            let (parent, op) = ticket::control_target(action)?;
            ticket::handle(client, config, confirm, parent, op).await
        }
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

/// Build the `GET .../controls` path with the `requiredApprovals` filter and
/// `expand[]`. Pure.
fn build_list_path(
    workspace_id: &str,
    required_approvals: Option<&RequiredApprovals>,
    expand: &[String],
) -> Result<String> {
    let mut q = QueryPath::new(controls_path(workspace_id)?);
    q.push_opt("requiredApprovals", required_approvals.map(wire_name));
    Ok(append_expand(&q.finish(), expand))
}

/// `/workspaces/{w}/controls`. Pure.
fn controls_path(workspace_id: &str) -> Result<String> {
    path::build("/workspaces/{workspaceId}/controls", &[&workspace_id])
}

/// `/workspaces/{w}/controls/{controlId}`; the id may be `code:DCF-37`. Pure.
fn control_path(workspace_id: &str, control_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/controls/{controlId}",
        &[&workspace_id, &control_id],
    )
}

#[instrument(skip(client, config))]
async fn get(
    client: &DrataClient,
    config: &Config,
    workspace_id: &str,
    control_id: &str,
    expand: &[String],
) -> Result<()> {
    debug!(workspace_id, control_id, expand_len = expand.len(), "control get");
    let path = append_expand(&control_path(workspace_id, control_id)?, expand);
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    workspace_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(workspace_id, "control create");
    let path = controls_path(workspace_id)?;
    client.require_writes("POST", &path)?;
    // Validate before confirming so we never prompt for a request the server
    // would reject.
    let body = build_create_body(flags, data)?;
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
    control_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(workspace_id, control_id, "control update");
    let path = control_path(workspace_id, control_id)?;
    client.require_writes("PUT", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config))]
async fn compare(client: &DrataClient, config: &Config, workspace_id: &str, control_ids: &[u64]) -> Result<()> {
    debug!(workspace_id, control_count = control_ids.len(), "control compare");
    // The spec marks `controlIds[]` required (minItems 1); fail before the call
    // rather than send a request the server would reject with a 400.
    if control_ids.is_empty() {
        bail!("`drata control compare` requires at least one --control-ids value");
    }
    let mut path = path::build(
        "/workspaces/{workspaceId}/controls-requirement-comparison",
        &[&workspace_id],
    )?;
    let mut sep = '?';
    for id in control_ids {
        path.push(sep);
        path.push_str(&encode_query("controlIds[]"));
        path.push('=');
        path.push_str(&id.to_string());
        sep = '&';
    }
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The create flags the user gave, as body keys. The two evidence flags must
/// each be a JSON array; they are sent as strings, which is what the spec
/// types them.
fn create_flags(
    name: Option<&str>,
    description: Option<&str>,
    code: Option<&str>,
    question: Option<&str>,
    activity: Option<&str>,
    external_evidence_metadata: Option<&str>,
    base64_files: Option<&str>,
) -> Result<Flags> {
    if let Some(meta) = external_evidence_metadata {
        require_json_array("--external-evidence-metadata", meta)?;
    }
    if let Some(files) = base64_files {
        require_json_array("--base64-files", files)?;
    }
    let mut flags = Flags::new();
    flags
        .set_opt("name", name)
        .set_opt("description", description)
        .set_opt("code", code)
        .set_opt("question", question)
        .set_opt("activity", activity)
        .set_opt("externalEvidenceMetadata", external_evidence_metadata)
        .set_opt("base64Files", base64_files);
    Ok(flags)
}

/// The create body: `--data` merged with the given flags. The spec requires
/// `name`, `description`, `code`, `externalEvidenceMetadata` and
/// `base64Files`; the two evidence fields default to `"[]"` (no evidence) when
/// neither a flag nor `--data` gives them.
fn build_create_body(flags: Flags, data: Option<&str>) -> Result<Value> {
    let mut body = data::merge(data, DataSource::Any, flags)?;
    for (key, flag) in [("name", "--name"), ("description", "--description"), ("code", "--code")] {
        data::require(&body, key, flag)?;
    }
    if let Some(object) = body.as_object_mut() {
        for key in ["externalEvidenceMetadata", "base64Files"] {
            object.entry(key).or_insert_with(|| json!("[]"));
        }
    }
    Ok(body)
}

fn require_json_array(flag: &str, raw: &str) -> Result<()> {
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(_)) => Ok(()),
        Ok(_) => bail!("{} must be a JSON array, got: {}", flag, raw),
        Err(e) => bail!("{} is not valid JSON: {}", flag, e),
    }
}

#[cfg(test)]
mod tests;
