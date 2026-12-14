//! `drata upload-url create` - request a presigned upload URL (`POST
//! /upload-urls`) and, with `--file`, upload the file through it.
//!
//! Without `--file` the response (`presignedUrl`, `objectKey`, `expiresAt`,
//! `webUploadUrl`) is printed for the caller to use. With `--file` the file's
//! name and MIME type go into the request, the bytes are PUT to the presigned
//! URL with a matching `Content-Type` (the only header S3 checks), and only the
//! `objectKey` is printed: the value `--file-key` takes. The presigned URL is
//! never printed or logged in that mode; its query string is the signature.

use crate::cli::{UploadPurpose, UploadUrlAction};
use crate::client::DrataClient;
use crate::client::presigned::put_presigned;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::query::wire_name;
use clap::ValueEnum;
use eyre::{Context, Result, bail, eyre};
use reqwest::Method;
use serde_json::Value;
use std::path::Path;
use tracing::{debug, instrument};

const UPLOAD_URLS_PATH: &str = "/upload-urls";

pub async fn handle(
    action: &UploadUrlAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        UploadUrlAction::Create {
            purpose,
            workspace,
            file,
            include_web_upload_url,
            existing_artifact_id,
            add_to_evidence_id,
            multi_artifact,
            data,
        } => {
            let mut browser = Flags::new();
            browser
                .set_if("includeWebUploadUrl", *include_web_upload_url, true)
                .set_opt("existingArtifactId", *existing_artifact_id)
                .set_opt("addToEvidenceId", *add_to_evidence_id)
                .set_if("multiArtifact", *multi_artifact, true);
            create(
                client,
                config,
                confirm,
                *purpose,
                *workspace,
                file.as_deref(),
                browser,
                data.as_deref(),
            )
            .await
        }
    }
}

/// A local file read into memory, with the name and MIME type the URL
/// request declares for it.
#[derive(Debug)]
pub struct UploadFile {
    pub name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// Read `path` and derive its upload name and MIME type (from the extension,
/// `application/octet-stream` when unknown).
pub fn load_file(path: &Path) -> Result<UploadFile> {
    let bytes = std::fs::read(path).with_context(|| format!("Failed to read upload file `{}`", path.display()))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| eyre!("upload file `{}` has no UTF-8 file name", path.display()))?
        .to_string();
    let content_type = mime_guess::from_path(path).first_or_octet_stream().to_string();
    debug!(%name, %content_type, bytes = bytes.len(), "loaded upload file");
    Ok(UploadFile {
        name,
        content_type,
        bytes,
    })
}

/// The `POST /upload-urls` body: `--data` merged with the given flags
/// (`browser` holds the browser-flow flags already given). Fails when it has
/// no `purpose`, or a workspace-scoped purpose has no workspace, before any
/// request.
pub fn build_request_body(
    purpose: Option<UploadPurpose>,
    workspace: Option<u64>,
    file: Option<&UploadFile>,
    browser: Flags,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = browser;
    flags
        .set_opt("purpose", purpose.as_ref().map(wire_name))
        .set_opt("workspaceId", workspace)
        .set_opt("fileName", file.map(|f| f.name.clone()))
        .set_opt("contentType", file.map(|f| f.content_type.clone()));
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "purpose", "--purpose")?;
    let scoped = body["purpose"]
        .as_str()
        .and_then(|p| <UploadPurpose as ValueEnum>::from_str(p, true).ok())
        .is_some_and(UploadPurpose::workspace_scoped);
    if scoped && body.get("workspaceId").is_none_or(Value::is_null) {
        bail!(
            "--purpose {} requires --workspace",
            body["purpose"].as_str().unwrap_or_default()
        );
    }
    Ok(body)
}

/// A string field of the `/upload-urls` response; missing is a loud error.
fn response_str<'a>(resp: &'a Value, field: &str) -> Result<&'a str> {
    resp.get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| eyre!("POST {UPLOAD_URLS_PATH} response has no `{field}` string"))
}

#[allow(clippy::too_many_arguments)]
#[instrument(skip(client, config, confirm, browser, data))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    purpose: Option<UploadPurpose>,
    workspace: Option<u64>,
    file: Option<&Path>,
    browser: Flags,
    data: Option<&str>,
) -> Result<()> {
    client.require_writes("POST", UPLOAD_URLS_PATH)?;
    debug!(?purpose, ?workspace, has_file = file.is_some(), "upload-url create");

    // Read the file before any request: an unreadable file fails before the mutation.
    let upload = file.map(load_file).transpose()?;
    let body = build_request_body(purpose, workspace, upload.as_ref(), browser, data)?;

    if !confirm("POST", UPLOAD_URLS_PATH)? {
        bail!("aborted");
    }
    let resp = client.post(UPLOAD_URLS_PATH, body).await?;

    let Some(upload) = upload else {
        print_value(&resp, &config.output_format);
        return Ok(());
    };

    let presigned_url = response_str(&resp, "presignedUrl")?;
    let object_key = response_str(&resp, "objectKey")?.to_string();
    let headers = vec![("Content-Type".to_string(), upload.content_type)];
    put_presigned(Method::PUT, presigned_url, &headers, upload.bytes).await?;

    debug!(%object_key, "upload-url create uploaded file");
    println!("{object_key}");
    Ok(())
}

#[cfg(test)]
mod tests;
