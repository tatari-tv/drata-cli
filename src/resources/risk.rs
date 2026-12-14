//! `drata risk ...` - risks in a risk register.
//!
//! Paths are all nested under `/risk-registers/{riskRegisterId}/risks`.
//! Create and update share the body flags (`RiskBodyArgs`): every scalar field
//! has one; the four id-object arrays (`categories`, `owners`, `reviewers`,
//! `controls`) take ids and send `[{"id": N}]`; `customFields` rides `--data`.
//! `update --clear-vendor` sends `vendorId: null`, which makes the risk
//! internal again.
//!
//! The register-level reads (`stats`, `posture`, `report`) and the atomic
//! `remove-many` live here; notes, the library and categories are children.

use crate::UsageError;
use crate::cli::{RiskAction, RiskBodyArgs, RiskExpand, RiskSearchArgs, RiskSearchFacet, RiskTicketAction};
use crate::client::{DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::document;
use crate::resources::list::{Output, print_list_as, push_order};
use crate::resources::search::push_custom_fields;
use crate::resources::{search, ticket};
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
use tracing::{debug, instrument};

pub mod category;
pub mod library;
pub mod note;

const REMOVE_MANY: &str = "/risk-registers/{riskRegisterId}/risks/action-delete";
const MAX_REMOVE_MANY: usize = 300;

pub fn example_if_requested(action: &RiskAction) -> Option<Result<String>> {
    match action {
        RiskAction::Create { example: true, .. } => {
            Some(example_skeleton("POST", "/risk-registers/{riskRegisterId}/risks"))
        }
        RiskAction::Ticket {
            action: RiskTicketAction::Create { args, .. },
        } => ticket::create_example(args, ticket::RISK_CREATE_SPEC_PATH),
        RiskAction::RemoveMany { example: true, .. } => Some(example_skeleton("POST", REMOVE_MANY)),
        RiskAction::Note { action } => note::example_if_requested(action),
        RiskAction::Library { action } => library::example_if_requested(action),
        _ => None,
    }
}

fn example_skeleton(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))
}

