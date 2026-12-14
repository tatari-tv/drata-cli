//! `drata custom-connection ...`: the connections themselves, plus the
//! resource attribute read. HRIS identities, devices, data records and
//! upload sessions are child modules.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/custom-connections` |
//! | `get` | GET | `/custom-connections/{connectionId}` |
//! | `create` | POST | `/custom-connections` |
//! | `update` | PUT | `/custom-connections/{connectionId}` |
//! | `remove` | DELETE | `/custom-connections/{connectionId}` |
//! | `hris-identity ...` | | `hris.rs` |
//! | `device ...` | | `device.rs` |
//! | `record ...` | | `record.rs` |
//! | `session ...` | | `session.rs` |
//! | `resource-attribute` | GET | `/workspaces/{w}/custom-connections/{c}/resources/{r}/attributes` |

pub mod device;
pub mod hris;
pub mod record;
pub mod session;

use crate::backend::Backend;
use crate::cli::{CustomConnectionAction, CustomConnectionExpand, CustomConnectionProviderType};
use crate::client::DrataClient;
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

const COLLECTION: &str = "/custom-connections";
const ITEM: &str = "/custom-connections/{connectionId}";

/// `/workspaces/{w}/custom-connections/{c}/resources/{r}/attributes`, each id
/// one encoded segment: `connection_id` and `resource_id` may be
/// `name:<clientAlias or resource name>`, and a name can hold a space or slash.
pub fn attributes_path(workspace_id: &str, connection_id: &str, resource_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/custom-connections/{connectionId}/resources/{resourceId}/attributes",
        &[&workspace_id, &connection_id, &resource_id],
    )
}

/// `/custom-connections/{connectionId}`, the id a positive integer.
pub fn item_path(connection_id: &str) -> Result<String> {
    path::build(ITEM, &[&connection_id])
}

/// `GET /custom-connections` with its filters and `expand[]`. Pure.
pub fn list_path(name: Option<&str>, workspace_id: Option<u64>, expand: &[CustomConnectionExpand]) -> String {
    let mut q = QueryPath::new(COLLECTION);
    q.push_opt("name", name)
        .push_opt("workspaceId", workspace_id)
        .push_each("expand[]", expand.iter().map(wire_name));
    q.finish()
}

