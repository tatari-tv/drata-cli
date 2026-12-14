//! `drata vendor security-review ...` - security review command group for a vendor.
//!
//! Implements the 10 base security-review operations from the Drata spec under
//! `drata vendor security-review <verb>`. All paths are nested under
//! `/vendors/{vendorId}`.
//!
//! ## Verb map
//!
//! | Verb | Method | Path |
//! |------|--------|------|
//! | `list` | GET | `/security-reviews` |
//! | `create` | POST | `/security-reviews` |
//! | `create-with-file` | POST | `/security-reviews/with-file` |
//! | `get` | GET | `/security-reviews/{srId}` |
//! | `update` | PUT | `/security-reviews/{srId}` |
//! | `actions` | GET | `/security-reviews/{srId}/actions` |
//! | `run-action` | POST | `/security-reviews/{srId}/actions` |
//! | `questionnaires` | GET | `/security-reviews/{srId}/security-questionnaires` |
//! | `upload-questionnaire` | POST | `/security-questionnaires` |
//! | `upload-questionnaire-to-review` | POST | `/security-reviews/{srId}/security-questionnaires` |
//!
//! The beta notes, observations, assessments and agent workflow verbs live in
//! the `finding`, `assessment` and `agent` submodules.
//!
//! ## Enum serialization (confirmed against spec)
//!
//! - `SecurityReviewStatus` -> body key `securityReviewStatus`:
//!   `NOT_YET_STARTED | IN_PROGRESS | COMPLETED | NOT_REQUIRED`
//! - `SecurityReviewType` -> body key `securityReviewType`:
//!   `SECURITY | SOC_REPORT | UPLOAD_REPORT`
//! - `SecurityReviewAction` -> body key `action`:
//!   `finalize | reopen`
//!
//! ## Content-type notes
//!
//! The `upload-questionnaire` and `upload-questionnaire-to-review` endpoints are
//! confirmed `multipart/form-data` with a `files` array (Q1a). `create-with-file`
//! is the spec's self-contradiction: an `application/json` body holding a
//! `format: binary` `file`. It is sent as multipart (a `file` part plus the
//! other fields); a `415` means nothing was created, so it is re-sent once as
//! JSON with `file` base64-encoded. Without `--file`, `--data` carries a
//! base64 `file` and the body goes as JSON.

use crate::cli::{
    ListArgs, SecurityReviewAction, SecurityReviewDecision, SecurityReviewExpand, SecurityReviewStatus,
    SecurityReviewType, VendorSecurityReviewAction,
};
use crate::client::{ApiError, CURSOR_SIZE_MAX, DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{listed, print_count, print_list};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use eyre::{Context, Result, bail};
use reqwest::StatusCode;
use serde_json::{Value, json};
use std::io;
use std::path::Path;
use tracing::debug;

pub mod agent;
pub mod assessment;
pub mod finding;

// ---------------------------------------------------------------------------
// Serialization helpers
// ---------------------------------------------------------------------------

/// Render a `SecurityReviewStatus` to its spec string value.
pub(crate) fn status_str(s: &SecurityReviewStatus) -> &'static str {
    match s {
        SecurityReviewStatus::NotYetStarted => "NOT_YET_STARTED",
        SecurityReviewStatus::InProgress => "IN_PROGRESS",
        SecurityReviewStatus::Completed => "COMPLETED",
        SecurityReviewStatus::NotRequired => "NOT_REQUIRED",
    }
}

/// Render a `SecurityReviewType` to its spec string value.
pub(crate) fn type_str(t: &SecurityReviewType) -> &'static str {
    match t {
        SecurityReviewType::Security => "SECURITY",
        SecurityReviewType::SocReport => "SOC_REPORT",
        SecurityReviewType::UploadReport => "UPLOAD_REPORT",
    }
}

/// Render a `SecurityReviewAction` to its spec string value.
pub(crate) fn action_str(a: &SecurityReviewAction) -> &'static str {
    match a {
        SecurityReviewAction::Finalize => "finalize",
        SecurityReviewAction::Reopen => "reopen",
    }
}

