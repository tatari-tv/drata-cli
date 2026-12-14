//! `drata connection vendor-mapping get | set`: the vendor mapping of a
//! procurement connection (Ironclad, Tropic).
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `get` | GET | `/connections/{connectionId}/vendor-mapping` |
//! | `set` | PUT | `/connections/{connectionId}/vendor-mapping` |
//!
//! Both answer the mapping object (`connectionId`, `clientType`,
//! `vendorMapping`, `vendorTypes`, `dryRun`, ...), printed whole: no table
//! renderer claims it.

use crate::backend::Backend;
use crate::cli::VendorMappingAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const MAPPING: &str = "/connections/{connectionId}/vendor-mapping";

/// The `--example` skeleton of `set`, `None` otherwise.
pub fn example_if_requested(action: &VendorMappingAction) -> Option<Result<String>> {
    match action {
        VendorMappingAction::Set { example: true, .. } => Some(
            spec::full_example_for_operation(Backend::Drata, "PUT", MAPPING)
                .and_then(|s| s.ok_or_else(|| eyre!("operation `PUT {MAPPING}` has no JSON request body"))),
        ),
        _ => None,
    }
}

/// `/connections/{connectionId}/vendor-mapping`, the id a positive integer.
pub fn mapping_path(connection_id: &str) -> Result<String> {
    path::build(MAPPING, &[&connection_id])
}

/// The `set` body: `--data` merged with the given flags; at least one field.
/// `vendor_types` empty means the flag was not given. Pure.
pub fn build_set(
    dry_run_mode: Option<bool>,
    vendor_types: &[String],
    clear_vendor_types: bool,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("dryRun", dry_run_mode);
    if !vendor_types.is_empty() {
        flags.set("vendorTypes", vendor_types.to_vec());
    }
    flags.set_if("vendorTypes", clear_vendor_types, Value::Null);
    let body = data::merge(data, DataSource::Any, flags)?;
    if !body.is_object() {
        bail!("--data must be a JSON object");
    }
    data::require_any(&body, "--dry-run-mode, --vendor-type or --clear-vendor-types")?;
    Ok(body)
}

#[instrument(skip_all)]
pub async fn handle(
    action: &VendorMappingAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        VendorMappingAction::Get { connection_id } => {
            let path = mapping_path(connection_id)?;
            debug!(path, "connection vendor-mapping get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        VendorMappingAction::Set {
            connection_id,
            dry_run_mode,
            vendor_type,
            clear_vendor_types,
            data,
            example: _,
        } => {
            let connection_id = connection_id.as_deref().ok_or_else(|| {
                eyre!("`drata connection vendor-mapping set` requires <CONNECTION_ID> (or use --example)")
            })?;
            let path = mapping_path(connection_id)?;
            client.require_writes("PUT", &path)?;
            let body = build_set(*dry_run_mode, vendor_type, *clear_vendor_types, data.as_deref())?;
            debug!(path, "connection vendor-mapping set");
            if !confirm("PUT", &path)? {
                bail!("aborted");
            }
            print_value(&client.put(&path, body).await?, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
