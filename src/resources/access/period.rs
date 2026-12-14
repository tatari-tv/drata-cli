//! `drata access-review period ...`: review periods, the applications scoped
//! into one, and the period's evidence package. Only one period may be active
//! on the account at a time; `create`'s confirm prompt says so. The evidence
//! package is a short-lived signed URL in a JSON body, printed and never
//! downloaded.

use super::{example, merged, require};
use crate::cli::{
    AccessReviewActionKind, AccessReviewPeriodAction, AccessReviewPeriodAppAction, AccessReviewPeriodStatus,
    PeriodAppRef, ReviewedApplication,
};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data;
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use eyre::{Result, bail};
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use tracing::{debug, instrument};

const COLLECTION: &str = "/access-review-periods";
const ITEM_TEMPLATE: &str = "/access-review-periods/{periodId}";
const APP_TEMPLATE: &str = "/access-review-periods/{periodId}/applications/{reviewAppId}";
const ITEM_ACTIONS_TEMPLATE: &str = "/access-review-periods/{periodId}/actions";
const APP_ACTIONS_TEMPLATE: &str = "/access-review-periods/{periodId}/applications/{reviewAppId}/actions";

/// `/access-review-periods/{p}`. Pure.
pub fn item_path(period_id: u64) -> Result<String> {
    path::build(ITEM_TEMPLATE, &[&period_id])
}

/// `/access-review-periods/{p}/actions`. Pure.
pub fn actions_path(period_id: u64) -> Result<String> {
    path::build(ITEM_ACTIONS_TEMPLATE, &[&period_id])
}

/// `/access-review-periods/{p}/evidence-package`. Pure.
pub fn evidence_package_path(period_id: u64) -> Result<String> {
    path::build("/access-review-periods/{periodId}/evidence-package", &[&period_id])
}

/// `/access-review-periods/{p}/applications/{r}`. Pure.
pub fn app_path(target: &PeriodAppRef) -> Result<String> {
    path::build(APP_TEMPLATE, &[&target.period_id, &target.review_app_id])
}

/// `/access-review-periods/{p}/applications/{r}/actions`. Pure.
pub fn app_actions_path(target: &PeriodAppRef) -> Result<String> {
    path::build(APP_ACTIONS_TEMPLATE, &[&target.period_id, &target.review_app_id])
}

/// `/access-review-periods/{p}/applications/{r}/users`. Pure.
pub fn app_users_path(target: &PeriodAppRef) -> Result<String> {
    path::build(
        "/access-review-periods/{periodId}/applications/{reviewAppId}/users",
        &[&target.period_id, &target.review_app_id],
    )
}

/// `GET` the period list, filtered by status. Pure.
pub fn list_path(status: Option<&AccessReviewPeriodStatus>) -> String {
    let mut q = QueryPath::new(COLLECTION);
    q.push_opt("status", status.map(wire_name));
    q.finish()
}

/// The `create` body: the dates and one entry per `--application`, each with
/// its reviewers. An application given twice is rejected: it would be scoped
/// in twice with competing reviewers. `--data` is the starting body; the
/// dates and applications are required in the merged body.
pub fn build_create_body(
    starting_date: Option<&str>,
    ending_date: Option<&str>,
    applications: &[ReviewedApplication],
    data: Option<&str>,
) -> Result<Value> {
    let mut seen = HashSet::new();
    if let Some(dup) = applications.iter().find(|a| !seen.insert(a.application_id)) {
        bail!("application {} is given twice in --application", dup.application_id);
    }
    let mut built = Map::new();
    if let Some(start) = starting_date {
        built.insert("startingDate".to_string(), json!(start));
    }
    if let Some(end) = ending_date {
        built.insert("endingDate".to_string(), json!(end));
    }
    if !applications.is_empty() {
        let applications: Vec<Value> = applications
            .iter()
            .map(|a| json!({ "applicationId": a.application_id, "reviewersIds": a.reviewer_ids }))
            .collect();
        built.insert("applications".to_string(), json!(applications));
    }
    let body = merged(data, Value::Object(built))?;
    data::require(&body, "startingDate", "--starting-date")?;
    data::require(&body, "endingDate", "--ending-date")?;
    data::require(&body, "applications", "--application")?;
    Ok(body)
}

/// The period `run-action` body (`POST .../{p}/actions`): `--data` merged with
/// `--action`, which is required in the merged body.
pub fn build_action_body(action: Option<&AccessReviewActionKind>, data: Option<&str>) -> Result<Value> {
    let built = match action {
        Some(action) => json!({ "action": wire_name(action) }),
        None => json!({}),
    };
    let body = merged(data, built)?;
    data::require(&body, "action", "--action")?;
    Ok(body)
}

/// The application `run-action` body (`POST .../applications/{r}/actions`):
/// `--data` merged with the given flags. `markUnreviewedUsersOutOfScope` is
/// sent only when the flag is set (or `--data` has it); leaving it out is the
/// spec's "reject with 409 while unreviewed users remain".
pub fn build_app_action_body(
    action: Option<&AccessReviewActionKind>,
    mark_unreviewed_out_of_scope: bool,
    data: Option<&str>,
) -> Result<Value> {
    let mut built = Map::new();
    if let Some(action) = action {
        built.insert("action".to_string(), json!(wire_name(action)));
    }
    if mark_unreviewed_out_of_scope {
        built.insert("markUnreviewedUsersOutOfScope".to_string(), json!(true));
    }
    let body = merged(data, Value::Object(built))?;
    data::require(&body, "action", "--action")?;
    Ok(body)
}