pub async fn handle(action: &RiskAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        RiskAction::List { register_id, all, .. } => {
            debug!(register_id, all, "risk list");
            let (path, list) = list_path(action)?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        RiskAction::Get {
            register_id,
            risk_id,
            expand,
        } => get(client, config, register_id, risk_id, expand).await,
        RiskAction::Create {
            register_id,
            body,
            vendor_id,
            data,
            example: _,
        } => {
            let register_id = register_id
                .as_deref()
                .ok_or_else(|| eyre::eyre!("`drata risk create` requires <register_id> (or use --example)"))?;
            let mut flags = body_flags(body);
            flags.set_opt("vendorId", *vendor_id);
            create(client, config, confirm, register_id, flags, data.as_deref()).await
        }
        RiskAction::Update {
            register_id,
            risk_id,
            body,
            vendor_id,
            clear_vendor,
            data,
        } => {
            let mut flags = body_flags(body);
            flags
                .set_opt("vendorId", *vendor_id)
                .set_if("vendorId", *clear_vendor, Value::Null);
            update(client, config, confirm, register_id, risk_id, flags, data.as_deref()).await
        }
        RiskAction::Insights {
            register_id,
            owner_id,
            status,
        } => {
            let mut q = QueryPath::new(path::build(
                "/risk-registers/{riskRegisterId}/insights",
                &[&register_id],
            )?);
            q.push_each("ownerIds[]", owner_id)
                .push_each("status[]", status.iter().map(wire_name));
            insights(client, config, &q.finish()).await
        }
        RiskAction::Upload {
            register_id,
            risk_id,
            files,
        } => upload(client, config, confirm, register_id, risk_id, files).await,
        RiskAction::Remove { register_id, risk_id } => remove(client, config, confirm, register_id, risk_id).await,
        RiskAction::RemoveMany {
            register_id,
            risk_ids,
            data,
            example: _,
        } => {
            let register_id = register_id
                .as_deref()
                .ok_or_else(|| eyre::eyre!("`drata risk remove-many` requires <register_id> (or use --example)"))?;
            let path = path::build(REMOVE_MANY, &[&register_id])?;
            let body = build_remove_many(risk_ids, data.as_deref())?;
            write(client, config, confirm, "POST", &path, Some(body)).await
        }
        RiskAction::Stats {
            register_id,
            classification,
            vendor_linked,
        } => {
            let mut q = QueryPath::new(path::build(
                "/risk-registers/{riskRegisterId}/risks-stats",
                &[&register_id],
            )?);
            q.push_each("classifications[]", classification.iter().map(wire_name))
                .push_opt("vendorLinked", vendor_linked.then_some(true));
            insights(client, config, &q.finish()).await
        }
        RiskAction::Posture {
            register_id,
            owner_id,
            status,
            score_type,
            months,
        } => {
            let mut q = QueryPath::new(path::build(
                "/risk-registers/{riskRegisterId}/risks-posture-over-time",
                &[&register_id],
            )?);
            q.push_each("ownerIds[]", owner_id)
                .push_each("status[]", status.iter().map(wire_name))
                .push_opt("scoreType", score_type.as_ref().map(wire_name))
                .push_opt("months", months.as_ref().map(wire_name));
            insights(client, config, &q.finish()).await
        }
        RiskAction::Report {
            register_id,
            vendor_linked,
        } => {
            let mut q = QueryPath::new(path::build(
                "/risk-registers/{riskRegisterId}/risks-report",
                &[&register_id],
            )?);
            q.push_opt("vendorLinked", vendor_linked.then_some(true));
            insights(client, config, &q.finish()).await
        }
        RiskAction::Note { action } => note::handle(action, client, config, confirm).await,
        RiskAction::Library { action } => library::handle(action, client, config, confirm).await,
        RiskAction::Search(args) => {
            let (query, facets) = build_search(args)?;
            search::run(client, config, query, &facets, args.list.count).await
        }
        RiskAction::Document { action } => document::risk(action, client, config, confirm).await,
        RiskAction::Ticket { action } => {
            let (parent, op) = ticket::risk_target(action)?;
            ticket::handle(client, config, confirm, parent, op).await
        }
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

/// The `risk list` path with every given filter, and its list flags. An error
/// for any other verb. Pure.
pub fn list_path(action: &RiskAction) -> Result<(String, &crate::cli::ListArgs)> {
    let RiskAction::List {
        register_id,
        expand,
        title,
        status,
        treatment_plan,
        min_score,
        max_score,
        vendor_id,
        list,
        ..
    } = action
    else {
        bail!("internal: risk list_path on another verb");
    };
    let mut q = QueryPath::new(path::build("/risk-registers/{riskRegisterId}/risks", &[&register_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name))
        .push_opt("title", title.as_deref())
        .push_opt("status", status.as_ref().map(wire_name))
        .push_opt("treatmentPlan", treatment_plan.as_ref().map(wire_name))
        .push_opt("minScore", *min_score)
        .push_opt("maxScore", *max_score)
        .push_opt("vendorId", *vendor_id);
    Ok((q.finish(), list))
}

#[instrument(skip(client, config))]
async fn get(
    client: &DrataClient,
    config: &Config,
    register_id: &str,
    risk_id: &str,
    expand: &[RiskExpand],
) -> Result<()> {
    debug!(register_id, risk_id, expand_len = expand.len(), "risk get");
    let mut q = QueryPath::new(path::build(
        "/risk-registers/{riskRegisterId}/risks/{riskId}",
        &[&register_id, &risk_id],
    )?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    let path = q.finish();
    let resp = client.get(&path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

/// The body flags the user gave, as body keys (create and update; `vendorId`
/// is the caller's). An id list becomes `[{"id": N}]`. Pure.
pub fn body_flags(body: &RiskBodyArgs) -> Flags {
    let objects =
        |ids: &Vec<u64>| (!ids.is_empty()).then(|| ids.iter().map(|id| json!({ "id": id })).collect::<Vec<_>>());
    let mut flags = Flags::new();
    flags
        .set_opt("title", body.title.as_deref())
        .set_opt("description", body.description.as_deref())
        .set_opt("treatmentPlan", body.treatment_plan.as_ref().map(wire_name))
        .set_opt("treatmentDetails", body.treatment_details.as_deref())
        .set_opt("impact", body.impact)
        .set_opt("likelihood", body.likelihood)
        .set_opt("residualImpact", body.residual_impact)
        .set_opt("residualLikelihood", body.residual_likelihood)
        .set_opt("status", body.status.as_ref().map(wire_name))
        .set_opt("identifiedAt", body.identified_at.as_deref())
        .set_if("identifiedAt", body.clear_identified_at, Value::Null)
        .set_opt("anticipatedCompletionDate", body.anticipated_completion_date.as_deref())
        .set_opt("completionDate", body.completion_date.as_deref())
        .set_opt("categories", objects(&body.category_id))
        .set_opt("owners", objects(&body.owner_id))
        .set_opt("reviewers", objects(&body.reviewer_id))
        .set_opt("controls", objects(&body.control_id));
    flags
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn create(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    register_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(register_id, "risk create");
    let path = path::build("/risk-registers/{riskRegisterId}/risks", &[&register_id])?;
    client.require_writes("POST", &path)?;
    // Spec requires title and description.
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "title", "--title")?;
    data::require(&body, "description", "--description")?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }
    let result = client.post(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    register_id: &str,
    risk_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(register_id, risk_id, "risk update");
    let path = path::build(
        "/risk-registers/{riskRegisterId}/risks/{riskId}",
        &[&register_id, &risk_id],
    )?;
    client.require_writes("PUT", &path)?;
    let body = data::merge(data, DataSource::Any, flags)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config))]
async fn insights(client: &DrataClient, config: &Config, path: &str) -> Result<()> {
    debug!(path, "risk insights");
    let resp = client.get(path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn upload(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    register_id: &str,
    risk_id: &str,
    files: &[std::path::PathBuf],
) -> Result<()> {
    debug!(register_id, risk_id, file_count = files.len(), "risk upload document");
    // The spec's request body is a required `files` array; send each file as a
    // `files` part. Validate before confirming.
    if files.is_empty() {
        bail!("`drata risk upload` requires at least one --file");
    }
    let path = path::build(
        "/risk-registers/{riskRegisterId}/risks/{riskId}/documents",
        &[&register_id, &risk_id],
    )?;
    client.require_writes("POST", &path)?;
    if !confirm("POST", &path)? {
        bail!("aborted");
    }
    let mut form = Multipart::new();
    for file in files {
        form.add_file("files", file.clone());
    }
    let result = client.post_multipart(&path, &form).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm))]
async fn remove(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    register_id: &str,
    risk_id: &str,
) -> Result<()> {
    debug!(register_id, risk_id, "risk remove");
    let path = path::build(
        "/risk-registers/{riskRegisterId}/risks/{riskId}",
        &[&register_id, &risk_id],
    )?;
    client.require_writes("DELETE", &path)?;
    if !confirm("DELETE", &path)? {
        bail!("aborted");
    }
    let result = client.delete(&path, None).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

/// The shared write: `require_writes`, then the confirm, then the send. The
/// caller builds and checks the body first, so a bad body sends and asks
/// nothing. An empty 2xx body prints `null`.
#[instrument(skip(client, config, confirm, body))]
async fn write(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<()> {
    debug!(method, path, "risk write");
    client.require_writes(method, path)?;
    if !confirm(method, path)? {
        bail!("aborted");
    }
    let result = match (method, body) {
        ("POST", Some(b)) => client.post(path, b).await?,
        ("PUT", Some(b)) => client.put(path, b).await?,
        ("DELETE", None) => client.delete(path, None).await?,
        (m, _) => bail!("internal: unsupported write {m}"),
    };
    print_value(&result, &config.output_format);
    Ok(())
}

/// The `remove-many` body: `--data` merged with `--risk-id`; 1 to 300 risks,
/// each a number or a code such as `RISK-001`. A digits-only value is sent as
/// a number. Anything else is a `UsageError`, exit 2, nothing sent. Pure.
pub fn build_remove_many(risk_ids: &[String], data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    if !risk_ids.is_empty() {
        let items: Vec<Value> = risk_ids
            .iter()
            .map(|id| id.parse::<u64>().map_or_else(|_| json!(id), |n| json!(n)))
            .collect();
        flags.set("riskIds", items);
    }
    let body = data::merge(data, DataSource::Any, flags)?;
    let usage = |msg: String| eyre::Report::new(UsageError(msg));
    let ids = body
        .get("riskIds")
        .filter(|v| !v.is_null())
        .ok_or_else(|| usage("requires --risk-id (or `riskIds` in --data)".to_string()))?
        .as_array()
        .ok_or_else(|| usage("`riskIds` must be an array".to_string()))?;
    if ids.is_empty() || ids.len() > MAX_REMOVE_MANY {
        return Err(usage(format!(
            "--risk-id takes 1 to {MAX_REMOVE_MANY} risks per call, got {}; send them in batches",
            ids.len()
        )));
    }
    if let Some(bad) = ids.iter().find(|v| !(v.is_u64() || v.is_string())) {
        return Err(usage(format!(
            "`riskIds` holds a value that is not a number or a code: {bad}"
        )));
    }
    Ok(body)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The search query and the facet wire names. `/risks-search` spans every
/// register; `/risk-registers/{id}/risks-search` is one register and does not
/// accept the `riskRegisterId` facet, so that combination fails before any
/// request. Pure.
fn build_search(args: &RiskSearchArgs) -> Result<(QueryPath, Vec<String>)> {
    if args.register_id.is_some() && args.facet.contains(&RiskSearchFacet::RiskRegisterId) {
        bail!("--facet riskRegisterId is only valid when searching every register (omit --register-id)");
    }
    let base = match &args.register_id {
        Some(id) => path::build("/risk-registers/{riskRegisterId}/risks-search", &[&id])?,
        None => "/risks-search".to_string(),
    };
    let mut q = QueryPath::new(base);
    q.push_opt("q", args.q.as_deref())
        .push_each("status[]", args.status.iter().map(wire_name))
        .push_each("treatmentPlan[]", args.treatment_plan.iter().map(wire_name))
        .push_each("type[]", args.kinds.iter().map(wire_name))
        .push_each("riskRegisterId[]", &args.risk_register_ids)
        .push_opt("inherentScoreGte", args.inherent_score_gte)
        .push_opt("inherentScoreLte", args.inherent_score_lte)
        .push_opt("residualScoreGte", args.residual_score_gte)
        .push_opt("residualScoreLte", args.residual_score_lte)
        .push_each("categories[]", &args.categories)
        .push_each("controls[]", &args.controls)
        .push_each("ownerEmails[]", &args.owner_emails)
        .push_each("reviewerEmails[]", &args.reviewer_emails)
        .push_each("vendorNames[]", &args.vendor_names)
        .push_opt("vendorLinked", args.vendor_linked.then_some(true))
        .push_opt(
            "anticipatedCompletionDateGte",
            args.anticipated_completion_date_gte.as_deref(),
        )
        .push_opt(
            "anticipatedCompletionDateLte",
            args.anticipated_completion_date_lte.as_deref(),
        )
        .push_opt("completedDateGte", args.completed_date_gte.as_deref())
        .push_opt("completedDateLte", args.completed_date_lte.as_deref());
    push_custom_fields(&mut q, &args.custom_field, &args.custom_range_field)?;
    q.push_each("expand[]", args.expand.iter().map(wire_name));
    push_order(&mut q, &args.list.order);
    let facets = args.facet.iter().map(wire_name).collect();
    Ok((q, facets))
}

#[cfg(test)]
mod tests;
