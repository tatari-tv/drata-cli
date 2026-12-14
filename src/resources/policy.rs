//! `drata policy ...` - policies.
//!
//! Paths: `/policies` (list/create), `/policies/{policyId}` (get/update),
//! plus sub-resources (actions, versions, approval configuration, owner).
//!
//! `create` takes one content source: UPLOADED with `--file` (multipart) or
//! EXTERNAL with `--external-file-id` (JSON). `update` has no owner flag:
//! `ownerId` is not a field of the modify body, and the owner changes through
//! `PUT /policies/{policyId}/owner`. Custom fields (`customFields`, an array of
//! objects) go in `--data` on both.

use crate::cli::{PolicyAction, PolicyCreateArgs, PolicySourceType, PolicyUpdateArgs};
use crate::client::{DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list, print_list_as};
use crate::spec;
use eyre::{Result, bail};
use serde_json::{Value, json};
use tracing::{debug, instrument};

pub fn example_if_requested(action: &PolicyAction) -> Option<Result<String>> {
    match action {
        PolicyAction::Create(args) if args.example => Some(create_example()),
        PolicyAction::Version { action: Some(sub), .. } => version::example_if_requested(sub),
        PolicyAction::RunAction { example, .. } => approval::example_if_requested(Some(*example), None, None),
        PolicyAction::ApprovalConfiguration { action } => approval::example_if_requested(None, Some(action), None),
        PolicyAction::Owner { action } => approval::example_if_requested(None, None, Some(action)),
        _ => None,
    }
}

/// The `create --example` skeleton: the spec's example with `sourceType`
/// EXTERNAL. The spec's example pairs UPLOADED with an `externalFileId`, which
/// no request can send: UPLOADED needs a file part (multipart), and the JSON
/// body this skeleton feeds through `--data` is the EXTERNAL shape.
fn create_example() -> Result<String> {
    let text = spec::example_for_operation(crate::backend::Backend::Drata, "POST", "/policies")?
        .ok_or_else(|| eyre::eyre!("operation `POST /policies` has no JSON request body"))?;
    let mut example: Value = serde_json::from_str(&text)?;
    example["sourceType"] = json!("EXTERNAL");
    Ok(format!("{}\n", serde_json::to_string_pretty(&example)?))
}

/// The request body `create` sends: a file part forces multipart, anything else is JSON.
#[derive(Debug)]
pub enum Payload {
    Multipart(Multipart),
    Json(Value),
}

/// The `create` body: `--data` merged with the given flags, checked against
/// the spec's required fields and its per-source rules before any confirm.
/// `--file` excludes `--data` (clap), so a multipart body is the flags alone.
pub fn build_create(args: &PolicyCreateArgs) -> Result<Payload> {
    let mut flags = Flags::new();
    flags
        .set_opt("name", args.name.as_deref())
        .set_opt("ownerId", args.owner_id)
        .set_opt("sourceType", args.source_type.as_ref().map(source_type_str))
        .set_opt("description", args.description.as_deref())
        .set_opt("renewalDate", args.renewal_date.as_deref())
        .set_opt("externalFileId", args.external_file_id)
        .set_opt("fileName", args.file_name.as_deref())
        .set_opt("disclaimer", args.disclaimer.as_deref())
        .set_opt("requiresAcknowledgement", args.requires_acknowledgement)
        .set_opt("assignedTo", args.assigned_to.as_ref().map(wire_name));
    if !args.group_ids.is_empty() {
        flags.set("groupIds", args.group_ids.clone());
    }
    let body = data::merge(args.data.as_deref(), DataSource::Any, flags)?;
    for (key, flag) in [
        ("name", "--name"),
        ("ownerId", "--owner-id"),
        ("sourceType", "--source-type"),
        ("description", "--description"),
        ("renewalDate", "--renewal-date"),
    ] {
        data::require(&body, key, flag)?;
    }
    let external = body.get("externalFileId").is_some_and(|v| !v.is_null());
    match (body["sourceType"].as_str(), &args.file, external) {
        (Some("UPLOADED"), None, _) => bail!(
            "--source-type UPLOADED requires --file: the policy file is a multipart upload \
             (for an existing external file, use --source-type EXTERNAL --external-file-id <ID>)"
        ),
        (Some("UPLOADED"), Some(_), true) => bail!("--external-file-id is only valid with --source-type EXTERNAL"),
        (Some("EXTERNAL"), Some(_), _) => bail!(
            "--file is only valid with --source-type UPLOADED; an EXTERNAL policy references an \
             existing file with --external-file-id and takes no upload"
        ),
        (Some("EXTERNAL"), None, false) => bail!("--source-type EXTERNAL requires --external-file-id"),
        _ => {}
    }
    check_groups(&body)?;
    let Some(file) = &args.file else {
        return Ok(Payload::Json(body));
    };
    let mut form = Multipart::single("file", file);
    form.add_body_fields(&body)?;
    Ok(Payload::Multipart(form))
}

