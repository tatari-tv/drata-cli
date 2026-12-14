//! The `document` sub-resource under `user`, `device`, `vendor` and `risk`.
//!
//! | Parent | Verbs | Paths |
//! |--------|-------|-------|
//! | user | list, get, upload, remove | `/users/{userId}/documents[/{documentId}]` |
//! | device | list, get, remove | `/devices/{deviceId}/documents[/{documentId}]` |
//! | vendor | list, get | `/vendors/{vendorId}/documents[/{documentId}]` |
//! | risk | list, get, remove | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents[/{documentId}]` |
//!
//! The device list is one response, `{"documents": [...]}`, with no paging;
//! the others are cursor lists. A remove runs `require_writes`, then the
//! confirm, then sends; a 2xx with an empty body prints `null`. A user upload
//! is multipart with `--file` and JSON with `--file-key` (or `base64File` in
//! `--data`); the spec allows exactly one artifact source.

use crate::cli::{
    DeviceDocumentAction, DocumentExpand, RiskDocumentAction, UserDocumentAction, UserDocumentType,
    VendorDocumentAction,
};
use crate::client::{DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const USER_LIST: &str = "/users/{userId}/documents";
const USER_ITEM: &str = "/users/{userId}/documents/{documentId}";
const DEVICE_LIST: &str = "/devices/{deviceId}/documents";
const DEVICE_ITEM: &str = "/devices/{deviceId}/documents/{documentId}";
const VENDOR_LIST: &str = "/vendors/{vendorId}/documents";
const VENDOR_ITEM: &str = "/vendors/{vendorId}/documents/{documentId}";
const RISK_LIST: &str = "/risk-registers/{riskRegisterId}/risks/{riskId}/documents";
const RISK_ITEM: &str = "/risk-registers/{riskRegisterId}/risks/{riskId}/documents/{documentId}";

/// The artifact keys a user upload body may carry: the spec allows one.
const SOURCE_KEYS: [&str; 2] = ["base64File", "fileKey"];

pub fn user_example_if_requested(action: &UserDocumentAction) -> Option<Result<String>> {
    match action {
        UserDocumentAction::Upload { example: true, .. } => Some(upload_example()),
        _ => None,
    }
}

/// The `upload --example` skeleton: the spec's example with one artifact
/// source, `fileKey`. The spec's example carries `base64File` and `fileKey`
/// together, which the spec forbids, so fed back through `--data` it could
/// never be sent.
fn upload_example() -> Result<String> {
    let text = spec::example_for_operation(crate::backend::Backend::Drata, "POST", USER_LIST)?
        .ok_or_else(|| eyre!("operation `POST {USER_LIST}` has no JSON request body"))?;
    let mut example: Value = serde_json::from_str(&text)?;
    if let Some(map) = example.as_object_mut() {
        map.remove("base64File");
    }
    Ok(format!("{}\n", serde_json::to_string_pretty(&example)?))
}

/// `base` with `type` and `expand[]` appended. Pure.
fn typed(base: String, doc_type: Option<&str>, expand: &[DocumentExpand]) -> String {
    let mut q = QueryPath::new(base);
    q.push_opt("type", doc_type);
    q.push_each("expand[]", expand.iter().map(wire_name));
    q.finish()
}

/// `base` with `expand[]` appended. Pure.
fn expanded(base: String, expand: &[DocumentExpand]) -> String {
    typed(base, None, expand)
}

/// The user list's path: `name`, `type`, `expand[]`. Pure past path building.
pub fn user_list_path(
    user_id: &str,
    name: Option<&str>,
    doc_type: Option<&str>,
    expand: &[DocumentExpand],
) -> Result<String> {
    let mut q = QueryPath::new(path::build(USER_LIST, &[&user_id])?);
    q.push_opt("name", name);
    q.push_opt("type", doc_type);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// Exactly one artifact source (`base64File` or `fileKey`) must be on a JSON
/// upload body. Pure.
pub fn check_source(body: &Value) -> Result<()> {
    let present: Vec<&str> = SOURCE_KEYS
        .iter()
        .copied()
        .filter(|k| body.get(*k).is_some_and(|v| !v.is_null()))
        .collect();
    match present.len() {
        1 => Ok(()),
        0 => bail!("needs a file: --file, --file-key, or `base64File` in --data"),
        _ => bail!("`base64File` and `fileKey` are mutually exclusive: send one artifact source"),
    }
}

pub async fn user(
    action: &UserDocumentAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        UserDocumentAction::List {
            user_id,
            name,
            doc_type,
            expand,
            all,
            list,
        } => {
            debug!(user_id, all, "user document list");
            let wire = doc_type.as_ref().map(wire_name);
            let path = user_list_path(user_id, name.as_deref(), wire.as_deref(), expand)?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        UserDocumentAction::Get {
            user_id,
            document_id,
            expand,
        } => {
            get(
                client,
                config,
                expanded(path::build(USER_ITEM, &[user_id, document_id])?, expand),
            )
            .await
        }
        UserDocumentAction::Upload {
            user_id,
            file,
            file_key,
            doc_type,
            completion_date,
            data,
            example: _,
        } => {
            let user_id = user_id
                .as_deref()
                .ok_or_else(|| eyre!("`drata user document upload` requires <user_id> (or use --example)"))?;
            upload(
                client,
                config,
                confirm,
                user_id,
                file.as_deref(),
                file_key.as_deref(),
                doc_type.as_ref(),
                completion_date.as_deref(),
                data.as_deref(),
            )
            .await
        }
        UserDocumentAction::Remove { user_id, document_id } => {
            remove(
                client,
                config,
                confirm,
                path::build(USER_ITEM, &[user_id, document_id])?,
            )
            .await
        }
    }
}

pub async fn device(
    action: &DeviceDocumentAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        DeviceDocumentAction::List {
            device_id,
            doc_type,
            expand,
        } => {
            debug!(device_id, "device document list");
            let wire = doc_type.as_ref().map(wire_name);
            let path = typed(path::build(DEVICE_LIST, &[device_id])?, wire.as_deref(), expand);
            get(client, config, path).await
        }
        DeviceDocumentAction::Get {
            device_id,
            document_id,
            expand,
        } => {
            get(
                client,
                config,
                expanded(path::build(DEVICE_ITEM, &[device_id, document_id])?, expand),
            )
            .await
        }
        DeviceDocumentAction::Remove { device_id, document_id } => {
            remove(
                client,
                config,
                confirm,
                path::build(DEVICE_ITEM, &[device_id, document_id])?,
            )
            .await
        }
    }
}

pub async fn vendor(action: &VendorDocumentAction, client: &DrataClient, config: &Config) -> Result<()> {
    match action {
        VendorDocumentAction::List {
            vendor_id,
            doc_type,
            expand,
            all,
            list,
        } => {
            debug!(vendor_id, all, "vendor document list");
            let wire = doc_type.as_ref().map(wire_name);
            let path = typed(path::build(VENDOR_LIST, &[vendor_id])?, wire.as_deref(), expand);
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        VendorDocumentAction::Get { vendor_id, document_id } => {
            get(client, config, path::build(VENDOR_ITEM, &[vendor_id, document_id])?).await
        }
    }
}

pub async fn risk(
    action: &RiskDocumentAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        RiskDocumentAction::List {
            register_id,
            risk_id,
            all,
            list,
        } => {
            debug!(register_id, risk_id, all, "risk document list");
            let path = path::build(RISK_LIST, &[register_id, risk_id])?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        RiskDocumentAction::Get {
            register_id,
            risk_id,
            document_id,
        } => {
            get(
                client,
                config,
                path::build(RISK_ITEM, &[register_id, risk_id, document_id])?,
            )
            .await
        }
        RiskDocumentAction::Remove {
            register_id,
            risk_id,
            document_id,
        } => {
            remove(
                client,
                config,
                confirm,
                path::build(RISK_ITEM, &[register_id, risk_id, document_id])?,
            )
            .await
        }
    }
}

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, path: String) -> Result<()> {
    debug!(%path, "document get");
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn remove(client: &DrataClient, config: &Config, confirm: &ConfirmFn, path: String) -> Result<()> {
    debug!(%path, "document remove");
    client.require_writes("DELETE", &path)?;
    if !confirm("DELETE", &path)? {
        bail!("aborted");
    }
    let result = client.delete(&path, None).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[instrument(skip(client, config, confirm, data))]
async fn upload(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    user_id: &str,
    file: Option<&std::path::Path>,
    file_key: Option<&str>,
    doc_type: Option<&UserDocumentType>,
    completion_date: Option<&str>,
    data: Option<&str>,
) -> Result<()> {
    debug!(user_id, has_file = file.is_some(), "user document upload");
    let path = path::build(USER_LIST, &[&user_id])?;
    client.require_writes("POST", &path)?;
    let wire_type = doc_type.map(wire_name);
    let result = match file {
        Some(file) => {
            let wire_type = wire_type.ok_or_else(|| eyre!("--file requires --type"))?;
            let mut form = Multipart::single("file", file);
            form.add_field("type", wire_type);
            form.add_opt_field("completionDate", completion_date);
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            client.post_multipart(&path, &form).await?
        }
        None => {
            let mut flags = Flags::new();
            flags
                .set_opt("type", wire_type)
                .set_opt("fileKey", file_key)
                .set_opt("completionDate", completion_date);
            let body = data::merge(data, DataSource::Any, flags)?;
            data::require(&body, "type", "--type")?;
            check_source(&body)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            client.post(&path, body).await?
        }
    };
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
