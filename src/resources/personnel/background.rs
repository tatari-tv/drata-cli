//! `drata background-check create`: `POST /background-checks`.
//!
//! Records a manual background check and marks the user compliant for the
//! Background Check requirement. The API has no op to delete or edit the
//! record, so the command is labeled irreversible. The three required body
//! fields (`userId`, `url`, `filedAt`) are checked on the merged body before
//! the confirm.

use crate::UsageError;
use crate::backend::Backend;
use crate::cli::BackgroundCheckAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

pub const BACKGROUND_CHECKS: &str = "/background-checks";

/// The `create` body: `--data` merged with the flags; `userId`, `url` and
/// `filedAt` required (a miss is a `UsageError`, exit 2). Pure.
pub fn build_create(
    user_id: Option<u64>,
    url: Option<&str>,
    filed_at: Option<&str>,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("userId", user_id)
        .set_opt("url", url)
        .set_opt("filedAt", filed_at);
    let body = data::merge(data, DataSource::Any, flags)?;
    for (key, flag) in [("userId", "--user-id"), ("url", "--url"), ("filedAt", "--filed-at")] {
        data::require(&body, key, flag).map_err(|e| eyre::Report::new(UsageError(e.to_string())))?;
    }
    Ok(body)
}

/// The `--example` skeleton of `create`, `None` otherwise.
pub fn example_if_requested(action: &BackgroundCheckAction) -> Option<Result<String>> {
    match action {
        BackgroundCheckAction::Create { example: true, .. } => Some(
            spec::example_for_operation(Backend::Drata, "POST", BACKGROUND_CHECKS).and_then(|e| {
                e.ok_or_else(|| eyre::eyre!("operation `POST {BACKGROUND_CHECKS}` has no JSON request body"))
            }),
        ),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle(
    action: &BackgroundCheckAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    let BackgroundCheckAction::Create {
        user_id,
        url,
        filed_at,
        data,
        example: _,
    } = action;
    debug!(?user_id, "background-check create");
    client.require_writes("POST", BACKGROUND_CHECKS)?;
    let body = build_create(*user_id, url.as_deref(), filed_at.as_deref(), data.as_deref())?;
    if !confirm(
        "POST",
        &format!("{BACKGROUND_CHECKS} (records a background check; there is no delete)"),
    )? {
        bail!("aborted");
    }
    let result = client.post(BACKGROUND_CHECKS, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
