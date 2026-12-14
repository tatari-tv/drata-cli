//! The command table's audit rows: `audit list | get | create | personnel |
//! request-owners`, `audit request list | get | controls | map-controls |
//! unmap-controls | evidence | evaluate-evidence | evidence-analysis |
//! decide-evidence-analysis` and `audit request dcf-suggestion ...`. Part of
//! `tests/commands/table.rs`, split out per noun to keep that file under the
//! 1500-line limit.

use super::*;

/// One control mapped: the body `audit request map-controls` answers.
pub const CONTROLS_MAPPED: &str =
    r#"{"attached": [{"id": 4, "code": "DCF-4", "name": "c", "controlNumber": 4}], "skipped": []}"#;

/// One control unmapped: the body `audit request unmap-controls` answers.
pub const CONTROLS_UNMAPPED: &str = r#"{"detached": [4], "skipped": []}"#;

/// One request evaluating: the 202 body `audit request evaluate-evidence` answers.
pub const EVALUATE_RESULTS: &str =
    r#"{"data": [{"requestId": 3, "status": "STARTED", "reason": null, "error": null}]}"#;

pub const AUDIT_ROWS: &[Row] = &[
    row("GET", "/workspaces/{workspaceId}/audits", &["audit", "list", "1"], Page),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}",
        &["audit", "get", "1", "2"],
        Object,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/audits",
        &[
            "audit",
            "create",
            "1",
            "--framework-type",
            "SOC_2_TYPE_2",
            "--start-date",
            "2026-01-01",
            "--end-date",
            "2026-12-31",
        ],
        Object,
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/personnel",
        &["audit", "personnel", "1", "2", "--type", "CURRENT_WITHIN_DATE_RANGE"],
        Page,
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/request-owners",
        &["audit", "request-owners", "1", "2"],
        Page,
    ),
    // audit requests
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/requests",
        &["audit", "request", "list", "1", "2"],
        Page,
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}",
        &["audit", "request", "get", "1", "2", "3"],
        Object,
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls",
        &["audit", "request", "controls", "1", "2", "3"],
        Page,
    ),
    row(
        "PUT",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls",
        &["audit", "request", "map-controls", "1", "2", "3", "--control-id", "4"],
        Json(200, CONTROLS_MAPPED),
    ),
    row(
        "DELETE",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls",
        &["audit", "request", "unmap-controls", "1", "2", "3", "--control-id", "4"],
        Json(200, CONTROLS_UNMAPPED),
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence",
        &["audit", "request", "evidence", "1", "2", "3"],
        Page,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/action-evaluate-evidence",
        &["audit", "request", "evaluate-evidence", "1", "2", "--request-id", "3"],
        Json(202, EVALUATE_RESULTS),
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis",
        &["audit", "request", "evidence-analysis", "1", "2", "3"],
        Object,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis/actions",
        &[
            "audit",
            "request",
            "decide-evidence-analysis",
            "1",
            "2",
            "3",
            "--action",
            "ACCEPT_AS_IS",
        ],
        Object,
    ),
    // DCF suggestions
    row(
        "POST",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/action-generate-dcf-suggestions",
        &[
            "audit",
            "request",
            "dcf-suggestion",
            "generate",
            "1",
            "2",
            "--request-id",
            "3",
        ],
        Json(202, DCF_GENERATE_RESULTS),
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/action-accept-dcf-suggestions",
        &[
            "audit",
            "request",
            "dcf-suggestion",
            "accept",
            "1",
            "2",
            "--all-requests",
        ],
        Json(200, DCF_ACCEPT_RESULTS),
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions",
        &["audit", "request", "dcf-suggestion", "list", "1", "2", "3"],
        Page,
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}",
        &["audit", "request", "dcf-suggestion", "get", "1", "2", "3", "4"],
        Object,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}/actions",
        &[
            "audit",
            "request",
            "dcf-suggestion",
            "run-action",
            "1",
            "2",
            "3",
            "4",
            "--action",
            "accept",
        ],
        Object,
    ),
];
