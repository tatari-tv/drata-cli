//! `drata connection aws | azure | gcp | gitlab ...`: the Standard Connections.
//! One implementation, parameterized by `Provider`: the four specs differ only
//! in the path prefix and the request body.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/<provider>-connections` |
//! | `get` | GET | `/<provider>-connections/{connectionId}` |
//! | `create` | POST | `/<provider>-connections` |
//! | `update` | PUT | `/<provider>-connections/{connectionId}` |
//! | `remove` | DELETE | `/<provider>-connections/{connectionId}` |
//!
//! `create` and `update` bodies carry cloud credentials (an Azure client
//! secret, a GCP service account key, a GitLab token), so they come only from
//! `--data @file` or `--data -`, and nothing here logs, prints or echoes a body.
//! The spec's responses carry no credential field: every credential property is
//! documented "Never returned in any response". The one sensitive-looking field
//! a read returns is the AWS `externalId`, which the operator needs to write the
//! role's trust policy.
//!
//! `connection vendor-mapping get | set` (`mapping.rs`) reads and writes the
//! vendor mapping of a procurement connection (Ironclad, Tropic):
//! `GET | PUT /connections/{connectionId}/vendor-mapping`.

pub mod mapping;

use crate::cli::{
    ConnectionAction, ConnectionBodyArgs, ConnectionExpand, ConnectionGetArgs, ConnectionListArgs, ConnectionVerb,
};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{DataSource, read_data};
use crate::output::print_value;
use crate::path::{self, PathIdFormError};
use crate::query::{QueryPath, wire_name};
use crate::resources::list::print_list;
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Aws,
    Azure,
    Gcp,
    Gitlab,
}

impl Provider {
    /// The collection path, also the spec path template of `list` and `create`.
    pub fn collection(self) -> &'static str {
        match self {
            Provider::Aws => "/aws-connections",
            Provider::Azure => "/azure-connections",
            Provider::Gcp => "/gcp-connections",
            Provider::Gitlab => "/gitlab-connections",
        }
    }

    /// The command noun, for error messages.
    fn noun(self) -> &'static str {
        match self {
            Provider::Aws => "connection aws",
            Provider::Azure => "connection azure",
            Provider::Gcp => "connection gcp",
            Provider::Gitlab => "connection gitlab",
        }
    }

    /// The prefix of the spec's string form of `{connectionId}`, if the
    /// provider has one: AWS, Azure and GCP take a numeric id or a prefixed
    /// natural key; GitLab takes a numeric id only.
    pub fn id_prefix(self) -> Option<&'static str> {
        match self {
            Provider::Aws => Some("roleArn:"),
            Provider::Azure => Some("subscriptionId:"),
            Provider::Gcp => Some("projectId:"),
            Provider::Gitlab => None,
        }
    }

    /// The spec path template of the item ops, for `--example` on `update`.
    fn item_template(self) -> String {
        format!("{}/{{connectionId}}", self.collection())
    }
}

/// Check a `{connectionId}` against the forms the provider's spec accepts: a
/// numeric id, or (AWS, Azure, GCP) the provider's prefix and a non-empty key.
/// A `%` is refused: no accepted form contains one, so it can only be a
/// pre-encoded `/` that `encode_path_segment` would encode a second time. A
/// refusal is a `PathIdFormError` (exit 2). Pure.
pub fn check_connection_id(provider: Provider, connection_id: &str) -> Result<()> {
    if connection_id.parse::<u64>().is_ok() {
        return Ok(());
    }
    let refuse = |message: String| Err(PathIdFormError { message }.into());
    let Some(prefix) = provider.id_prefix() else {
        return refuse(format!(
            "`{}` takes a numeric connection id, got `{connection_id}`",
            provider.noun()
        ));
    };
    match connection_id.strip_prefix(prefix) {
        Some(key) if !key.is_empty() && !key.contains('%') => Ok(()),
        Some(key) if key.contains('%') => refuse(format!(
            "`{}`: pass the connection id unencoded (drata percent-encodes `/` itself), got `{connection_id}`",
            provider.noun()
        )),
        _ => refuse(format!(
            "`{}` takes a numeric connection id or `{prefix}<value>`, got `{connection_id}`",
            provider.noun()
        )),
    }
}

/// `.../{connectionId}`, the id checked and encoded as one path segment.
pub fn item_path(provider: Provider, connection_id: &str) -> Result<String> {
    check_connection_id(provider, connection_id)?;
    path::build(&provider.item_template(), &[&connection_id])
}

/// `GET` collection with `expand[]`. Pure.
pub fn list_path(provider: Provider, expand: &[ConnectionExpand]) -> String {
    let mut q = QueryPath::new(provider.collection().to_string());
    q.push_each("expand[]", expand.iter().map(wire_name));
    q.finish()
}

