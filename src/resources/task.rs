//! `drata task list | create | get | update | run-action | upcoming`.
//!
//! | Command | Method | Path |
//! |---------|--------|------|
//! | `list` | GET | `/workspaces/{w}/tasks` |
//! | `create` | POST | `/workspaces/{w}/tasks` |
//! | `get` | GET | `/workspaces/{w}/tasks/{taskId}` |
//! | `update` | PUT | `/workspaces/{w}/tasks/{taskId}` |
//! | `run-action` | POST | `/workspaces/{w}/tasks/{taskId}/actions` |
//! | `upcoming` | GET | `/workspaces/{w}/upcoming-tasks` |
//!
//! Link lists (`controlIds`, `policyIds`, `riskIds`) are flags; the spec says an
//! empty list on update clears every link, so the update flags take zero values.

use crate::UsageError;
use crate::cli::{TaskAction, TaskActionKind, TaskStatus, TaskType};
use crate::client::DrataClient;
use crate::config::Config;
use crate::confirm::ConfirmFn;
use crate::data::{self, DataSource, Flags};
use crate::output::print_value;
use crate::path;
use crate::query::{QueryPath, wire_name};
use crate::resources::list::{Output, print_list_as};
use crate::spec;
use eyre::{Result, bail, eyre};
use serde_json::Value;
use tracing::{debug, instrument};

const TASKS: &str = "/workspaces/{workspaceId}/tasks";
const TASK: &str = "/workspaces/{workspaceId}/tasks/{taskId}";
const TASK_ACTIONS: &str = "/workspaces/{workspaceId}/tasks/{taskId}/actions";
const UPCOMING: &str = "/workspaces/{workspaceId}/upcoming-tasks";

/// The `--example` skeleton of `create`, `update` or `run-action`, `None` otherwise.
pub fn example_if_requested(action: &TaskAction) -> Option<Result<String>> {
    match action {
        TaskAction::Create { example: true, .. } => Some(skeleton("POST", TASKS)),
        TaskAction::Update { example: true, .. } => Some(skeleton("PUT", TASK)),
        TaskAction::RunAction { example: true, .. } => Some(skeleton("POST", TASK_ACTIONS)),
        _ => None,
    }
}

fn skeleton(method: &str, template: &str) -> Result<String> {
    let text = spec::example_for_operation(crate::backend::Backend::Drata, method, template)?
        .ok_or_else(|| eyre!("operation `{method} {template}` has no JSON request body"))?;
    let value: Value = serde_json::from_str(&text)?;
    Ok(format!("{}\n", serde_json::to_string_pretty(&value)?))
}

/// The task filters of `list` and `upcoming` that are scalars; the caller adds
/// the rest. Pure.
fn push_common(q: &mut QueryPath, status: Option<&TaskStatus>, task_type: Option<&TaskType>) {
    q.push_opt("status", status.map(wire_name))
        .push_opt("taskType", task_type.map(wire_name));
}

/// The `create` body: `--data` merged with the flags; `dueDate` required, and
/// `title` required unless `configurationId` is given (the spec's "required
/// unless"). A missing flag is a `UsageError`, exit 2. Pure.
pub fn build_create(flags: Flags, data: Option<&str>) -> Result<Value> {
    let body = data::merge(data, DataSource::Any, flags)?;
    let usage = |e: eyre::Report| eyre::Report::new(UsageError(e.to_string()));
    data::require(&body, "dueDate", "--due-date").map_err(usage)?;
    if body.get("configurationId").is_none_or(Value::is_null) {
        data::require(&body, "title", "--title (or --configuration-id)").map_err(usage)?;
    }
    Ok(body)
}

/// The `update` body: `--data` merged with the flags; something to change. Pure.
pub fn build_update(flags: Flags, data: Option<&str>) -> Result<Value> {
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require_any(&body, "at least one field to change")
        .map_err(|e| eyre::Report::new(UsageError(e.to_string())))?;
    Ok(body)
}

/// The `run-action` body: `--data` merged with `--action`, which is required. Pure.
pub fn build_action(action: Option<&TaskActionKind>, data: Option<&str>) -> Result<Value> {
    let mut flags = Flags::new();
    flags.set_opt("action", action.map(wire_name));
    let body = data::merge(data, DataSource::Any, flags)?;
    data::require(&body, "action", "--action").map_err(|e| eyre::Report::new(UsageError(e.to_string())))?;
    Ok(body)
}

/// `GET .../tasks/{taskId}` with `expand[]`. Pure past path building.
fn get_path(workspace_id: &str, task_id: &str, expand: &[crate::cli::TaskExpand]) -> Result<String> {
    let mut q = QueryPath::new(path::build(TASK, &[&workspace_id, &task_id])?);
    q.push_each("expand[]", expand.iter().map(wire_name));
    Ok(q.finish())
}

