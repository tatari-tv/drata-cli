//! `drata audit request ...`: one audit's requests, their controls, evidence
//! and AI evidence analysis. The DCF suggestion ops are in `dcf.rs`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/workspaces/{w}/audits/{a}/requests` |
//! | `get` | GET | `/workspaces/{w}/audits/{a}/requests/{r}` |
//! | `controls` | GET | `/workspaces/{w}/audits/{a}/requests/{r}/controls` |
//! | `map-controls` | PUT | `/workspaces/{w}/audits/{a}/requests/{r}/controls` |
//! | `unmap-controls` | DELETE | `/workspaces/{w}/audits/{a}/requests/{r}/controls` |
//! | `evidence` | GET | `/workspaces/{w}/audits/{a}/requests/{r}/evidence` |
//! | `evaluate-evidence` | POST | `/workspaces/{w}/audits/{a}/requests/action-evaluate-evidence` |
//! | `evidence-analysis` | GET | `/workspaces/{w}/audits/{a}/requests/{r}/evidence-analysis` |
//! | `decide-evidence-analysis` | POST | `/workspaces/{w}/audits/{a}/requests/{r}/evidence-analysis/actions` |
//!
//! `controls` pages at 50, its op's `size` maximum; every other list at 500.
//! `evaluate-evidence` answers 202 with one row per request and goes through
//! `resources::bulk` (rule `EVALUATE_STATUS`): every row prints, a `FAILED`
//! row exits 1, `SKIPPED` does not.

use crate::UsageError;
use crate::cli::{
    AuditRef, AuditRequestAction, AuditRequestEvidenceExpand, AuditRequestEvidenceType, AuditRequestExpand,
    AuditRequestListExpand, AuditRequestRef, AuditRequestStatus, EvidenceAnalysisDecision, ExampleAuditRef,
    ExampleAuditRequestRef,
};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::bulk;
use crate::resources::list::{Output, print_sorted_as, print_sorted_paged};
use eyre::{Result, bail, eyre};
use serde_json::Value;
use std::collections::HashSet;
use tracing::{debug, instrument};

const REQUESTS: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests";
const REQUEST: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}";
const CONTROLS: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls";
const EVIDENCE: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence";
const EVALUATE: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests/action-evaluate-evidence";
const ANALYSIS: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis";
const ANALYSIS_ACTIONS: &str =
    "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis/actions";

/// The page size of `controls`: its op's spec `size` maximum.
pub const CONTROLS_PAGE_SIZE: u32 = 50;
/// The most controls one map or unmap call takes (spec `maxItems`).
const CONTROLS_MAX: usize = 100;
/// The most requests one `evaluate-evidence` call takes (spec `maxItems`).
const EVALUATE_MAX: usize = 5;

/// The `--example` skeleton of a body verb, `None` otherwise.
pub fn example_if_requested(action: &AuditRequestAction) -> Option<Result<String>> {
    match action {
        AuditRequestAction::MapControls { example: true, .. } => Some(super::skeleton("PUT", CONTROLS)),
        AuditRequestAction::UnmapControls { example: true, .. } => Some(super::skeleton("DELETE", CONTROLS)),
        AuditRequestAction::EvaluateEvidence { example: true, .. } => Some(super::skeleton("POST", EVALUATE)),
        AuditRequestAction::DecideEvidenceAnalysis { example: true, .. } => {
            Some(super::skeleton("POST", ANALYSIS_ACTIONS))
        }
        AuditRequestAction::DcfSuggestion { action } => super::dcf::example_if_requested(action),
        _ => None,
    }
}

fn usage(msg: impl Into<String>) -> eyre::Report {
    eyre::Report::new(UsageError(msg.into()))
}

