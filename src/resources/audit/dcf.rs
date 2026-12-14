//! `drata audit request dcf-suggestion ...`: the spec's beta DCF suggestion ops
//! under Audit Requests. `generate` answers 202 with one row per request and
//! `accept` answers one row per processed request; both go through
//! `resources::bulk`, so every row prints and a failed row exits 1. The 202 is
//! not polled: status is read with `audit get --expand dcfSuggestionsSummary`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `generate` | POST | `/workspaces/{w}/audits/{a}/requests/action-generate-dcf-suggestions` |
//! | `accept` | POST | `/workspaces/{w}/audits/{a}/requests/action-accept-dcf-suggestions` |
//! | `list` | GET | `/workspaces/{w}/audits/{a}/requests/{r}/dcf-suggestions` |
//! | `get` | GET | `/workspaces/{w}/audits/{a}/requests/{r}/dcf-suggestions/{s}` |
//! | `run-action` | POST | `/workspaces/{w}/audits/{a}/requests/{r}/dcf-suggestions/{s}/actions` |

use crate::cli::{
    AuditRequestRef, DcfConfidenceLevel, DcfSuggestionAction, DcfSuggestionDecision, DcfSuggestionRef,
    DcfSuggestionStatus, ExampleAuditRef, ExampleDcfSuggestionRef, SortArgs,
};
use crate::client::{CURSOR_SIZE_MAX, DrataClient};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::bulk;
use crate::resources::list::push_order;
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::{Value, json};
use std::collections::HashSet;
use tracing::{debug, instrument};

const REQUESTS_TEMPLATE: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests";
const SUGGESTION_TEMPLATE: &str =
    "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}";

/// The most requests one `generate` call takes (spec `maxItems`).
const GENERATE_MAX: usize = 100;
/// The most requests one `accept` call takes (spec `maxItems`).
const ACCEPT_MAX: usize = 500;

/// `POST .../requests/action-generate-dcf-suggestions`. Pure.
pub fn generate_path(workspace_id: &str, audit_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/audits/{auditId}/requests/action-generate-dcf-suggestions",
        &[&workspace_id, &audit_id],
    )
}

/// `POST .../requests/action-accept-dcf-suggestions`. Pure.
pub fn accept_path(workspace_id: &str, audit_id: &str) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/audits/{auditId}/requests/action-accept-dcf-suggestions",
        &[&workspace_id, &audit_id],
    )
}

/// `.../requests/{r}/dcf-suggestions`, with the list filters as query pairs. Pure.
pub fn list_path(
    target: &AuditRequestRef,
    status: &[DcfSuggestionStatus],
    confidence: &[DcfConfidenceLevel],
    order: &SortArgs,
) -> Result<String> {
    let mut q = QueryPath::new(path::build(
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions",
        &[&target.workspace_id, &target.audit_id, &target.request_id],
    )?);
    q.push_each("status[]", status.iter().map(wire_name));
    q.push_each("confidenceLevel[]", confidence.iter().map(wire_name));
    push_order(&mut q, order);
    Ok(q.finish())
}

/// `.../requests/{r}/dcf-suggestions/{s}`. Pure.
pub fn item_path(target: &DcfSuggestionRef) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}",
        &[
            &target.workspace_id,
            &target.audit_id,
            &target.request_id,
            &target.suggestion_id,
        ],
    )
}

/// `.../requests/{r}/dcf-suggestions/{s}/actions`. Pure.
pub fn actions_path(target: &DcfSuggestionRef) -> Result<String> {
    path::build(
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}/actions",
        &[
            &target.workspace_id,
            &target.audit_id,
            &target.request_id,
            &target.suggestion_id,
        ],
    )
}

fn request_ids_checked(ids: &[u64], max: usize, verb: &str) -> Result<()> {
    if ids.is_empty() {
        bail!("`audit request dcf-suggestion {verb}` needs at least one --request-id");
    }
    if ids.len() > max {
        bail!(
            "{} request ids exceed the {max} one `{verb}` call takes; send them in batches",
            ids.len()
        );
    }
    let mut seen = HashSet::new();
    if let Some(dup) = ids.iter().find(|id| !seen.insert(**id)) {
        bail!("request id {dup} is given twice in --request-id");
    }
    Ok(())
}

/// The merged body's `requestIds`, as numbers; `None` when absent.
fn body_request_ids(body: &Value) -> Result<Option<Vec<u64>>> {
    let Some(ids) = body.get("requestIds").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let ids = ids
        .as_array()
        .ok_or_else(|| eyre!("`requestIds` must be an array of request ids"))?;
    ids.iter()
        .map(|v| {
            v.as_u64()
                .ok_or_else(|| eyre!("`requestIds` holds a non-id value: {v}"))
        })
        .collect::<Result<Vec<_>>>()
        .map(Some)
}

