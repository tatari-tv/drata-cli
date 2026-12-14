//! `drata register ...` - risk registers.
//!
//! Paths under `/risk-registers`. Required to discover `riskRegisterId` before
//! using the `risk` command. Confirmed camelCase fields from spec:
//! `ownerIds`, `workspaceIds`, `createdAt`.
//!
//! All four verbs (list/get/create/update) plus delete. No multipart operations.

use crate::cli::RegisterAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

pub fn example_if_requested(action: &RegisterAction) -> Option<Result<String>> {
    match action {
        RegisterAction::Create { example: true, .. } => Some(example_skeleton("POST", "/risk-registers")),
        _ => None,
    }
}

fn example_skeleton(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))
}

pub async fn handle(action: &RegisterAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        RegisterAction::List { list: args, .. } => print_list(client, config, &list_path(action), args).await,
        RegisterAction::Get { register_id } => get(client, config, register_id).await,
        RegisterAction::Create {
            name,
            description,
            clear_description,
            owner_ids,
            workspace_ids,
            data,
            example: _,
        } => {
            let flags = register_flags(
                name.as_deref(),
                description.as_deref(),
                *clear_description,
                owner_ids,
                workspace_ids,
            );
            create(client, config, confirm, flags, data.as_deref()).await
        }
        RegisterAction::Update {
            register_id,
            name,
            description,
            clear_description,
            owner_ids,
            workspace_ids,
            data,
        } => {
            let flags = register_flags(
                name.as_deref(),
                description.as_deref(),
                *clear_description,
                owner_ids,
                workspace_ids,
            );
            update(client, config, confirm, register_id, flags, data.as_deref()).await
        }
        RegisterAction::Remove { register_id } => remove(client, config, confirm, register_id).await,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

/// The `register list` path with every given filter; `/risk-registers` for
/// any other verb. Pure.
pub fn list_path(action: &RegisterAction) -> String {
    let mut q = QueryPath::new("/risk-registers");
    if let RegisterAction::List {
        name,
        owner_id,
        workspace_id,
        expand,
        ..
    } = action
    {
        q.push_opt("name", name.as_deref())
            .push_each("ownerIds[]", owner_id)
            .push_each("workspaceIds[]", workspace_id)
            .push_each("expand[]", expand.iter().map(wire_name));
    }
    q.finish()
}

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, register_id: &str) -> Result<()> {
    debug!(register_id, "register get");
    let resp = client
        .get(&path::build("/risk-registers/{riskRegisterId}", &[&register_id])?)
        .await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

/// The register flags the user gave, as body keys. `None` omits an id list;
/// `Some([])` (the flag with no values) sends an empty array. Pure.
fn register_flags(
    name: Option<&str>,
    description: Option<&str>,
    clear_description: bool,
    owner_ids: &Option<Vec<u64>>,
    workspace_ids: &Option<Vec<u64>>,
) -> Flags {
    let mut flags = Flags::new();
    flags
        .set_opt("name", name)
        .set_opt("description", description)
        .set_if("description", clear_description, Value::Null)
        .set_opt("ownerIds", owner_ids.clone())
        .set_opt("workspaceIds", workspace_ids.clone());
    flags
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    client.require_writes("POST", "/risk-registers")?;
    debug!("register create");
    // Spec requires name.
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "name", "--name")?;
    if !confirm("POST", "/risk-registers")? {
        bail!("aborted");
    }
    let result = client.post("/risk-registers", body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    register_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(register_id, "register update");
    let path = path::build("/risk-registers/{riskRegisterId}", &[&register_id])?;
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
async fn remove(client: &DrataClient, config: &Config, confirm: &ConfirmFn, register_id: &str) -> Result<()> {
    debug!(register_id, "register remove");
    let path = path::build("/risk-registers/{riskRegisterId}", &[&register_id])?;
    client.require_writes("DELETE", &path)?;
    if !confirm("DELETE", &path)? {
        bail!("aborted");
    }
    let result = client.delete(&path, None).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