/// Render a `SecurityReviewDecision` to its spec string value.
pub(crate) fn decision_str(d: &SecurityReviewDecision) -> &'static str {
    match d {
        SecurityReviewDecision::Pending => "PENDING",
        SecurityReviewDecision::Approved => "APPROVED",
        SecurityReviewDecision::ApprovedWithConditions => "APPROVED_WITH_CONDITIONS",
        SecurityReviewDecision::Rejected => "REJECTED",
    }
}

// ---------------------------------------------------------------------------
// Example skeletons
// ---------------------------------------------------------------------------

/// JSON skeleton printed by `vendor security-review create --example`.
/// `reviewDeadlineAt` is a date-time; `--review-deadline-at` also takes a
/// bare `YYYY-MM-DD` and expands it to this midnight-UTC form.
const SECURITY_REVIEW_CREATE_EXAMPLE: &str = r#"{
  "securityReviewStatus": "NOT_YET_STARTED",
  "securityReviewType": "SECURITY",
  "reviewDeadlineAt": "2026-12-31T00:00:00.000Z",
  "title": "Annual vendor security review",
  "note": "Free-form notes about this review",
  "requestedAt": "2026-06-28T00:00:00.000Z",
  "requesterUserId": 0
}
"#;

/// JSON skeleton printed by `vendor security-review update --example`.
/// `socForm` is a nested object (`SocReviewFormSaveRequestPublicV2Dto`); only a
/// representative subset of its sections is shown. Pass it via `--data` or
/// `--soc-form '<json object>'`.
/// `updatedAt` overrides the review's last-updated timestamp; it is the only
/// field the spec accepts on a completed review.
const SECURITY_REVIEW_UPDATE_EXAMPLE: &str = r#"{
  "title": "Updated review title",
  "socForm": {
    "reviewerInformation": {},
    "complianceScope": {},
    "reportOpinion": {}
  },
  "updatedAt": "2025-07-01T16:45:55.246Z"
}
"#;

