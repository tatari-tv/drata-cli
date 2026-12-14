//! `drata user ...` - users, roles, and the policies assigned to a user.
//!
//! Reads: GET /users, GET /users/{userId}, GET /roles, GET /roles/{roleId},
//! GET /roles/{roleId}/users. `user assigned-policy` (`user/policy.rs`) lists a
//! user's assigned policies and acknowledges them on the user's behalf, the one
//! write under `user`: guarded, confirmed, one POST per policy. Users and roles
//! themselves have no create, update or delete in the API.
//! Confirmed camelCase fields from spec: `firstName`, `lastName`, `jobTitle`,
//! `createdAt`, `drataTermsAgreedAt`.

pub mod policy;

use crate::cli::{UserAction, UserFilters};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::document;
use crate::resources::list::{Output, print_list, print_list_as};
use eyre::Result;
use tracing::{debug, instrument};

/// `base` with the shared user filters appended. Pure.
pub fn filtered(base: impl Into<String>, filters: &UserFilters) -> String {
    let mut q = QueryPath::new(base);
    q.push_opt("firstName", filters.first_name.as_deref())
        .push_opt("lastName", filters.last_name.as_deref())
        .push_each("expand[]", filters.expand.iter().map(wire_name));
    q.finish()
}

/// `base` with `expand[]` once per value. Pure.
fn expanded<E: clap::ValueEnum>(base: impl Into<String>, expand: &[E]) -> String {
    let mut q = QueryPath::new(base);
    q.push_each("expand[]", expand.iter().map(wire_name));
    q.finish()
}

/// `--example` for the one user verb with a JSON body.
pub fn example_if_requested(action: &UserAction) -> Option<Result<String>> {
    match action {
        UserAction::AssignedPolicy { action } => policy::example_if_requested(action),
        UserAction::Document { action } => document::user_example_if_requested(action),
        _ => None,
    }
}

pub async fn handle(action: &UserAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        UserAction::AssignedPolicy { action } => policy::handle(action, client, config, confirm).await,
        UserAction::Document { action } => document::user(action, client, config, confirm).await,
        UserAction::List {
            all,
            filters,
            list: list_args,
        } => {
            debug!(all, "user list");
            let path = filtered("/users", filters);
            print_list_as(client, config, &path, list_args, Output { all: *all, limit: None }).await
        }
        UserAction::Get { user_id, expand } => {
            let path = expanded(path::build("/users/{userId}", &[&user_id])?, expand);
            get(client, config, &path).await
        }
        UserAction::Roles { expand, list } => {
            debug!("user roles list");
            print_list(client, config, &expanded("/roles", expand), list).await
        }
        UserAction::Role { role_id, expand } => {
            let path = expanded(path::build("/roles/{roleId}", &[&role_id])?, expand);
            get(client, config, &path).await
        }
        UserAction::RoleUsers {
            role_id,
            all,
            filters,
            list,
        } => {
            debug!(role_id, all, "user role-users list");
            let path = filtered(path::build("/roles/{roleId}/users", &[&role_id])?, filters);
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, path: &str) -> Result<()> {
    debug!(path, "user/role get");
    let resp = client.get(path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