/// The application `update` body: `--data` merged with the reviewers that
/// replace the current ones, which are required in the merged body.
pub fn build_app_update_body(reviewer_ids: &[u64], data: Option<&str>) -> Result<Value> {
    let built = if reviewer_ids.is_empty() {
        json!({})
    } else {
        json!({ "reviewersIds": reviewer_ids })
    };
    let body = merged(data, built)?;
    data::require(&body, "reviewersIds", "--reviewer-id")?;
    Ok(body)
}

/// What the confirm prompt says for `create`. Pure.
pub fn create_prompt() -> String {
    format!("{COLLECTION} (starts a review period; only one may be active on the account at a time)")
}

/// What the confirm prompt says for the application `run-action`: with
/// `markUnreviewedUsersOutOfScope` in the body, every unreviewed user is swept
/// to OUT_OF_SCOPE as the calling key's user. Read from the body about to be
/// sent, so `--data` gets it too. Pure.
pub fn app_action_prompt(path: &str, body: &Value) -> String {
    if body.get("markUnreviewedUsersOutOfScope") == Some(&Value::Bool(true)) {
        format!("{path} (marks every NOT_REVIEWED user OUT_OF_SCOPE, recorded as this API key's user)")
    } else {
        path.to_string()
    }
}

pub fn example_if_requested(action: &AccessReviewPeriodAction) -> Option<Result<String>> {
    match action {
        AccessReviewPeriodAction::Create { example: true, .. } => Some(example("POST", COLLECTION)),
        AccessReviewPeriodAction::RunAction { example: true, .. } => Some(example("POST", ITEM_ACTIONS_TEMPLATE)),
        AccessReviewPeriodAction::App {
            action: AccessReviewPeriodAppAction::Update { example: true, .. },
        } => Some(example("PUT", APP_TEMPLATE)),
        AccessReviewPeriodAction::App {
            action: AccessReviewPeriodAppAction::RunAction { example: true, .. },
        } => Some(example("POST", APP_ACTIONS_TEMPLATE)),
        _ => None,
    }
}

/// Resolve the optional `--example` ids into a `PeriodAppRef`.
fn period_app_ref(period_id: Option<u64>, review_app_id: Option<u64>, verb: &str) -> Result<PeriodAppRef> {
    Ok(PeriodAppRef {
        period_id: require(period_id, "<period_id>", verb)?,
        review_app_id: require(review_app_id, "<review_app_id>", verb)?,
    })
}

#[instrument(skip_all)]
pub async fn handle(
    action: &AccessReviewPeriodAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        AccessReviewPeriodAction::List { status, list } => {
            let path = list_path(status.as_ref());
            debug!(path, "access-review period list");
            print_list(client, config, &path, list).await?;
        }
        AccessReviewPeriodAction::Get { period_id } => {
            let path = item_path(*period_id)?;
            debug!(path, "access-review period get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        AccessReviewPeriodAction::Create {
            starting_date,
            ending_date,
            applications,
            data,
            example: _,
        } => {
            client.require_writes("POST", COLLECTION)?;
            let body = build_create_body(
                starting_date.as_deref(),
                ending_date.as_deref(),
                applications,
                data.as_deref(),
            )?;
            debug!(path = COLLECTION, "access-review period create");
            if !confirm("POST", &create_prompt())? {
                bail!("aborted");
            }
            print_value(&client.post(COLLECTION, body).await?, &config.output_format);
        }
        AccessReviewPeriodAction::RunAction {
            target,
            action,
            data,
            example: _,
        } => {
            let path = actions_path(require(target.period_id, "<period_id>", "period run-action")?)?;
            debug!(path, "access-review period run-action");
            client.require_writes("POST", &path)?;
            let body = build_action_body(action.as_ref(), data.as_deref())?;
            if !confirm("POST", &path)? {
                bail!("aborted");
            }
            print_value(&client.post(&path, body).await?, &config.output_format);
        }
        AccessReviewPeriodAction::App { action } => handle_app(action, client, config, confirm).await?,
        AccessReviewPeriodAction::EvidencePackage { period_id } => {
            let path = evidence_package_path(*period_id)?;
            debug!(path, "access-review period evidence-package");
            print_value(&client.get(&path).await?, &config.output_format);
        }
    }
    Ok(())
}

async fn handle_app(
    action: &AccessReviewPeriodAppAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        AccessReviewPeriodAppAction::Get(target) => {
            let path = app_path(target)?;
            debug!(path, "access-review period app get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        AccessReviewPeriodAppAction::Update {
            target,
            reviewer_ids,
            data,
            example: _,
        } => {
            let target = period_app_ref(target.period_id, target.review_app_id, "period app update")?;
            let path = app_path(&target)?;
            debug!(path, "access-review period app update");
            client.require_writes("PUT", &path)?;
            let body = build_app_update_body(reviewer_ids, data.as_deref())?;
            if !confirm("PUT", &path)? {
                bail!("aborted");
            }
            print_value(&client.put(&path, body).await?, &config.output_format);
        }
        AccessReviewPeriodAppAction::RunAction {
            target,
            action,
            mark_unreviewed_out_of_scope,
            data,
            example: _,
        } => {
            let target = period_app_ref(target.period_id, target.review_app_id, "period app run-action")?;
            let path = app_actions_path(&target)?;
            debug!(path, "access-review period app run-action");
            client.require_writes("POST", &path)?;
            let body = build_app_action_body(action.as_ref(), *mark_unreviewed_out_of_scope, data.as_deref())?;
            if !confirm("POST", &app_action_prompt(&path, &body))? {
                bail!("aborted");
            }
            print_value(&client.post(&path, body).await?, &config.output_format);
        }
        AccessReviewPeriodAppAction::Users { target, list } => {
            let path = app_users_path(target)?;
            debug!(path, "access-review period app users");
            print_list(client, config, &path, list).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
