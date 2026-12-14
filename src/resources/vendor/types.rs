//! `drata vendor-type list | create | update | remove`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/vendor-types` |
//! | `create` | POST | `/vendor-types` with `{name}` |
//! | `update` | PUT | `/vendor-types/{vendorTypeId}` with `{name}` |
//! | `remove` | DELETE | `/vendor-types/{vendorTypeId}` |
//!
//! `vendor stats` (`GET /vendors-stats`) is here too: one read of counts.

use super::write::{example_skeleton, send};
use crate::cli::{VendorStatsExpand, VendorTypeAction};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use eyre::{Result, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const TYPES: &str = "/vendor-types";
const TYPE: &str = "/vendor-types/{vendorTypeId}";
const STATS: &str = "/vendors-stats";

/// The `--example` skeleton of `create` or `update`, `None` otherwise.
pub fn example_if_requested(action: &VendorTypeAction) -> Option<Result<String>> {
    match action {
        VendorTypeAction::Create { example: true, .. } => Some(example_skeleton("POST", TYPES)),
        VendorTypeAction::Update { example: true, .. } => Some(example_skeleton("PUT", TYPE)),
        _ => None,
    }
}

/// The `create` and `update` body: `--data` merged with `--name`, `name`
/// required. Pure.
pub fn build_body(name: Option<&str>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("name", name);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "name", "--name")?;
    Ok(body)
}

/// `GET /vendors-stats` with the required `expand[]` and `includeArchived`. Pure.
pub fn stats_path(expand: &[VendorStatsExpand], include_archived: bool) -> String {
    let mut q = QueryPath::new(STATS);
    q.push_each("expand[]", expand.iter().map(wire_name))
        .push_opt("includeArchived", include_archived.then_some(true));
    q.finish()
}

/// `vendor stats`.
#[instrument(skip_all)]
pub async fn stats(
    client: &DrataClient,
    config: &Config,
    expand: &[VendorStatsExpand],
    include_archived: bool,
) -> Result<()> {
    debug!(scopes = expand.len(), include_archived, "vendor stats");
    let resp = client.get(&stats_path(expand, include_archived)).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip_all)]
pub async fn handle(
    action: &VendorTypeAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        VendorTypeAction::List { all, list } => {
            debug!("vendor-type list");
            print_list_as(client, config, TYPES, list, Output { all: *all, limit: None }).await
        }
        VendorTypeAction::Create { name, data, example: _ } => {
            let body = build_body(name.as_deref(), data.as_deref())?;
            send(client, config, confirm, "POST", TYPES, Some(body)).await
        }
        VendorTypeAction::Update {
            id,
            name,
            data,
            example: _,
        } => {
            let id = id
                .as_deref()
                .ok_or_else(|| eyre!("`drata vendor-type update` requires <ID> (or use --example)"))?;
            let path = path::build(TYPE, &[&id])?;
            let body = build_body(name.as_deref(), data.as_deref())?;
            send(client, config, confirm, "PUT", &path, Some(body)).await
        }
        VendorTypeAction::Remove { id } => {
            let path = path::build(TYPE, &[id])?;
            send(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

#[cfg(test)]
mod tests;