/// The `generate` body: `--data` merged with `--request-id`; one entry per
/// request id, 1 to 100, no repeats.
pub fn build_generate_body(request_ids: &[u64], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !request_ids.is_empty() {
        flags.set("requestIds", request_ids.to_vec());
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    request_ids_checked(&body_request_ids(&body)?.unwrap_or_default(), GENERATE_MAX, "generate")?;
    Ok(body)
}

/// The `accept` body: `--data` merged with the given flags. `requestIds` or
/// `allRequests`, never both and never neither, plus `confidenceLevels` only
/// when given (leaving it out accepts every level).
pub fn build_accept_body(
    request_ids: &[u64],
    all_requests: bool,
    confidence_levels: &[DcfConfidenceLevel],
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = Flags::new();
    if !request_ids.is_empty() {
        flags.set("requestIds", request_ids.to_vec());
    }
    flags.set_if("allRequests", all_requests, true);
    if !confidence_levels.is_empty() {
        let mut seen = HashSet::new();
        let levels: Vec<String> = confidence_levels
            .iter()
            .map(wire_name)
            .filter(|l| seen.insert(l.clone()))
            .collect();
        flags.set("confidenceLevels", levels);
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    let all = body.get("allRequests") == Some(&Value::Bool(true));
    match (body_request_ids(&body)?, all) {
        (Some(_), true) => bail!("--request-id and --all-requests cannot be sent together"),
        (None, false) => {
            bail!("`audit request dcf-suggestion accept` needs --request-id or --all-requests (or --data)")
        }
        (Some(ids), false) => request_ids_checked(&ids, ACCEPT_MAX, "accept")?,
        (None, true) => {}
    }
    Ok(body)
}

/// The `run-action` body: `--data` merged with `--action`, which is required
/// in the merged body.
pub fn build_action_body(decision: Option<&DcfSuggestionDecision>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("action", decision.map(wire_name));
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "action", "--action")?;
    Ok(body)
}

/// What the confirm prompt says for `accept`: `allRequests` maps controls onto
/// every request in the audit with a matching pending suggestion, so the prompt
/// says so. Read from the body about to be sent, so `--data` gets it too. Pure.
pub fn accept_prompt(path: &str, body: &Value) -> String {
    if body.get("allRequests") == Some(&Value::Bool(true)) {
        format!("{path} (accepts pending suggestions on EVERY matching request in the audit, up to 500)")
    } else {
        path.to_string()
    }
}

fn example(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre!("operation `{method} {path}` has no JSON request body"))
}

pub fn example_if_requested(action: &DcfSuggestionAction) -> Option<Result<String>> {
    let requests = REQUESTS_TEMPLATE;
    match action {
        DcfSuggestionAction::Generate { example: true, .. } => {
            Some(example("POST", &format!("{requests}/action-generate-dcf-suggestions")))
        }
        DcfSuggestionAction::Accept { example: true, .. } => {
            Some(example("POST", &format!("{requests}/action-accept-dcf-suggestions")))
        }
        DcfSuggestionAction::RunAction { example: true, .. } => {
            Some(example("POST", &format!("{SUGGESTION_TEMPLATE}/actions")))
        }
        _ => None,
    }
}

fn require<'a>(value: &'a Option<String>, what: &str, verb: &str) -> Result<&'a str> {
    value
        .as_deref()
        .ok_or_else(|| eyre!("`audit request dcf-suggestion {verb}` requires {what} (or use --example)"))
}

fn audit_ids<'a>(audit: &'a ExampleAuditRef, verb: &str) -> Result<(&'a str, &'a str)> {
    Ok((
        require(&audit.workspace_id, "<workspace_id>", verb)?,
        require(&audit.audit_id, "<audit_id>", verb)?,
    ))
}

fn suggestion_ref(target: &ExampleDcfSuggestionRef) -> Result<DcfSuggestionRef> {
    let verb = "run-action";
    let number = |value: Option<u64>, what: &str| {
        value.ok_or_else(|| eyre!("`audit request dcf-suggestion {verb}` requires {what} (or use --example)"))
    };
    Ok(DcfSuggestionRef {
        workspace_id: require(&target.workspace_id, "<workspace_id>", verb)?.to_string(),
        audit_id: require(&target.audit_id, "<audit_id>", verb)?.to_string(),
        request_id: number(target.request_id, "<request_id>")?,
        suggestion_id: number(target.suggestion_id, "<suggestion_id>")?,
    })
}

#[instrument(skip_all)]
pub async fn handle(
    action: &DcfSuggestionAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        DcfSuggestionAction::Generate {
            audit,
            request_ids,
            data,
            example: _,
        } => {
            let (workspace_id, audit_id) = audit_ids(audit, "generate")?;
            let path = generate_path(workspace_id, audit_id)?;
            let body = build_generate_body(request_ids, data.as_deref())?;
            debug!(path, "audit request dcf-suggestion generate");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            bulk::post(client, config, &path, body, bulk::GENERATE_STATUS).await?;
        }
        DcfSuggestionAction::Accept {
            audit,
            request_ids,
            all_requests,
            confidence_level,
            data,
            example: _,
        } => {
            let (workspace_id, audit_id) = audit_ids(audit, "accept")?;
            let path = accept_path(workspace_id, audit_id)?;
            let body = build_accept_body(request_ids, *all_requests, confidence_level, data.as_deref())?;
            debug!(path, "audit request dcf-suggestion accept");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &accept_prompt(&path, &body))? {
                bail!("aborted");
            }
            bulk::post(client, config, &path, body, bulk::ACCEPT_ERROR).await?;
        }
        DcfSuggestionAction::List {
            request,
            status,
            confidence_level,
            order,
        } => {
            let path = list_path(request, status, confidence_level, order)?;
            debug!(path, "audit request dcf-suggestion list");
            let items = client.get_all(&path, CURSOR_SIZE_MAX).await?;
            print_value(&json!({ "data": items }), &config.output_format);
        }
        DcfSuggestionAction::Get(target) => {
            let path = item_path(target)?;
            debug!(path, "audit request dcf-suggestion get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        DcfSuggestionAction::RunAction {
            target,
            action,
            data,
            example: _,
        } => {
            let target = suggestion_ref(target)?;
            let path = actions_path(&target)?;
            let body = build_action_body(action.as_ref(), data.as_deref())?;
            debug!(path, "audit request dcf-suggestion run-action");
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            print_value(&client.post(&path, body).await?, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
