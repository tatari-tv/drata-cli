//! `drata vendor ...` - the curated vendors vertical, end-to-end.
//!
//! This module is the template the later phases copy: a typed `VendorAction`
//! clap enum, typed create/update args, cursor-paginated list filtered through
//! the 3-tier matcher, a `--example` skeleton, and questionnaire sub-commands.
//! Writes (create/update/remove/send) go through the client, which enforces the
//! write guardrail, then through the confirm gate.
//!
//! Phase 4 adds:
//! - `--all` NDJSON streaming on list
//! - `--expand` on list/get (spec: `expand[]` query param)
//! - `--file` multipart upload on vendor documents
//! - confirm-on-mutation gate (POST/PUT/DELETE ask before sending)
//!
//! Drata vendor JSON is camelCase (confirmed against
//! `spec/drata-openapi-v2.json`): `renewalDate`, `recipientEmail`, etc. Bodies
//! are built incrementally with `json!`.

use crate::backend::Backend;
use crate::cli::{
    VendorAction, VendorDocumentType, VendorExpand, VendorListFilters, VendorQuestionnaireAction, VendorSearchArgs,
};
use crate::client::{CURSOR_SIZE_MAX, DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::filter;
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::document;
use crate::resources::list::{listed, print_count, print_list, push_order};
use crate::resources::search;
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
use std::io;
use tracing::{debug, instrument};

/// `drata vendor create --example`: the skeleton of the spec's
/// `POST /vendors` request schema, every property included (only `name` is
/// required).
fn create_example() -> Result<String> {
    spec::full_example_for_operation(Backend::Drata, "POST", "/vendors")?
        .ok_or_else(|| eyre::eyre!("the spec has no JSON request schema for POST /vendors"))
}

/// Returns the skeleton to print if this is a `--example` request, else `None`.
/// Checked before config/auth load so `--example` needs no key.
pub fn example_if_requested(action: &VendorAction) -> Option<Result<String>> {
    match action {
        VendorAction::Create { example: true, .. } => Some(create_example()),
        VendorAction::InherentRisk { action: sub } => inherent::example_if_requested(sub),
        VendorAction::SecurityReview { action: sub } => security::example_if_requested(sub),
        _ => None,
    }
}

pub async fn handle(action: &VendorAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        VendorAction::List {
            patterns,
            all,
            filters,
            list: list_args,
        } => {
            let path = build_list_path(filters);
            if list_args.count {
                if !patterns.is_empty() {
                    bail!(
                        "--count counts every vendor the filters match; name patterns are applied after fetching, so drop them"
                    );
                }
                return print_count(client, config, &listed(path, list_args)).await;
            }
            list(client, config, patterns, *all, &listed(path, list_args)).await
        }
        VendorAction::Get { id, expand } => get(client, config, id, expand).await,
        VendorAction::Create { body, data, example: _ } => {
            create(
                client,
                config,
                confirm,
                body::flags(body, body::Op::Create),
                data.as_deref(),
            )
            .await
        }
        VendorAction::Update {
            id,
            body,
            vendor_type_id,
            clear_vendor_type_id,
            data,
        } => {
            let mut flags = body::flags(body, body::Op::Update);
            flags
                .set_opt("vendorTypeId", *vendor_type_id)
                .set_if("vendorTypeId", *clear_vendor_type_id, Value::Null);
            update(client, config, confirm, id, flags, data.as_deref()).await
        }
        VendorAction::Remove { id } => remove(client, config, confirm, id).await,
        VendorAction::Upload {
            vendor_id,
            file,
            doc_type,
            security_review_id,
        } => {
            upload(
                client,
                config,
                confirm,
                vendor_id,
                file,
                doc_type.as_ref(),
                *security_review_id,
            )
            .await
        }
        VendorAction::Search(args) => {
            let (query, facets) = build_search(args)?;
            search::run(client, config, query, &facets, args.list.count).await
        }
        VendorAction::TrustOverview { vendor_id } => {
            let resp = client.get(&build_trust_overview_path(vendor_id)?).await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
        VendorAction::Stats {
            expand,
            include_archived,
        } => types::stats(client, config, expand, *include_archived).await,
        VendorAction::InherentRisk { action } => inherent::handle(action, client, config, confirm).await,
        VendorAction::Document { action } => document::vendor(action, client, config).await,
        VendorAction::Questionnaire { action } => questionnaire(client, config, confirm, action).await,
        VendorAction::SecurityReview { action } => security::handle(action, client, config, confirm).await,
    }
}

// ---------------------------------------------------------------------------
// CRUD
// ---------------------------------------------------------------------------

/// Build the `GET /vendors` path from the list filters: one bracketed key per
/// value for the array filters, plain keys for the scalars, then `expand[]`.
/// Pure, so the encoding is unit-tested.
fn build_list_path(f: &VendorListFilters) -> String {
    let mut q = QueryPath::new("/vendors");
    q.push_each("statuses[]", f.status.iter().map(wire_name))
        .push_opt("status", f.single_status.as_ref().map(wire_name))
        .push_each("categories[]", f.category.iter().map(wire_name))
        .push_opt("category", f.single_category.as_ref().map(wire_name))
        .push_each("types[]", f.vendor_type.iter().map(wire_name))
        .push_opt("type", f.single_type.as_ref().map(wire_name))
        .push_opt("risk", f.risk.as_ref().map(wire_name))
        .push_opt("impactLevel", f.impact_level.as_ref().map(wire_name))
        .push_opt("renewalDate", f.renewal_date.as_deref())
        .push_opt("renewalScheduleType", f.renewal_schedule_type.as_ref().map(wire_name))
        .push_each("vendorTypeIds[]", &f.vendor_type_id)
        .push_each("vendorUserIds[]", &f.vendor_user_id)
        .push_opt("isSubProcessor", f.sub_processor)
        .push_opt("actionRequired", f.action_required)
        .push_each(
            "nextReviewDeadlineStatus[]",
            f.review_deadline_status.iter().map(wire_name),
        )
        .push_each("expand[]", f.expand.iter().map(wire_name));
    q.finish()
}

/// The `GET /vendors-search` query and the facet wire names. Array filters
/// repeat their bracketed key once per value; scalars are plain keys; custom
/// field filters are indexed. `Err` on a malformed custom field filter. Pure.
fn build_search(args: &VendorSearchArgs) -> Result<(QueryPath, Vec<String>)> {
    let mut q = QueryPath::new("/vendors-search");
    q.push_opt("q", args.q.as_deref())
        .push_each("status[]", args.status.iter().map(wire_name))
        .push_each("category[]", args.category.iter().map(wire_name))
        .push_each("vendorTypeIds[]", &args.vendor_type_id)
        .push_each("vendorUserIds[]", &args.vendor_user_id)
        .push_opt("risk", args.risk.as_ref().map(wire_name))
        .push_opt("impactLevel", args.impact_level.as_ref().map(wire_name))
        .push_opt("isSubProcessor", args.sub_processor)
        .push_opt("actionRequired", args.action_required)
        .push_opt("renewalDateGte", args.renewal_from.as_deref())
        .push_opt("renewalDateLte", args.renewal_to.as_deref())
        .push_opt(
            "renewalScheduleType",
            args.renewal_schedule_type.as_ref().map(wire_name),
        )
        .push_each(
            "nextReviewDeadlineStatus[]",
            args.review_deadline_status.iter().map(wire_name),
        )
        .push_each(
            "securityReviewStatus[]",
            args.security_review_status.iter().map(wire_name),
        )
        .push_each(
            "securityReviewDecision[]",
            args.security_review_decision.iter().map(wire_name),
        )
        .push_each(
            "scheduledQuestionnaireStatus[]",
            args.scheduled_questionnaire_status.iter().map(wire_name),
        )
        .push_each("expand[]", args.expand.iter().map(wire_name));
    search::push_custom_fields(&mut q, &args.custom_field, &args.custom_range_field)?;
    push_order(&mut q, &args.list.order);
    let facets = args.facet.iter().map(wire_name).collect();
    Ok((q, facets))
}

/// `GET /vendors/{vendorId}/trust-overview` path. Pure.
fn build_trust_overview_path(vendor_id: &str) -> Result<String> {
    path::build("/vendors/{vendorId}/trust-overview", &[&vendor_id])
}

/// `GET /vendors/{vendorId}/questionnaires/{questionnaireId}/questions` path. Pure.
fn build_questions_path(vendor_id: &str, questionnaire_id: &str) -> Result<String> {
    path::build(
        "/vendors/{vendorId}/questionnaires/{questionnaireId}/questions",
        &[&vendor_id, &questionnaire_id],
    )
}

#[instrument(skip(client, config))]
async fn list(client: &DrataClient, config: &Config, patterns: &[String], all: bool, path: &str) -> Result<()> {
    debug!(patterns_len = patterns.len(), all, path, "vendor list");
    // --all streams the full tenant export as NDJSON; name-pattern filtering is
    // buffered and does not apply to streaming mode. Reject the combination so
    // the caller cannot silently get a wrong result.
    if all && !patterns.is_empty() {
        bail!(
            "--all and name patterns are mutually exclusive. \
             --all streams the full unfiltered export; \
             omit --all to filter by name patterns."
        );
    }
    if all {
        let mut stdout = io::stdout();
        client.stream_all(path, CURSOR_SIZE_MAX, &mut stdout).await?;
    } else {
        let raw = client.get_all(path, CURSOR_SIZE_MAX).await?;
        let filtered = filter::filter_into(raw, patterns, vendor_name);
        let result = json!({ "data": filtered });
        print_value(&result, &config.output_format);
    }
    Ok(())
}

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, id: &str, expand: &[VendorExpand]) -> Result<()> {
    debug!(id, expand_len = expand.len(), "vendor get");
    let mut q = QueryPath::new(path::build("/vendors/{vendorId}", &[&id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let path = q.finish();
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    client.require_writes("POST", "/vendors")?;
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "name", "--name")?;
    debug!(name = ?body.get("name"), "vendor create");
    if !confirm("POST", "/vendors")? {
        bail!("aborted");
    }
    let result = client.post("/vendors", body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(id, "vendor update");
    let path = path::build("/vendors/{vendorId}", &[&id])?;
    client.require_writes("PUT", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn remove(client: &DrataClient, config: &Config, confirm: &ConfirmFn, id: &str) -> Result<()> {
    debug!(id, "vendor remove");
    let path = path::build("/vendors/{vendorId}", &[&id])?;
    client.require_writes("DELETE", &path)?;
    if !confirm("DELETE", &path)? {
        bail!("aborted");
    }
    let result = client.delete(&path, None).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn upload(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    vendor_id: &str,
    file: &std::path::Path,
    doc_type: Option<&VendorDocumentType>,
    security_review_id: Option<u64>,
) -> Result<()> {
    debug!(vendor_id, file = %file.display(), "vendor upload document");
    let path = path::build("/vendors/{vendorId}/documents", &[&vendor_id])?;
    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }
    // Spec requires the `file` part; `type` and `securityReviewId` are optional.
    let mut form = Multipart::single("file", file);
    form.add_opt_field("type", doc_type.map(wire_name))
        .add_opt_field("securityReviewId", security_review_id.map(|id| id.to_string()));
    let result = client.post_multipart(&path, &form).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

// ---------------------------------------------------------------------------
// Questionnaire subresource
// ---------------------------------------------------------------------------

#[instrument(skip_all)]
async fn questionnaire(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    action: &VendorQuestionnaireAction,
) -> Result<()> {
    match action {
        VendorQuestionnaireAction::List { vendor_id, list } => {
            debug!(vendor_id, "questionnaire list");
            let path = path::build("/vendors/{vendorId}/questionnaires", &[&vendor_id])?;
            print_list(client, config, &path, list).await
        }
        VendorQuestionnaireAction::Get {
            vendor_id,
            questionnaire_id,
        } => {
            debug!(vendor_id, questionnaire_id, "questionnaire get");
            let resp = client
                .get(&path::build(
                    "/vendors/{vendorId}/questionnaires/{questionnaireId}",
                    &[&vendor_id, &questionnaire_id],
                )?)
                .await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
        VendorQuestionnaireAction::Questions {
            vendor_id,
            questionnaire_id,
            list,
        } => {
            debug!(vendor_id, questionnaire_id, "questionnaire questions");
            print_list(
                client,
                config,
                &build_questions_path(vendor_id, questionnaire_id)?,
                list,
            )
            .await
        }
        VendorQuestionnaireAction::Send {
            vendor_id,
            email,
            questionnaire_id,
            security_review_id,
            email_content,
            email_subject,
            data,
        } => {
            debug!(vendor_id, questionnaire_id, "questionnaire send");
            let path = path::build("/vendors/{vendorId}/questionnaires", &[&vendor_id])?;
            let mut flags = Flags::new();
            flags
                .set_opt("email", email.as_deref())
                .set_opt("questionnaireId", *questionnaire_id)
                .set_opt("securityReviewId", *security_review_id)
                .set_opt("emailContent", email_content.as_deref())
                .set_opt("emailSubject", email_subject.as_deref());
            let body = data::merge(data.as_deref(), DataSource::Any, flags)?;
            for (key, flag) in [
                ("email", "--email"),
                ("questionnaireId", "--questionnaire-id"),
                ("securityReviewId", "--security-review-id"),
                ("emailContent", "--email-content"),
            ] {
                data::require(&body, key, flag)?;
            }
            client.require_writes("POST", &path)?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            let result = client.post(&path, body).await?;
            print_value(&result, &config.output_format);
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn vendor_name(value: &Value) -> &str {
    value.get("name").and_then(|v| v.as_str()).unwrap_or("")
}

#[cfg(test)]
mod tests;

pub mod body;
pub mod inherent;
pub mod reference;
pub mod security;
pub mod types;
pub mod write;
