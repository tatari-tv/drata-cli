//! `drata control ...` - controls in a workspace.
//!
//! All paths are workspace-scoped: `/workspaces/{workspaceId}/controls/...`.
//! A control id may be `code:<CODE>` (the spec's `oneOf` number / code).
//!
//! Create and update share the body flags (`ControlBodyArgs`); `customFields`
//! rides `--data`. Create sends JSON. The spec requires
//! `externalEvidenceMetadata` and `base64Files`, both JSON arrays carried as
//! strings; they default to `"[]"`. `--example` prints a body `--data` can
//! send: those two as JSON strings, and no `externalEvidence` (binary files,
//! multipart only).

mod action;
mod note;
mod owner;

use crate::cli::{ControlAction, ControlBodyArgs, ControlExpand, ControlFilters, ControlTicketAction, SortArgs};
use crate::client::{DrataClient, encode_query};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, ordered, print_list, print_list_as};
use crate::resources::ticket;
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
use tracing::{debug, instrument};

pub fn example_if_requested(action: &ControlAction) -> Option<Result<String>> {
    match action {
        ControlAction::Create { example: true, .. } => Some(create_example()),
        ControlAction::Ticket {
            action: ControlTicketAction::Create { args, .. },
        } => ticket::create_example(args, ticket::CONTROL_CREATE_SPEC_PATH),
        ControlAction::Note { action } => note::example_if_requested(action),
        ControlAction::Owner { action } => owner::example_if_requested(action),
        _ => action::example_if_requested(action),
    }
}

/// The `create --example` body: the spec's example, made sendable. The spec
/// types `base64Files` and `externalEvidenceMetadata` as strings but its
/// example shows arrays, so each array is re-encoded as a JSON string; and
/// `externalEvidence` (binary files) is dropped, since a JSON body cannot
/// carry it.
pub fn create_example() -> Result<String> {
    let text = spec::example_for_operation(
        crate::backend::Backend::Drata,
        "POST",
        "/workspaces/{workspaceId}/controls",
    )?
    .ok_or_else(|| eyre::eyre!("operation `POST /workspaces/{{workspaceId}}/controls` has no JSON request body"))?;
    let mut example: Value = serde_json::from_str(&text)?;
    let object = example
        .as_object_mut()
        .ok_or_else(|| eyre::eyre!("the control create example is not an object"))?;
    object.remove("externalEvidence");
    for key in ["base64Files", "externalEvidenceMetadata"] {
        if let Some(value) = object.get_mut(key).filter(|v| !v.is_string()) {
            *value = json!(serde_json::to_string(value)?);
        }
    }
    Ok(format!("{}\n", serde_json::to_string_pretty(&example)?))
}

pub async fn handle(action: &ControlAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        ControlAction::List {
            workspace_id,
            all,
            expand,
            filters,
            list,
        } => {
            let path = build_list_path(workspace_id, filters, expand)?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        ControlAction::Get {
            workspace_id,
            control_id,
            expand,
            order,
        } => get(client, config, workspace_id, control_id, expand, order).await,
        ControlAction::Create {
            workspace_id,
            body,
            external_evidence_metadata,
            base64_files,
            data,
            example: _,
        } => {
            let workspace_id = workspace_id
                .as_deref()
                .ok_or_else(|| eyre::eyre!("`drata control create` requires <workspace_id> (or use --example)"))?;
            let flags = create_flags(body, external_evidence_metadata.as_deref(), base64_files.as_deref())?;
            create(client, config, confirm, workspace_id, flags, data.as_deref()).await
        }
        ControlAction::Update {
            workspace_id,
            control_id,
            body,
            data,
        } => {
            update(
                client,
                config,
                confirm,
                workspace_id,
                control_id,
                body_flags(body),
                data.as_deref(),
            )
            .await
        }
        ControlAction::Requirements {
            workspace_id,
            control_id,
            framework_tag,
            exclude_id,
            framework_slug,
            list,
        } => {
            let mut q = QueryPath::new(path::build(
                "/workspaces/{workspaceId}/controls/{controlId}/requirements",
                &[&workspace_id, &control_id],
            )?);
            q.push_each("frameworkTag", framework_tag.iter().map(wire_name))
                .push_each("excludeIds", exclude_id)
                .push_opt("frameworkSlug", framework_slug.as_deref());
            print_list(client, config, &q.finish(), list).await
        }
        ControlAction::Compare {
            workspace_id,
            control_ids,
        } => compare(client, config, workspace_id, control_ids).await,
        ControlAction::Ticket { action } => {
            let (parent, op) = ticket::control_target(action)?;
            ticket::handle(client, config, confirm, parent, op).await
        }
        ControlAction::Note { action } => note::handle(action, client, config, confirm).await,
        ControlAction::Owner { action } => owner::handle(action, client, config, confirm).await,
        ControlAction::RunAction { .. } => action::run_action(action, client, config, confirm).await,
        ControlAction::ResetMappings { .. } => action::reset_mappings(action, client, config, confirm).await,
        ControlAction::WorkspaceGroup {
            workspace_id,
            control_id,
        } => action::workspace_group(client, config, workspace_id, control_id).await,
    }
}

