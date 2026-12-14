//! `drata event ...` - events (read-only list/get).
//!
//! Paths: GET /events, GET /events/{eventId}.
//! Confirmed camelCase fields from spec: `userId`, `connectionId`,
//! `requestDescription`, `testName`, `testId`, `createdAt`.
//!
//! Download-job creation/status is deferred to `raw` (requires event ID and a
//! multi-step polling workflow; `raw` is sufficient for occasional use).

use crate::cli::EventAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::output::print_value;
use crate::path;
use crate::resources::list::{Output, print_list_as};
use eyre::Result;
use tracing::{debug, instrument};

pub async fn handle(action: &EventAction, client: &DrataClient, config: &Config) -> Result<()> {
    match action {
        EventAction::List {
            all,
            limit,
            list: list_args,
        } => {
            debug!(all, ?limit, "event list");
            let output = Output {
                all: *all,
                limit: limit.map(|n| n as usize),
            };
            print_list_as(client, config, "/events", list_args, output).await
        }
        EventAction::Get { event_id } => get(client, config, event_id).await,
    }
}

// ---------------------------------------------------------------------------
// Verbs
// ---------------------------------------------------------------------------

#[instrument(skip(client, config))]
async fn get(client: &DrataClient, config: &Config, event_id: &str) -> Result<()> {
    debug!(event_id, "event get");
    let resp = client.get(&path::build("/events/{eventId}", &[&event_id])?).await?;
    print_value(&resp, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
