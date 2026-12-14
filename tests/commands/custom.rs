//! The command table's rows for the Phase 16 and 17 ops: `custom-connection`
//! (the connections, `hris-identity`, `device`, `record`, `session`) and
//! `connection vendor-mapping`.
//! Part of `tests/commands/table.rs`, split out per noun to keep that file
//! under the 1500-line limit. The `custom-connection resource-attribute` row
//! stays in `table.rs`.

use super::*;

/// Two records saved: the 201 body HRIS identity upsert answers, a top-level
/// array with a per-item `statusCode`.
pub const HRIS_RESULTS: &str =
    r#"[{"statusCode": 201, "data": {"id": 1, "identityId": "e1"}}, {"statusCode": 200, "data": null}]"#;

/// Two records saved: the 200 bulk body custom data record and session upsert
/// answer, each row with its `id` and per-item `statusCode`.
pub const CUSTOM_DATA_RESULTS: &str =
    r#"[{"id": "e1", "statusCode": 201, "data": {"id": "e1"}}, {"id": "e2", "statusCode": 200, "data": {"id": "e2"}}]"#;

pub const CUSTOM_ROWS: &[Row] = &[
    // custom connections
    row("GET", "/custom-connections", &["custom-connection", "list"], Page),
    row(
        "GET",
        "/custom-connections/{connectionId}",
        &["custom-connection", "get", "1"],
        Object,
    ),
    row(
        "POST",
        "/custom-connections",
        &["custom-connection", "create", "--name", "HR", "--provider-type", "HRIS"],
        Object,
    ),
    row(
        "PUT",
        "/custom-connections/{connectionId}",
        &["custom-connection", "update", "1", "--description", "d"],
        Object,
    ),
    row(
        "DELETE",
        "/custom-connections/{connectionId}",
        &["custom-connection", "remove", "1"],
        Empty,
    ),
    // HRIS user identities
    row(
        "GET",
        "/custom-connections/{connectionId}/hris-user-identities",
        &["custom-connection", "hris-identity", "list", "1"],
        Page,
    ),
    row(
        "GET",
        "/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}",
        &["custom-connection", "hris-identity", "get", "1", "2"],
        Object,
    ),
    row(
        "POST",
        "/custom-connections/{connectionId}/hris-user-identities",
        &[
            "custom-connection",
            "hris-identity",
            "upsert",
            "1",
            "--identity-id",
            "e1",
        ],
        Json(201, HRIS_RESULTS),
    ),
    row(
        "DELETE",
        "/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}",
        &["custom-connection", "hris-identity", "remove", "1", "2"],
        Empty,
    ),
    // devices
    row(
        "GET",
        "/connections/{connectionId}/devices",
        &["custom-connection", "device", "list", "1"],
        Page,
    ),
    row(
        "POST",
        "/custom-connections/{connectionId}/devices",
        &[
            "custom-connection",
            "device",
            "upsert",
            "1",
            "--personnel-id",
            "5",
            "--platform-name",
            "MACOS",
            "--platform-version",
            "15.1",
        ],
        Object,
    ),
    row(
        "DELETE",
        "/custom-connections/{connectionId}/devices/{deviceId}",
        &["custom-connection", "device", "remove", "1", "2"],
        Empty,
    ),
    // procurement vendor mapping
    row(
        "GET",
        "/connections/{connectionId}/vendor-mapping",
        &["connection", "vendor-mapping", "get", "1"],
        Object,
    ),
    row(
        "PUT",
        "/connections/{connectionId}/vendor-mapping",
        &["connection", "vendor-mapping", "set", "1", "--dry-run-mode", "true"],
        Object,
    ),
    // custom data records
    row(
        "GET",
        "/custom-connections/{connectionId}/resources/{resourceId}/records",
        &["custom-connection", "record", "list", "1", "2"],
        Page,
    ),
    row(
        "POST",
        "/custom-connections/{connectionId}/resources/{resourceId}/records",
        &[
            "custom-connection",
            "record",
            "upsert",
            "1",
            "2",
            "--data",
            r#"{"data": [{"id": "e1"}, {"id": "e2"}]}"#,
        ],
        Json(200, CUSTOM_DATA_RESULTS),
    ),
    row(
        "PUT",
        "/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}",
        &[
            "custom-connection",
            "record",
            "update",
            "1",
            "2",
            "e1",
            "--data",
            r#"{"data": {"name": "J"}}"#,
        ],
        Object,
    ),
    row(
        "DELETE",
        "/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}",
        &["custom-connection", "record", "remove", "1", "2", "e1"],
        Empty,
    ),
    // custom data sessions
    row(
        "GET",
        "/custom-connections/{connectionId}/resources/{resourceId}/sessions",
        &["custom-connection", "session", "list", "1", "2"],
        Page,
    ),
    row(
        "POST",
        "/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}",
        &[
            "custom-connection",
            "session",
            "upsert",
            "1",
            "2",
            "s1",
            "--data",
            r#"{"data": [{"id": "e1"}, {"id": "e2"}]}"#,
        ],
        Json(200, CUSTOM_DATA_RESULTS),
    ),
    row(
        "POST",
        "/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}/actions",
        &[
            "custom-connection",
            "session",
            "run-action",
            "1",
            "2",
            "s1",
            "--action",
            "cancel",
        ],
        Object,
    ),
];
