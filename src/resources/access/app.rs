//! `drata access-review app ...`: Access Review Applications and the user set
//! loaded into each. `users set` replaces the whole set; its confirm prompt
//! says users left out are removed.

use super::{example, merged, require};
use crate::cli::{AccessReviewAppAction, AccessReviewAppUsersAction, ReviewUser, RoleGrant, review_users, role_grants};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data;
use crate::output::print_value;
use crate::path;
use crate::resources::list::print_list;
use eyre::{Result, bail};
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use tracing::{debug, instrument};

const COLLECTION: &str = "/access-review-applications";
const ITEM_TEMPLATE: &str = "/access-review-applications/{applicationId}";
const USERS_TEMPLATE: &str = "/access-review-applications/{applicationId}/users";

/// `/access-review-applications/{a}`. Pure.
pub fn item_path(application_id: u64) -> Result<String> {
    path::build(ITEM_TEMPLATE, &[&application_id])
}

/// `/access-review-applications/{a}/users`. Pure.
pub fn users_path(application_id: u64) -> Result<String> {
    path::build(USERS_TEMPLATE, &[&application_id])
}

/// The `create` body: `--data` merged with the given flags. `name` and
/// `reviewersIds` are spec-required; `websiteUrl` is sent when given.
pub fn build_create_body(
    name: Option<&str>,
    website_url: Option<&str>,
    reviewer_ids: &[u64],
    data: Option<&str>,
) -> Result<Value> {
    let mut body = Map::new();
    if let Some(name) = name {
        body.insert("name".to_string(), json!(name));
    }
    if let Some(url) = website_url {
        body.insert("websiteUrl".to_string(), json!(url));
    }
    if !reviewer_ids.is_empty() {
        body.insert("reviewersIds".to_string(), json!(reviewer_ids));
    }
    let body = merged(data, Value::Object(body))?;
    data::require(&body, "name", "--name")?;
    data::require(&body, "reviewersIds", "--reviewer-id")?;
    Ok(body)
}

/// The `update` body: `--data` merged with the given flags, a partial update.
/// `--clear-website-url` sends `null` (the spec's documented clear). An update
/// that changes nothing is rejected before the confirm.
pub fn build_update_body(
    name: Option<&str>,
    website_url: Option<&str>,
    clear_website_url: bool,
    reviewer_ids: &[u64],
    data: Option<&str>,
) -> Result<Value> {
    let mut body = Map::new();
    if let Some(name) = name {
        body.insert("name".to_string(), json!(name));
    }
    match (website_url, clear_website_url) {
        (Some(url), _) => {
            body.insert("websiteUrl".to_string(), json!(url));
        }
        (None, true) => {
            body.insert("websiteUrl".to_string(), Value::Null);
        }
        (None, false) => {}
    }
    if !reviewer_ids.is_empty() {
        body.insert("reviewersIds".to_string(), json!(reviewer_ids));
    }
    let body = merged(data, Value::Object(body))?;
    data::require_any(&body, "--name, --website-url, --clear-website-url or --reviewer-id")?;
    Ok(body)
}

/// The `users set` body: `identities`, one entry per `--user` and nothing
/// else, each with the `--role` values naming its identity id, in the order
/// given. `roles` is sent only when a user has one (the spec: "Omit for an
/// empty list"). Rejected before the confirm: two users with one identity id
/// (the spec makes it unique within the application), a role for an identity
/// id no `--user` names, and the same role given twice to one user. `--data`
/// is the starting body; `identities` from `--user` overwrites its key, and is
/// required in the merged body.
pub fn build_users_body(users: &[ReviewUser], roles: &[RoleGrant], data: Option<&str>) -> Result<Value> {
    let mut seen = HashSet::new();
    for user in users {
        if !seen.insert(user.identity_id.as_str()) {
            bail!("identity id `{}` is given twice in --user", user.identity_id);
        }
    }
    let mut granted = HashSet::new();
    for grant in roles {
        if !seen.contains(grant.identity_id.as_str()) {
            bail!(
                "--role `{}:{}` names identity id `{}`, which no --user gives",
                grant.identity_id,
                grant.role,
                grant.identity_id
            );
        }
        if !granted.insert((grant.identity_id.as_str(), grant.role.as_str())) {
            bail!("--role `{}:{}` is given twice", grant.identity_id, grant.role);
        }
    }
    let identities: Vec<Value> = users
        .iter()
        .map(|user| {
            let mut identity = Map::new();
            identity.insert("identityId".to_string(), json!(user.identity_id));
            identity.insert("username".to_string(), json!(user.username));
            identity.insert("email".to_string(), json!(user.email));
            let user_roles: Vec<&str> = roles
                .iter()
                .filter(|g| g.identity_id == user.identity_id)
                .map(|g| g.role.as_str())
                .collect();
            if !user_roles.is_empty() {
                identity.insert("roles".to_string(), json!(user_roles));
            }
            Value::Object(identity)
        })
        .collect();
    let built = if identities.is_empty() {
        json!({})
    } else {
        json!({ "identities": identities })
    };
    let body = merged(data, built)?;
    data::require(&body, "identities", "--user")?;
    Ok(body)
}

