//! `drata policy version create | replace-file`.
//!
//! | Command | Method | Path | Body |
//! |---------|--------|------|------|
//! | `create` | POST | `/policies/{policyId}/policy-versions` | multipart (UPLOADED) or JSON (EXTERNAL) |
//! | `replace-file` | PUT | `/policies/{policyId}/policy-versions/{policyVersionId}/file` | multipart: `file`, optional `language`; JSON with `--data` |
//!
//! Multipart field names are the spec's property names, verbatim.

use crate::cli::{PolicySourceType, PolicyVersionAction, PolicyVersionCreateArgs};
use crate::client::{DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use std::path::Path;
use tracing::{debug, instrument};

/// The request body `create` sends: a file part forces multipart, anything else is JSON.
#[derive(Debug)]
pub enum Payload {
    Multipart(Multipart),
    Json(Value),
}

/// `POST /policies/{policyId}/policy-versions`. Pure.
pub fn create_path(policy_id: &str) -> Result<String> {
    path::build("/policies/{policyId}/policy-versions", &[&policy_id])
}

/// `PUT /policies/{policyId}/policy-versions/{policyVersionId}/file`. Pure.
pub fn replace_file_path(policy_id: &str, version_id: &str) -> Result<String> {
    path::build(
        "/policies/{policyId}/policy-versions/{policyVersionId}/file",
        &[&policy_id, &version_id],
    )
}

fn source_type_value(source: &PolicySourceType) -> &'static str {
    match source {
        PolicySourceType::Uploaded => "UPLOADED",
        PolicySourceType::External => "EXTERNAL",
    }
}

/// The `create` body: `--data` merged with the given flags. An UPLOADED
/// version needs `--file` (multipart); an EXTERNAL one needs an external file
/// id and takes no file (JSON). A flag that belongs to the other source type
/// is rejected before the confirm and the request. `--file` excludes `--data`
/// (clap), so a multipart body is the flags alone.
pub fn build_create(args: &PolicyVersionCreateArgs) -> Result<Payload> {
    let mut flags = Flags::new();
    flags
        .set_opt("sourceType", args.source_type.as_ref().map(source_type_value))
        .set_opt("ownerId", args.owner_id)
        .set_opt("isMaterialChange", args.material_change)
        .set_opt("renewalDate", args.renewal_date.as_deref())
        .set_opt("requiresApproval", args.requires_approval)
        .set_opt("externalFileId", args.external_file_id)
        .set_opt("fileName", args.file_name.as_deref())
        .set_opt("description", args.description.as_deref())
        .set_opt("changeSummary", args.change_summary.as_deref())
        .set_opt("changesExplanation", args.changes_explanation.as_deref())
        .set_opt("requiresAcknowledgement", args.requires_acknowledgement);
    let body = data::merge(args.data.as_deref(), DataSource::Any, flags)?;
    for (key, flag) in [
        ("sourceType", "--source-type"),
        ("ownerId", "--owner-id"),
        ("isMaterialChange", "--material-change true|false"),
        ("renewalDate", "--renewal-date"),
    ] {
        data::require(&body, key, flag)?;
    }
    let external = body.get("externalFileId").is_some_and(|v| !v.is_null());
    match (body["sourceType"].as_str(), &args.file, external) {
        (Some("UPLOADED"), None, _) => bail!("--source-type UPLOADED requires --file"),
        (Some("UPLOADED"), Some(_), true) => bail!("--external-file-id is only valid with --source-type EXTERNAL"),
        (Some("EXTERNAL"), Some(_), _) => bail!("--file is only valid with --source-type UPLOADED"),
        (Some("EXTERNAL"), None, false) => bail!("--source-type EXTERNAL requires --external-file-id"),
        _ => {}
    }
    let Some(path) = &args.file else {
        return Ok(Payload::Json(body));
    };
    let mut form = Multipart::single("file", path);
    for (name, value) in body.as_object().into_iter().flatten() {
        let text = match value {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        form.add_field(name, text);
    }
    Ok(Payload::Multipart(form))
}

/// The `replace-file` multipart body: the spec's `file` part and optional `language`. Pure.
pub fn build_replace_file(file: &Path, language: Option<&str>) -> Multipart {
    let mut form = Multipart::single("file", file);
    form.add_opt_field("language", language);
    form
}

/// The `replace-file` JSON body: `--data` merged with `--language`; `file`
/// is required in the merged body.
pub fn build_replace_file_json(language: Option<&str>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("language", language);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "file", "--file")?;
    Ok(body)
}

pub fn example_if_requested(action: &PolicyVersionAction) -> Option<Result<String>> {
    match action {
        PolicyVersionAction::Create(args) if args.example => Some(
            spec::example_for_operation(
                crate::backend::Backend::Drata,
                "POST",
                "/policies/{policyId}/policy-versions",
            )
            .and_then(|e| e.ok_or_else(|| eyre!("`POST /policies/{{policyId}}/policy-versions` has no JSON body"))),
        ),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle(
    action: &PolicyVersionAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        PolicyVersionAction::Create(args) => {
            let policy_id = args
                .policy_id
                .as_deref()
                .ok_or_else(|| eyre!("`policy version create` requires <policy_id> (or --example)"))?;
            let path = create_path(policy_id)?;
            let payload = build_create(args)?;
            debug!(
                path,
                multipart = matches!(payload, Payload::Multipart(_)),
                "policy version create"
            );
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let result = match payload {
                Payload::Multipart(form) => client.post_multipart(&path, &form).await?,
                Payload::Json(body) => client.post(&path, body).await?,
            };
            print_value(&result, &config.output_format);
        }
        PolicyVersionAction::ReplaceFile {
            policy_id,
            version_id,
            file,
            language,
            data,
        } => {
            let path = replace_file_path(policy_id, version_id)?;
            debug!(path, has_language = language.is_some(), "policy version replace-file");
            client.require_writes("PUT", &path)?;
            let payload = match file {
                Some(file) => Payload::Multipart(build_replace_file(file, language.as_deref())),
                None => Payload::Json(build_replace_file_json(language.as_deref(), data.as_deref())?),
            };
            if !confirm("PUT", &path)? {
                bail!("aborted");
            }
            let result = match payload {
                Payload::Multipart(form) => client.put_multipart(&path, &form).await?,
                Payload::Json(body) => client.put(&path, body).await?,
            };
            print_value(&result, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
