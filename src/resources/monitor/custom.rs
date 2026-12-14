//! Custom monitoring tests: create, recipe validate and replace, and retest.
//!
//! The handler in `monitor.rs` reads `--recipe`, calls these builders (which
//! merge `--data` with the given flags), confirms, and sends.

use crate::client::ApiError;
use crate::data::{self, DataSource, Flags};
use eyre::{Result, bail};
use reqwest::StatusCode;
use serde_json::Value;

/// The spec's `maxItems` on `connectionIds`.
pub const MAX_CONNECTION_IDS: usize = 300;

/// A `--recipe` value must be a JSON object (`CustomTestRecipePublicV2Dto`).
pub fn check_recipe(recipe: Value) -> Result<Value> {
    if !recipe.is_object() {
        bail!("--recipe must be a JSON object (see --example), got {}", recipe);
    }
    Ok(recipe)
}

/// The merged body's `connectionIds`, at most `MAX_CONNECTION_IDS`.
fn check_connection_ids(body: &Value) -> Result<()> {
    let count = body.get("connectionIds").and_then(Value::as_array).map_or(0, Vec::len);
    if count > MAX_CONNECTION_IDS {
        bail!("--connection-id takes {MAX_CONNECTION_IDS} IDs at most, got {count}");
    }
    Ok(())
}

/// The merged body's `recipe`: present and a JSON object.
fn check_body_recipe(body: &Value) -> Result<()> {
    match body.get("recipe") {
        Some(recipe) if !recipe.is_null() => check_recipe(recipe.clone()).map(|_| ()),
        _ => bail!("requires --recipe (or `recipe` in --data)"),
    }
}

/// The flags every recipe body shares, when given.
fn recipe_flags(connection_ids: &[u64], recipe: Option<Value>) -> Flags {
    let mut flags = Flags::new();
    if !connection_ids.is_empty() {
        flags.set("connectionIds", connection_ids.to_vec());
    }
    flags.set_opt("recipe", recipe);
    flags
}

/// `POST .../monitoring-tests` body: `--data` merged with the given flags.
/// `name` and `recipe` are required by the spec; `description` and
/// `connectionIds` are sent only when given.
pub fn build_create_body(
    name: Option<&str>,
    description: Option<&str>,
    connection_ids: &[u64],
    recipe: Option<Value>,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = recipe_flags(connection_ids, recipe);
    flags.set_opt("name", name).set_opt("description", description);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "name", "--name")?;
    check_body_recipe(&body)?;
    check_connection_ids(&body)?;
    Ok(body)
}

/// `POST .../action-validate-recipe` body: `--data` merged with `--recipe`.
pub fn build_validate_body(recipe: Option<Value>, data: Option<&str>) -> Result<Value> {
    let body = data::merge(data, DataSource::Any, recipe_flags(&[], recipe))?;
    check_body_recipe(&body)?;
    Ok(body)
}

/// `PUT .../{testId}/recipe` body: `--data` merged with the replacement
/// `recipe`, plus `connectionIds` when given.
pub fn build_recipe_body(connection_ids: &[u64], recipe: Option<Value>, data: Option<&str>) -> Result<Value> {
    let body = data::merge(data, DataSource::Any, recipe_flags(connection_ids, recipe))?;
    check_body_recipe(&body)?;
    check_connection_ids(&body)?;
    Ok(body)
}

/// The validate op answers 200 whether or not the recipe is valid; an invalid
/// recipe fails the command after its errors print. A body without a boolean
/// `isValid` is an error, never a pass.
pub fn check_validation(value: &Value) -> Result<()> {
    match value.get("isValid").and_then(Value::as_bool) {
        Some(true) => Ok(()),
        Some(false) => {
            let n = value.get("errors").and_then(Value::as_array).map_or(0, Vec::len);
            bail!("the recipe is invalid: {n} error(s)")
        }
        None => bail!(
            "expected a boolean `isValid` in the validation response, got: {}",
            value
        ),
    }
}

/// Name a retest's 409 (a run is already in flight) and 429 (the cooldown after
/// a completed run) apart. The wrapped `ApiError` still prints the server's
/// message; any other error passes through unchanged.
pub fn retest_error(err: eyre::Report, test_id: &str) -> eyre::Report {
    let status = err.downcast_ref::<ApiError>().map(|api| api.status);
    match status {
        Some(StatusCode::CONFLICT) => err.wrap_err(format!(
            "monitoring test {test_id} already has a run in flight; \
             wait until `monitor get` shows checkStatus leave TESTING"
        )),
        Some(StatusCode::TOO_MANY_REQUESTS) => err.wrap_err(format!(
            "monitoring test {test_id} is in the cooldown that follows a completed run; retest later"
        )),
        _ => err,
    }
}