/// What the confirm prompt says for `users set`: the list is the complete set,
/// and everyone not in it is removed. The count comes from the body about to
/// be sent, so `--data` gets it too. Pure.
pub fn users_set_prompt(path: &str, body: &Value) -> String {
    let count = match body.get("identities").and_then(Value::as_array) {
        Some(identities) => format!("{} users", identities.len()),
        None => "the --data body".to_string(),
    };
    format!(
        "{path} (replaces the application's full user list with {count}; \
         users omitted from it are removed from the application and its open review)"
    )
}

/// What the confirm prompt says for `remove`. Pure.
pub fn remove_prompt(path: &str) -> String {
    format!("{path} (deletes the application and removes it from every review period it has not completed in)")
}

pub fn example_if_requested(action: &AccessReviewAppAction) -> Option<Result<String>> {
    match action {
        AccessReviewAppAction::Create { example: true, .. } => Some(example("POST", COLLECTION)),
        AccessReviewAppAction::Update { example: true, .. } => Some(example("PUT", ITEM_TEMPLATE)),
        AccessReviewAppAction::Users {
            action: AccessReviewAppUsersAction::Set { example: true, .. },
        } => Some(example("PUT", USERS_TEMPLATE)),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle(
    action: &AccessReviewAppAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        AccessReviewAppAction::List { list } => {
            debug!(path = COLLECTION, "access-review app list");
            print_list(client, config, COLLECTION, list).await?;
        }
        AccessReviewAppAction::Get { application_id } => {
            let path = item_path(*application_id)?;
            debug!(path, "access-review app get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        AccessReviewAppAction::Create {
            name,
            website_url,
            reviewer_ids,
            data,
            example: _,
        } => {
            client.require_writes("POST", COLLECTION)?;
            let body = build_create_body(name.as_deref(), website_url.as_deref(), reviewer_ids, data.as_deref())?;
            debug!(path = COLLECTION, "access-review app create");
            if !confirm("POST", COLLECTION)? {
                bail!("aborted");
            }
            print_value(&client.post(COLLECTION, body).await?, &config.output_format);
        }
        AccessReviewAppAction::Update {
            application_id,
            name,
            website_url,
            clear_website_url,
            reviewer_ids,
            data,
            example: _,
        } => {
            let path = item_path(require(*application_id, "<application_id>", "app update")?)?;
            debug!(path, "access-review app update");
            client.require_writes("PUT", &path)?;
            let body = build_update_body(
                name.as_deref(),
                website_url.as_deref(),
                *clear_website_url,
                reviewer_ids,
                data.as_deref(),
            )?;
            if !confirm("PUT", &path)? {
                bail!("aborted");
            }
            print_value(&client.put(&path, body).await?, &config.output_format);
        }
        AccessReviewAppAction::Remove { application_id } => {
            let path = item_path(*application_id)?;
            debug!(path, "access-review app remove");
            client.require_writes("DELETE", &path)?;
            if !confirm("DELETE", &remove_prompt(&path))? {
                bail!("aborted");
            }
            print_value(&client.delete(&path, None).await?, &config.output_format);
        }
        AccessReviewAppAction::Users { action } => handle_users(action, client, config, confirm).await?,
    }
    Ok(())
}

async fn handle_users(
    action: &AccessReviewAppUsersAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        AccessReviewAppUsersAction::List { application_id, list } => {
            let path = users_path(*application_id)?;
            debug!(path, "access-review app users list");
            print_list(client, config, &path, list).await?;
        }
        AccessReviewAppUsersAction::Set {
            application_id,
            users,
            roles,
            data,
            example: _,
        } => {
            let path = users_path(require(*application_id, "<application_id>", "app users set")?)?;
            let users = review_users(users).map_err(eyre::Error::msg)?;
            let roles = role_grants(roles).map_err(eyre::Error::msg)?;
            debug!(
                path,
                users = users.len(),
                roles = roles.len(),
                "access-review app users set"
            );
            client.require_writes("PUT", &path)?;
            let body = build_users_body(&users, &roles, data.as_deref())?;
            if !confirm("PUT", &users_set_prompt(&path, &body))? {
                bail!("aborted");
            }
            print_value(&client.put(&path, body).await?, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
