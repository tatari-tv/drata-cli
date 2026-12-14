//! `drata vendor inherent-risk set | classify | classification` (all beta).
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `set` | PUT | `/vendors/{vendorId}/inherent-risk` with `{inherentRiskLevelId}` |
//! | `classify` | POST | `/vendors/{vendorId}/inherent-risk/action-classify` with `{applyToVendor?}` |
//! | `classification` | GET | `/vendors/{vendorId}/inherent-risk/classification` |
//!
//! `classify` starts background work (202); `classification` reads its status.

use super::write::{example_skeleton, send};
use crate::cli::VendorInherentRiskAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use eyre::{Result, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const SET: &str = "/vendors/{vendorId}/inherent-risk";
const CLASSIFY: &str = "/vendors/{vendorId}/inherent-risk/action-classify";
const CLASSIFICATION: &str = "/vendors/{vendorId}/inherent-risk/classification";

/// The `--example` skeleton of `set` or `classify`, `None` otherwise.
pub fn example_if_requested(action: &VendorInherentRiskAction) -> Option<Result<String>> {
    match action {
        VendorInherentRiskAction::Set { example: true, .. } => Some(example_skeleton("PUT", SET)),
        VendorInherentRiskAction::Classify { example: true, .. } => Some(example_skeleton("POST", CLASSIFY)),
        _ => None,
    }
}

/// The `set` body: `--data` merged with `--inherent-risk-level-id`, required. Pure.
pub fn build_set(level_id: Option<u64>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("inherentRiskLevelId", level_id);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "inherentRiskLevelId", "--inherent-risk-level-id")?;
    Ok(body)
}

/// The `classify` body: `--data` merged with `--apply-to-vendor`. The spec
/// marks the body required but every property optional, so none is `{}`. Pure.
pub fn build_classify(apply_to_vendor: Option<bool>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("applyToVendor", apply_to_vendor);
    data::merge(data, DataSource::Any, flags)
}

fn vendor<'a>(vendor_id: &'a Option<String>, verb: &str) -> Result<&'a str> {
    vendor_id
        .as_deref()
        .ok_or_else(|| eyre!("`drata vendor inherent-risk {verb}` requires <VENDOR_ID> (or use --example)"))
}

#[instrument(skip_all)]
pub async fn handle(
    action: &VendorInherentRiskAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        VendorInherentRiskAction::Set {
            vendor_id,
            inherent_risk_level_id,
            data,
            example: _,
        } => {
            let vendor_id = vendor(vendor_id, "set")?;
            debug!(vendor_id, "vendor inherent-risk set");
            let path = path::build(SET, &[&vendor_id])?;
            let body = build_set(*inherent_risk_level_id, data.as_deref())?;
            send(client, config, confirm, "PUT", &path, Some(body)).await
        }
        VendorInherentRiskAction::Classify {
            vendor_id,
            apply_to_vendor,
            data,
            example: _,
        } => {
            let vendor_id = vendor(vendor_id, "classify")?;
            debug!(vendor_id, "vendor inherent-risk classify");
            let path = path::build(CLASSIFY, &[&vendor_id])?;
            let body = build_classify(*apply_to_vendor, data.as_deref())?;
            send(client, config, confirm, "POST", &path, Some(body)).await
        }
        VendorInherentRiskAction::Classification { vendor_id } => {
            debug!(vendor_id, "vendor inherent-risk classification");
            let resp = client.get(&path::build(CLASSIFICATION, &[vendor_id])?).await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