/// Returns the example skeleton if the action is a `--example` request.
/// Called from `vendor::example_if_requested` before config/auth load.
pub fn example_if_requested(action: &VendorSecurityReviewAction) -> Option<Result<String>> {
    match action {
        VendorSecurityReviewAction::Create { example: true, .. } => {
            Some(Ok(SECURITY_REVIEW_CREATE_EXAMPLE.to_string()))
        }
        VendorSecurityReviewAction::Update { example: true, .. } => {
            Some(Ok(SECURITY_REVIEW_UPDATE_EXAMPLE.to_string()))
        }
        VendorSecurityReviewAction::Note { action } => finding::example_if_requested(Some(action), None),
        VendorSecurityReviewAction::Observation { action } => finding::example_if_requested(None, Some(action)),
        VendorSecurityReviewAction::Agent(action) => agent::example_if_requested(action),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

/// Dispatch a `vendor security-review <verb>` action.
pub async fn handle(
    action: &VendorSecurityReviewAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        VendorSecurityReviewAction::List {
            vendor_id,
            status,
            review_type,
            decision,
            created_from,
            created_to,
            updated_from,
            updated_to,
            expand,
            all,
            list: list_args,
        } => {
            let path = build_list_path(
                vendor_id,
                status,
                review_type,
                decision,
                created_from.as_deref(),
                created_to.as_deref(),
                updated_from.as_deref(),
                updated_to.as_deref(),
                expand,
            )?;
            let path = listed(path, list_args);
            if list_args.count {
                return print_count(client, config, &path).await;
            }
            list(client, config, &path, *all).await
        }
        VendorSecurityReviewAction::Create {
            vendor_id,
            review_deadline_at,
            status,
            review_type,
            title,
            clear_title,
            note,
            clear_note,
            requested_at,
            requester_user_id,
            clear_requester_user_id,
            data,
            example: _,
        } => {
            let vendor_id = vendor_id
                .as_deref()
                .ok_or_else(|| eyre::eyre!("requires <VENDOR_ID>"))?;
            // The status and type flags translate to the body keys
            // `securityReviewStatus` / `securityReviewType`.
            let mut flags = Flags::new();
            flags
                .set_opt("securityReviewStatus", status.as_ref().map(status_str))
                .set_opt("securityReviewType", review_type.as_ref().map(type_str))
                .set_opt("reviewDeadlineAt", review_deadline_at.as_deref())
                .set_opt("title", title.as_deref())
                .set_if("title", *clear_title, Value::Null)
                .set_opt("note", note.as_deref())
                .set_if("note", *clear_note, Value::Null)
                .set_opt("requestedAt", requested_at.as_deref())
                .set_opt("requesterUserId", *requester_user_id)
                .set_if("requesterUserId", *clear_requester_user_id, Value::Null);
            create(client, config, confirm, vendor_id, flags, data.as_deref()).await
        }
        VendorSecurityReviewAction::Get {
            vendor_id,
            security_review_id,
            expand,
        } => get(client, config, vendor_id, *security_review_id, expand).await,
        VendorSecurityReviewAction::Update {
            vendor_id,
            security_review_id,
            title,
            soc_form,
            clear_soc_form,
            updated_at,
            data,
            example: _,
        } => {
            let (Some(vendor_id), Some(security_review_id)) = (vendor_id.as_deref(), *security_review_id) else {
                bail!("requires <VENDOR_ID> and <SECURITY_REVIEW_ID>");
            };
            let mut flags = build_update_flags(title.as_deref(), soc_form.as_deref(), updated_at.as_deref())?;
            flags.set_if("socForm", *clear_soc_form, Value::Null);
            update(
                client,
                config,
                confirm,
                vendor_id,
                security_review_id,
                flags,
                data.as_deref(),
            )
            .await
        }
        VendorSecurityReviewAction::Actions {
            vendor_id,
            security_review_id,
        } => actions(client, config, vendor_id, *security_review_id).await,
        VendorSecurityReviewAction::RunAction {
            vendor_id,
            security_review_id,
            action,
            decision,
            note,
            reset_decision,
            data,
        } => {
            let flags = match action {
                Some(action) => build_run_action_body(action, decision.as_ref(), note.as_deref(), *reset_decision)?,
                None if decision.is_some() || note.is_some() || *reset_decision => {
                    bail!("--decision, --note and --reset-decision need --action")
                }
                None => json!({}),
            };
            let flags = Flags::from(flags.as_object().cloned().unwrap_or_default());
            let body = data::merge(data.as_deref(), DataSource::Any, flags)?;
            data::require(&body, "action", "--action")?;
            run_action(client, config, confirm, vendor_id, *security_review_id, body).await
        }
        VendorSecurityReviewAction::Questionnaires {
            vendor_id,
            security_review_id,
            list,
        } => questionnaires(client, config, vendor_id, *security_review_id, list).await,
        VendorSecurityReviewAction::CreateWithFile {
            vendor_id,
            file,
            title,
            review_deadline_at,
            status,
            review_type,
            document_type,
            note,
            requested_at,
            requester_user_id,
            data,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("title", title.as_deref())
                .set_opt("reviewDeadlineAt", review_deadline_at.as_deref())
                .set_opt("securityReviewStatus", status.as_ref().map(status_str))
                .set_opt("securityReviewType", review_type.as_ref().map(type_str))
                .set_opt("documentType", document_type.as_ref().map(wire_name))
                .set_opt("note", note.as_deref())
                .set_opt("requestedAt", requested_at.as_deref())
                .set_opt("requesterUserId", *requester_user_id);
            create_with_file(
                client,
                config,
                confirm,
                vendor_id,
                file.as_deref(),
                flags,
                data.as_deref(),
            )
            .await
        }
        VendorSecurityReviewAction::Note { action } => {
            finding::handle(client, config, confirm, finding::note_target(action)?).await
        }
        VendorSecurityReviewAction::Observation { action } => {
            finding::handle(client, config, confirm, finding::observation_target(action)?).await
        }
        VendorSecurityReviewAction::Assessment { action } => assessment::handle(action, client, config).await,
        VendorSecurityReviewAction::UploadQuestionnaire { vendor_id, file } => {
            upload_questionnaire(client, config, confirm, vendor_id, file).await
        }
        VendorSecurityReviewAction::UploadQuestionnaireToReview {
            vendor_id,
            security_review_id,
            file,
        } => upload_questionnaire_to_review(client, config, confirm, vendor_id, *security_review_id, file).await,
        VendorSecurityReviewAction::Agent(action) => agent::handle(action, client, config, confirm).await,
    }
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

async fn list(client: &DrataClient, config: &Config, path: &str, all: bool) -> Result<()> {
    debug!(path, all, "security_review list");

    if all {
        let mut stdout = io::stdout();
        let total = client.stream_all(path, CURSOR_SIZE_MAX, &mut stdout).await?;
        debug!(total, "security_review list stream complete");
    } else {
        let items = client.get_all(path, CURSOR_SIZE_MAX).await?;
        let count = items.len();
        let result = json!({ "data": items });
        print_value(&result, &config.output_format);
        debug!(count, "security_review list complete");
    }
    Ok(())
}

async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    vendor_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(vendor_id, has_data = data.is_some(), "security_review create");

    let path = path::build("/vendors/{vendorId}/security-reviews", &[&vendor_id])?;

    client.require_writes("POST", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "reviewDeadlineAt", "--review-deadline-at")?;
    data::require(&body, "securityReviewStatus", "--status")?;
    data::require(&body, "securityReviewType", "--type")?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }

    let result = client.post(&path, body).await?;
    print_value(&result, &config.output_format);
    debug!("security_review create complete");
    Ok(())
}

