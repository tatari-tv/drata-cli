//! `drata evidence ...` - evidence library items in a workspace.
//!
//! All paths are workspace-scoped: `/workspaces/{workspaceId}/evidence-library/...`.
//! Confirmed camelCase from spec: `evidenceLibraryId`, `renewalScheduleType`,
//! `implementationGuidance`, `evidenceTemplateCode`.
//! Enum field promoted to `clap::ValueEnum`: `renewalScheduleType`
//! (ONE_MONTH/TWO_MONTHS/THREE_MONTHS/SIX_MONTHS/ONE_YEAR/CUSTOM/NONE).
//!
//! An artifact source (`--file` multipart, `--file-key`, `--url`,
//! `--ticket-url`, or `base64File` in `--data`) makes the spec require
//! `filedAt` and `renewalScheduleType` (and `ownerId` on create), and
//! `CUSTOM` requires `renewalDate`. `check_body` enforces those on the merged
//! body before the confirm, for both transports.

pub mod item;

use crate::cli::{EvidenceAction, EvidenceLibraryFields, RenewalScheduleType};
use crate::client::{DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

pub fn example_if_requested(action: &EvidenceAction) -> Option<Result<String>> {
    match action {
        EvidenceAction::Create { example: true, .. } => Some(create_example()),
        _ => None,
    }
}

/// The `create --example` skeleton: the spec's example with one artifact
/// source, `url`. The spec's example carries all four JSON sources at once,
/// which the spec itself forbids ("Only one artifact source"), so fed back
/// through `--data` it could never be sent.
fn create_example() -> Result<String> {
    let path = "/workspaces/{workspaceId}/evidence-library";
    let text = spec::example_for_operation(crate::backend::Backend::Drata, "POST", path)?
        .ok_or_else(|| eyre::eyre!("operation `POST {path}` has no JSON request body"))?;
    let mut example: Value = serde_json::from_str(&text)?;
    if let Some(map) = example.as_object_mut() {
        for other in ["base64File", "fileKey", "ticketUrl"] {
            map.remove(other);
        }
    }
    Ok(format!("{}\n", serde_json::to_string_pretty(&example)?))
}

pub async fn handle(action: &EvidenceAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        EvidenceAction::List {
            workspace_id,
            all,
            name,
            status,
            expand,
            list: list_args,
        } => {
            debug!(workspace_id, all, expand_len = expand.len(), "evidence list");
            let mut q = QueryPath::new(library_path(workspace_id)?);
            q.push_opt("name", name.as_deref())
                .push_each("statuses[]", status.iter().map(wire_name))
                .push_each("expand[]", expand.iter().map(wire_name));
            print_list_as(
                client,
                config,
                &q.finish(),
                list_args,
                Output { all: *all, limit: None },
            )
            .await
        }
        EvidenceAction::Get {
            workspace_id,
            evidence_id,
            expand,
        } => {
            let mut q = QueryPath::new(item_path(workspace_id, evidence_id)?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            get(client, config, &q.finish()).await
        }
        EvidenceAction::Create {
            workspace_id,
            name,
            renewal_schedule_type,
            url,
            fields,
            file,
            file_key,
            data,
            example: _,
        } => {
            // workspace_id is clap-required unless --example (which never reaches here).
            let workspace_id = workspace_id
                .as_deref()
                .ok_or_else(|| eyre::eyre!("`drata evidence create` requires <workspace_id> (or use --example)"))?;
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt(
                    "renewalScheduleType",
                    renewal_schedule_type.as_ref().map(renewal_schedule_type_str),
                )
                .set_opt("url", url.as_deref())
                .set_opt("fileKey", file_key.as_deref());
            set_fields(&mut flags, fields);
            let path = library_path(workspace_id)?;
            client.require_writes("POST", &path)?;
            let payload = build_payload(flags, file.as_deref(), data.as_deref(), Mode::Create)?;
            send(client, config, confirm, "POST", &path, payload).await
        }
        EvidenceAction::Update {
            workspace_id,
            evidence_id,
            name,
            renewal_schedule_type,
            clear_renewal_schedule_type,
            url,
            clear_url,
            fields,
            file,
            data,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt(
                    "renewalScheduleType",
                    renewal_schedule_type.as_ref().map(renewal_schedule_type_str),
                )
                .set_if("renewalScheduleType", *clear_renewal_schedule_type, Value::Null)
                .set_opt("url", url.as_deref())
                .set_if("url", *clear_url, Value::Null);
            set_fields(&mut flags, fields);
            let path = item_path(workspace_id, evidence_id)?;
            client.require_writes("PUT", &path)?;
            let payload = build_payload(flags, file.as_deref(), data.as_deref(), Mode::Update)?;
            send(client, config, confirm, "PUT", &path, payload).await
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
        } => {
            let template = "/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}/versions/{versionId}";
            let mut q = QueryPath::new(path::build(template, &[workspace_id, evidence_id, version_id])?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            get(client, config, &q.finish()).await
        }
    }
}

// ---------------------------------------------------------------------------
// Bodies
// ---------------------------------------------------------------------------

/// Which op a body is for: the two differ in which keys are artifact sources
/// and whether an artifact needs `ownerId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Create,
    Update,
}

/// The request body: multipart with `--file`, JSON otherwise.
#[derive(Debug)]
pub enum Payload {
    Multipart(Multipart),
    Json(Value),
}

/// The shared body fields as given flags; each `--clear-*` sends `null`.
fn set_fields(flags: &mut Flags, fields: &EvidenceLibraryFields) {
    flags
        .set_opt("description", fields.description.as_deref())
        .set_if("description", fields.clear_description, Value::Null)
        .set_opt("implementationGuidance", fields.implementation_guidance.as_deref())
        .set_if(
            "implementationGuidance",
            fields.clear_implementation_guidance,
            Value::Null,
        )
        .set_opt("renewalDate", fields.renewal_date.as_deref())
        .set_if("renewalDate", fields.clear_renewal_date, Value::Null)
        .set_opt("ticketUrl", fields.ticket_url.as_deref())
        .set_if("ticketUrl", fields.clear_ticket_url, Value::Null)
        .set_opt("filedAt", fields.filed_at.as_deref())
        .set_opt("ownerId", fields.owner_id)
        .set_if("controlIds", fields.clear_control_ids, Value::Null);
    if !fields.control_ids.is_empty() {
        flags.set("controlIds", fields.control_ids.clone());
    }
}

/// The merged body checked by `check_body`, then the transport: `--file`
/// sends the flags as multipart fields beside the file part.
pub fn build_payload(flags: Flags, file: Option<&std::path::Path>, data: Option<&str>, mode: Mode) -> Result<Payload> {
    let body = data::merge(data, DataSource::Any, flags)?;
    check_body(&body, file.is_some(), mode)?;
    let Some(file) = file else {
        return Ok(Payload::Json(body));
    };
    let mut form = Multipart::single("file", file);
    form.add_body_fields(&body)?;
    Ok(Payload::Multipart(form))
}

/// The spec's conditional requirements on a merged body. `has_file` counts
/// the multipart `file` part as an artifact source. Pure.
pub fn check_body(body: &Value, has_file: bool, mode: Mode) -> Result<()> {
    let given = |k: &str| body.get(k).is_some_and(|v| !v.is_null());
    if mode == Mode::Create {
        data::require(body, "name", "--name")?;
    }
    let keys: &[(&str, &str)] = match mode {
        Mode::Create => &[
            ("fileKey", "--file-key"),
            ("url", "--url"),
            ("ticketUrl", "--ticket-url"),
            ("base64File", "`base64File`"),
        ],
        Mode::Update => &[
            ("url", "--url"),
            ("ticketUrl", "--ticket-url"),
            ("base64File", "`base64File`"),
        ],
    };
    let mut sources: Vec<&str> = keys.iter().filter(|(k, _)| given(k)).map(|(_, f)| *f).collect();
    if has_file {
        sources.insert(0, "--file");
    }
    if sources.len() > 1 {
        bail!("one artifact source at a time, got {}", sources.join(", "));
    }
    if let Some(source) = sources.first() {
        let mut needed = vec![
            ("filedAt", "--filed-at"),
            ("renewalScheduleType", "--renewal-schedule-type"),
        ];
        if mode == Mode::Create {
            needed.push(("ownerId", "--owner-id"));
        }
        for (key, flag) in needed {
            if !given(key) {
                bail!("{source} adds an artifact, which requires {flag} (or `{key}` in --data)");
            }
        }
    }
    if body.get("renewalScheduleType").and_then(Value::as_str) == Some("CUSTOM") && !given("renewalDate") {
        bail!("--renewal-schedule-type CUSTOM requires --renewal-date (or `renewalDate` in --data)");
    }
    Ok(())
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
async fn get(client: &DrataClient, config: &Config, path: &str) -> Result<()> {
    debug!(path, "evidence get");
    let resp = client.get(path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, payload))]
async fn send(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    payload: Payload,
) -> Result<()> {
    debug!(multipart = matches!(payload, Payload::Multipart(_)), "evidence write");
    if !confirm(method, path)? {
        bail!("aborted");
    }
    let result = match (method, payload) {
        ("POST", Payload::Multipart(form)) => client.post_multipart(path, &form).await?,
        ("POST", Payload::Json(body)) => client.post(path, body).await?,
        (_, Payload::Multipart(form)) => client.put_multipart(path, &form).await?,
        (_, Payload::Json(body)) => client.put(path, body).await?,
    };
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

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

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
