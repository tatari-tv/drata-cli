//! `drata audit ...` - audits, their personnel and request owners; under
//! `audit request`, the requests (`audit/request.rs`) and the beta DCF
//! suggestion ops (`audit/dcf.rs`).
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/workspaces/{w}/audits` |
//! | `create` | POST | `/workspaces/{w}/audits` |
//! | `get` | GET | `/workspaces/{w}/audits/{a}` |
//! | `personnel` | GET | `/workspaces/{w}/audits/{a}/personnel` |
//! | `request-owners` | GET | `/workspaces/{w}/audits/{a}/request-owners` |
//!
//! `create` cannot be undone: the API has no op that deletes an audit, and a
//! retry without a connection creates a second one. Its help says so.

pub mod dcf;
pub mod request;

use crate::UsageError;
use crate::cli::{AuditAction, AuditExpand, AuditPersonnelExpand, AuditPersonnelType, AuditRef};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_sorted_as};
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const AUDITS: &str = "/workspaces/{workspaceId}/audits";
const AUDIT: &str = "/workspaces/{workspaceId}/audits/{auditId}";
const PERSONNEL: &str = "/workspaces/{workspaceId}/audits/{auditId}/personnel";
const REQUEST_OWNERS: &str = "/workspaces/{workspaceId}/audits/{auditId}/request-owners";

pub async fn handle(action: &AuditAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        AuditAction::List {
            workspace_id,
            all,
            expand,
            order,
        } => {
            debug!(workspace_id, all, "audit list");
            let mut q = QueryPath::new(path::build(AUDITS, &[&workspace_id])?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            print_sorted_as(client, config, &q.finish(), order, Output { all: *all, limit: None }).await
        }
        AuditAction::Get {
            workspace_id,
            audit_id,
            expand,
        } => get(client, config, workspace_id, audit_id, expand).await,
        AuditAction::Create {
            workspace_id,
            framework_type,
            start_date,
            end_date,
            audit_type,
            clear_audit_type,
            is_internal_audit,
            custom_framework_id,
            clear_custom_framework_id,
            connection_id,
            clear_connection_id,
            external_engagement_id,
            clear_external_engagement_id,
            data,
            example: _,
        } => {
            let workspace_id = workspace_id
                .as_deref()
                .ok_or_else(|| eyre!("`audit create` requires <WORKSPACE_ID> (or use --example)"))?;
            let path = path::build(AUDITS, &[&workspace_id])?;
            let mut flags = Flags::new();
            flags
                .set_opt("frameworkType", framework_type.as_ref().map(wire_name))
                .set_opt("startDate", start_date.as_deref())
                .set_opt("endDate", end_date.as_deref())
                .set_opt("auditType", audit_type.as_ref().map(wire_name))
                .set_if("auditType", *clear_audit_type, Value::Null)
                .set_if("isInternalAudit", *is_internal_audit, true)
                .set_opt("customFrameworkId", custom_framework_id.as_deref())
                .set_if("customFrameworkId", *clear_custom_framework_id, Value::Null)
                .set_opt("connectionId", *connection_id)
                .set_if("connectionId", *clear_connection_id, Value::Null)
                .set_opt("externalEngagementId", external_engagement_id.as_deref())
                .set_if("externalEngagementId", *clear_external_engagement_id, Value::Null);
            let body = build_create(flags, data.as_deref())?;
            debug!(path, "audit create");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &format!("{path} (creates an audit; there is no delete)"))? {
                bail!("aborted");
            }
            print_value(&client.post(&path, body).await?, &config.output_format);
            Ok(())
        }
        AuditAction::Personnel {
            audit,
            personnel_type,
            name,
            expand,
            all,
            order,
        } => {
            let path = personnel_path(audit, personnel_type, name.as_deref(), expand)?;
            debug!(path, "audit personnel");
            print_sorted_as(client, config, &path, order, Output { all: *all, limit: None }).await
        }
        AuditAction::RequestOwners {
            audit,
            name,
            exclude_user_ids,
            all,
            order,
        } => {
            let path = request_owners_path(audit, name.as_deref(), exclude_user_ids)?;
            debug!(path, "audit request-owners");
            print_sorted_as(client, config, &path, order, Output { all: *all, limit: None }).await
        }
        AuditAction::Request { action } => request::handle(action, client, config, confirm).await,
    }
}

pub fn example_if_requested(action: &AuditAction) -> Option<Result<String>> {
    match action {
        AuditAction::Create { example: true, .. } => Some(skeleton("POST", AUDITS)),
        AuditAction::Request { action } => request::example_if_requested(action),
        _ => None,
    }
}

/// The spec example body of `method template`, pretty-printed.
pub(crate) fn skeleton(method: &str, template: &str) -> Result<String> {
    let text = spec::example_for_operation(crate::backend::Backend::Drata, method, template)?
        .ok_or_else(|| eyre!("operation `{method} {template}` has no JSON request body"))?;
    let value: Value = serde_json::from_str(&text)?;
    Ok(format!("{}\n", serde_json::to_string_pretty(&value)?))
}

/// True when `key` is present and not null.
fn present(body: &Value, key: &str) -> bool {
    body.get(key).is_some_and(|v| !v.is_null())
}

/// The `create` body: `--data` merged with the flags. Checked before the
/// confirm, each a `UsageError` (exit 2, nothing sent): `frameworkType`,
/// `startDate` and `endDate` are required; `customFrameworkId` is required
/// when `frameworkType` is `CUSTOM`; `connectionId` and `externalEngagementId`
/// each require the other (the spec's rules). Pure.
pub fn build_create(flags: Flags, data: Option<&str>) -> Result<Value> {
    let body = data::merge(data, DataSource::Any, flags)?;
    let usage = |msg: String| eyre::Report::new(UsageError(msg));
    for (key, flag) in [
        ("frameworkType", "--framework-type"),
        ("startDate", "--start-date"),
        ("endDate", "--end-date"),
    ] {
        data::require(&body, key, flag).map_err(|e| usage(e.to_string()))?;
    }
    if body.get("frameworkType").and_then(Value::as_str) == Some("CUSTOM") && !present(&body, "customFrameworkId") {
        return Err(usage(
            "--framework-type CUSTOM requires --custom-framework-id (`customFrameworkId`)".to_string(),
        ));
    }
    match (present(&body, "connectionId"), present(&body, "externalEngagementId")) {
        (true, false) => Err(usage(
            "--connection-id requires --external-engagement-id (`externalEngagementId`)".to_string(),
        )),
        (false, true) => Err(usage(
            "--external-engagement-id requires --connection-id (`connectionId`)".to_string(),
        )),
        _ => Ok(body),
    }
}

/// `GET .../audits/{a}/personnel` with its filters. Pure past path building.
pub fn personnel_path(
    audit: &AuditRef,
    personnel_type: &AuditPersonnelType,
    name: Option<&str>,
    expand: &[AuditPersonnelExpand],
) -> Result<String> {
    let mut q = QueryPath::new(path::build(PERSONNEL, &[&audit.workspace_id, &audit.audit_id])?);
    q.push("auditPersonnelType", wire_name(personnel_type))
        .push_opt("name", name);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// `GET .../audits/{a}/request-owners` with its filters. Pure past path building.
pub fn request_owners_path(audit: &AuditRef, name: Option<&str>, exclude_user_ids: &[u64]) -> Result<String> {
    let mut q = QueryPath::new(path::build(REQUEST_OWNERS, &[&audit.workspace_id, &audit.audit_id])?);
    q.push_opt("name", name);
    q.push_each("excludeUserIds[]", exclude_user_ids.iter());
    Ok(q.finish())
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
    let mut q = QueryPath::new(path::build(AUDIT, &[&workspace_id, &audit_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let path = q.finish();
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
