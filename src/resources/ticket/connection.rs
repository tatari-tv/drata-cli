//! `drata ticketing-connection ...`: the ticketing connections a ticket can be
//! created through, and the projects, issue types, fields, lists and teams a
//! `ticket create` names. Read-only.
//!
//! | Verb | Path | Paging |
//! |------|------|--------|
//! | `list` | `/ticketing-connections` | none |
//! | `issue-types` | `/ticketing-connections/{connectionId}/issue-types` | none |
//! | `issue-type-fields` | `.../issue-types/{issueTypeId}/fields` | none |
//! | `lists` | `/ticketing-connections/{connectionId}/lists` | `nextPage` |
//! | `projects` | `/ticketing-connections/{connectionId}/projects` | `nextPage` |
//! | `teams` | `/ticketing-connections/{connectionId}/teams` | `nextPage` |
//!
//! The unpaged ops print the body as returned. The `nextPage` ops drain every
//! page (`DrataClient::get_all_next_page`) and print `{"data": [...]}`.

use crate::cli::TicketingConnectionAction;
use crate::client::DrataClient;
use crate::config::Config;
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use eyre::Result;
use serde_json::json;
use tracing::{debug, instrument};

/// The spec `size` maximum on `projects`, `lists` and `teams`.
const OPTIONS_PAGE_SIZE: u32 = 500;

/// A request this module sends: an unpaged GET, or a `nextPage` drain.
#[derive(Debug, PartialEq, Eq)]
enum Request {
    Get(String),
    Drain(String),
}

/// The request for one verb, query params appended. Pure.
fn request(action: &TicketingConnectionAction) -> Result<Request> {
    Ok(match action {
        TicketingConnectionAction::List => Request::Get("/ticketing-connections".to_string()),
        TicketingConnectionAction::IssueTypes {
            connection_id,
            project_id,
            project_name,
            external_workspace_id,
        } => {
            let mut q = QueryPath::new(path::build(
                "/ticketing-connections/{connectionId}/issue-types",
                &[&connection_id],
            )?);
            q.push_opt("projectId", project_id.as_ref())
                .push_opt("projectName", project_name.as_ref())
                .push_opt("externalWorkspaceId", external_workspace_id.as_ref());
            Request::Get(q.finish())
        }
        TicketingConnectionAction::IssueTypeFields {
            connection_id,
            issue_type_id,
            project_id,
            project_name,
            list_id,
            team_id,
            external_workspace_id,
            organization,
        } => {
            let mut q = QueryPath::new(path::build(
                "/ticketing-connections/{connectionId}/issue-types/{issueTypeId}/fields",
                &[&connection_id, &issue_type_id],
            )?);
            q.push_opt("projectId", project_id.as_ref())
                .push_opt("projectName", project_name.as_ref())
                .push_opt("listId", list_id.as_ref())
                .push_opt("teamId", team_id.as_ref())
                .push_opt("externalWorkspaceId", external_workspace_id.as_ref())
                .push_opt("organization", organization.as_ref());
            Request::Get(q.finish())
        }
        TicketingConnectionAction::Lists {
            connection_id,
            search,
            directory_id,
            directory_type,
        } => {
            let mut q = QueryPath::new(path::build(
                "/ticketing-connections/{connectionId}/lists",
                &[&connection_id],
            )?);
            q.push_opt("search", search.as_ref())
                .push_opt("directoryId", directory_id.as_ref())
                .push_opt("directoryType", directory_type.as_ref().map(wire_name));
            Request::Drain(q.finish())
        }
        TicketingConnectionAction::Projects {
            connection_id,
            search,
            external_workspace_id,
        } => {
            let mut q = QueryPath::new(path::build(
                "/ticketing-connections/{connectionId}/projects",
                &[&connection_id],
            )?);
            q.push_opt("search", search.as_ref())
                .push_opt("externalWorkspaceId", external_workspace_id.as_ref());
            Request::Drain(q.finish())
        }
        TicketingConnectionAction::Teams { connection_id, search } => {
            let mut q = QueryPath::new(path::build(
                "/ticketing-connections/{connectionId}/teams",
                &[&connection_id],
            )?);
            q.push_opt("search", search.as_ref());
            Request::Drain(q.finish())
        }
    })
}

#[instrument(skip(client, config))]
pub async fn handle(action: &TicketingConnectionAction, client: &DrataClient, config: &Config) -> Result<()> {
    let req = request(action)?;
    debug!(?req, "ticketing-connection");
    let result = match req {
        Request::Get(path) => client.get(&path).await?,
        Request::Drain(path) => json!({ "data": client.get_all_next_page(&path, OPTIONS_PAGE_SIZE).await? }),
    };
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
