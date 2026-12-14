//! `drata audit ...` - audits (read-only) and, under `audit request
//! dcf-suggestion`, the beta DCF suggestion ops (`audit/dcf.rs`).
//!
//! Paths: GET /workspaces/{workspaceId}/audits and
//! GET /workspaces/{workspaceId}/audits/{auditId}.
//! Confirmed camelCase fields from spec: `frameworkType`, `auditType`,
//! `isInternalAudit`, `startDate`, `endDate`, `completedAt`.
//!
//! Sub-commands: list/get/request. Other audit request ops stay on `raw`.

pub mod dcf;

use crate::cli::{AuditAction, AuditExpand, AuditRequestAction};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_sorted_as};
use eyre::Result;
use tracing::{debug, instrument};

pub async fn handle(action: &AuditAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        AuditAction::List {
            workspace_id,
            all,
            expand,
            order,
        } => {
            debug!(workspace_id, all, "audit list");
            let mut q = QueryPath::new(path::build("/workspaces/{workspaceId}/audits", &[&workspace_id])?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            print_sorted_as(client, config, &q.finish(), order, Output { all: *all, limit: None }).await
        }
        AuditAction::Get {
            workspace_id,
            audit_id,
            expand,
        } => get(client, config, workspace_id, audit_id, expand).await,
        AuditAction::Request {
            action: AuditRequestAction::DcfSuggestion { action },
        } => dcf::handle(action, client, config, confirm).await,
    }
}

pub fn example_if_requested(action: &AuditAction) -> Option<Result<String>> {
    match action {
        AuditAction::Request {
            action: AuditRequestAction::DcfSuggestion { action },
        } => dcf::example_if_requested(action),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(
    client: &DrataClient,
    config: &Config,
    workspace_id: &str,
    audit_id: &str,
    expand: &[AuditExpand],
) -> Result<()> {
    debug!(workspace_id, audit_id, expand_len = expand.len(), "audit get");
    let mut q = QueryPath::new(path::build(
        "/workspaces/{workspaceId}/audits/{auditId}",
        &[&workspace_id, &audit_id],
    )?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let path = q.finish();
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
