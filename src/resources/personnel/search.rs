//! `drata personnel search`: the query for `/personnel-search` and
//! `/workspaces/{workspaceId}/personnel-search`. Pure.

use crate::cli::{ComplianceCheckStatus, PersonnelSearchArgs};
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::push_order;
use crate::resources::search::push_custom_fields;
use eyre::{Result, bail};

/// The spec's `maxLength` on `q`, `firstName` and `lastName`.
const MAX_TEXT: usize = 191;

/// The search query and the facet wire names. Pure.
pub fn build_search(args: &PersonnelSearchArgs) -> Result<(QueryPath, Vec<String>)> {
    for (flag, value) in [
        ("--q", &args.q),
        ("--first-name", &args.first_name),
        ("--last-name", &args.last_name),
    ] {
        if value.as_ref().is_some_and(|v| v.chars().count() > MAX_TEXT) {
            bail!("{flag} takes at most {MAX_TEXT} characters");
        }
    }
    let base = match &args.workspace_id {
        Some(id) => path::build("/workspaces/{workspaceId}/personnel-search", &[id])?,
        None => "/personnel-search".to_string(),
    };
    let mut q = QueryPath::new(base);
    q.push_opt("q", args.q.as_deref())
        .push_opt("firstName", args.first_name.as_deref())
        .push_opt("lastName", args.last_name.as_deref())
        .push_each("employmentStatus[]", args.employment_status.iter().map(wire_name));
    for (key, statuses) in status_filters(args) {
        q.push_each(key, statuses.iter().map(wire_name));
    }
    q.push_each("groupIds[]", &args.group_id)
        .push_opt("syncStatus", args.sync_status.as_ref().map(wire_name))
        .push_each("idpConnectionIds[]", &args.idp_connection_id)
        .push_each("hrisConnectionIds[]", &args.hris_connection_id);
    push_custom_fields(&mut q, &args.custom_field, &args.custom_range_field)?;
    q.push_each("expand[]", args.expand.iter().map(wire_name));
    push_order(&mut q, &args.list.order);
    let facets = args.facet.iter().map(wire_name).collect();
    Ok((q, facets))
}

/// Each status filter's query key with its values, in the spec's order.
fn status_filters(args: &PersonnelSearchArgs) -> [(&'static str, &Vec<ComplianceCheckStatus>); 14] {
    [
        ("complianceStatus[]", &args.compliance_status),
        ("acceptedPoliciesStatus[]", &args.accepted_policies_status),
        ("bgCheckStatus[]", &args.bg_check_status),
        ("identityMfaStatus[]", &args.identity_mfa_status),
        ("securityTrainingStatus[]", &args.security_training_status),
        ("hipaaTrainingStatus[]", &args.hipaa_training_status),
        ("aiAwarenessTrainingStatus[]", &args.ai_awareness_training_status),
        ("offboardingStatus[]", &args.offboarding_status),
        ("agentInstalledStatus[]", &args.agent_installed_status),
        ("passwordManagerStatus[]", &args.password_manager_status),
        ("diskEncryptionStatus[]", &args.disk_encryption_status),
        ("antivirusStatus[]", &args.antivirus_status),
        ("autoUpdatesStatus[]", &args.auto_updates_status),
        ("lockScreenStatus[]", &args.lock_screen_status),
    ]
}

#[cfg(test)]
mod tests;
