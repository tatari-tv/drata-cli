//! The command table's ticket rows: `control | risk | monitor ticket` and
//! `ticketing-connection`. Part of `tests/commands/table.rs`, split out only
//! to keep that file under the 1500-line limit.

use super::*;

/// One page of ticketing options with no further page.
const OPTIONS_PAGE: &str = r#"{"data": [], "nextPage": null}"#;

pub const TICKET_ROWS: &[Row] = &[
    // control tickets
    row(
        "GET",
        "/workspaces/{workspaceId}/controls/{controlId}/tickets",
        &["control", "ticket", "list", "1", "2"],
        Page,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/controls/{controlId}/ticket-links",
        &["control", "ticket", "link", "1", "2", "https://x.test/T-1"],
        Object,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/controls/{controlId}/tickets",
        &[
            "control",
            "ticket",
            "create",
            "1",
            "2",
            "--connection-id",
            "3",
            "--field",
            "summary",
            "string",
            "s",
        ],
        Object,
    ),
    row(
        "DELETE",
        "/workspaces/{workspaceId}/controls/{controlId}/tickets/{ticketId}",
        &["control", "ticket", "unlink", "1", "2", "3"],
        Empty,
    ),
    // risk tickets
    row(
        "GET",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/tickets",
        &["risk", "ticket", "list", "1", "2"],
        Page,
    ),
    row(
        "POST",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/ticket-links",
        &["risk", "ticket", "link", "1", "2", "https://x.test/T-1"],
        Object,
    ),
    row(
        "POST",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/tickets",
        &[
            "risk",
            "ticket",
            "create",
            "1",
            "2",
            "--connection-id",
            "3",
            "--field",
            "summary",
            "string",
            "s",
        ],
        Object,
    ),
    row(
        "DELETE",
        "/risk-registers/{riskRegisterId}/risks/{riskId}/tickets/{ticketId}",
        &["risk", "ticket", "unlink", "1", "2", "3"],
        Empty,
    ),
    // monitoring test tickets
    row(
        "GET",
        "/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets",
        &["monitor", "ticket", "list", "1", "2"],
        Page,
    ),
    row(
        "GET",
        "/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets/{ticketId}",
        &["monitor", "ticket", "get", "1", "2", "3"],
        Object,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/monitoring-tests/{testId}/ticket-links",
        &["monitor", "ticket", "link", "1", "2", "https://x.test/T-1"],
        Object,
    ),
    row(
        "POST",
        "/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets",
        &[
            "monitor",
            "ticket",
            "create",
            "1",
            "2",
            "--connection-id",
            "3",
            "--field",
            "summary",
            "string",
            "s",
        ],
        Object,
    ),
    row(
        "DELETE",
        "/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets/{ticketId}",
        &["monitor", "ticket", "unlink", "1", "2", "3"],
        Empty,
    ),
    // ticketing connections
    row(
        "GET",
        "/ticketing-connections",
        &["ticketing-connection", "list"],
        Json(200, r#"{"data": []}"#),
    ),
    row(
        "GET",
        "/ticketing-connections/{connectionId}/issue-types",
        &["ticketing-connection", "issue-types", "1"],
        Json(200, r#"{"data": []}"#),
    ),
    row(
        "GET",
        "/ticketing-connections/{connectionId}/issue-types/{issueTypeId}/fields",
        &["ticketing-connection", "issue-type-fields", "1", "10001"],
        Json(200, r#"{"projectId": "10000", "issueTypeId": "10001", "data": []}"#),
    ),
    row(
        "GET",
        "/ticketing-connections/{connectionId}/lists",
        &["ticketing-connection", "lists", "1"],
        Json(200, OPTIONS_PAGE),
    ),
    row(
        "GET",
        "/ticketing-connections/{connectionId}/projects",
        &["ticketing-connection", "projects", "1"],
        Json(200, OPTIONS_PAGE),
    ),
    row(
        "GET",
        "/ticketing-connections/{connectionId}/teams",
        &["ticketing-connection", "teams", "1"],
        Json(200, OPTIONS_PAGE),
    ),
];
