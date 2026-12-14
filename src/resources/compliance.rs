//! `drata compliance-check-exclusion ...`: personnel compliance-check
//! exclusions of a workspace.
//!
//! | Verb | Method | Path under `/workspaces/{w}/compliance-check-exclusions` |
//! |------|--------|------|
//! | `list` | GET | (the collection) |
//! | `create` | POST | (the collection; per-target results) |
//! | `remove` | POST | `action-delete` (per-target results) |
//!
//! Both writes answer 2xx with one result per requested target, each with its
//! own `outcome`; `bulk` prints every result and exits 1 if any is `FAILED_*`.

pub mod exclusion;

use crate::cli::{ComplianceCheckExclusionAction, CreatedAtSort, UncountedListArgs};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::path;
use crate::resources::bulk;
use crate::resources::list::print_uncounted_list;
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

const TEMPLATE: &str = "/workspaces/{workspaceId}/compliance-check-exclusions";

pub fn example_if_requested(action: &ComplianceCheckExclusionAction) -> Option<Result<String>> {
    match action {
        ComplianceCheckExclusionAction::Create { example: true, .. } => Some(
            spec::example_for_operation(crate::backend::Backend::Drata, "POST", TEMPLATE)
                .and_then(|s| s.ok_or_else(|| eyre::eyre!("operation `POST {TEMPLATE}` has no JSON request body"))),
        ),
        _ => None,
    }
}

/// `/workspaces/{w}/compliance-check-exclusions`. Pure.
pub fn collection_path(workspace_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/compliance-check-exclusions",
        &[&workspace_id],
    )
}

/// One verb resolved to its request.
#[derive(Debug)]
pub enum Call<'a> {
    List {
        path: String,
        list: &'a UncountedListArgs<CreatedAtSort>,
    },
    /// A confirmed POST answered with per-target results.
    Bulk { path: String, body: Value },
}

/// Resolve a verb to its request. Reads `--data` (file or stdin) but sends nothing.
pub fn plan(action: &ComplianceCheckExclusionAction) -> Result<Call<'_>> {
    use ComplianceCheckExclusionAction as A;
    Ok(match action {
        A::List {
            workspace_id,
            compliance_check,
            expand,
            list,
        } => Call::List {
            path: exclusion::list_path(workspace_id, compliance_check.as_ref(), expand)?,
            list,
        },
        A::Create {
            workspace_id,
            target_id,
            compliance_check,
            reason,
            start_date,
            end_date,
            clear_end_date,
            data,
            example: _,
        } => {
            let Some(workspace_id) = workspace_id else {
                bail!(
                    "`compliance-check-exclusion create` requires <workspace_id>; use --example to print the body skeleton"
                );
            };
            Call::Bulk {
                path: collection_path(workspace_id)?,
                body: exclusion::build_create_body(
                    &exclusion::CreateFlags {
                        target_ids: target_id,
                        checks: compliance_check,
                        reason: reason.as_deref(),
                        start_date: start_date.as_deref(),
                        end_date: end_date.as_deref(),
                        clear_end_date: *clear_end_date,
                    },
                    data.as_deref(),
                )?,
            }
        }
        A::Remove {
            workspace_id,
            target_id,
            compliance_check,
            data,
        } => Call::Bulk {
            path: path::build(
                "/workspaces/{workspaceId}/compliance-check-exclusions/action-delete",
                &[&workspace_id],
            )?,
            body: exclusion::build_delete_body(target_id, compliance_check, data.as_deref())?,
        },
    })
}

#[instrument(skip_all)]
pub async fn handle(
    action: &ComplianceCheckExclusionAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match plan(action)? {
        Call::List { path, list } => {
            debug!(path, "compliance-check-exclusion list");
            print_uncounted_list(client, config, &path, list).await?;
        }
        Call::Bulk { path, body } => {
            debug!(path, "compliance-check-exclusion bulk");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            bulk::post(client, config, &path, body, bulk::OUTCOME).await?;
        }
    }
    Ok(())
}
