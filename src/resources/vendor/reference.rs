//! Vendor-adjacent read nouns: criteria, criteria-creation jobs, questionnaire
//! templates, risk levels, and security reviews across every vendor.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `vendor-criteria list` | GET | `/vendor-criteria` |
//! | `vendor-criteria create` | POST | `/vendor-criteria` |
//! | `vendor-criteria get` | GET | `/vendor-criteria/{criterionId}` |
//! | `vendor-criteria update` | PUT | `/vendor-criteria/{criterionId}` |
//! | `vendor-criteria remove` | DELETE | `/vendor-criteria/{criterionId}` |
//! | `vendor-criteria-creation list` | GET | `/workspaces/{ws}/vendor-criteria-creations` |
//! | `vendor-questionnaire-template list` | GET | `/vendor-questionnaire-templates` |
//! | `vendor-questionnaire-template questions` | GET | `/vendor-questionnaire-templates/{id}/questions` |
//! | `vendor-risk-level list` | GET | `/vendor-risk-levels` |
//! | `vendor-security-review list` | GET | `/vendor-security-reviews` |
//!
//! Every list has a `cursor` param, so each goes through `get_all`.

const CRITERIA: &str = "/vendor-criteria";
const CRITERION: &str = "/vendor-criteria/{criterionId}";

use crate::cli::{
    CriteriaCreationStatus, CriteriaExpand, CriterionType, ImpactLevel, ReviewListExpand, SecurityReviewDecision,
    SecurityReviewStatus, SecurityReviewType, Severity, TemplateCategory, TemplateStatus, VendorCriteriaAction,
    VendorCriteriaCreationAction, VendorQuestionnaireTemplateAction, VendorRisk, VendorRiskLevelAction,
    VendorSecurityReviewsAction,
};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use crate::resources::vendor::security::{decision_str, status_str, type_str};
use crate::resources::vendor::write::{example_skeleton, send};
use eyre::{Result, eyre};
use serde_json::Value;
use tracing::instrument;

/// `GET /vendor-criteria` path. Pure.
#[allow(clippy::too_many_arguments)]
pub fn build_criteria_path(
    name: Option<&str>,
    impact_level: &[ImpactLevel],
    vendor_risk_level_id: &[u64],
    vendor_type_id: &[u64],
    draft: Option<bool>,
    security_review_id: Option<u64>,
    criterion_type: &[CriterionType],
    severity: &[Severity],
    expand: &[CriteriaExpand],
) -> String {
    let mut q = QueryPath::new("/vendor-criteria");
    q.push_opt("name", name)
        .push_each("impactLevels[]", impact_level.iter().map(wire_name))
        .push_each("vendorRiskLevelIds[]", vendor_risk_level_id)
        .push_each("vendorTypeIds[]", vendor_type_id)
        .push_opt("isDraft", draft)
        .push_opt("securityReviewId", security_review_id)
        .push_each("criterionTypes[]", criterion_type.iter().map(wire_name))
        .push_each("severities[]", severity.iter().map(wire_name))
        .push_each("expand[]", expand.iter().map(wire_name));
    q.finish()
}

/// `GET /workspaces/{workspaceId}/vendor-criteria-creations` path. Pure.
pub fn build_criteria_creation_path(workspace_id: &str, status: &[CriteriaCreationStatus]) -> Result<String> {
    let mut q = QueryPath::new(path::build(
        "/workspaces/{workspaceId}/vendor-criteria-creations",
        &[&workspace_id],
    )?);
    q.push_each("statuses[]", status.iter().map(wire_name));
    Ok(q.finish())
}

/// `GET /vendor-questionnaire-templates` path. Pure.
pub fn build_template_path(
    title: Option<&str>,
    status: Option<&TemplateStatus>,
    risk_level: &[VendorRisk],
    category: &[TemplateCategory],
) -> String {
    let mut q = QueryPath::new("/vendor-questionnaire-templates");
    q.push_opt("title", title)
        .push_opt("status", status.map(wire_name))
        .push_each("riskLevels[]", risk_level.iter().map(wire_name))
        .push_each("categories[]", category.iter().map(wire_name));
    q.finish()
}