/// `GET .../requests` with its filters. Pure past path building.
pub fn list_path(
    audit: &AuditRef,
    status: &[AuditRequestStatus],
    user_ids: &[u64],
    expand: &[AuditRequestListExpand],
) -> Result<String> {
    let mut q = QueryPath::new(path::build(REQUESTS, &[&audit.workspace_id, &audit.audit_id])?);
    q.push_each("status[]", status.iter().map(wire_name))
        .push_each("userIds[]", user_ids.iter())
        .push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

fn request_path(template: &str, r: &AuditRequestRef) -> Result<String> {
    path::build(template, &[&r.workspace_id, &r.audit_id, &r.request_id])
}

/// `GET .../requests/{r}` with `expand[]`. Pure past path building.
pub fn get_path(request: &AuditRequestRef, expand: &[AuditRequestExpand]) -> Result<String> {
    let mut q = QueryPath::new(request_path(REQUEST, request)?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// `GET .../requests/{r}/controls` with `name`. Pure past path building.
pub fn controls_path(request: &AuditRequestRef, name: Option<&str>) -> Result<String> {
    let mut q = QueryPath::new(request_path(CONTROLS, request)?);
    q.push_opt("name", name);
    Ok(q.finish())
}

/// `GET .../requests/{r}/evidence` with its filters. Pure past path building.
pub fn evidence_path(
    request: &AuditRequestRef,
    name: Option<&str>,
    types: &[AuditRequestEvidenceType],
    expand: &[AuditRequestEvidenceExpand],
) -> Result<String> {
    let mut q = QueryPath::new(request_path(EVIDENCE, request)?);
    q.push_opt("name", name)
        .push_each("types[]", types.iter().map(wire_name))
        .push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// `key` of the merged body as a list of ids: 1 to `max`, numbers, no repeats.
/// Anything else is a `UsageError` naming `flag`. Pure.
pub fn ids_checked(body: &Value, key: &str, flag: &str, max: usize) -> Result<Vec<u64>> {
    let Some(ids) = body.get(key).filter(|v| !v.is_null()) else {
        return Err(usage(format!("missing {flag} (`{key}`)")));
    };
    let ids = ids
        .as_array()
        .ok_or_else(|| usage(format!("`{key}` must be an array of ids")))?
        .iter()
        .map(|v| {
            v.as_u64()
                .ok_or_else(|| usage(format!("`{key}` holds a non-id value: {v}")))
        })
        .collect::<Result<Vec<_>>>()?;
    if ids.is_empty() || ids.len() > max {
        return Err(usage(format!(
            "{flag} takes 1 to {max} ids per call, got {}; send them in batches",
            ids.len()
        )));
    }
    let mut seen = HashSet::new();
    if let Some(dup) = ids.iter().find(|id| !seen.insert(**id)) {
        return Err(usage(format!("id {dup} is given twice in {flag}")));
    }
    Ok(ids)
}

/// The `map-controls` / `unmap-controls` body: `--data` merged with
/// `--control-id`; 1 to 100 control ids, no repeats. Pure.
pub fn build_controls_body(control_ids: &[u64], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !control_ids.is_empty() {
        flags.set("controlIds", control_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    ids_checked(&body, "controlIds", "--control-id", CONTROLS_MAX)?;
    Ok(body)
}

/// The `evaluate-evidence` body: `--data` merged with `--request-id` and
/// `--replace-accepted-results`; 1 to 5 request ids, no repeats. Pure.
pub fn build_evaluate_body(request_ids: &[u64], replace_accepted_results: bool, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !request_ids.is_empty() {
        flags.set("requestIds", request_ids.to_vec());
    }
    flags.set_if("replaceAcceptedResults", replace_accepted_results, true);
    let body = data::merge(data, DataSource::Any, flags)?;
    ids_checked(&body, "requestIds", "--request-id", EVALUATE_MAX)?;
    Ok(body)
}

/// The `decide-evidence-analysis` body: `--data` merged with `--action` and
/// `--reason` / `--clear-reason`; `action` is required. Pure.
pub fn build_decide_body(
    action: Option<&EvidenceAnalysisDecision>,
    reason: Option<&str>,
    clear_reason: bool,
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("action", action.map(wire_name))
        .set_opt("reason", reason)
        .set_if("reason", clear_reason, Value::Null);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "action", "--action").map_err(|e| usage(e.to_string()))?;
    Ok(body)
}

fn need<'a, T>(value: Option<&'a T>, what: &str, verb: &str) -> Result<&'a T>
where
    T: ?Sized,
{
    value.ok_or_else(|| eyre!("`audit request {verb}` requires {what} (or use --example)"))
}

/// The ids clap leaves optional so `--example` can stand alone.
fn request_ref(target: &ExampleAuditRequestRef, verb: &str) -> Result<AuditRequestRef> {
    Ok(AuditRequestRef {
        workspace_id: need(target.workspace_id.as_deref(), "<WORKSPACE_ID>", verb)?.to_string(),
        audit_id: need(target.audit_id.as_deref(), "<AUDIT_ID>", verb)?.to_string(),
        request_id: *need(target.request_id.as_ref(), "<REQUEST_ID>", verb)?,
    })
}

fn audit_ref(audit: &ExampleAuditRef, verb: &str) -> Result<AuditRef> {
    Ok(AuditRef {
        workspace_id: need(audit.workspace_id.as_deref(), "<WORKSPACE_ID>", verb)?.to_string(),
        audit_id: need(audit.audit_id.as_deref(), "<AUDIT_ID>", verb)?.to_string(),
    })
}

#[instrument(skip_all)]
pub async fn handle(
    action: &AuditRequestAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        AuditRequestAction::List {
            audit,
            status,
            user_ids,
            expand,
            all,
            order,
        } => {
            let path = list_path(audit, status, user_ids, expand)?;
            debug!(path, "audit request list");
            print_sorted_as(client, config, &path, order, Output { all: *all, limit: None }).await
        }
        AuditRequestAction::Get { request, expand } => {
            let path = get_path(request, expand)?;
            debug!(path, "audit request get");
            print_value(&client.get(&path).await?, &config.output_format);
            Ok(())
        }
        AuditRequestAction::Controls {
            request,
            name,
            all,
            order,
        } => {
            let path = controls_path(request, name.as_deref())?;
            debug!(path, page_size = CONTROLS_PAGE_SIZE, "audit request controls");
            let output = Output { all: *all, limit: None };
            print_sorted_paged(client, config, &path, order, output, CONTROLS_PAGE_SIZE).await
        }
        AuditRequestAction::MapControls {
            target,
            control_ids,
            data,
            example: _,
        } => {
            let path = request_path(CONTROLS, &request_ref(target, "map-controls")?)?;
            let body = build_controls_body(control_ids, data.as_deref())?;
            write(client, config, confirm, "PUT", &path, body).await
        }
        AuditRequestAction::UnmapControls {
            target,
            control_ids,
            data,
            example: _,
        } => {
            let path = request_path(CONTROLS, &request_ref(target, "unmap-controls")?)?;
            let body = build_controls_body(control_ids, data.as_deref())?;
            write(client, config, confirm, "DELETE", &path, body).await
        }
        AuditRequestAction::Evidence {
            request,
            name,
            types,
            expand,
            all,
            order,
        } => {
            let path = evidence_path(request, name.as_deref(), types, expand)?;
            debug!(path, "audit request evidence");
            print_sorted_as(client, config, &path, order, Output { all: *all, limit: None }).await
        }
        AuditRequestAction::EvaluateEvidence {
            audit,
            request_ids,
            replace_accepted_results,
            data,
            example: _,
        } => {
            let audit = audit_ref(audit, "evaluate-evidence")?;
            let path = path::build(EVALUATE, &[&audit.workspace_id, &audit.audit_id])?;
            let body = build_evaluate_body(request_ids, *replace_accepted_results, data.as_deref())?;
            debug!(path, "audit request evaluate-evidence");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            bulk::post(client, config, &path, body, bulk::EVALUATE_STATUS).await
        }
        AuditRequestAction::EvidenceAnalysis(request) => {
            let path = request_path(ANALYSIS, request)?;
            debug!(path, "audit request evidence-analysis");
            print_value(&client.get(&path).await?, &config.output_format);
            Ok(())
        }
        AuditRequestAction::DecideEvidenceAnalysis {
            target,
            action,
            reason,
            clear_reason,
            data,
            example: _,
        } => {
            let path = request_path(ANALYSIS_ACTIONS, &request_ref(target, "decide-evidence-analysis")?)?;
            let body = build_decide_body(action.as_ref(), reason.as_deref(), *clear_reason, data.as_deref())?;
            write(client, config, confirm, "POST", &path, body).await
        }
        AuditRequestAction::DcfSuggestion { action } => super::dcf::handle(action, client, config, confirm).await,
    }
}

/// `require_writes`, confirm, send, print. The caller built and checked the
/// body first, so a bad body sends and asks nothing.
#[instrument(skip(client, config, confirm, body))]
async fn write(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    body: Value,
) -> Result<()> {
    client.require_writes(method, path)?;
    if !confirm(method, path)? {
        bail!("aborted");
    }
    let result = match method {
        "POST" => client.post(path, body).await?,
        "PUT" => client.put(path, body).await?,
        "DELETE" => client.delete(path, Some(body)).await?,
        m => bail!("internal: unsupported write {m}"),
    };
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
