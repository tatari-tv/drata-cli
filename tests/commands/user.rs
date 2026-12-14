//! The command table's user rows: `user list | get | roles | role |
//! role-users` and `user assigned-policy list | acknowledge`. Part of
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
];
