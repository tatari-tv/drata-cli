//! The command table's rows for the Phase 14 risk ops: `risk note`, `risk
//! library`, `risk remove-many | stats | posture | report`, `risk-category` and
//! `risk-settings`. Part of `tests/commands/table.rs`, split out per noun to
//! keep that file under the 1500-line limit. The older `risk` rows stay in
//! `table.rs`.

use super::*;

pub const RISK_ROWS: &[Row] = &[
    // notes
    row(
        "GET",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/notes",
        &["risk", "note", "list", "1", "2"],
        Page,
    ),
    row(
        "POST",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/notes",
        &["risk", "note", "create", "1", "2", "--comment", "c"],
        Object,
    ),
    row(
        "GET",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}",
        &["risk", "note", "get", "1", "2", "3"],
        Object,
    ),
    row(
        "PUT",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}",
        &["risk", "note", "update", "1", "2", "3", "--comment", "c"],
        Object,
    ),
    row(
        "DELETE",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}",
        &["risk", "note", "remove", "1", "2", "3"],
        Empty,
    ),
    // library
    row(
        "GET",
        "/risk-registers/{riskRegisterId}/risk-library",
        &["risk", "library", "list", "1"],
        Page,
    ),
    row(
        "GET",
        "/risk-registers/{riskRegisterId}/risk-library/{riskLibraryId}",
        &["risk", "library", "get", "1", "2"],
        Object,
    ),
    row(
        "POST",
        "/risk-library/action-copy",
        &[
            "risk",
            "library",
            "copy",
            "--bulk-action-type",
            "COPY_BY_IDS",
            "--register-id",
            "1",
            "--risk-id",
            "LIB-1",
        ],
        Json(201, r#"{"data": []}"#),
    ),
    // register-level reads and the atomic delete
    row(
        "POST",
        "/risk-registers/{riskRegisterId}/risks/action-delete",
        &["risk", "remove-many", "1", "--risk-id", "2", "3"],
        Empty,
    ),
    row(
        "GET",
        "/risk-registers/{riskRegisterId}/risks-stats",
        &["risk", "stats", "1"],
        Object,
    ),
    row(
        "GET",
        "/risk-registers/{riskRegisterId}/risks-posture-over-time",
        &["risk", "posture", "1"],
        Object,
    ),
    row(
        "GET",
        "/risk-registers/{riskRegisterId}/risks-report",
        &["risk", "report", "1"],
        Object,
    ),
    // categories and settings
    row("GET", "/risk-categories", &["risk-category", "list"], Page),
    row(
        "POST",
        "/risk-categories",
        &["risk-category", "create", "--name", "n"],
        Object,
    ),
    row(
        "POST",
        "/risk-categories/action-delete",
        &["risk-category", "remove-many", "--id", "1", "2"],
        Empty,
    ),
    row("GET", "/risk-settings", &["risk-settings", "get"], Object),
];
