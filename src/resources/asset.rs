//! `drata asset ...` - assets (CRUD).
//!
//! Paths: `/assets` (list/create), `/assets/{assetId}` (get/update/delete).
//! Confirmed camelCase from spec: `assetType`, `assetProvider`, `removedAt`,
//! `assetClassTypes`, `externalId`, `ownerId`.
//! Every scalar body field has a flag; `customFields` (an array of objects)
//! goes in `--data`.

use crate::cli::{AssetAction, AssetClassType, AssetExpand, AssetType, ListArgs};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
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
            asset_class_type,
            asset_type,
            asset_provider,
            user_id,
            employment_status,
            expand,
            list: list_args,
        } => {
            let mut q = QueryPath::new("/assets");
            q.push_opt("assetClassType", asset_class_type.as_ref().map(wire_name))
                .push_opt("assetType", asset_type.as_ref().map(wire_name))
                .push_opt("assetProvider", asset_provider.as_ref().map(wire_name))
                .push_opt("userId", *user_id)
                .push_opt("employmentStatus", employment_status.as_ref().map(wire_name))
                .push_each("expand[]", expand.iter().map(wire_name));
            list(client, config, *all, *limit, &q.finish(), list_args).await
        }
        AssetAction::Get { asset_id, expand } => get(client, config, asset_id, expand).await,
        AssetAction::Create {
            name,
            description,
            asset_type,
            asset_class_types,
            owner_id,
            notes,
            associated_id,
            external_id,
            external_owner_id,
            removed_at,
            data,
            example: _,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt("description", description.as_deref())
                .set_opt("assetType", asset_type.as_ref().map(asset_type_str))
                .set_opt("ownerId", *owner_id)
                .set_opt("notes", notes.as_deref())
                .set_opt("associatedId", associated_id.as_deref())
                .set_opt("externalId", external_id.as_deref())
                .set_opt("externalOwnerId", external_owner_id.as_deref())
                .set_opt("removedAt", removed_at.as_deref());
            set_class_types(&mut flags, asset_class_types);
            create(client, config, confirm, flags, data.as_deref()).await
        }
        AssetAction::Update {
            asset_id,
            name,
            description,
            asset_type,
            asset_class_types,
            owner_id,
            notes,
            data,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt("description", description.as_deref())
                .set_opt("notes", notes.as_deref())
                .set_opt("assetType", asset_type.as_ref().map(asset_type_str))
                .set_opt("ownerId", *owner_id);
            set_class_types(&mut flags, asset_class_types);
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
    path: &str,
    list: &ListArgs,
) -> Result<()> {
    debug!(all, ?limit, path, "asset list");
    let output = Output {
        all,
        limit: limit.map(|n| n as usize),
    };
    print_list_as(client, config, path, list, output).await
}

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, asset_id: &str, expand: &[AssetExpand]) -> Result<()> {
    debug!(asset_id, expand_len = expand.len(), "asset get");
    let mut q = QueryPath::new(path::build("/assets/{assetId}", &[&asset_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let resp = client.get(&q.finish()).await?;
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

/// `assetClassTypes` when any class type was given.
fn set_class_types(flags: &mut Flags, class_types: &[AssetClassType]) {
    if !class_types.is_empty() {
        let values: Vec<&str> = class_types.iter().map(asset_class_type_str).collect();
        flags.set("assetClassTypes", values);
    }
}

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
