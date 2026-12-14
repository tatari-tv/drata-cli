//! The send step the Phase 15 vendor writes share: `require_writes`, then
//! `confirm`, then the request, then print the body (an empty 2xx prints
//! `null`). The caller builds and checks the body first, so a bad body sends
//! and asks nothing.

use crate::backend::Backend;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::output::print_value;
use crate::spec;
use eyre::{Result, bail};
use serde_json::Value;
use tracing::{debug, instrument};

/// The `--example` skeleton of `method path`'s JSON request body.
pub fn example_skeleton(method: &str, path: &str) -> Result<String> {
    spec::example_for_operation(Backend::Drata, method, path)?
        .ok_or_else(|| eyre::eyre!("operation `{} {}` has no JSON request body", method, path))
}

#[instrument(skip(client, config, confirm, body))]
pub async fn send(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<()> {
    debug!(method, path, "vendor write");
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
