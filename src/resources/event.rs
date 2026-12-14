//! `drata event ...` - events: list, get, and PDF download jobs (`job.rs`).
//!
//! Paths: GET /events, GET /events/{eventId}; `download-job` in `job.rs`.
//! Confirmed camelCase fields from spec: `userId`, `connectionId`,
//! `requestDescription`, `testName`, `testId`, `createdAt`.
//!
//! `event list` takes every filter the op declares. `--no-connection` and
//! `--no-user` send `connectionId` / `userId` blank, which the spec reads as
//! "events with no connection / no user". The date range
//! (`--created-at-start`, `--created-at-end`) keeps a lookup from paging the
//! whole tenant.

use crate::cli::EventAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, ordered, print_list_as};
use eyre::Result;
use tracing::{debug, instrument};

pub mod job;

/// The `event list` path with every given filter. Pure.
pub fn list_path(action: &EventAction) -> Option<String> {
    let EventAction::List {
        event_type,
        source,
        category,
        connection_id,
        no_connection,
        user_id,
        no_user,
        workspace_id,
        created_at_start,
        created_at_end,
        expand,
        ..
    } = action
    else {
        return None;
    };
    let mut q = QueryPath::new("/events");
    q.push_opt("type", event_type.as_deref())
        .push_opt("source", source.as_ref().map(wire_name))
        .push_opt("category", category.as_ref().map(wire_name))
        .push_opt("connectionId", *connection_id)
        .push_opt("connectionId", no_connection.then_some(""))
        .push_opt("userId", *user_id)
        .push_opt("userId", no_user.then_some(""))
        .push_opt("workspaceId", *workspace_id)
        .push_opt("createdAtStartDate", created_at_start.as_deref())
        .push_opt("createdAtEndDate", created_at_end.as_deref())
        .push_each("expand[]", expand.iter().map(wire_name));
    Some(q.finish())
}

pub async fn handle(action: &EventAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        EventAction::List {
            all,
            limit,
            list: list_args,
            ..
        } => {
            debug!(all, ?limit, "event list");
            let output = Output {
                all: *all,
                limit: limit.map(|n| n as usize),
            };
            let path = list_path(action).unwrap_or_else(|| "/events".to_string());
            print_list_as(client, config, &path, list_args, output).await
        }
        EventAction::Get {
            event_id,
            expand,
            order,
        } => {
            let mut q = QueryPath::new(path::build("/events/{eventId}", &[&event_id])?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            get(client, config, &ordered(q.finish(), order)).await
        }
        EventAction::DownloadJob { action } => job::handle(action, client, config, confirm).await,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, path: &str) -> Result<()> {
    debug!(path, "event get");
    let resp = client.get(path).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
