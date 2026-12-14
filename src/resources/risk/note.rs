//! `drata risk note list | create | get | update | remove`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/risk-registers/{r}/risks/{risk}/notes` |
//! | `create` | POST | `.../notes` with `{comment}` |
//! | `get` | GET | `.../notes/{noteId}` |
//! | `update` | PUT | `.../notes/{noteId}` with `{comment}` |
//! | `remove` | DELETE | `.../notes/{noteId}` |
//!
//! The risk id is a number or a code such as `RISK-001`; every id goes through
//! `path::build`.

use super::{example_skeleton, write};
use crate::cli::{RiskNoteAction, RiskNoteExpand};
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

const NOTES: &str = "/risk-registers/{riskRegisterId}/risks/{riskId}/notes";
const NOTE: &str = "/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}";

/// The `--example` skeleton of `create` or `update`, `None` otherwise.
pub fn example_if_requested(action: &RiskNoteAction) -> Option<Result<String>> {
    match action {
        RiskNoteAction::Create { example: true, .. } => Some(example_skeleton("POST", NOTES)),
        RiskNoteAction::Update { example: true, .. } => Some(example_skeleton("PUT", NOTE)),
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

/// `GET .../notes` with `expand[]`. Pure past path building.
pub fn list_path(register_id: &str, risk_id: &str, expand: &[RiskNoteExpand]) -> Result<String> {
    let mut q = QueryPath::new(path::build(NOTES, &[&register_id, &risk_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

/// `GET .../notes/{noteId}` with `expand[]`. Pure past path building.
pub fn get_path(register_id: &str, risk_id: &str, note_id: &str, expand: &[RiskNoteExpand]) -> Result<String> {
    let mut q = QueryPath::new(path::build(NOTE, &[&register_id, &risk_id, &note_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

#[instrument(skip_all)]
pub async fn handle(action: &RiskNoteAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        RiskNoteAction::List {
            register_id,
            risk_id,
            all,
            expand,
            list,
        } => {
            debug!(register_id, risk_id, "risk note list");
            let path = list_path(register_id, risk_id, expand)?;
            print_list_as(client, config, &path, list, Output { all: *all, limit: None }).await
        }
        RiskNoteAction::Get {
            register_id,
            risk_id,
            note_id,
            expand,
        } => {
            let resp = client.get(&get_path(register_id, risk_id, note_id, expand)?).await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
        RiskNoteAction::Create {
            register_id,
            risk_id,
            comment,
            data,
            example: _,
        } => {
            let (register_id, risk_id) = both(register_id, risk_id, "create")?;
            let path = path::build(NOTES, &[&register_id, &risk_id])?;
            let body = build_body(comment.as_deref(), data.as_deref())?;
            write(client, config, confirm, "POST", &path, Some(body)).await
        }
        RiskNoteAction::Update {
            register_id,
            risk_id,
            note_id,
            comment,
            data,
            example: _,
        } => {
            let (register_id, risk_id) = both(register_id, risk_id, "update")?;
            let note_id = note_id
                .as_deref()
                .ok_or_else(|| eyre!("`risk note update` requires <NOTE_ID>"))?;
            let path = path::build(NOTE, &[&register_id, &risk_id, &note_id])?;
            let body = build_body(comment.as_deref(), data.as_deref())?;
            write(client, config, confirm, "PUT", &path, Some(body)).await
        }
        RiskNoteAction::Remove {
            register_id,
            risk_id,
            note_id,
        } => {
            let path = path::build(NOTE, &[register_id, risk_id, note_id])?;
            write(client, config, confirm, "DELETE", &path, None).await
        }
    }
}

/// The two ids clap leaves optional so `--example` can stand alone.
fn both<'a>(register_id: &'a Option<String>, risk_id: &'a Option<String>, verb: &str) -> Result<(&'a str, &'a str)> {
    match (register_id.as_deref(), risk_id.as_deref()) {
        (Some(r), Some(k)) => Ok((r, k)),
        _ => Err(eyre!("`risk note {verb}` requires <REGISTER_ID> and <RISK_ID>")),
    }
}