/// `GET /vendor-questionnaire-templates/{questionnaireId}/questions` path. Pure.
pub fn build_template_questions_path(questionnaire_id: &str) -> Result<String> {
    path::build(
        "/vendor-questionnaire-templates/{questionnaireId}/questions",
        &[&questionnaire_id],
    )
}

/// `GET /vendor-security-reviews` path (all vendors). Pure.
#[allow(clippy::too_many_arguments)]
pub fn build_security_reviews_path(
    status: &[SecurityReviewStatus],
    review_type: &[SecurityReviewType],
    decision: &[SecurityReviewDecision],
    created_from: Option<&str>,
    created_to: Option<&str>,
    updated_from: Option<&str>,
    updated_to: Option<&str>,
    vendor_id: &[u64],
    expand: &[ReviewListExpand],
) -> String {
    let mut q = QueryPath::new("/vendor-security-reviews");
    q.push_each("status[]", status.iter().map(status_str))
        .push_each("type[]", review_type.iter().map(type_str))
        .push_each("decision[]", decision.iter().map(decision_str))
        .push_opt("createdAtFrom", created_from)
        .push_opt("createdAtTo", created_to)
        .push_opt("updatedAtFrom", updated_from)
        .push_opt("updatedAtTo", updated_to)
        .push_each("vendorIds[]", vendor_id)
        .push_each("expand[]", expand.iter().map(wire_name));
    q.finish()
}

/// The `--example` skeleton of `create` or `update`, `None` otherwise.
pub fn criteria_example_if_requested(action: &VendorCriteriaAction) -> Option<Result<String>> {
    match action {
        VendorCriteriaAction::Create { example: true, .. } => Some(example_skeleton("POST", CRITERIA)),
        VendorCriteriaAction::Update { example: true, .. } => Some(example_skeleton("PUT", CRITERION)),
        _ => None,
    }
}

/// The body fields `create` and `update` share: the flags given, `severity`
/// as `null` under `--clear-severity`. Pure.
fn criterion_flags(
    name: Option<&str>,
    description: Option<&str>,
    severity: Option<&Severity>,
    clear_severity: bool,
    vendor_risk_level_id: &[u64],
    vendor_type_id: &[u64],
) -> Flags {
    let mut flags = Flags::new();
    flags
        .set_opt("name", name)
        .set_opt("description", description)
        .set_opt("severity", severity.map(wire_name))
        .set_if("severity", clear_severity, Value::Null);
    if !vendor_risk_level_id.is_empty() {
        flags.set("vendorRiskLevelIds", vendor_risk_level_id.to_vec());
    }
    if !vendor_type_id.is_empty() {
        flags.set("vendorTypeIds", vendor_type_id.to_vec());
    }
    flags
}

/// The `create` body: the flags merged over `--data`; `name`, `description`
/// and `vendorRiskLevelIds` required. Pure.
#[allow(clippy::too_many_arguments)]
pub fn build_criterion_create(
    name: Option<&str>,
    description: Option<&str>,
    severity: Option<&Severity>,
    clear_severity: bool,
    draft: Option<bool>,
    vendor_risk_level_id: &[u64],
    vendor_type_id: &[u64],
    data: Option<&str>,
) -> Result<Value> {
    let mut flags = criterion_flags(
        name,
        description,
        severity,
        clear_severity,
        vendor_risk_level_id,
        vendor_type_id,
    );
    flags.set_opt("isDraft", draft);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "name", "--name")?;
    data::require(&body, "description", "--description")?;
    data::require(&body, "vendorRiskLevelIds", "--vendor-risk-level-id")?;
    Ok(body)
}

/// The `update` body: the flags merged over `--data`; at least one field. Pure.
pub fn build_criterion_update(
    name: Option<&str>,
    description: Option<&str>,
    severity: Option<&Severity>,
    clear_severity: bool,
    vendor_risk_level_id: &[u64],
    vendor_type_id: &[u64],
    data: Option<&str>,
) -> Result<Value> {
    let flags = criterion_flags(
        name,
        description,
        severity,
        clear_severity,
        vendor_risk_level_id,
        vendor_type_id,
    );
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require_any(
        &body,
        "--name, --description, --severity, --clear-severity, --vendor-risk-level-id or --vendor-type-id",
    )?;
    Ok(body)
}

