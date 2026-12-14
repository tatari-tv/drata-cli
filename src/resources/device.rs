//! `drata device ...` - devices, their apps, and their compliance documents.
//!
//! Reads: `/devices`, `/devices/{deviceId}`, `/personnel/{personnelId}/devices`,
//! `/devices/{deviceId}/apps`. Write: `device upload`, a multipart (or JSON)
//! POST to `/devices/{deviceId}/documents`. Custom-connection devices
//! (`/custom-connections/{connectionId}/devices`) are a different resource.
//! Confirmed camelCase response fields: `osVersion`, `serialNumber`, `macAddress`,
//! `lastCheckedAt`, `sourceType`, `isDeviceCompliant`.

use crate::cli::{DeviceAction, DeviceDocumentType, DeviceFilters, DeviceGetExpand};
use crate::client::{DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::document;
use crate::resources::list::{Output, print_list, print_list_as};
use eyre::{Result, bail};
use tracing::{debug, instrument};

/// `base` with the shared device filters appended. Pure.
pub fn filtered(base: String, filters: &DeviceFilters) -> QueryPath {
    let mut q = QueryPath::new(base);
    q.push_opt("externalId", filters.external_id.as_deref())
        .push_opt("macAddress", filters.mac_address.as_deref())
        .push_opt("serialNumber", filters.serial_number.as_deref())
        .push_opt("sourceType", filters.source_type.as_ref().map(wire_name))
        .push_each("expand[]", filters.expand.iter().map(wire_name));
    q
}

pub async fn handle(action: &DeviceAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        DeviceAction::List {
            all,
            personnel_id,
            filters,
            list: list_args,
        } => {
            debug!(all, ?personnel_id, "device list");
            let mut q = filtered("/devices".to_string(), filters);
            q.push_opt("personnelId", *personnel_id);
            print_list_as(
                client,
                config,
                &q.finish(),
                list_args,
                Output { all: *all, limit: None },
            )
            .await
        }
        DeviceAction::Get { device_id, expand } => get(client, config, device_id, expand).await,
        DeviceAction::ForPersonnel {
            personnel_id,
            filters,
            list,
        } => {
            debug!(personnel_id, "device for-personnel");
            let base = path::build("/personnel/{personnelId}/devices", &[&personnel_id])?;
            print_list(client, config, &filtered(base, filters).finish(), list).await
        }
        DeviceAction::Apps { device_id, list } => {
            debug!(device_id, "device apps");
            print_list(
                client,
                config,
                &path::build("/devices/{deviceId}/apps", &[&device_id])?,
                list,
            )
            .await
        }
        DeviceAction::Document { action } => document::device(action, client, config, confirm).await,
        DeviceAction::Upload {
            device_id,
            file,
            doc_type,
            data,
        } => {
            upload(
                client,
                config,
                confirm,
                device_id,
                file.as_deref(),
                doc_type.as_ref(),
                data.as_deref(),
            )
            .await
        }
    }
}

/// The spec's `DeviceDocumentTypeEnum` wire value for a CLI document type.
fn device_document_type_str(t: &DeviceDocumentType) -> &'static str {
    match t {
        DeviceDocumentType::PasswordManagerEvidence => "PASSWORD_MANAGER_EVIDENCE",
        DeviceDocumentType::AutoUpdatesEvidence => "AUTO_UPDATES_EVIDENCE",
        DeviceDocumentType::HardDriveEncryptionEvidence => "HARD_DRIVE_ENCRYPTION_EVIDENCE",
        DeviceDocumentType::AntivirusEvidence => "ANTIVIRUS_EVIDENCE",
        DeviceDocumentType::LockScreenEvidence => "LOCK_SCREEN_EVIDENCE",
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, device_id: &str, expand: &[DeviceGetExpand]) -> Result<()> {
    debug!(device_id, expand_len = expand.len(), "device get");
    let mut q = QueryPath::new(path::build("/devices/{deviceId}", &[&device_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let resp = client.get(&q.finish()).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, data))]
async fn upload(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    device_id: &str,
    file: Option<&std::path::Path>,
    doc_type: Option<&DeviceDocumentType>,
    data: Option<&str>,
) -> Result<()> {
    debug!(device_id, has_file = file.is_some(), "device upload document");
    let path = path::build("/devices/{deviceId}/documents", &[&device_id])?;
    client.require_writes("POST", &path)?;
    let result = match file {
        Some(file) => {
            // Spec requires the `type` field alongside the file.
            let doc_type = doc_type.ok_or_else(|| eyre::eyre!("--file requires --type"))?;
            let mut form = Multipart::single("file", file);
            form.add_field("type", device_document_type_str(doc_type));
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            client.post_multipart(&path, &form).await?
        }
        None => {
            let mut flags = Flags::new();
            flags.set_opt("type", doc_type.map(device_document_type_str));
            let body = data::merge(data, DataSource::Any, flags)?;
            data::require(&body, "type", "--type")?;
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