/// `GET /custom-connections/{connectionId}` with `expand[]`.
pub fn get_path(connection_id: &str, expand: &[CustomConnectionExpand]) -> Result<String> {
    let mut q = QueryPath::new(item_path(connection_id)?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// The flags `create` was given.
#[derive(Debug, Default)]
pub struct CreateFlags<'a> {
    pub name: Option<&'a str>,
    pub provider_types: &'a [CustomConnectionProviderType],
    pub description: Option<&'a str>,
    pub clear_description: bool,
    pub display_name_key: Option<&'a str>,
    pub workspace_ids: &'a [u64],
}

/// The `create` body: `--data` merged with the given flags; `name` and
/// `providerTypes` required. Which of `schema`, `sampleData`,
/// `displayNameKey` and `workspaceIds` a provider type needs is the server's
/// rule. Pure.
pub fn build_create(f: &CreateFlags, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("name", f.name)
        .set_opt("description", f.description)
        .set_if("description", f.clear_description, Value::Null);
    if !f.provider_types.is_empty() {
        flags.set(
            "providerTypes",
            f.provider_types.iter().map(wire_name).collect::<Vec<_>>(),
        );
    }
    flags.set_opt("displayNameKey", f.display_name_key);
    if !f.workspace_ids.is_empty() {
        flags.set("workspaceIds", f.workspace_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "name", "--name")?;
    data::require(&body, "providerTypes", "--provider-type")?;
    Ok(body)
}

/// The `update` body: `--data` merged with the given flags; at least one
/// field. Pure.
pub fn build_update(
    client_alias: Option<&str>,
    clear_client_alias: bool,
    description: Option<&str>,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("clientAlias", client_alias)
        .set_if("clientAlias", clear_client_alias, Value::Null)
        .set_opt("description", description);
    let body = data::merge(data, DataSource::Any, flags)?;
    if !body.is_object() {
        bail!("--data must be a JSON object");
    }
    data::require_any(&body, "--client-alias, --clear-client-alias or --description")?;
    Ok(body)
}

/// The `--example` skeleton of `method path`'s JSON request body.
fn example(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(Backend::Drata, method, path)?
        .ok_or_else(|| eyre!("operation `{method} {path}` has no JSON request body"))
}

/// The `--example` skeleton of a body verb, `None` otherwise.
pub fn example_if_requested(action: &CustomConnectionAction) -> Option<Result<String>> {
    match action {
        CustomConnectionAction::Create { example: true, .. } => Some(example("POST", COLLECTION)),
        CustomConnectionAction::Update { example: true, .. } => Some(example("PUT", ITEM)),
        CustomConnectionAction::HrisIdentity { action } => hris::example_if_requested(action),
        CustomConnectionAction::Device { action } => device::example_if_requested(action),
        CustomConnectionAction::Record { action } => record::example_if_requested(action),
        CustomConnectionAction::Session { action } => session::example_if_requested(action),
        _ => None,
    }
}

/// `require_writes`, then `confirm`, then the request, then print the body (an
/// empty 2xx prints `null`). The caller has built and checked the body.
#[instrument(skip(client, config, confirm, body))]
async fn send(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<()> {
    debug!(method, path, "custom-connection write");
    client.require_writes(method, path)?;
    if !confirm(method, path)? {
        bail!("aborted");
    }
    let result = match (method, body) {
        ("POST", Some(b)) => client.post(path, b).await?,
        ("PUT", Some(b)) => client.put(path, b).await?,
        ("DELETE", None) => client.delete(path, None).await?,
        (m, _) => bail!("internal: unsupported write {m}"),
    };
    print_value(&result, &config.output_format);
    Ok(())
}

/// `<connection_id>`, which clap leaves optional only so `--example` parses alone.
fn required<'a>(id: &'a Option<String>, verb: &str) -> Result<&'a str> {
    id.as_deref()
        .ok_or_else(|| eyre!("`drata custom-connection {verb}` requires <CONNECTION_ID> (or use --example)"))
}

#[instrument(skip_all)]
pub async fn handle(
    action: &CustomConnectionAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        CustomConnectionAction::List {
            name,
            workspace_id,
            expand,
            all,
            list,
        } => {
            let path = list_path(name.as_deref(), *workspace_id, expand);
            debug!(path, "custom-connection list");
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        CustomConnectionAction::Get { connection_id, expand } => {
            let path = get_path(connection_id, expand)?;
            debug!(path, "custom-connection get");
            print_value(&client.get(&path).await?, &config.output_format);
            Ok(())
        }
        CustomConnectionAction::Create {
            name,
            provider_type,
            description,
            clear_description,
            display_name_key,
            workspace_id,
            data,
            example: _,
        } => {
            client.require_writes("POST", COLLECTION)?;
            let flags = CreateFlags {
                name: name.as_deref(),
                provider_types: provider_type,
                description: description.as_deref(),
                clear_description: *clear_description,
                display_name_key: display_name_key.as_deref(),
                workspace_ids: workspace_id,
            };
            let body = build_create(&flags, data.as_deref())?;
            send(client, config, confirm, "POST", COLLECTION, Some(body)).await
        }
        CustomConnectionAction::Update {
            connection_id,
            client_alias,
            clear_client_alias,
            description,
            data,
            example: _,
        } => {
            let path = item_path(required(connection_id, "update")?)?;
            client.require_writes("PUT", &path)?;
            let body = build_update(
                client_alias.as_deref(),
                *clear_client_alias,
                description.as_deref(),
                data.as_deref(),
            )?;
            send(client, config, confirm, "PUT", &path, Some(body)).await
        }
        CustomConnectionAction::Remove { connection_id } => {
            let path = item_path(connection_id)?;
            send(client, config, confirm, "DELETE", &path, None).await
        }
        CustomConnectionAction::HrisIdentity { action } => hris::handle(action, client, config, confirm).await,
        CustomConnectionAction::Device { action } => device::handle(action, client, config, confirm).await,
        CustomConnectionAction::Record { action } => record::handle(action, client, config, confirm).await,
        CustomConnectionAction::Session { action } => session::handle(action, client, config, confirm).await,
        CustomConnectionAction::ResourceAttribute {
            workspace_id,
            connection_id,
            resource_id,
        } => {
            let path = attributes_path(workspace_id, connection_id, resource_id)?;
            debug!(path, "custom-connection resource-attribute");
            print_value(&client.get(&path).await?, &config.output_format);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