#[instrument(skip_all)]
pub async fn handle(action: &TaskAction, client: &DrataClient, config: &Config, confirm: &ConfirmFn) -> Result<()> {
    match action {
        TaskAction::List {
            workspace_id,
            all,
            expand,
            status,
            assignee_id,
            created_by_id,
            due_date_from,
            due_date_to,
            control_id,
            task_type,
            title,
            description,
            list,
        } => {
            debug!(workspace_id, "task list");
            let mut q = QueryPath::new(path::build(TASKS, &[workspace_id])?);
            q.push_each("expand[]", expand.iter().map(wire_name));
            push_common(&mut q, status.as_ref(), task_type.as_ref());
            q.push_opt("assigneeId", *assignee_id)
                .push_opt("createdById", *created_by_id)
                .push_opt("dueDateFrom", due_date_from.as_deref())
                .push_opt("dueDateTo", due_date_to.as_deref())
                .push_opt("controlId", *control_id)
                .push_opt("title", title.as_deref())
                .push_opt("description", description.as_deref());
            print_list_as(client, config, &q.finish(), list, Output { all: *all, limit: None }).await
        }
        TaskAction::Upcoming {
            workspace_id,
            all,
            status,
            task_type,
            due_date_from,
            due_date_to,
            list,
        } => {
            debug!(workspace_id, "task upcoming");
            let mut q = QueryPath::new(path::build(UPCOMING, &[workspace_id])?);
            push_common(&mut q, status.as_ref(), task_type.as_ref());
            q.push_opt("dueDateFrom", due_date_from.as_deref())
                .push_opt("dueDateTo", due_date_to.as_deref());
            print_list_as(client, config, &q.finish(), list, Output { all: *all, limit: None }).await
        }
        TaskAction::Get {
            workspace_id,
            task_id,
            expand,
        } => {
            let resp = client.get(&get_path(workspace_id, task_id, expand)?).await?;
            print_value(&resp, &config.output_format);
            Ok(())
        }
        TaskAction::Create {
            workspace_id,
            title,
            due_date,
            description,
            assignee_id,
            task_type,
            configuration_id,
            control_id,
            policy_id,
            risk_id,
            data,
            example: _,
        } => {
            let workspace_id = workspace_id
                .as_deref()
                .ok_or_else(|| eyre!("`task create` requires <WORKSPACE_ID>"))?;
            let path = path::build(TASKS, &[&workspace_id])?;
            let mut flags = Flags::new();
            flags
                .set_opt("title", title.as_deref())
                .set_opt("dueDate", due_date.as_deref())
                .set_opt("description", description.as_deref())
                .set_opt("assigneeId", *assignee_id)
                .set_opt("taskType", task_type.as_ref().map(wire_name))
                .set_opt("configurationId", *configuration_id)
                .set_opt("controlIds", control_id.clone())
                .set_opt("policyIds", policy_id.clone())
                .set_opt("riskIds", risk_id.clone());
            let body = build_create(flags, data.as_deref())?;
            write(client, config, confirm, "POST", &path, body).await
        }
        TaskAction::Update {
            workspace_id,
            task_id,
            title,
            due_date,
            description,
            clear_description,
            assignee_id,
            clear_assignee_id,
            control_id,
            policy_id,
            risk_id,
            data,
            example: _,
        } => {
            let (workspace_id, task_id) = both(workspace_id, task_id, "update")?;
            let path = path::build(TASK, &[&workspace_id, &task_id])?;
            let mut flags = Flags::new();
            flags
                .set_opt("title", title.as_deref())
                .set_opt("dueDate", due_date.as_deref())
                .set_opt("description", description.as_deref())
                .set_if("description", *clear_description, Value::Null)
                .set_opt("assigneeId", *assignee_id)
                .set_if("assigneeId", *clear_assignee_id, Value::Null)
                .set_opt("controlIds", control_id.clone())
                .set_opt("policyIds", policy_id.clone())
                .set_opt("riskIds", risk_id.clone());
            let body = build_update(flags, data.as_deref())?;
            write(client, config, confirm, "PUT", &path, body).await
        }
        TaskAction::RunAction {
            workspace_id,
            task_id,
            action,
            data,
            example: _,
        } => {
            let (workspace_id, task_id) = both(workspace_id, task_id, "run-action")?;
            let path = path::build(TASK_ACTIONS, &[&workspace_id, &task_id])?;
            let body = build_action(action.as_ref(), data.as_deref())?;
            write(client, config, confirm, "POST", &path, body).await
        }
    }
}

/// The two ids clap leaves optional so `--example` can stand alone.
fn both<'a>(workspace_id: &'a Option<String>, task_id: &'a Option<String>, verb: &str) -> Result<(&'a str, &'a str)> {
    match (workspace_id.as_deref(), task_id.as_deref()) {
        (Some(w), Some(t)) => Ok((w, t)),
        _ => Err(eyre!("`task {verb}` requires <WORKSPACE_ID> and <TASK_ID>")),
    }
}

/// `require_writes`, confirm, send, print. The caller built and checked the
/// body first, so a bad body sends and asks nothing.
#[instrument(skip(client, config, confirm, body))]
async fn write(
    client: &DrataClient,
    config: &Config,
    confirm: &ConfirmFn,
    method: &str,
    path: &str,
    body: Value,
) -> Result<()> {
    client.require_writes(method, path)?;
    if !confirm(method, path)? {
        bail!("aborted");
    }
    let result = match method {
        "POST" => client.post(path, body).await?,
        "PUT" => client.put(path, body).await?,
        m => bail!("internal: unsupported write {m}"),
    };
    print_value(&result, &config.output_format);
    Ok(())
}

#[cfg(test)]
mod tests;