/// `GET` one connection with `expand[]`.
pub fn get_path(provider: Provider, args: &ConnectionGetArgs) -> Result<String> {
    let mut q = QueryPath::new(item_path(provider, &args.connection_id)?);
    q.push_each("expand[]", args.expand.iter().map(wire_name));
    Ok(q.finish())
}

/// The `--data` body for `create` or `update`: `@file` or `-` only, and a JSON
/// object. An error names the problem, never a value from the body. Reading
/// happens before the confirm and before any request.
pub fn read_body(data: &str) -> Result<Value> {
    let body = read_data(data, DataSource::FileOrStdinOnly)?;
    if !body.is_object() {
        bail!("--data must be a JSON object, got {}", json_kind(&body));
    }
    Ok(body)
}

fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

fn example(method: &str, template: &str) -> Result<String> {
    spec::example_for_operation(crate::backend::Backend::Drata, method, template)?
        .ok_or_else(|| eyre::eyre!("operation `{method} {template}` has no JSON request body"))
}

/// The provider and verb of a Standard Connection action; `None` for
/// `vendor-mapping`, which is not a provider.
fn provider_verb(action: &ConnectionAction) -> Option<(Provider, &ConnectionVerb)> {
    match action {
        ConnectionAction::Aws { verb } => Some((Provider::Aws, verb)),
        ConnectionAction::Azure { verb } => Some((Provider::Azure, verb)),
        ConnectionAction::Gcp { verb } => Some((Provider::Gcp, verb)),
        ConnectionAction::Gitlab { verb } => Some((Provider::Gitlab, verb)),
        ConnectionAction::VendorMapping { .. } => None,
    }
}

pub fn example_if_requested(action: &ConnectionAction) -> Option<Result<String>> {
    if let ConnectionAction::VendorMapping { action } = action {
        return mapping::example_if_requested(action);
    }
    let (provider, verb) = provider_verb(action)?;
    match verb {
        ConnectionVerb::Create(ConnectionBodyArgs { example: true, .. }) => {
            Some(example("POST", provider.collection()))
        }
        ConnectionVerb::Update {
            body: ConnectionBodyArgs { example: true, .. },
            ..
        } => Some(example("PUT", &provider.item_template())),
        _ => None,
    }
}

#[instrument(skip_all)]
pub async fn handle(
    action: &ConnectionAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    if let ConnectionAction::VendorMapping { action } = action {
        return mapping::handle(action, client, config, confirm).await;
    }
    let Some((provider, verb)) = provider_verb(action) else {
        bail!("internal: `connection` action with no provider");
    };
    match verb {
        ConnectionVerb::List(ConnectionListArgs { expand, list }) => {
            let path = list_path(provider, expand);
            debug!(path, noun = provider.noun(), "connection list");
            print_list(client, config, &path, list).await?;
        }
        ConnectionVerb::Get(args) => {
            let path = get_path(provider, args)?;
            debug!(path, noun = provider.noun(), "connection get");
            print_value(&client.get(&path).await?, &config.output_format);
        }
        ConnectionVerb::Create(args) => {
            let Some(data) = args.data.as_deref() else {
                bail!(
                    "`{} create` requires --data @file or - (or use --example)",
                    provider.noun()
                );
            };
            let body = read_body(data)?;
            let path = provider.collection();
            debug!(path, noun = provider.noun(), "connection create");
            client.require_writes("POST", path)?;
            if !confirm("POST", path)? {
                bail!("aborted");
            }
            print_value(&client.post(path, body).await?, &config.output_format);
        }
        ConnectionVerb::Update { connection_id, body } => {
            let (Some(connection_id), Some(data)) = (connection_id, body.data.as_deref()) else {
                bail!(
                    "`{} update` requires <connection_id> and --data @file or - (or use --example)",
                    provider.noun()
                );
            };
            let path = item_path(provider, connection_id)?;
            let payload = read_body(data)?;
            debug!(path, noun = provider.noun(), "connection update");
            client.require_writes("PUT", &path)?;
            if !confirm("PUT", &path)? {
                bail!("aborted");
            }
            print_value(&client.put(&path, payload).await?, &config.output_format);
        }
        ConnectionVerb::Remove { connection_id } => {
            let path = item_path(provider, connection_id)?;
            debug!(path, noun = provider.noun(), "connection remove");
            client.require_writes("DELETE", &path)?;
            if !confirm("DELETE", &path)? {
                bail!("aborted");
            }
            print_value(&client.delete(&path, None).await?, &config.output_format);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