/// The skeleton of `POST` or `PUT` `template` from the spec's example. Pure.
fn skeleton(method: &str, template: &str) -> Result<String> {
    let text = spec::example_for_operation(crate::backend::Backend::Drata, method, template)?
        .ok_or_else(|| eyre::eyre!("operation `{method} {template}` has no JSON request body"))?;
    let value: Value = serde_json::from_str(&text)?;
    Ok(format!("{}\n", serde_json::to_string_pretty(&value)?))
}

/// `require_writes`, confirm, send, print: the one write path of the control
/// sub-resources. The caller builds and checks the body first, so a bad body
/// sends and asks nothing.
#[instrument(skip(client, config, confirm, body))]
async fn write(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<()> {
    debug!(method, path, "control write");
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

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

/// Build the `GET .../controls` path with every given filter and `expand[]`. Pure.
pub fn build_list_path(workspace_id: &str, filters: &ControlFilters, expand: &[ControlExpand]) -> Result<String> {
    let mut q = QueryPath::new(controls_path(workspace_id)?);
    q.push_opt("isMonitored", filters.monitored)
        .push_opt("isReady", filters.ready)
        .push_opt("hasEvidence", filters.has_evidence)
        .push_opt("hasPolicy", filters.has_policy)
        .push_opt("hasPassingTest", filters.has_passing_test)
        .push_opt("ticketStatus", filters.ticket_status.as_ref().map(wire_name))
        .push_opt("policyId", filters.policy_id)
        .push_opt("isEnabled", filters.enabled)
        .push_opt("isArchived", filters.archived)
        .push_opt("requiredApprovals", filters.required_approvals.as_ref().map(wire_name))
        .push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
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

#[instrument(skip(client, config, order))]
async fn get(
    client: &DrataClient,
    config: &Config,
    workspace_id: &str,
    control_id: &str,
    expand: &[ControlExpand],
    order: &SortArgs,
) -> Result<()> {
    debug!(workspace_id, control_id, expand_len = expand.len(), "control get");
    let mut q = QueryPath::new(control_path(workspace_id, control_id)?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let path = ordered(q.finish(), order);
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

/// The body flags the user gave, as body keys (create and update). Pure.
pub fn body_flags(body: &ControlBodyArgs) -> Flags {
    let ids = |v: &Vec<u64>| (!v.is_empty()).then(|| v.clone());
    let mut flags = Flags::new();
    flags
        .set_opt("name", body.name.as_deref())
        .set_opt("description", body.description.as_deref())
        .set_opt("code", body.code.as_deref())
        .set_opt("question", body.question.as_deref())
        .set_opt("activity", body.activity.as_deref())
        .set_opt("reportIds", ids(&body.report_id))
        .set_opt("policyIds", ids(&body.policy_id))
        .set_opt("requirementIds", ids(&body.requirement_id))
        .set_opt("ownersIds", ids(&body.owner_id))
        .set_opt("testIds", ids(&body.test_id));
    flags
}

/// The create flags the user gave, as body keys. The two evidence flags must
/// each be a JSON array; they are sent as strings, which is what the spec
/// types them.
fn create_flags(
    body: &ControlBodyArgs,
    external_evidence_metadata: Option<&str>,
    base64_files: Option<&str>,
) -> Result<Flags> {
    if let Some(meta) = external_evidence_metadata {
        require_json_array("--external-evidence-metadata", meta)?;
    }
    if let Some(files) = base64_files {
        require_json_array("--base64-files", files)?;
    }
    let mut flags = body_flags(body);
    flags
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
