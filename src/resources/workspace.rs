//! `drata workspace ...` - workspaces (read-only, list only).
//!
//! Path: GET `/workspaces`. Response is a paginated list of workspace objects.
//! Confirmed camelCase fields: `numInScopeControls`, `numInScopeRequirements`.

use crate::cli::{ListArgs, WorkspaceAction, WorkspaceExpand};
use crate::client::DrataClient;
use crate::config::Config;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use eyre::Result;
use tracing::{debug, instrument};

pub async fn handle(action: &WorkspaceAction, client: &DrataClient, config: &Config) -> Result<()> {
    match action {
        WorkspaceAction::List { expand, list: args } => list(client, config, expand, args).await,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

/// `GET /workspaces` with each `--expand` as `expand[]`. Pure.
pub fn list_path(expand: &[WorkspaceExpand]) -> String {
    let mut q = QueryPath::new("/workspaces");
    q.push_each("expand[]", expand.iter().map(wire_name));
    q.finish()
}

#[instrument(skip_all)]
async fn list(client: &DrataClient, config: &Config, expand: &[WorkspaceExpand], args: &ListArgs) -> Result<()> {
    debug!(expand = expand.len(), "workspace list");
    print_list(client, config, &list_path(expand), args).await
}

#[cfg(test)]
mod tests;
