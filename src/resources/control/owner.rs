//! `drata control owner list | add | set | remove`.
//!
//! | Command | Method | Path | Body |
//! |---------|--------|------|------|
//! | `list` | GET | `/workspaces/{w}/controls/{c}/owners` | none |
//! | `add` | POST | `.../owners` | `ownerId` |
//! | `set` | PUT | `.../owners` | `ownerUserIds`, the whole owner list |
//! | `remove` | DELETE | `.../owners/{ownerId}` | none |

use super::{skeleton, write};
use crate::cli::ControlOwnerAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::path;
use crate::query::QueryPath;
use crate::resources::list::{Output, print_list_as};
use eyre::{Result, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const OWNERS: &str = "/workspaces/{workspaceId}/controls/{controlId}/owners";
const OWNER: &str = "/workspaces/{workspaceId}/controls/{controlId}/owners/{ownerId}";

/// The `--example` skeleton of `add` or `set`, `None` otherwise.
pub fn example_if_requested(action: &ControlOwnerAction) -> Option<Result<String>> {
    match action {
        ControlOwnerAction::Add { example: true, .. } => Some(skeleton("POST", OWNERS)),
        ControlOwnerAction::Set { example: true, .. } => Some(skeleton("PUT", OWNERS)),
        _ => None,
    }
}

/// The `add` body: `--data` merged with the positional owner ID. Pure.
pub fn build_add(owner_id: Option<u64>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("ownerId", owner_id);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "ownerId", "<OWNER_ID>")?;
    Ok(body)
}

/// The `set` body: `--data` merged with `--owner-user-id`. Pure.
pub fn build_set(owner_user_ids: &[u64], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !owner_user_ids.is_empty() {
        flags.set("ownerUserIds", owner_user_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "ownerUserIds", "--owner-user-id")?;
    Ok(body)
}

/// `GET .../owners` with its filters. Pure past path building.
pub fn list_path(
    workspace_id: &str,
    control_id: &str,
    framework_slug: Option<&str>,
    include_user_ids: &[u64],
    exclude_user_ids: &[u64],
) -> Result<String> {
    let mut q = QueryPath::new(path::build(OWNERS, &[&workspace_id, &control_id])?);
    q.push_opt("frameworkSlug", framework_slug)
        .push_each("includeUserIds[]", include_user_ids)
        .push_each("excludeUserIds", exclude_user_ids);
    Ok(q.finish())
}

#[instrument(skip_all)]
pub async fn handle(
    action: &ControlOwnerAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        ControlOwnerAction::List {
            workspace_id,
            control_id,
            all,
            framework_slug,
            include_user_id,
            exclude_user_id,
            list,
        } => {
            debug!(workspace_id, control_id, "control owner list");
            let path = list_path(
                workspace_id,
                control_id,
                framework_slug.as_deref(),
                include_user_id,
                exclude_user_id,
            )?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        ControlOwnerAction::Add {
            workspace_id,
            control_id,
            owner_id,
            data,
            example: _,
        } => {
            let (workspace_id, control_id) = both(workspace_id, control_id, "add")?;
            let path = path::build(OWNERS, &[&workspace_id, &control_id])?;
            let body = build_add(*owner_id, data.as_deref())?;
            write(client, config, confirm, "POST", &path, Some(body)).await
        }
        ControlOwnerAction::Set {
            workspace_id,
            control_id,
            owner_user_id,
            data,
            example: _,
        } => {
            let (workspace_id, control_id) = both(workspace_id, control_id, "set")?;
            let path = path::build(OWNERS, &[&workspace_id, &control_id])?;
            let body = build_set(owner_user_id, data.as_deref())?;
            write(client, config, confirm, "PUT", &path, Some(body)).await
        }
        ControlOwnerAction::Remove {
            workspace_id,
            control_id,
            owner_id,
        } => {
            let path = path::build(OWNER, &[workspace_id, control_id, owner_id])?;
            write(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

/// The two ids clap leaves optional so `--example` can stand alone.
fn both<'a>(
    workspace_id: &'a Option<String>,
    control_id: &'a Option<String>,
    verb: &str,
) -> Result<(&'a str, &'a str)> {
    match (workspace_id.as_deref(), control_id.as_deref()) {
        (Some(w), Some(c)) => Ok((w, c)),
        _ => Err(eyre!("`control owner {verb}` requires <WORKSPACE_ID> and <CONTROL_ID>")),
    }
}
