//! `drata asset ...` - assets (CRUD).
//!
//! Paths: `/assets` (list/create), `/assets/{assetId}` (get/update/delete).
//! Confirmed camelCase from spec: `assetType`, `assetProvider`, `removedAt`,
//! `assetClassTypes`, `externalId`, `ownerId`.
//! Enum field promoted to `clap::ValueEnum`: `assetType` (PHYSICAL/VIRTUAL).
//!
//! Phase 4 adds: `--all` NDJSON streaming, `--expand`, confirm-on-mutation.

use crate::cli::{AssetAction, AssetClassType, AssetType, ListArgs};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::expand::append_expand;
use crate::output::print_value;
use crate::path;
use crate::resources::list::{Output, print_list_as};
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

pub fn example_if_requested(action: &AssetAction) -> Option<Result<String>> {
    match action {
        AssetAction::Create { example: true, .. } => Some(example_skeleton("POST", "/assets")),
        _ => None,
    }
}

fn example_skeleton(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))
}

pub async fn handle(action: &AssetAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        AssetAction::List {
            all,
            limit,
            expand,
            list: list_args,
        } => list(client, config, *all, *limit, expand, list_args).await,
        AssetAction::Get { asset_id, expand } => get(client, config, asset_id, expand).await,
        AssetAction::Create {
            name,
            description,
            asset_type,
            asset_class_types,
            owner_id,
            notes,
            data,
            example: _,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt("description", description.as_deref())
                .set_opt("assetType", asset_type.as_ref().map(asset_type_str))
                .set_opt("ownerId", *owner_id)
                .set_opt("notes", notes.as_deref());
            if !asset_class_types.is_empty() {
                let class_types: Vec<&str> = asset_class_types.iter().map(asset_class_type_str).collect();
                flags.set("assetClassTypes", class_types);
            }
            create(client, config, confirm, flags, data.as_deref()).await
        }
        AssetAction::Update {
            asset_id,
            name,
            description,
            asset_type,
            notes,
            data,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt("description", description.as_deref())
                .set_opt("notes", notes.as_deref())
                .set_opt("assetType", asset_type.as_ref().map(asset_type_str));
            update(client, config, confirm, asset_id, flags, data.as_deref()).await
        }
        AssetAction::Remove { asset_id } => remove(client, config, confirm, asset_id).await,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn list(
    client: &DrataClient,
    config: &Config,
    all: bool,
    limit: Option<u64>,
    expand: &[String],
    list: &ListArgs,
) -> Result<()> {
    debug!(all, ?limit, expand_len = expand.len(), "asset list");
    let output = Output {
        all,
        limit: limit.map(|n| n as usize),
    };
    print_list_as(client, config, &append_expand("/assets", expand), list, output).await
}

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, asset_id: &str, expand: &[String]) -> Result<()> {
    debug!(asset_id, expand_len = expand.len(), "asset get");
    let path = append_expand(&path::build("/assets/{assetId}", &[&asset_id])?, expand);
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    client.require_writes("POST", "/assets")?;
    debug!("asset create");
    // Spec requires name, description, assetType, assetClassTypes, ownerId.
    let body = data::merge(data, DataSource::Any, flags)?;
    for (key, flag) in [
        ("name", "--name"),
        ("description", "--description"),
        ("assetType", "--asset-type"),
        ("ownerId", "--owner-id"),
    ] {
        data::require(&body, key, flag)?;
    }
    if body
        .get("assetClassTypes")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty)
    {
        bail!("`drata asset create` requires at least one --asset-class-types (or `assetClassTypes` in --data)");
    }
    if !confirm("POST", "/assets")? {
        bail!("aborted");
    }
    let result = client.post("/assets", body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    asset_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(asset_id, "asset update");
    let path = path::build("/assets/{assetId}", &[&asset_id])?;
    client.require_writes("PUT", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn remove(client: &DrataClient, config: &Config, confirm: &ConfirmFn, asset_id: &str) -> Result<()> {
    debug!(asset_id, "asset remove");
    let path = path::build("/assets/{assetId}", &[&asset_id])?;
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

fn asset_type_str(at: &AssetType) -> &'static str {
    match at {
        AssetType::Physical => "PHYSICAL",
        AssetType::Virtual => "VIRTUAL",
    }
}

fn asset_class_type_str(t: &AssetClassType) -> &'static str {
    match t {
        AssetClassType::Hardware => "HARDWARE",
        AssetClassType::Policy => "POLICY",
        AssetClassType::Document => "DOCUMENT",
        AssetClassType::Personnel => "PERSONNEL",
        AssetClassType::Software => "SOFTWARE",
        AssetClassType::Code => "CODE",
        AssetClassType::Container => "CONTAINER",
        AssetClassType::Compute => "COMPUTE",
        AssetClassType::Networking => "NETWORKING",
        AssetClassType::Database => "DATABASE",
        AssetClassType::Storage => "STORAGE",
    }
}

#[cfg(test)]
mod tests;
