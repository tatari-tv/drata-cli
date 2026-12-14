//! `drata control note list | create | get | update | remove`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/workspaces/{w}/controls/{c}/notes` |
//! | `create` | POST | `.../notes` with `{comment}` |
//! | `get` | GET | `.../notes/{noteId}` |
//! | `update` | PUT | `.../notes/{noteId}` with `{comment}` |
//! | `remove` | DELETE | `.../notes/{noteId}` |
//!
//! The control and note ids are path ids built by `path::build`; the spec types
//! the control id as a number here, so `code:<CODE>` is not accepted.

use super::{skeleton, write};
use crate::cli::{ControlNoteAction, ControlNoteExpand};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use eyre::{Result, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const NOTES: &str = "/workspaces/{workspaceId}/controls/{controlId}/notes";
const NOTE: &str = "/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}";

/// The `--example` skeleton of `create` or `update`, `None` otherwise.
pub fn example_if_requested(action: &ControlNoteAction) -> Option<Result<String>> {
    match action {
        ControlNoteAction::Create { example: true, .. } => Some(skeleton("POST", NOTES)),
        ControlNoteAction::Update { example: true, .. } => Some(skeleton("PUT", NOTE)),
        _ => None,
    }
}

/// The `create` and `update` body: `--data` merged with `--comment`, `comment`
/// required. Pure.
pub fn build_body(comment: Option<&str>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("comment", comment);
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "comment", "--comment")?;
    Ok(body)
}

/// `GET .../notes` with `excludeIds` and `expand[]`. Pure past path building.
pub fn list_path(
    workspace_id: &str,
    control_id: &str,
    exclude_ids: &[String],
    expand: &[ControlNoteExpand],
) -> Result<String> {
    let mut q = QueryPath::new(path::build(NOTES, &[&workspace_id, &control_id])?);
    q.push_each("excludeIds", exclude_ids)
        .push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// `GET .../notes/{noteId}` with `expand[]`. Pure past path building.
pub fn get_path(workspace_id: &str, control_id: &str, note_id: &str, expand: &[ControlNoteExpand]) -> Result<String> {
    let mut q = QueryPath::new(path::build(NOTE, &[&workspace_id, &control_id, &note_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

#[instrument(skip_all)]
pub async fn handle(
    action: &ControlNoteAction,
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
) -> Result<()> {
    match action {
        ControlNoteAction::List {
            workspace_id,
            control_id,
            all,
            exclude_id,
            expand,
            list,
        } => {
            debug!(workspace_id, control_id, "control note list");
            let path = list_path(workspace_id, control_id, exclude_id, expand)?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        ControlNoteAction::Get {
            workspace_id,
            control_id,
            note_id,
            expand,
        } => {
            let resp = client
                .get(&get_path(workspace_id, control_id, note_id, expand)?)
                .await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
        ControlNoteAction::Create {
            workspace_id,
            control_id,
            comment,
            data,
            example: _,
        } => {
            let (workspace_id, control_id) = both(workspace_id, control_id, "create")?;
            let path = path::build(NOTES, &[&workspace_id, &control_id])?;
            let body = build_body(comment.as_deref(), data.as_deref())?;
            write(client, config, confirm, "POST", &path, Some(body)).await
        }
        ControlNoteAction::Update {
            workspace_id,
            control_id,
            note_id,
            comment,
            data,
            example: _,
        } => {
            let (workspace_id, control_id) = both(workspace_id, control_id, "update")?;
            let note_id = note_id
                .as_deref()
                .ok_or_else(|| eyre!("`control note update` requires <NOTE_ID>"))?;
            let path = path::build(NOTE, &[&workspace_id, &control_id, &note_id])?;
            let body = build_body(comment.as_deref(), data.as_deref())?;
            write(client, config, confirm, "PUT", &path, Some(body)).await
        }
        ControlNoteAction::Remove {
            workspace_id,
            control_id,
            note_id,
        } => {
            let path = path::build(NOTE, &[workspace_id, control_id, note_id])?;
            write(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

/// The two ids clap leaves optional so `--example` can stand alone.
fn both<'a>(
    workspace_id: &'a Option<String>,
    control_id: &'a Option<String>,
    verb: &str,
) -> Result<(&'a str, &'a str)> {
    match (workspace_id.as_deref(), control_id.as_deref()) {
        (Some(w), Some(c)) => Ok((w, c)),
        _ => Err(eyre!("`control note {verb}` requires <WORKSPACE_ID> and <CONTROL_ID>")),
    }
}