/// The `update` body: `--data` merged with the given flags. Pure.
pub fn build_update(args: &PolicyUpdateArgs) -> Result<Value> {
    let mut flags = Flags::new();
    flags
        .set_opt("name", args.name.as_deref())
        .set_opt("description", args.description.as_deref())
        .set_opt("disclaimer", args.disclaimer.as_deref())
        .set_if("disclaimer", args.clear_disclaimer, Value::Null)
        .set_opt("renewalDate", args.renewal_date.as_deref())
        .set_opt("renewalSchedule", args.renewal_schedule.as_ref().map(wire_name))
        .set_opt("assignedTo", args.assigned_to.as_ref().map(wire_name))
        .set_opt("notifyGroups", args.notify_groups);
    if !args.group_ids.is_empty() {
        flags.set("groupIds", args.group_ids.clone());
    }
    if !args.control_ids.is_empty() {
        flags.set("controlIds", args.control_ids.clone());
    }
    let body = data::merge(args.data.as_deref(), DataSource::Any, flags)?;
    let given = |k: &str| body.get(k).is_some_and(|v| !v.is_null());
    if given("renewalDate") && given("renewalSchedule") {
        bail!(
            "--renewal-date and --renewal-schedule are mutually exclusive (the server computes the date from the schedule)"
        );
    }
    check_groups(&body)?;
    Ok(body)
}

/// `assignedTo: GROUP` needs a non-empty `groupIds`, the spec's rule on both
/// create and modify. Pure.
fn check_groups(body: &Value) -> Result<()> {
    let groups = body
        .get("groupIds")
        .and_then(Value::as_array)
        .is_some_and(|g| !g.is_empty());
    if body.get("assignedTo").and_then(Value::as_str) == Some("GROUP") && !groups {
        bail!("--assigned-to GROUP requires --group-id (or `groupIds` in --data)");
    }
    Ok(())
}

