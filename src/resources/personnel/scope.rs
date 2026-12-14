//! `drata personnel group ...`: a workspace's personnel scope (beta).
//!
//! | Verb | Method | Path |
//! |------|--------|------|
//! | `list` | GET | `/workspaces/{w}/scoped-personnel-groups` |
//! | `counts` | GET | `/workspaces/{w}/scoped-personnel-counts` |
//! | `add` | POST | `/workspaces/{w}/scoped-personnel-groups` |
//! | `replace` | PUT | `/workspaces/{w}/scoped-personnel-groups` |
//! | `remove` | DELETE | `/workspaces/{w}/scoped-personnel-groups/{groupId}` |

use crate::cli::PersonnelGroupAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::resources::list::print_uncounted_list;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

/// `/workspaces/{w}/scoped-personnel-groups`. Pure.
pub fn groups_path(workspace_id: &str) -> Result<String> {
    path::build("/workspaces/{workspaceId}/scoped-personnel-groups", &[&workspace_id])
}

/// `/workspaces/{w}/scoped-personnel-counts`. Pure.
pub fn counts_path(workspace_id: &str) -> Result<String> {
    path::build("/workspaces/{workspaceId}/scoped-personnel-counts", &[&workspace_id])
}

/// `/workspaces/{w}/scoped-personnel-groups/{groupId}`. Pure.
pub fn group_path(workspace_id: &str, group_id: u64) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/scoped-personnel-groups/{groupId}",
        &[&workspace_id, &group_id],
    )
}

/// `POST` body: `--data` merged with the one group to add.
pub fn add_body(group_id: Option<u64>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("groupId", group_id);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "groupId", "<GROUP_ID>")?;
    Ok(body)
}

/// `PUT` body: `--data` merged with the full set the scope holds afterwards
/// (`--clear`: none).
pub fn replace_body(group_ids: &[u64], clear: bool, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !group_ids.is_empty() || clear {
        flags.set("groupIds", group_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    if !body.get("groupIds").is_some_and(Value::is_array) {
        bail!("requires --group-id or --clear (or `groupIds` in --data)");
    }
    Ok(body)
}

/// What the confirm prompt says about a `PUT` body: the server removes every
/// group the body omits, so the prompt names that. Pure.
pub fn replace_prompt(path: &str, body: &Value) -> String {
    let ids: Vec<String> = body
        .get("groupIds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|id| id.to_string())
        .collect();
    let listed = if ids.is_empty() {
        "no groups, so the scope is cleared".to_string()
    } else {
        format!("exactly groups {}", ids.join(", "))
    };
    format!("{path} (replaces the whole scope with {listed}; groups not listed are removed)")
}

#[instrument(skip_all)]
pub async fn handle(
    action: &PersonnelGroupAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    use PersonnelGroupAction as G;
    match action {
        G::List { workspace_id, list } => {
            print_uncounted_list(client, config, &groups_path(workspace_id)?, list).await?;
        }
        G::Counts { workspace_id } => {
            print_value(&client.get(&counts_path(workspace_id)?).await?, &config.output_format);
        }
        G::Add {
            workspace_id,
            group_id,
            data,
        } => {
            let path = groups_path(workspace_id)?;
            debug!(path, ?group_id, "personnel group add");
            client.require_writes("POST", &path)?;
            let body = add_body(*group_id, data.as_deref())?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let result = client.post(&path, body).await?;
            print_value(&result, &config.output_format);
        }
        G::Replace {
            workspace_id,
            group_id,
            clear,
            data,
        } => {
            let path = groups_path(workspace_id)?;
            debug!(path, groups = group_id.len(), "personnel group replace");
            client.require_writes("PUT", &path)?;
            let body = replace_body(group_id, *clear, data.as_deref())?;
            if !confirm("PUT", &replace_prompt(&path, &body))? {
                bail!("aborted");
            }
            let result = client.put(&path, body).await?;
            print_value(&result, &config.output_format);
        }
        G::Remove { workspace_id, group_id } => {
            let path = group_path(workspace_id, *group_id)?;
            debug!(path, "personnel group remove");
            client.require_writes("DELETE", &path)?;
            if !confirm("DELETE", &path)? {
                bail!("aborted");
            }
            let result = client.delete(&path, None).await?;
            print_value(&result, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
