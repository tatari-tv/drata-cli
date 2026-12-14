//! `drata workspace ...` - workspaces (read-only, list only).
//!
//! Path: GET `/workspaces`. Response is a paginated list of workspace objects.
//! Confirmed camelCase fields: `numInScopeControls`, `numInScopeRequirements`.

use crate::cli::{ListArgs, WorkspaceAction};
use crate::client::DrataClient;
use crate::config::Config;
use crate::resources::list::print_list;
use eyre::Result;
use tracing::{debug, instrument};

pub async fn handle(action: &WorkspaceAction, client: &DrataClient, config: &Config) -> Result<()> {
    match action {
        WorkspaceAction::List { list: args } => list(client, config, args).await,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip_all)]
async fn list(client: &DrataClient, config: &Config, args: &ListArgs) -> Result<()> {
    debug!("workspace list");
    print_list(client, config, "/workspaces", args).await
}

#[cfg(test)]
mod tests;