pub async fn handle(action: &PolicyAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        PolicyAction::List {
            all,
            name,
            status,
            reviewer_user_id,
            reviewer_status,
            expand,
            list: list_args,
        } => {
            debug!(all, expand_len = expand.len(), "policy list");
            let mut q = QueryPath::new("/policies");
            q.push_opt("name", name.as_deref())
                .push_each("statuses[]", status.iter().map(wire_name))
                .push_opt("reviewerUserId", reviewer_user_id.as_deref())
                .push_each("reviewerStatus[]", reviewer_status.iter().map(wire_name))
                .push_each("expand[]", expand.iter().map(wire_name));
            print_list_as(
                client,
                config,
                &q.finish(),
                list_args,
                Output { all: *all, limit: None },
            )
            .await
        }
        PolicyAction::Get { policy_id, expand } => {
            let mut q = QueryPath::new(path::build("/policies/{policyId}", &[&policy_id])?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            get(client, config, &q.finish()).await
        }
        PolicyAction::Create(args) => create(client, config, confirm, args).await,
        PolicyAction::Update(args) => update(client, config, confirm, args).await,
        PolicyAction::Actions { policy_id } => actions(client, config, policy_id).await,
        PolicyAction::RunAction {
            policy_id,
            action,
            reason,
            override_reason,
            data,
            ..
        } => {
            let policy_id = policy_id
                .as_deref()
                .ok_or_else(|| eyre::eyre!("`run-action` requires <POLICY_ID>"))?;
            client.require_writes("POST", &path::build("/policies/{policyId}/actions", &[&policy_id])?)?;
            let body = approval::build_run_action(
                action.as_ref(),
                reason.as_deref(),
                override_reason.as_deref(),
                data.as_deref(),
            )?;
            approval::run_action(client, config, confirm, policy_id, body).await
        }
        PolicyAction::ApprovalConfiguration { action } => {
            approval::approval_configuration(action, client, config, confirm).await
        }
        PolicyAction::Owner { action } => approval::owner(action, client, config, confirm).await,
        PolicyAction::Versions {
            policy_id,
            version,
            current,
            status,
            expand,
            list,
        } => {
            debug!(policy_id, expand_len = expand.len(), "policy versions");
            let mut q = QueryPath::new(path::build("/policies/{policyId}/policy-versions", &[&policy_id])?);
            q.push_opt("version", *version)
                .push_opt("current", *current)
                .push_each("statuses[]", status.iter().map(wire_name))
                .push_each("expand[]", expand.iter().map(wire_name));
            print_list(client, config, &q.finish(), list).await
        }
        PolicyAction::Version { action: Some(sub), .. } => version::handle(sub, client, config, confirm).await,
        PolicyAction::Version {
            policy_id: Some(policy_id),
            version_id: Some(version_id),
            expand,
            action: None,
        } => {
            let mut q = QueryPath::new(path::build(
                "/policies/{policyId}/policy-versions/{policyVersionId}",
                &[&policy_id, &version_id],
            )?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            get(client, config, &q.finish()).await
        }
        PolicyAction::Version { .. } => bail!("`policy version` requires <policy_id> <version_id> or a subcommand"),
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, path: &str) -> Result<()> {
    debug!(path, "policy get");
    let resp = client.get(path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[instrument(skip_all)]
async fn create(client: &DrataClient, config: &Config, confirm: &ConfirmFn, args: &PolicyCreateArgs) -> Result<()> {
    client.require_writes("POST", "/policies")?;
    let payload = build_create(args)?;
    debug!(multipart = matches!(payload, Payload::Multipart(_)), "policy create");
    if !confirm("POST", "/policies")? {
        bail!("aborted");
    }
    let result = match payload {
        Payload::Multipart(form) => client.post_multipart("/policies", &form).await?,
        Payload::Json(body) => client.post("/policies", body).await?,
    };
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip_all)]
async fn update(client: &DrataClient, config: &Config, confirm: &ConfirmFn, args: &PolicyUpdateArgs) -> Result<()> {
    let path = path::build("/policies/{policyId}", &[&args.policy_id])?;
    debug!(path, "policy update");
    client.require_writes("PUT", &path)?;
    let body = build_update(args)?;
    if !confirm("PUT", &path)? {
        bail!("aborted");
    }
    let result = client.put(&path, body).await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config))]
async fn actions(client: &DrataClient, config: &Config, policy_id: &str) -> Result<()> {
    debug!(policy_id, "policy actions");
    // One unpaginated `{data}` envelope: the op takes no query params, `size` included.
    let result = client
        .get(&path::build("/policies/{policyId}/actions", &[&policy_id])?)
        .await?;
    print_value(&result, &config.output_format);
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn source_type_str(st: &PolicySourceType) -> &'static str {
    match st {
        PolicySourceType::Uploaded => "UPLOADED",
        PolicySourceType::External => "EXTERNAL",
    }
}

pub mod approval;
pub mod language;
pub mod version;

#[cfg(test)]
mod tests;
