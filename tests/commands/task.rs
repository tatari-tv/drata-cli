//! The command table's task and framework-requirement rows: `task list |
//! create | get | update | run-action | upcoming` and `framework requirement
//! list | create | update | update-legacy`. Part of `tests/commands/table.rs`,
//! split out per noun to keep that file under the 1500-line limit.

use super::*;

pub const TASK_ROWS: &[Row] = &[
    row("GET", "/workspaces/{workspaceId}/tasks", &["task", "list", "1"], Page),
    row(
        "POST",
        "/workspaces/{workspaceId}/tasks",
        &["task", "create", "1", "--title", "t", "--due-date", "2026-01-02"],
        Object,
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/tasks/{taskId}",
        &["task", "get", "1", "2"],
        Object,
    ),
    row(
        "PUT",
        "/workspaces/{workspaceId}/tasks/{taskId}",
        &["task", "update", "1", "2", "--title", "t"],
        Object,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/tasks/{taskId}/actions",
        &["task", "run-action", "1", "2", "--action", "complete"],
        Object,
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/upcoming-tasks",
        &["task", "upcoming", "1"],
        Page,
    ),
    // framework requirements
    row(
        "GET",
        "/workspaces/{workspaceId}/framework-requirements",
        &["framework", "requirement", "list", "1"],
        Page,
    ),
    row(
        "PUT",
        "/workspaces/{workspaceId}/framework-requirements/{frameworkRequirementId}",
        &[
            "framework",
            "requirement",
            "update-legacy",
            "1",
            "2",
            "--data",
            r#"{"customFields":[{"id":1,"value":"v"}]}"#,
        ],
        Object,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements",
        &[
            "framework",
            "requirement",
            "create",
            "1",
            "2",
            "--code",
            "c",
            "--name",
            "n",
        ],
        Object,
    ),
    row(
        "PUT",
        "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}",
        &["framework", "requirement", "update", "1", "2", "3", "--name", "n"],
        Object,
    ),
];
