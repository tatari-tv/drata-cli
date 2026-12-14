//! `drata group list`: `GET /groups`, the account's personnel groups. The
//! resolved `id` feeds `personnel search --group-id` and `personnel group add`.

use crate::cli::GroupAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::query::QueryPath;
use crate::resources::list::print_list;
use eyre::{Result, bail};
use tracing::instrument;

/// The spec's `maxLength` on `q`.
const MAX_NAME: usize = 191;

/// `GET /groups` with the name-substring filter `q`. Pure.
pub fn list_path(name: Option<&str>) -> Result<String> {
    if name.is_some_and(|n| n.chars().count() > MAX_NAME) {
        bail!("--name takes at most {MAX_NAME} characters");
    }
    let mut q = QueryPath::new("/groups");
    q.push_opt("q", name);
    Ok(q.finish())
}

#[instrument(skip_all)]
pub async fn handle(action: &GroupAction, client: &DrataClient, config: &Config) -> Result<()> {
    match action {
        GroupAction::List { name, list } => print_list(client, config, &list_path(name.as_deref())?, list).await,
    }
}

#[cfg(test)]
mod tests;