#[instrument(skip_all)]
pub async fn criteria(
    action: &VendorCriteriaAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        VendorCriteriaAction::List {
            name,
            impact_level,
            vendor_risk_level_id,
            vendor_type_id,
            draft,
            security_review_id,
            criterion_type,
            severity,
            expand,
            list,
        } => {
            let path = build_criteria_path(
                name.as_deref(),
                impact_level,
                vendor_risk_level_id,
                vendor_type_id,
                *draft,
                *security_review_id,
                criterion_type,
                severity,
                expand,
            );
            print_list(client, config, &path, list).await
        }
        VendorCriteriaAction::Create {
            name,
            description,
            severity,
            clear_severity,
            draft,
            vendor_risk_level_id,
            vendor_type_id,
            data,
            example: _,
        } => {
            let body = build_criterion_create(
                name.as_deref(),
                description.as_deref(),
                severity.as_ref(),
                *clear_severity,
                *draft,
                vendor_risk_level_id,
                vendor_type_id,
                data.as_deref(),
            )?;
            send(client, config, confirm, "POST", CRITERIA, Some(body)).await
        }
        VendorCriteriaAction::Get { id } => {
            let resp = client.get(&path::build(CRITERION, &[id])?).await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
        VendorCriteriaAction::Update {
            id,
            name,
            description,
            severity,
            clear_severity,
            vendor_risk_level_id,
            vendor_type_id,
            data,
            example: _,
        } => {
            let id = id
                .as_deref()
                .ok_or_else(|| eyre!("`drata vendor-criteria update` requires <ID> (or use --example)"))?;
            let path = path::build(CRITERION, &[&id])?;
            let body = build_criterion_update(
                name.as_deref(),
                description.as_deref(),
                severity.as_ref(),
                *clear_severity,
                vendor_risk_level_id,
                vendor_type_id,
                data.as_deref(),
            )?;
            send(client, config, confirm, "PUT", &path, Some(body)).await
        }
        VendorCriteriaAction::Remove { id } => {
            let path = path::build(CRITERION, &[id])?;
            send(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

#[instrument(skip_all)]
pub async fn criteria_creation(
    action: &VendorCriteriaCreationAction,
    client: &DrataClient,
    config: &Config,
) -> Result<()> {
    let VendorCriteriaCreationAction::List {
        workspace_id,
        status,
        list,
    } = action;
    print_list(
        client,
        config,
        &build_criteria_creation_path(workspace_id, status)?,
        list,
    )
    .await
}

#[instrument(skip_all)]
pub async fn template(action: &VendorQuestionnaireTemplateAction, client: &DrataClient, config: &Config) -> Result<()> {
    let (path, list) = match action {
        VendorQuestionnaireTemplateAction::List {
            title,
            status,
            risk_level,
            category,
            list,
        } => (
            build_template_path(title.as_deref(), status.as_ref(), risk_level, category),
            list,
        ),
        VendorQuestionnaireTemplateAction::Questions { questionnaire_id, list } => {
            (build_template_questions_path(questionnaire_id)?, list)
        }
    };
    print_list(client, config, &path, list).await
}

#[instrument(skip_all)]
pub async fn risk_level(action: &VendorRiskLevelAction, client: &DrataClient, config: &Config) -> Result<()> {
    let VendorRiskLevelAction::List { list } = action;
    print_list(client, config, "/vendor-risk-levels", list).await
}

#[instrument(skip_all)]
pub async fn security_reviews(
    action: &VendorSecurityReviewsAction,
    client: &DrataClient,
    config: &Config,
) -> Result<()> {
    let VendorSecurityReviewsAction::List {
        status,
        review_type,
        decision,
        created_from,
        created_to,
        updated_from,
        updated_to,
        vendor_id,
        expand,
        list,
    } = action;
    let path = build_security_reviews_path(
        status,
        review_type,
        decision,
        created_from.as_deref(),
        created_to.as_deref(),
        updated_from.as_deref(),
        updated_to.as_deref(),
        vendor_id,
        expand,
    );
    print_list(client, config, &path, list).await
}

#[cfg(test)]
mod tests;