async fn get(
    client: &DrataClient,
    config: &Config,
    vendor_id: &str,
    security_review_id: u64,
    expand: &[SecurityReviewExpand],
) -> Result<()> {
    debug!(
        vendor_id,
        security_review_id,
        expand_len = expand.len(),
        "security_review get"
    );
    let mut q = QueryPath::new(path::build(
        "/vendors/{vendorId}/security-reviews/{securityReviewId}",
        &[&vendor_id, &security_review_id],
    )?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let path = q.finish();
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    debug!(vendor_id, security_review_id, "security_review get complete");
    Ok(())
}

async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    vendor_id: &str,
    security_review_id: u64,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(
        vendor_id,
        security_review_id,
        has_data = data.is_some(),
        "security_review update"
    );

    let path = path::build(
        "/vendors/{vendorId}/security-reviews/{securityReviewId}",
        &[&vendor_id, &security_review_id],
    )?;

    client.require_writes("PUT", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }

    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    debug!(vendor_id, security_review_id, "security_review update complete");
    Ok(())
}

async fn actions(client: &DrataClient, config: &Config, vendor_id: &str, security_review_id: u64) -> Result<()> {
    debug!(vendor_id, security_review_id, "security_review actions");
    let path = path::build(
        "/vendors/{vendorId}/security-reviews/{securityReviewId}/actions",
        &[&vendor_id, &security_review_id],
    )?;
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    debug!(vendor_id, security_review_id, "security_review actions complete");
    Ok(())
}

/// The update flags as body keys: only `title`, `socForm` and `updatedAt`,
/// never create's fields. `socForm` is a nested object
/// (`SocReviewFormSaveRequestPublicV2Dto`), so `--soc-form` is parsed as JSON
/// rather than sent as a bare string. Pure.
fn build_update_flags(title: Option<&str>, soc_form: Option<&str>, updated_at: Option<&str>) -> Result<Flags> {
    let mut flags = Flags::new();
    flags.set_opt("title", title).set_opt("updatedAt", updated_at);
    if let Some(sf) = soc_form {
        let parsed: Value =
            serde_json::from_str(sf).map_err(|e| eyre::eyre!("--soc-form must be a JSON object: {}", e))?;
        flags.set("socForm", parsed);
    }
    Ok(flags)
}

/// Build the `run-action` body. The spec accepts `decision` and `note` only
/// with `finalize` and `resetDecision` only with `reopen`; a flag paired with
/// the other action is rejected here, before any confirm or request. Pure.
fn build_run_action_body(
    action: &SecurityReviewAction,
    decision: Option<&SecurityReviewDecision>,
    note: Option<&str>,
    reset_decision: bool,
) -> Result<Value> {
    let mut body = json!({ "action": action_str(action) });
    match action {
        SecurityReviewAction::Finalize => {
            if reset_decision {
                bail!("--reset-decision is only valid with --action reopen");
            }
            if let Some(d) = decision {
                body["decision"] = json!(decision_str(d));
            }
            set_opt_str(&mut body, "note", note);
        }
        SecurityReviewAction::Reopen => {
            if decision.is_some() || note.is_some() {
                bail!("--decision and --note are only valid with --action finalize");
            }
            if reset_decision {
                body["resetDecision"] = json!(true);
            }
        }
    }
    Ok(body)
}

