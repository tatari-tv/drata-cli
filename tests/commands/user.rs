//! The command table's user rows: `user list | get | roles | role |
//! role-users`, `user assigned-policy list | acknowledge` and `user document
//! list | get | upload | remove`. Part of
//! `tests/commands/table.rs`, split out per noun to keep that file under the
//! 1500-line limit.

use super::*;

pub const USER_ROWS: &[Row] = &[
    row("GET", "/users", &["user", "list"], Page),
    row("GET", "/users/{userId}", &["user", "get", "1"], Object),
    row("GET", "/roles", &["user", "roles"], Page),
    row("GET", "/roles/{roleId}", &["user", "role", "1"], Object),
    row("GET", "/roles/{roleId}/users", &["user", "role-users", "1"], Page),
    // assigned policies
    row(
        "GET",
        "/users/{userId}/assigned-policies",
        &["user", "assigned-policy", "list", "1"],
        Page,
    ),
    row(
        "POST",
        "/users/{userId}/assigned-policies/{policyId}/action-acknowledge",
        &[
            "user",
            "assigned-policy",
            "acknowledge",
            "1",
            "2",
            "--accepted-at",
            "2026-12-01T00:00:00.000Z",
        ],
        Object,
    ),
    // documents
    row(
        "GET",
        "/users/{userId}/documents",
        &["user", "document", "list", "1"],
        Page,
    ),
    row(
        "GET",
        "/users/{userId}/documents/{documentId}",
        &["user", "document", "get", "1", "2"],
        Object,
    ),
    row(
        "POST",
        "/users/{userId}/documents",
        &[
            "user",
            "document",
            "upload",
            "1",
            "--file",
            FIXTURE,
            "--type",
            "SEC_TRAINING",
        ],
        Object,
    ),
    row(
        "DELETE",
        "/users/{userId}/documents/{documentId}",
        &["user", "document", "remove", "1", "2"],
        Empty,
    ),
];
