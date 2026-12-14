//! `drata user ...` - users and roles (read-only).
//!
//! Covers GET /users, GET /users/{userId}, GET /roles, GET /roles/{roleId},
//! GET /roles/{roleId}/users. All read-only; no create/update/delete curated here.
//! Confirmed camelCase fields from spec: `firstName`, `lastName`, `jobTitle`,
//! `createdAt`, `drataTermsAgreedAt`.

use crate::cli::UserAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::output::print_value;
use crate::path;
use crate::resources::list::{Output, print_list, print_list_as};
use eyre::Result;
use tracing::{debug, instrument};

pub async fn handle(action: &UserAction, client: &DrataClient, config: &Config) -> Result<()> {
    match action {
        UserAction::List { all, list: list_args } => {
            debug!(all, "user list");
            print_list_as(client, config, "/users", list_args, Output { all: *all, limit: None }).await
        }
        UserAction::Get { user_id } => get(client, config, user_id).await,
        UserAction::Roles { list } => {
            debug!("user roles list");
            print_list(client, config, "/roles", list).await
        }
        UserAction::Role { role_id } => role(client, config, role_id).await,
        UserAction::RoleUsers { role_id, all, list } => {
            debug!(role_id, all, "user role-users list");
            let path = path::build("/roles/{roleId}/users", &[&role_id])?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, user_id: &str) -> Result<()> {
    debug!(user_id, "user get");
    let resp = client.get(&path::build("/users/{userId}", &[&user_id])?).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config))]
async fn role(client: &DrataClient, config: &Config, role_id: &str) -> Result<()> {
    debug!(role_id, "user role get");
    let resp = client.get(&path::build("/roles/{roleId}", &[&role_id])?).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
