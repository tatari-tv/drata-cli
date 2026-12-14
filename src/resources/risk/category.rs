//! `drata risk-category list | create | remove-many` and `drata risk-settings get`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `risk-category list` | GET | `/risk-categories` |
//! | `risk-category create` | POST | `/risk-categories` with `{name}` |
//! | `risk-category remove-many` | POST | `/risk-categories/action-delete` with `{ids}` |
//! | `risk-settings get` | GET | `/risk-settings` |
//!
//! `remove-many` is atomic (204, no body), not per item.

use super::{example_skeleton, write};
use crate::UsageError;
use crate::cli::{RiskCategoryAction, RiskCategorySource, RiskSettingsAction};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use eyre::Result;
use serde_json::Value;
use tracing::{debug, instrument};

const CATEGORIES: &str = "/risk-categories";
const CATEGORIES_DELETE: &str = "/risk-categories/action-delete";
const SETTINGS: &str = "/risk-settings";
const MAX_REMOVE_MANY: usize = 300;

/// The `--example` skeleton of `create` or `remove-many`, `None` otherwise.
pub fn example_if_requested(action: &RiskCategoryAction) -> Option<Result<String>> {
    match action {
        RiskCategoryAction::Create { example: true, .. } => Some(example_skeleton("POST", CATEGORIES)),
        RiskCategoryAction::RemoveMany { example: true, .. } => Some(example_skeleton("POST", CATEGORIES_DELETE)),
        _ => None,
    }
}

/// The `create` body: `--data` merged with `--name`, `name` required. Pure.
pub fn build_create(name: Option<&str>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("name", name);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "name", "--name")?;
    Ok(body)
}

/// The `remove-many` body: `--data` merged with `--id`; 1 to 300 ids. A miss is
/// a `UsageError`, exit 2, nothing sent. Pure.
pub fn build_remove_many(ids: &[u64], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !ids.is_empty() {
        flags.set("ids", ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    let usage = |msg: String| eyre::Report::new(UsageError(msg));
    let given = body
        .get("ids")
        .filter(|v| !v.is_null())
        .ok_or_else(|| usage("requires --id (or `ids` in --data)".to_string()))?
        .as_array()
        .ok_or_else(|| usage("`ids` must be an array".to_string()))?;
    if given.is_empty() || given.len() > MAX_REMOVE_MANY {
        return Err(usage(format!(
            "--id takes 1 to {MAX_REMOVE_MANY} categories per call, got {}; send them in batches",
            given.len()
        )));
    }
    if let Some(bad) = given.iter().find(|v| !v.is_u64()) {
        return Err(usage(format!("`ids` holds a value that is not an id: {bad}")));
    }
    Ok(body)
}

/// `GET /risk-categories` with the `source` filter. Pure.
pub fn list_path(source: Option<&RiskCategorySource>) -> String {
    let mut q = QueryPath::new(CATEGORIES);
    q.push_opt("source", source.map(wire_name));
    q.finish()
}

#[instrument(skip_all)]
pub async fn handle(
    action: &RiskCategoryAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        RiskCategoryAction::List { all, source, list } => {
            debug!("risk-category list");
            print_list_as(
                client,
                config,
                &list_path(source.as_ref()),
                list,
                Output { all: *all, limit: None },
            )
            .await
        }
        RiskCategoryAction::Create { name, data, example: _ } => {
            let body = build_create(name.as_deref(), data.as_deref())?;
            write(client, config, confirm, "POST", CATEGORIES, Some(body)).await
        }
        RiskCategoryAction::RemoveMany { ids, data, example: _ } => {
            let body = build_remove_many(ids, data.as_deref())?;
            write(client, config, confirm, "POST", CATEGORIES_DELETE, Some(body)).await
        }
    }
}

#[instrument(skip_all)]
pub async fn settings(action: &RiskSettingsAction, client: &DrataClient, config: &Config) -> Result<()> {
    match action {
        RiskSettingsAction::Get => {
            let resp = client.get(SETTINGS).await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
    }
}