async fn run_action(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    vendor_id: &str,
    security_review_id: u64,
    body: Value,
) -> Result<()> {
    debug!(vendor_id, security_review_id, action = %body["action"], "security_review run-action");

    let path = path::build(
        "/vendors/{vendorId}/security-reviews/{securityReviewId}/actions",
        &[&vendor_id, &security_review_id],
    )?;

    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }

    let result = client.post(&path, body).await?;
    print_value(&result, &config.output_format);
    debug!(vendor_id, security_review_id, "security_review run-action complete");
    Ok(())
}

async fn questionnaires(
    client: &DrataClient,
    config: &Config,
    vendor_id: &str,
    security_review_id: u64,
    list: &ListArgs,
) -> Result<()> {
    debug!(vendor_id, security_review_id, "security_review questionnaires");
    let path = path::build(
        "/vendors/{vendorId}/security-reviews/{securityReviewId}/security-questionnaires",
        &[&vendor_id, &security_review_id],
    )?;
    print_list(client, config, &path, list).await?;
    debug!(vendor_id, security_review_id, "security_review questionnaires complete");
    Ok(())
}

/// Build the `list` request path with bracketed array filter params, the
/// created/updated date bounds, and expand. Filters are `status[]` / `type[]` /
/// `decision[]` per the spec; the brackets are percent-encoded in the key like
/// `expand[]` (`src/expand.rs`). Pure - no I/O - so the query encoding can be
/// unit-tested.
#[allow(clippy::too_many_arguments)]
fn build_list_path(
    vendor_id: &str,
    status: &[SecurityReviewStatus],
    review_type: &[SecurityReviewType],
    decision: &[SecurityReviewDecision],
    created_from: Option<&str>,
    created_to: Option<&str>,
    updated_from: Option<&str>,
    updated_to: Option<&str>,
    expand: &[SecurityReviewExpand],
) -> Result<String> {
    let mut q = QueryPath::new(path::build("/vendors/{vendorId}/security-reviews", &[&vendor_id])?);
    q.push_each("status[]", status.iter().map(status_str))
        .push_each("type[]", review_type.iter().map(type_str))
        .push_each("decision[]", decision.iter().map(decision_str))
        .push_opt("createdAtFrom", created_from)
        .push_opt("createdAtTo", created_to)
        .push_opt("updatedAtFrom", updated_from)
        .push_opt("updatedAtTo", updated_to)
        .push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

// ---------------------------------------------------------------------------
// Multipart handlers (Phase 3)
// ---------------------------------------------------------------------------

/// The keys `create-with-file` requires besides `file`, with the flag each
/// comes from.
const WITH_FILE_REQUIRED: [(&str, &str); 5] = [
    ("title", "--title"),
    ("reviewDeadlineAt", "--review-deadline-at"),
    ("securityReviewStatus", "--status"),
    ("securityReviewType", "--type"),
    ("documentType", "--document-type"),
];

/// How `create-with-file` sends its merged body.
#[derive(Debug)]
pub(crate) enum WithFile {
    /// `--file` given: multipart (the file part plus `fields` as text fields),
    /// and on a 415 the JSON `fallback` (`fields` plus `file` base64-encoded).
    Upload { form: Multipart, fallback: Value },
    /// No `--file`: `--data` carries `file` (base64) and the body goes as JSON.
    Json(Value),
}

/// Plan the `create-with-file` request from the merged body and the file's
/// path and bytes: validates the required keys first. A `file` key in the
/// body yields to `--file`. Pure.
pub(crate) fn plan_with_file(mut body: Value, file: Option<(&Path, &[u8])>) -> Result<WithFile> {
    for (key, flag) in WITH_FILE_REQUIRED {
        data::require(&body, key, flag)?;
    }
    let Some((path, bytes)) = file else {
        data::require(&body, "file", "--file")?;
        return Ok(WithFile::Json(body));
    };
    let Some(fields) = body.as_object_mut() else {
        bail!("create-with-file needs a JSON object body");
    };
    fields.remove("file");
    let mut form = Multipart::single("file", path);
    form.add_body_fields(&body)?;
    let mut fallback = body;
    fallback["file"] = Value::String(STANDARD.encode(bytes));
    Ok(WithFile::Upload { form, fallback })
}

/// True when `err` is the server's `415 Unsupported Media Type`.
fn is_unsupported_media_type(err: &eyre::Report) -> bool {
    err.downcast_ref::<ApiError>()
        .is_some_and(|api| api.status == StatusCode::UNSUPPORTED_MEDIA_TYPE)
}

/// Build the multipart body for the questionnaire-upload endpoints: a multi-file
/// `files` array (each file appended under the same `files` field). Pure - no I/O.
fn build_files_form(files: &[std::path::PathBuf]) -> Multipart {
    let mut form = Multipart::new();
    for f in files {
        form.add_file("files", f);
    }
    form
}

async fn create_with_file(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    vendor_id: &str,
    file: Option<&Path>,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(
        vendor_id,
        file = ?file.map(Path::display),
        has_data = data.is_some(),
        "security_review create-with-file"
    );

    let path = path::build("/vendors/{vendorId}/security-reviews/with-file", &[&vendor_id])?;

    client.require_writes("POST", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    // Read the file before the confirm: an unreadable file fails before any
    // request, and the bytes are at hand for the JSON fallback.
    let bytes = file
        .map(|f| std::fs::read(f).with_context(|| format!("Failed to read upload file `{}`", f.display())))
        .transpose()?;
    let plan = plan_with_file(body, file.zip(bytes.as_deref()))?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }

    let result = match plan {
        WithFile::Json(body) => client.post(&path, body).await?,
        WithFile::Upload { form, fallback } => match client.post_multipart(&path, &form).await {
            Err(e) if is_unsupported_media_type(&e) => {
                // A 415 means the server created nothing, so one resend is safe.
                debug!(
                    vendor_id,
                    "create-with-file: multipart refused with 415, re-sending as JSON"
                );
                client.post(&path, fallback).await?
            }
            other => other?,
        },
    };
    print_value(&result, &config.output_format);
    debug!(vendor_id, "security_review create-with-file complete");
    Ok(())
}

async fn upload_questionnaire(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    vendor_id: &str,
    files: &[std::path::PathBuf],
) -> Result<()> {
    debug!(
        vendor_id,
        file_count = files.len(),
        "security_review upload-questionnaire"
    );

    let path = path::build("/vendors/{vendorId}/security-questionnaires", &[&vendor_id])?;

    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }

    let form = build_files_form(files);
    let result = client.post_multipart(&path, &form).await?;
    print_value(&result, &config.output_format);
    debug!(
        vendor_id,
        file_count = files.len(),
        "security_review upload-questionnaire complete"
    );
    Ok(())
}

async fn upload_questionnaire_to_review(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    vendor_id: &str,
    security_review_id: u64,
    files: &[std::path::PathBuf],
) -> Result<()> {
    debug!(
        vendor_id,
        security_review_id,
        file_count = files.len(),
        "security_review upload-questionnaire-to-review"
    );

    let path = path::build(
        "/vendors/{vendorId}/security-reviews/{securityReviewId}/security-questionnaires",
        &[&vendor_id, &security_review_id],
    )?;

    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }

    let form = build_files_form(files);
    let result = client.post_multipart(&path, &form).await?;
    print_value(&result, &config.output_format);
    debug!(
        vendor_id,
        security_review_id,
        file_count = files.len(),
        "security_review upload-questionnaire-to-review complete"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Insert `key: value` into `body` only when `value` is `Some`. Keeps update
/// bodies sparse so unset fields are not overwritten.
pub(crate) fn set_opt_str(body: &mut Value, key: &str, value: Option<&str>) {
    if let Some(v) = value {
        body[key] = json!(v);
    }
}

#[cfg(test)]
mod tests;
