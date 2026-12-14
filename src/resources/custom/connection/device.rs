//! `drata custom-connection device ...`: the devices of a custom connection.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/connections/{connectionId}/devices` (beta) |
//! | `upsert` | POST | `/custom-connections/{connectionId}/devices` (beta) |
//! | `remove` | DELETE | `/custom-connections/{connectionId}/devices/{deviceId}` |
//!
//! `list` reads any connection's devices, so its path is under
//! `/connections`; the writes are custom-connection ops. `upsert` updates the
//! device matching the body's `serialNumber`, `macAddress` or `externalId`,
//! else creates one.

use super::{required, send};
use crate::backend::Backend;
use crate::cli::{AgentPlatform, CustomDeviceAction, DeviceExpand};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use crate::spec;
use eyre::{Result, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const LIST: &str = "/connections/{connectionId}/devices";
const DEVICES: &str = "/custom-connections/{connectionId}/devices";
const DEVICE: &str = "/custom-connections/{connectionId}/devices/{deviceId}";

/// The filters `device list` was given.
#[derive(Debug, Default)]
pub struct ListFilters<'a> {
    pub external_id: Option<&'a str>,
    pub mac_address: Option<&'a str>,
    pub serial_number: Option<&'a str>,
    pub personnel_id: Option<u64>,
    pub expand: &'a [DeviceExpand],
}

/// `GET /connections/{connectionId}/devices` with its filters.
pub fn list_path(connection_id: &str, f: &ListFilters) -> Result<String> {
    let mut q = QueryPath::new(path::build(LIST, &[&connection_id])?);
    q.push_opt("externalId", f.external_id)
        .push_opt("macAddress", f.mac_address)
        .push_opt("serialNumber", f.serial_number)
        .push_opt("personnelId", f.personnel_id)
        .push_each("expand[]", f.expand.iter().map(wire_name));
    Ok(q.finish())
}

/// The flags `device upsert` was given.
#[derive(Debug, Default)]
pub struct UpsertFlags<'a> {
    pub personnel_id: Option<&'a str>,
    pub platform_name: Option<&'a AgentPlatform>,
    pub platform_version: Option<&'a str>,
    pub alias: Option<&'a str>,
    pub serial_number: Option<&'a str>,
    pub mac_address: Option<&'a str>,
    pub clear_mac_address: bool,
    pub external_id: Option<&'a str>,
    pub model: Option<&'a str>,
}

/// `--personnel-id` on the wire: digits as a number (the spec's personnel ID
/// branch), anything else (`email:<address>`) as a string. Pure.
pub fn personnel_value(personnel_id: &str) -> Value {
    personnel_id
        .parse::<u64>()
        .map_or_else(|_| Value::from(personnel_id), Value::from)
}

/// The `upsert` body: `--data` merged with the given flags; `personnelId`,
/// `platformName` and `platformVersion` required (the spec's required set). Pure.
pub fn build_upsert(f: &UpsertFlags, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("personnelId", f.personnel_id.map(personnel_value))
        .set_opt("platformName", f.platform_name.map(wire_name))
        .set_opt("platformVersion", f.platform_version)
        .set_opt("alias", f.alias)
        .set_opt("serialNumber", f.serial_number)
        .set_opt("macAddress", f.mac_address)
        .set_if("macAddress", f.clear_mac_address, Value::Null)
        .set_opt("externalId", f.external_id)
        .set_opt("model", f.model);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "personnelId", "--personnel-id")?;
    data::require(&body, "platformName", "--platform-name")?;
    data::require(&body, "platformVersion", "--platform-version")?;
    Ok(body)
}

/// The `--example` skeleton of `upsert`, `None` otherwise.
pub fn example_if_requested(action: &CustomDeviceAction) -> Option<Result<String>> {
    match action {
        CustomDeviceAction::Upsert { example: true, .. } => Some(
            spec::example_for_operation(Backend::Drata, "POST", DEVICES)
                .and_then(|s| s.ok_or_else(|| eyre!("operation `POST {DEVICES}` has no JSON request body"))),
        ),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle(
    action: &CustomDeviceAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        CustomDeviceAction::List {
            connection_id,
            external_id,
            mac_address,
            serial_number,
            personnel_id,
            expand,
            all,
            list,
        } => {
            let filters = ListFilters {
                external_id: external_id.as_deref(),
                mac_address: mac_address.as_deref(),
                serial_number: serial_number.as_deref(),
                personnel_id: *personnel_id,
                expand,
            };
            let path = list_path(connection_id, &filters)?;
            debug!(path, "custom-connection device list");
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        CustomDeviceAction::Upsert {
            connection_id,
            personnel_id,
            platform_name,
            platform_version,
            alias,
            serial_number,
            mac_address,
            clear_mac_address,
            external_id,
            model,
            data,
            example: _,
        } => {
            let path = path::build(DEVICES, &[&required(connection_id, "device upsert")?])?;
            client.require_writes("POST", &path)?;
            let flags = UpsertFlags {
                personnel_id: personnel_id.as_deref(),
                platform_name: platform_name.as_ref(),
                platform_version: platform_version.as_deref(),
                alias: alias.as_deref(),
                serial_number: serial_number.as_deref(),
                mac_address: mac_address.as_deref(),
                clear_mac_address: *clear_mac_address,
                external_id: external_id.as_deref(),
                model: model.as_deref(),
            };
            let body = build_upsert(&flags, data.as_deref())?;
            send(client, config, confirm, "POST", &path, Some(body)).await
        }
        CustomDeviceAction::Remove {
            connection_id,
            device_id,
        } => {
            let path = path::build(DEVICE, &[&connection_id, &device_id])?;
            send(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

#[cfg(test)]
mod tests;
