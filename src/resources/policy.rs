//! `drata policy ...` - policies.
//!
//! Paths: `/policies` (list/create), `/policies/{policyId}` (get/update),
//! plus sub-resources (actions, versions, approval-configuration).
//! Confirmed camelCase: `ownerId`, `sourceType`, `renewalDate`, `policyVersionId`.
//! Enum field promoted to `clap::ValueEnum`: `sourceType` (UPLOADED/EXTERNAL).
//!
//! Phase 4 adds: `--all` NDJSON streaming, `--expand`, confirm-on-mutation,
//! and `--file` multipart upload (for UPLOADED source type on create).

use crate::cli::{PolicyAction, PolicySourceType};
use crate::client::{DrataClient, Multipart};
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::expand::append_expand;
use crate::output::print_value;
use crate::path;
use crate::resources::list::{Output, print_list, print_list_as};
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

pub fn example_if_requested(action: &PolicyAction) -> Option<Result<String>> {
    match action {
        PolicyAction::Create { example: true, .. } => Some(example_skeleton("POST", "/policies")),
        PolicyAction::Version { action: Some(sub), .. } => version::example_if_requested(sub),
        _ => None,
    }
}

fn example_skeleton(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, path)?
        .ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))
}

pub async fn handle(action: &PolicyAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        PolicyAction::List {
            all,
            expand,
            list: list_args,
        } => {
            debug!(all, expand_len = expand.len(), "policy list");
            let path = append_expand("/policies", expand);
            print_list_as(client, config, &path, list_args, Output { all: *all, limit: None }).await
        }
        PolicyAction::Get { policy_id, expand } => get(client, config, policy_id, expand).await,
        PolicyAction::Create {
            name,
            owner_id,
            source_type,
            description,
            renewal_date,
            file,
            data,
            example: _,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt("ownerId", *owner_id)
                .set_opt("sourceType", source_type.as_ref().map(source_type_str))
                .set_opt("description", description.as_deref())
                .set_opt("renewalDate", renewal_date.as_deref());
            create(client, config, confirm, flags, file.as_deref(), data.as_deref()).await
        }
        PolicyAction::Update {
            policy_id,
            name,
            owner_id,
            description,
            renewal_date,
            data,
        } => {
            let mut flags = Flags::new();
            flags
                .set_opt("name", name.as_deref())
                .set_opt("description", description.as_deref())
                .set_opt("renewalDate", renewal_date.as_deref())
                .set_opt("ownerId", *owner_id);
            update(client, config, confirm, policy_id, flags, data.as_deref()).await
        }
        PolicyAction::Actions { policy_id } => actions(client, config, policy_id).await,
        PolicyAction::Versions {
            policy_id,
            expand,
            list,
        } => {
            debug!(policy_id, expand_len = expand.len(), "policy versions");
            let path = append_expand(
                &path::build("/policies/{policyId}/policy-versions", &[&policy_id])?,
                expand,
            );
            print_list(client, config, &path, list).await
        }
        PolicyAction::Version { action: Some(sub), .. } => version::handle(sub, client, config, confirm).await,
        PolicyAction::Version {
            policy_id: Some(policy_id),
            version_id: Some(version_id),
            action: None,
        } => get_version(client, config, policy_id, version_id).await,
        PolicyAction::Version { .. } => bail!("`policy version` requires <policy_id> <version_id> or a subcommand"),
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, policy_id: &str, expand: &[String]) -> Result<()> {
    debug!(policy_id, expand_len = expand.len(), "policy get");
    let path = append_expand(&path::build("/policies/{policyId}", &[&policy_id])?, expand);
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
    file: Option<&std::path::Path>,
    data: Option<&str>,
) -> Result<()> {
    client.require_writes("POST", "/policies")?;
    debug!(has_file = file.is_some(), "policy create");
    // Spec requires name, ownerId, sourceType, renewalDate, and description for
    // both the JSON and multipart shapes. Validate before confirming.
    let body = data::merge(data, DataSource::Any, flags)?;
    for (key, flag) in [
        ("name", "--name"),
        ("ownerId", "--owner-id"),
        ("sourceType", "--source-type"),
        ("description", "--description"),
        ("renewalDate", "--renewal-date"),
    ] {
        data::require(&body, key, flag)?;
    }
    // When a file is provided, use multipart upload. --file is only valid with
    // sourceType UPLOADED. EXTERNAL policies use an externalFileId, not a file
    // upload.
    let form = match file {
        Some(path) => {
            if body["sourceType"] == "EXTERNAL" {
                bail!(
                    "--file is only valid for UPLOADED policies. \
                     EXTERNAL policies reference an existing file via --source-type external \
                     and do not accept a file upload. Remove --file or change --source-type."
                );
            }
            let mut form = Multipart::single("file", path);
            for key in ["name", "ownerId", "sourceType", "description", "renewalDate"] {
                let value = match &body[key] {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                form.add_field(key, value);
            }
            Some(form)
        }
        None => None,
    };
    if !confirm("POST", "/policies")? {
        bail!("aborted");
    }
    let result = match form {
        Some(form) => client.post_multipart("/policies", &form).await?,
        None => client.post("/policies", body).await?,
    };
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config, confirm, flags, data))]
async fn update(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    policy_id: &str,
    flags: Flags,
    data: Option<&str>,
) -> Result<()> {
    debug!(policy_id, "policy update");
    let path = path::build("/policies/{policyId}", &[&policy_id])?;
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
async fn actions(client: &DrataClient, config: &Config, policy_id: &str) -> Result<()> {
    debug!(policy_id, "policy actions");
    // One unpaginated `{data}` envelope: the op takes no query params, `size` included.
    let result = client
        .get(&path::build("/policies/{policyId}/actions", &[&policy_id])?)
        .await?;
    print_value(&result, &config.output_format);
    Ok(())
}

#[instrument(skip(client, config))]
async fn get_version(client: &DrataClient, config: &Config, policy_id: &str, version_id: &str) -> Result<()> {
    debug!(policy_id, version_id, "policy version get");
    let resp = client
        .get(&path::build(
            "/policies/{policyId}/policy-versions/{policyVersionId}",
            &[&policy_id, &version_id],
        )?)
        .await?;
    print_value(&resp, &config.output_format);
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

pub mod language;
pub mod version;

#[cfg(test)]
mod tests;
