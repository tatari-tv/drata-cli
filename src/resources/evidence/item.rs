//! `drata evidence-item ...`: Evidence Items, the spec's Evidence tag. Not the
//! Evidence Library (`drata evidence`, `src/resources/evidence.rs`).
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/workspaces/{w}/evidence` |
//! | `get` | GET | `/workspaces/{w}/evidence/{id}` |
//! | `create` | POST | `/workspaces/{w}/evidence` |
//! | `update` | PUT | `/workspaces/{w}/evidence/{id}` |
//! | `remove` | DELETE | `/workspaces/{w}/evidence/{id}` (the item and all its artifacts) |
//! | `upload` | POST | `/workspaces/{w}/evidence-files` (multipart `file`) |
//! | `artifact list` | GET | `/workspaces/{w}/evidence/{id}/artifacts` |
//! | `artifact update` | PUT | `/workspaces/{w}/evidence/{id}/artifacts/{a}` |
//! | `artifact remove` | DELETE | `/workspaces/{w}/evidence/{id}/artifacts/{a}` |
//! | `artifact run-action` | POST | `/workspaces/{w}/evidence/{id}/artifacts/{a}/actions` |
//!
//! File artifacts are two steps, as the spec has them: `upload` prints a
//! `fileKey`, and `create --file-key` / `update --file-key` reference it.

use crate::cli::{
    ArtifactActionKind, ArtifactRef, ArtifactType, EvidenceArtifactAction, EvidenceItemAction, EvidenceItemExpand,
    EvidenceItemFields, EvidenceItemListArgs, EvidenceItemRef, NewArtifactArgs,
};
use crate::client::{DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_uncounted_list;
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::{Map, Value, json};
use std::path::Path;
use tracing::{debug, instrument};

const ITEM_TEMPLATE: &str = "/workspaces/{workspaceId}/evidence/{evidenceId}";
const ARTIFACT_TEMPLATE: &str = "/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}";
const ARTIFACT_ACTIONS_TEMPLATE: &str =
    "/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}/actions";

/// `/workspaces/{w}/evidence`. Pure.
pub fn collection_path(workspace_id: &str) -> Result<String> {
    path::build("/workspaces/{workspaceId}/evidence", &[&workspace_id])
}

/// `/workspaces/{w}/evidence/{id}`. Pure.
pub fn item_path(workspace_id: &str, evidence_id: u64) -> Result<String> {
    path::build(ITEM_TEMPLATE, &[&workspace_id, &evidence_id])
}

/// `/workspaces/{w}/evidence-files`, the artifact file pre-upload. Pure.
pub fn files_path(workspace_id: &str) -> Result<String> {
    path::build("/workspaces/{workspaceId}/evidence-files", &[&workspace_id])
}

/// `/workspaces/{w}/evidence/{id}/artifacts`. Pure.
pub fn artifacts_path(target: &EvidenceItemRef) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts",
        &[&target.workspace_id, &target.evidence_id],
    )
}

/// `/workspaces/{w}/evidence/{id}/artifacts/{a}`. Pure.
pub fn artifact_path(target: &ArtifactRef) -> Result<String> {
    path::build(
        ARTIFACT_TEMPLATE,
        &[&target.workspace_id, &target.evidence_id, &target.artifact_id],
    )
}

/// `.../artifacts/{a}/actions`. Pure.
pub fn artifact_actions_path(target: &ArtifactRef) -> Result<String> {
    path::build(
        ARTIFACT_ACTIONS_TEMPLATE,
        &[&target.workspace_id, &target.evidence_id, &target.artifact_id],
    )
}

/// `GET` the item list with every filter the op takes. Pure.
pub fn list_path(args: &EvidenceItemListArgs) -> Result<String> {
    let mut q = QueryPath::new(collection_path(&args.workspace_id)?);
    q.push_opt("name", args.name.as_deref())
        .push_each("ownerIds[]", &args.owner_ids)
        .push_each("frameworkIds[]", &args.framework_ids)
        .push_each("evidenceStatuses[]", args.status.iter().map(wire_name))
        .push_each("artifactTypes[]", args.artifact_type.iter().map(wire_name))
        .push_each("expand[]", args.expand.iter().map(wire_name));
    Ok(q.finish())
}

/// `GET` one item with `expand[]`. Pure.
pub fn get_path(target: &EvidenceItemRef, expand: &[EvidenceItemExpand]) -> Result<String> {
    let mut q = QueryPath::new(item_path(&target.workspace_id, target.evidence_id)?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// `GET` an item's artifacts with the op's filters. Pure.
pub fn artifact_list_path(
    target: &EvidenceItemRef,
    name: Option<&str>,
    types: &[ArtifactType],
    archived: Option<bool>,
) -> Result<String> {
    let mut q = QueryPath::new(artifacts_path(target)?);
    q.push_opt("name", name)
        .push_each("artifactTypes[]", types.iter().map(wire_name))
        .push_opt("isArchived", archived);
    Ok(q.finish())
}

/// The new artifacts from `--url`, `--file-key` and `--ticket-url`, each filed
/// on `--filed-at`. The create body names the type field `type`, the update
/// body's `newArtifacts` name it `artifactType`; `type_key` picks. `--filed-at`
/// with no artifact is rejected: it would be silently dropped. Pure.
pub fn build_new_artifacts(args: &NewArtifactArgs, type_key: &str) -> Result<Vec<Value>> {
    let sources = [
        ("URL", "url", &args.urls),
        ("S3_FILE", "fileKey", &args.file_keys),
        ("TICKET_PROVIDER", "ticketUrl", &args.ticket_urls),
    ];
    let count: usize = sources.iter().map(|(_, _, values)| values.len()).sum();
    let filed_at = match (count, args.filed_at.as_deref()) {
        (0, None) => return Ok(Vec::new()),
        (0, Some(_)) => bail!("--filed-at applies only to new artifacts (--url, --file-key or --ticket-url)"),
        (_, None) => bail!("--filed-at is required with --url, --file-key or --ticket-url"),
        (_, Some(date)) => date,
    };
    let mut artifacts = Vec::with_capacity(count);
    for (artifact_type, field, values) in sources {
        for value in values {
            let mut artifact = Map::new();
            artifact.insert(type_key.to_string(), json!(artifact_type));
            artifact.insert(field.to_string(), json!(value));
            artifact.insert("filedAt".to_string(), json!(filed_at));
            artifacts.push(Value::Object(artifact));
        }
    }
    Ok(artifacts)
}

/// The shared scalar fields the user gave, as body keys; a `--clear-*` switch
/// sends `null`. Pure.
fn field_flags(flags: &mut Flags, fields: &EvidenceItemFields) {
    flags
        .set_opt("description", fields.description.as_deref())
        .set_if("description", fields.clear_description, Value::Null)
        .set_opt("implementationGuidance", fields.implementation_guidance.as_deref())
        .set_if(
            "implementationGuidance",
            fields.clear_implementation_guidance,
            Value::Null,
        )
        .set_opt("stepsToReproduce", fields.steps_to_reproduce.as_deref())
        .set_if("stepsToReproduce", fields.clear_steps_to_reproduce, Value::Null)
        .set_opt("renewalDate", fields.renewal_date.as_deref())
        .set_if("renewalDate", fields.clear_renewal_date, Value::Null)
        .set_opt("ownerId", fields.owner_id)
        .set_opt(
            "renewalScheduleType",
            fields.renewal_schedule_type.as_ref().map(wire_name),
        )
        .set_if("renewalScheduleType", fields.clear_renewal_schedule_type, Value::Null);
    if !fields.control_ids.is_empty() {
        flags.set("controlIds", fields.control_ids.clone());
    }
}

/// The `create` body: `--data` merged with the given flags. `name` is
/// required; `artifacts` is required by the spec, so it is sent empty when
/// neither `--data` nor an artifact flag gives one.
pub fn build_create_body(
    name: Option<&str>,
    fields: &EvidenceItemFields,
    artifacts: &NewArtifactArgs,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("name", name);
    field_flags(&mut flags, fields);
    let new_artifacts = build_new_artifacts(artifacts, "type")?;
    if !new_artifacts.is_empty() {
        flags.set("artifacts", new_artifacts);
    }
    let mut body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "name", "--name")?;
    if let Some(object) = body.as_object_mut() {
        object.entry("artifacts").or_insert_with(|| json!([]));
    }
    Ok(body)
}

/// What `update` changes beyond the shared fields.
#[derive(Debug)]
pub struct UpdateChanges<'a> {
    pub name: Option<&'a str>,
    pub fields: &'a EvidenceItemFields,
    pub artifacts: &'a NewArtifactArgs,
    pub archive: &'a [u64],
    pub restore: &'a [u64],
}

/// The `update` body: `--data` merged with the given flags, a partial update.
/// An update that changes nothing, an artifact both archived and restored, or
/// a non-`NONE` schedule without a renewal date (the spec: "required if
/// renewalScheduleType is not NONE") is rejected before the confirm.
pub fn build_update_body(changes: &UpdateChanges, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("name", changes.name);
    field_flags(&mut flags, changes.fields);
    let new_artifacts = build_new_artifacts(changes.artifacts, "artifactType")?;
    if !new_artifacts.is_empty() {
        flags.set("newArtifacts", new_artifacts);
    }
    if !changes.archive.is_empty() {
        flags.set("pastArtifacts", changes.archive.to_vec());
    }
    if !changes.restore.is_empty() {
        flags.set("currentArtifacts", changes.restore.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    let ids = |key: &str| -> Vec<Value> { body.get(key).and_then(Value::as_array).cloned().unwrap_or_default() };
    let restore = ids("currentArtifacts");
    if let Some(id) = ids("pastArtifacts").iter().find(|id| restore.contains(id)) {
        bail!("artifact {id} is in both --archive-artifact and --restore-artifact");
    }
    let schedule_needs_date = body
        .get("renewalScheduleType")
        .and_then(Value::as_str)
        .is_some_and(|s| s != "NONE");
    if schedule_needs_date && body.get("renewalDate").is_none_or(Value::is_null) {
        bail!("--renewal-schedule-type other than NONE requires --renewal-date");
    }
    data::require_any(&body, "at least one field to change")?;
    Ok(body)
}

/// The artifact `update` body: `--data` merged with `artifactName` and
/// `filedAt`, each set, cleared (`null`, the spec's documented clear) or left
/// out.
pub fn build_artifact_update_body(
    name: Option<&str>,
    clear_name: bool,
    filed_at: Option<&str>,
    clear_filed_at: bool,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("artifactName", name)
        .set_if("artifactName", clear_name, Value::Null)
        .set_opt("filedAt", filed_at)
        .set_if("filedAt", clear_filed_at, Value::Null);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require_any(&body, "--name, --filed-at, --clear-name or --clear-filed-at")?;
    Ok(body)
}

/// The artifact `run-action` body: `--data` merged with `--action`, which is
/// required in the merged body.
pub fn build_artifact_action_body(action: Option<&ArtifactActionKind>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("action", action.map(wire_name));
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "action", "--action")?;
    Ok(body)
}

/// The `upload` multipart body: the spec's `file` part. Pure.
pub fn build_upload_form(file: &Path) -> Multipart {
    Multipart::single("file", file)
}

/// What the confirm prompt says for `remove`: the item goes with every artifact. Pure.
pub fn remove_prompt(path: &str) -> String {
    format!("{path} (permanently deletes the evidence item and all of its artifacts)")
}

/// What the confirm prompt says for `artifact remove`. Pure.
pub fn artifact_remove_prompt(path: &str) -> String {
    format!("{path} (permanently deletes the artifact and its version history; `run-action --action archive` keeps it)")
}

/// A create/update response reports `artifactsCreated` of `artifactsRequested`;
/// fewer created means some artifacts failed while the item was still saved.
/// That fails the command after the response prints. A body without both
/// counts passes: the response is printed whole either way. Pure.
pub fn check_artifacts_created(resp: &Value) -> Result<()> {
    let count = |key: &str| resp.get(key).and_then(Value::as_u64);
    if let (Some(requested), Some(created)) = (count("artifactsRequested"), count("artifactsCreated"))
        && created < requested
    {
        let id = resp.get("id").map(Value::to_string).unwrap_or_else(|| "?".to_string());
        bail!(
            "evidence item {id} was saved, but only {created} of {requested} artifacts were created; {} failed",
            requested - created
        );
    }
    Ok(())
}

/// The `fileKey` an upload response carries, the value `--file-key` takes.
pub fn uploaded_file_key(resp: &Value) -> Result<&str> {
    resp.get("fileKey")
        .and_then(Value::as_str)
        .ok_or_else(|| eyre!("POST evidence-files response has no `fileKey` string"))
}

fn example(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre!("operation `{method} {path}` has no JSON request body"))
}

pub fn example_if_requested(action: &EvidenceItemAction) -> Option<Result<String>> {
    match action {
        EvidenceItemAction::Create { example: true, .. } => Some(example("POST", "/workspaces/{workspaceId}/evidence")),
        EvidenceItemAction::Update { example: true, .. } => Some(example("PUT", ITEM_TEMPLATE)),
        EvidenceItemAction::Artifact {
            action: EvidenceArtifactAction::Update { example: true, .. },
        } => Some(example("PUT", ARTIFACT_TEMPLATE)),
        EvidenceItemAction::Artifact {
            action: EvidenceArtifactAction::RunAction { example: true, .. },
        } => Some(example("POST", ARTIFACT_ACTIONS_TEMPLATE)),
        _ => None,
    }
}

fn require<'a, T>(value: Option<&'a T>, what: &str, verb: &str) -> Result<&'a T>
where
    T: ?Sized,
{
    value.ok_or_else(|| eyre!("`evidence-item {verb}` requires {what} (or use --example)"))
}

#[instrument(skip_all)]
pub async fn handle(
    action: &EvidenceItemAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        EvidenceItemAction::List(args) => {
            let path = list_path(args)?;
            debug!(path, "evidence-item list");
            print_uncounted_list(client, config, &path, &args.list).await?;
        }
        EvidenceItemAction::Get { target, expand } => {
            let path = get_path(target, expand)?;
            debug!(path, "evidence-item get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        EvidenceItemAction::Create {
            workspace_id,
            name,
            fields,
            artifacts,
            data,
            example: _,
        } => {
            let workspace_id = require(workspace_id.as_deref(), "<workspace_id>", "create")?;
            let path = collection_path(workspace_id)?;
            let body = build_create_body(name.as_deref(), fields, artifacts, data.as_deref())?;
            debug!(path, "evidence-item create");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let resp = client.post(&path, body).await?;
            print_value(&resp, &config.output_format);
            check_artifacts_created(&resp)?;
        }
        EvidenceItemAction::Update {
            target,
            name,
            fields,
            artifacts,
            archive_artifacts,
            restore_artifacts,
            data,
            example: _,
        } => {
            let workspace_id = require(target.workspace_id.as_deref(), "<workspace_id>", "update")?;
            let evidence_id = *require(target.evidence_id.as_ref(), "<evidence_id>", "update")?;
            let path = item_path(workspace_id, evidence_id)?;
            let body = build_update_body(
                &UpdateChanges {
                    name: name.as_deref(),
                    fields,
                    artifacts,
                    archive: archive_artifacts,
                    restore: restore_artifacts,
                },
                data.as_deref(),
            )?;
            debug!(path, "evidence-item update");
            client.require_writes("PUT", &path)?;
            if !confirm("PUT", &path)? {
                bail!("aborted");
            }
            let resp = client.put(&path, body).await?;
            print_value(&resp, &config.output_format);
            check_artifacts_created(&resp)?;
        }
        EvidenceItemAction::Remove(target) => {
            let path = item_path(&target.workspace_id, target.evidence_id)?;
            debug!(path, "evidence-item remove");
            client.require_writes("DELETE", &path)?;
            if !confirm("DELETE", &remove_prompt(&path))? {
                bail!("aborted");
            }
            print_value(&client.delete(&path, None).await?, &config.output_format);
        }
        EvidenceItemAction::Upload { workspace_id, file } => {
            let path = files_path(workspace_id)?;
            if !std::fs::metadata(file).is_ok_and(|m| m.is_file()) {
                bail!("--file `{}` is not a readable file", file.display());
            }
            debug!(path, file = %file.display(), "evidence-item upload");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let resp = client.post_multipart(&path, &build_upload_form(file)).await?;
            let key = uploaded_file_key(&resp)?;
            debug!(
                mime = ?resp.get("mimeType"),
                size = ?resp.get("fileSize"),
                "evidence-item upload stored"
            );
            println!("{key}");
        }
        EvidenceItemAction::Artifact { action } => handle_artifact(action, client, config, confirm).await?,
    }
    Ok(())
}

/// Resolve the optional `--example` ids into an `ArtifactRef`.
fn artifact_ref(
    workspace_id: Option<&str>,
    evidence_id: Option<u64>,
    artifact_id: Option<u64>,
    verb: &str,
) -> Result<ArtifactRef> {
    match (workspace_id, evidence_id, artifact_id) {
        (Some(w), Some(e), Some(a)) => Ok(ArtifactRef {
            workspace_id: w.to_string(),
            evidence_id: e,
            artifact_id: a,
        }),
        _ => bail!(
            "`evidence-item artifact {verb}` requires <workspace_id> <evidence_id> <artifact_id> (or use --example)"
        ),
    }
}

async fn handle_artifact(
    action: &EvidenceArtifactAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        EvidenceArtifactAction::List {
            target,
            name,
            artifact_type,
            archived,
            list,
        } => {
            let path = artifact_list_path(target, name.as_deref(), artifact_type, *archived)?;
            debug!(path, "evidence-item artifact list");
            print_uncounted_list(client, config, &path, list).await?;
        }
        EvidenceArtifactAction::Update {
            target,
            name,
            clear_name,
            filed_at,
            clear_filed_at,
            data,
            example: _,
        } => {
            let target = artifact_ref(
                target.workspace_id.as_deref(),
                target.evidence_id,
                target.artifact_id,
                "update",
            )?;
            let path = artifact_path(&target)?;
            let body = build_artifact_update_body(
                name.as_deref(),
                *clear_name,
                filed_at.as_deref(),
                *clear_filed_at,
                data.as_deref(),
            )?;
            debug!(path, "evidence-item artifact update");
            client.require_writes("PUT", &path)?;
            if !confirm("PUT", &path)? {
                bail!("aborted");
            }
            print_value(&client.put(&path, body).await?, &config.output_format);
        }
        EvidenceArtifactAction::Remove(target) => {
            let path = artifact_path(target)?;
            debug!(path, "evidence-item artifact remove");
            client.require_writes("DELETE", &path)?;
            if !confirm("DELETE", &artifact_remove_prompt(&path))? {
                bail!("aborted");
            }
            print_value(&client.delete(&path, None).await?, &config.output_format);
        }
        EvidenceArtifactAction::RunAction {
            target,
            action,
            data,
            example: _,
        } => {
            let target = artifact_ref(
                target.workspace_id.as_deref(),
                target.evidence_id,
                target.artifact_id,
                "run-action",
            )?;
            let path = artifact_actions_path(&target)?;
            let body = build_artifact_action_body(action.as_ref(), data.as_deref())?;
            debug!(path, "evidence-item artifact run-action");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            print_value(&client.post(&path, body).await?, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
