//! Appendix B4 (evidence, personnel, policies, users, assets, devices,
//! events), the rows Phase 3 closes. B4-28 and B4-35 sit in the parent file.

use super::{FIXTURE, help_about, long_help_of, test_config};
use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::Cli;
use drata_cli::client::DrataClient;
use drata_cli::confirm::default_confirm;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// What one dispatch did.
struct Sent {
    result: eyre::Result<()>,
    requests: Vec<wiremock::Request>,
}

impl Sent {
    /// The one request, after asserting success.
    fn one(self, argv: &[&str]) -> wiremock::Request {
        self.result.unwrap_or_else(|e| panic!("{argv:?}: {e:#}"));
        assert_eq!(self.requests.len(), 1, "{argv:?}: exactly one request");
        self.requests.into_iter().next().expect("one request")
    }

    /// The error, after asserting nothing was sent.
    fn refused(self, argv: &[&str]) -> String {
        assert!(
            self.requests.is_empty(),
            "{argv:?}: sent {} requests",
            self.requests.len()
        );
        format!("{:#}", self.result.expect_err(&format!("{argv:?} must fail")))
    }
}

/// Dispatch `argv` with `--yes` against a server answering `{"id": 1}`.
async fn exchange(argv: &[&str]) -> Sent {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"id": 1, "data": [], "pagination": {"cursor": null}})),
        )
        .mount(&server)
        .await;
    let cli = Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()).chain(["--yes"]))
        .unwrap_or_else(|e| panic!("{argv:?} parses: {e}"));
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    let result = drata_cli::dispatch(&cli, &client, &config, &default_confirm(true)).await;
    let requests = server.received_requests().await.unwrap_or_default();
    Sent { result, requests }
}

async fn send_one(argv: &[&str]) -> wiremock::Request {
    exchange(argv).await.one(argv)
}

fn body(req: &wiremock::Request) -> Value {
    serde_json::from_slice(&req.body).unwrap_or_else(|e| panic!("JSON body: {e}"))
}

fn pairs(req: &wiremock::Request) -> Vec<(String, String)> {
    req.url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

/// `req`'s query holds every `(key, value)` in `want`.
fn has_query(req: &wiremock::Request, want: &[(&str, &str)]) {
    let got = pairs(req);
    for (k, v) in want {
        assert!(
            got.iter().any(|(gk, gv)| gk == k && gv == v),
            "`{k}={v}` missing from {:?}",
            req.url.query()
        );
    }
}

/// The text of a multipart body's field `name` (every value, in order).
fn form_values(req: &wiremock::Request, name: &str) -> Vec<String> {
    let raw = String::from_utf8_lossy(&req.body);
    let marker = format!("name=\"{name}\"\r\n\r\n");
    raw.match_indices(&marker)
        .map(|(i, m)| {
            let rest = &raw[i + m.len()..];
            rest[..rest.find("\r\n").unwrap_or(rest.len())].to_string()
        })
        .collect()
}

/// A spec component schema's property names.
fn schema_keys(name: &str) -> BTreeSet<String> {
    Backend::Drata
        .spec()
        .expect("spec parses")
        .pointer(&format!("/components/schemas/{name}/properties"))
        .and_then(Value::as_object)
        .unwrap_or_else(|| panic!("no schema {name}"))
        .keys()
        .cloned()
        .collect()
}

const POLICY_CREATE: &[&str] = &[
    "policy",
    "create",
    "--name",
    "n",
    "--owner-id",
    "1",
    "--description",
    "d",
    "--renewal-date",
    "2027-01-01",
];

fn policy_create(extra: &[&'static str]) -> Vec<&'static str> {
    POLICY_CREATE.iter().chain(extra).copied().collect()
}

/// B4-01: `policy update` has no `--owner-id`: `ownerId` is not a field of
/// the modify body, so the flag is gone (removed, not redirected), and every
/// key the flags can send is a schema key.
#[tokio::test]
async fn b4_01() {
    let err = Cli::try_parse_from(["drata", "policy", "update", "1", "--owner-id", "5"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument, "{err}");
    let argv = [
        "policy",
        "update",
        "1",
        "--name",
        "n",
        "--description",
        "d",
        "--disclaimer",
        "x",
        "--renewal-schedule",
        "ONE_YEAR",
        "--assigned-to",
        "GROUP",
        "--group-id",
        "3",
        "--notify-groups",
        "true",
        "--control-id",
        "4",
    ];
    let sent = body(&send_one(&argv).await);
    let keys: BTreeSet<String> = sent.as_object().expect("object").keys().cloned().collect();
    let schema = schema_keys("PolicyModifyRequestPublicV2Dto");
    assert!(keys.is_subset(&schema), "{keys:?} not within {schema:?}");
    assert!(!keys.contains("ownerId"));
}

/// B4-02: an EXTERNAL policy sends `externalFileId`, and without it is
/// refused before any request.
#[tokio::test]
async fn b4_02() {
    let argv = policy_create(&["--source-type", "EXTERNAL", "--external-file-id", "2055"]);
    let req = send_one(&argv).await;
    assert_eq!(body(&req)["externalFileId"], 2055);
    assert_eq!(body(&req)["sourceType"], "EXTERNAL");
    let argv = policy_create(&["--source-type", "EXTERNAL"]);
    let err = exchange(&argv).await.refused(&argv);
    assert!(err.contains("--external-file-id"), "{err}");
}

/// B4-03: `evidence update --file` adds an artifact, so it needs `--filed-at`
/// and `--renewal-schedule-type` (and `--renewal-date` when CUSTOM), and can
/// send them with `--owner-id` beside the file part.
#[tokio::test]
async fn b4_03() {
    let base = ["evidence", "update", "1", "2", "--file", FIXTURE];
    let err = exchange(&base).await.refused(&base);
    assert!(err.contains("--filed-at"), "{err}");
    let custom: Vec<&str> = base
        .iter()
        .copied()
        .chain(["--filed-at", "2026-11-01", "--renewal-schedule-type", "CUSTOM"])
        .collect();
    let err = exchange(&custom).await.refused(&custom);
    assert!(err.contains("--renewal-date"), "{err}");
    let full: Vec<&str> = custom
        .iter()
        .copied()
        .chain(["--renewal-date", "2027-06-01", "--owner-id", "9"])
        .collect();
    let req = send_one(&full).await;
    assert_eq!(req.method.as_str(), "PUT");
    assert_eq!(form_values(&req, "filedAt"), ["2026-11-01"]);
    assert_eq!(form_values(&req, "renewalScheduleType"), ["CUSTOM"]);
    assert_eq!(form_values(&req, "renewalDate"), ["2027-06-01"]);
    assert_eq!(form_values(&req, "ownerId"), ["9"]);
}

/// B4-04: `evidence create --renewal-schedule-type CUSTOM` needs and sends
/// `--renewal-date`.
#[tokio::test]
async fn b4_04() {
    let argv = [
        "evidence",
        "create",
        "1",
        "--name",
        "n",
        "--renewal-schedule-type",
        "CUSTOM",
    ];
    let err = exchange(&argv).await.refused(&argv);
    assert!(err.contains("--renewal-date"), "{err}");
    let argv = [
        "evidence",
        "create",
        "1",
        "--name",
        "n",
        "--renewal-schedule-type",
        "CUSTOM",
        "--renewal-date",
        "2027-01-01",
    ];
    let req = send_one(&argv).await;
    assert_eq!(
        body(&req),
        json!({"name": "n", "renewalScheduleType": "CUSTOM", "renewalDate": "2027-01-01"})
    );
}

/// B4-05: an UPLOADED policy without `--file` is refused, not sent as JSON
/// with no file.
#[tokio::test]
async fn b4_05() {
    let argv = policy_create(&["--source-type", "UPLOADED"]);
    let err = exchange(&argv).await.refused(&argv);
    assert!(err.contains("requires --file"), "{err}");
    let argv = policy_create(&["--source-type", "UPLOADED", "--file", FIXTURE]);
    let req = send_one(&argv).await;
    assert_eq!(form_values(&req, "sourceType"), ["UPLOADED"]);
}

/// B4-06: `policy create` sends `disclaimer`, `fileName`,
/// `requiresAcknowledgement`, `assignedTo` and `groupIds`.
#[tokio::test]
async fn b4_06() {
    let argv = policy_create(&[
        "--source-type",
        "EXTERNAL",
        "--external-file-id",
        "5",
        "--disclaimer",
        "x",
        "--file-name",
        "p.pdf",
        "--requires-acknowledgement",
        "true",
        "--assigned-to",
        "GROUP",
        "--group-id",
        "3",
        "4",
    ]);
    let sent = body(&send_one(&argv).await);
    assert_eq!(sent["disclaimer"], "x");
    assert_eq!(sent["fileName"], "p.pdf");
    assert_eq!(sent["requiresAcknowledgement"], true);
    assert_eq!(sent["assignedTo"], "GROUP");
    assert_eq!(sent["groupIds"], json!([3, 4]));
}

/// B4-07: `policy update` sends `disclaimer` (and clears it), `renewalSchedule`,
/// `assignedTo`, `groupIds`, `notifyGroups` and `controlIds`.
#[tokio::test]
async fn b4_07() {
    let argv = [
        "policy",
        "update",
        "1",
        "--clear-disclaimer",
        "--renewal-schedule",
        "SIX_MONTHS",
        "--assigned-to",
        "GROUP",
        "--group-id",
        "3",
        "--notify-groups",
        "true",
        "--control-id",
        "7",
        "8",
    ];
    assert_eq!(
        body(&send_one(&argv).await),
        json!({
            "disclaimer": null,
            "renewalSchedule": "SIX_MONTHS",
            "assignedTo": "GROUP",
            "groupIds": [3],
            "notifyGroups": true,
            "controlIds": [7, 8],
        })
    );
}

/// B4-08: `policy list` filters on `name`, `statuses[]`, `reviewerUserId` and
/// `reviewerStatus[]`.
#[tokio::test]
async fn b4_08() {
    let argv = [
        "policy",
        "list",
        "--name",
        "Backup",
        "--status",
        "ACTIVE",
        "OUTDATED",
        "--reviewer-user-id",
        "12",
        "--reviewer-status",
        "APPROVED",
    ];
    has_query(
        &send_one(&argv).await,
        &[
            ("name", "Backup"),
            ("statuses[]", "ACTIVE"),
            ("statuses[]", "OUTDATED"),
            ("reviewerUserId", "12"),
            ("reviewerStatus[]", "APPROVED"),
        ],
    );
}

/// B4-09: `policy versions` filters on `version`, `current` and `statuses[]`.
#[tokio::test]
async fn b4_09() {
    let argv = [
        "policy",
        "versions",
        "1",
        "--version",
        "3",
        "--current",
        "false",
        "--status",
        "DRAFT",
    ];
    has_query(
        &send_one(&argv).await,
        &[("version", "3"), ("current", "false"), ("statuses[]", "DRAFT")],
    );
}

/// B4-10: `policy version <p> <v>` takes `--expand`.
#[tokio::test]
async fn b4_10() {
    let argv = ["policy", "version", "1", "2", "--expand", "owner", "languages"];
    let req = send_one(&argv).await;
    assert_eq!(req.url.path(), "/policies/1/policy-versions/2");
    has_query(&req, &[("expand[]", "owner"), ("expand[]", "languages")]);
}

/// B4-11: `personnel update` sends `customFields` from `--data`, merged with
/// the flags.
#[tokio::test]
async fn b4_11() {
    let argv = [
        "personnel",
        "update",
        "1",
        "--started-at",
        "2026-01-01",
        "--data",
        r#"{"customFields": [{"id": 8, "value": "Finance"}]}"#,
    ];
    assert_eq!(
        body(&send_one(&argv).await),
        json!({"customFields": [{"id": 8, "value": "Finance"}], "startedAt": "2026-01-01"})
    );
}

/// B4-12: OUT_OF_SCOPE needs `notHumanReason`, checked on the merged body
/// before any request.
#[tokio::test]
async fn b4_12() {
    for argv in [
        vec!["personnel", "update", "1", "--employment-status", "OUT_OF_SCOPE"],
        vec![
            "personnel",
            "update",
            "1",
            "--data",
            r#"{"employmentStatus": "OUT_OF_SCOPE"}"#,
        ],
    ] {
        let err = exchange(&argv).await.refused(&argv);
        assert!(err.contains("--not-human-reason"), "{err}");
    }
    let argv = [
        "personnel",
        "update",
        "1",
        "--employment-status",
        "OUT_OF_SCOPE",
        "--not-human-reason",
        "a shared mailbox",
    ];
    assert_eq!(body(&send_one(&argv).await)["notHumanReason"], "a shared mailbox");
}

/// B4-13: `personnel list` filters on `employmentStatus[]` and
/// `complianceStatus[]`.
#[tokio::test]
async fn b4_13() {
    let argv = [
        "personnel",
        "list",
        "--employment-status",
        "CURRENT_EMPLOYEE",
        "--compliance-status",
        "FAIL",
        "NOT_ASSESSED",
    ];
    has_query(
        &send_one(&argv).await,
        &[
            ("employmentStatus[]", "CURRENT_EMPLOYEE"),
            ("complianceStatus[]", "FAIL"),
            ("complianceStatus[]", "NOT_ASSESSED"),
        ],
    );
}

const DEVICE_FILTERS: [&str; 8] = [
    "--external-id",
    "e1",
    "--mac-address",
    "aa:bb",
    "--serial-number",
    "SN1",
    "--source-type",
    "JAMF",
];

const DEVICE_QUERY: [(&str, &str); 4] = [
    ("externalId", "e1"),
    ("macAddress", "aa:bb"),
    ("serialNumber", "SN1"),
    ("sourceType", "JAMF"),
];

/// B4-14: `device list` filters on `externalId`, `macAddress`,
/// `serialNumber`, `sourceType` and `personnelId`.
#[tokio::test]
async fn b4_14() {
    let argv: Vec<&str> = ["device", "list", "--personnel-id", "4"]
        .into_iter()
        .chain(DEVICE_FILTERS)
        .collect();
    let req = send_one(&argv).await;
    has_query(&req, &DEVICE_QUERY);
    has_query(&req, &[("personnelId", "4")]);
}

/// B4-15: `device for-personnel` takes the same four filters.
#[tokio::test]
async fn b4_15() {
    let argv: Vec<&str> = ["device", "for-personnel", "4"]
        .into_iter()
        .chain(DEVICE_FILTERS)
        .collect();
    let req = send_one(&argv).await;
    assert_eq!(req.url.path(), "/personnel/4/devices");
    has_query(&req, &DEVICE_QUERY);
}

/// B4-16: `evidence list` filters on `name` and `statuses[]`.
#[tokio::test]
async fn b4_16() {
    let argv = [
        "evidence", "list", "1", "--name", "Training", "--status", "EXPIRED", "READY",
    ];
    has_query(
        &send_one(&argv).await,
        &[("name", "Training"), ("statuses[]", "EXPIRED"), ("statuses[]", "READY")],
    );
}

const ARTIFACT: [&str; 6] = [
    "--filed-at",
    "2026-11-01",
    "--renewal-schedule-type",
    "ONE_YEAR",
    "--owner-id",
    "9",
];

/// B4-17: `evidence create` sends `controlIds`, `implementationGuidance`,
/// `renewalDate`, `url` and `ticketUrl` from flags, and `base64File` from
/// `--data`.
#[tokio::test]
async fn b4_17() {
    let argv: Vec<&str> = [
        "evidence",
        "create",
        "1",
        "--name",
        "n",
        "--control-id",
        "3",
        "4",
        "--implementation-guidance",
        "g",
        "--renewal-date",
        "2027-01-01",
        "--url",
        "https://example.com/a",
    ]
    .into_iter()
    .chain(ARTIFACT)
    .collect();
    let sent = body(&send_one(&argv).await);
    assert_eq!(sent["controlIds"], json!([3, 4]));
    assert_eq!(sent["implementationGuidance"], "g");
    assert_eq!(sent["renewalDate"], "2027-01-01");
    assert_eq!(sent["url"], "https://example.com/a");
    let argv: Vec<&str> = ["evidence", "create", "1", "--name", "n", "--ticket-url", "https://t/1"]
        .into_iter()
        .chain(ARTIFACT)
        .collect();
    assert_eq!(body(&send_one(&argv).await)["ticketUrl"], "https://t/1");
    let argv: Vec<&str> = [
        "evidence",
        "create",
        "1",
        "--name",
        "n",
        "--data",
        r#"{"base64File": "QQ=="}"#,
    ]
    .into_iter()
    .chain(ARTIFACT)
    .collect();
    assert_eq!(body(&send_one(&argv).await)["base64File"], "QQ==");
}

/// B4-18: `evidence update` sends `ownerId` (alone: it changes independently),
/// `filedAt`, `renewalDate`, `controlIds`, `implementationGuidance`, `url` and
/// `ticketUrl`.
#[tokio::test]
async fn b4_18() {
    let argv = ["evidence", "update", "1", "2", "--owner-id", "9"];
    assert_eq!(body(&send_one(&argv).await), json!({"ownerId": 9}));
    let argv = [
        "evidence",
        "update",
        "1",
        "2",
        "--url",
        "https://example.com/a",
        "--filed-at",
        "2026-11-01",
        "--renewal-schedule-type",
        "ONE_YEAR",
        "--renewal-date",
        "2027-01-01",
        "--control-id",
        "3",
        "--implementation-guidance",
        "g",
    ];
    assert_eq!(
        body(&send_one(&argv).await),
        json!({
            "url": "https://example.com/a",
            "filedAt": "2026-11-01",
            "renewalScheduleType": "ONE_YEAR",
            "renewalDate": "2027-01-01",
            "controlIds": [3],
            "implementationGuidance": "g",
        })
    );
    let argv = [
        "evidence",
        "update",
        "1",
        "2",
        "--ticket-url",
        "https://t/1",
        "--filed-at",
        "2026-11-01",
        "--renewal-schedule-type",
        "ONE_YEAR",
    ];
    assert_eq!(body(&send_one(&argv).await)["ticketUrl"], "https://t/1");
}

/// B4-19: `asset list` filters on `assetClassType`, `assetType`,
/// `assetProvider`, `userId` and `employmentStatus`.
#[tokio::test]
async fn b4_19() {
    let argv = [
        "asset",
        "list",
        "--asset-class-type",
        "SOFTWARE",
        "--asset-type",
        "VIRTUAL",
        "--asset-provider",
        "MICROSOFT_365",
        "--user-id",
        "5",
        "--employment-status",
        "FORMER_EMPLOYEE",
    ];
    has_query(
        &send_one(&argv).await,
        &[
            ("assetClassType", "SOFTWARE"),
            ("assetType", "VIRTUAL"),
            ("assetProvider", "MICROSOFT_365"),
            ("userId", "5"),
            ("employmentStatus", "FORMER_EMPLOYEE"),
        ],
    );
}

const ASSET_CREATE: [&str; 12] = [
    "asset",
    "create",
    "--name",
    "n",
    "--description",
    "d",
    "--asset-type",
    "VIRTUAL",
    "--asset-class-types",
    "SOFTWARE",
    "--owner-id",
    "1",
];

/// B4-20: `asset create` sends `associatedId`, `removedAt`, `externalId`,
/// `externalOwnerId`, and `customFields` from `--data`.
#[tokio::test]
async fn b4_20() {
    let argv: Vec<&str> = ASSET_CREATE
        .into_iter()
        .chain([
            "--associated-id",
            "C02",
            "--removed-at",
            "2026-01-02T03:04:05.000Z",
            "--external-id",
            "i-1",
            "--external-owner-id",
            "acct-1",
            "--data",
            r#"{"customFields": [{"id": 8, "value": 12}]}"#,
        ])
        .collect();
    let sent = body(&send_one(&argv).await);
    assert_eq!(sent["associatedId"], "C02");
    assert_eq!(sent["removedAt"], "2026-01-02T03:04:05.000Z");
    assert_eq!(sent["externalId"], "i-1");
    assert_eq!(sent["externalOwnerId"], "acct-1");
    assert_eq!(sent["customFields"], json!([{"id": 8, "value": 12}]));
}

/// B4-21: `asset update` sends `ownerId`, `assetClassTypes`, and
/// `customFields` from `--data`.
#[tokio::test]
async fn b4_21() {
    let argv = [
        "asset",
        "update",
        "1",
        "--owner-id",
        "7",
        "--asset-class-types",
        "HARDWARE",
        "PERSONNEL",
        "--data",
        r#"{"customFields": [{"id": 8, "value": 12}]}"#,
    ];
    assert_eq!(
        body(&send_one(&argv).await),
        json!({
            "ownerId": 7,
            "assetClassTypes": ["HARDWARE", "PERSONNEL"],
            "customFields": [{"id": 8, "value": 12}],
        })
    );
}

/// B4-22: `user list` filters on `firstName`, `lastName` and `expand[]`.
#[tokio::test]
async fn b4_22() {
    let argv = [
        "user",
        "list",
        "--first-name",
        "Ada",
        "--last-name",
        "L",
        "--expand",
        "roles",
    ];
    has_query(
        &send_one(&argv).await,
        &[("firstName", "Ada"), ("lastName", "L"), ("expand[]", "roles")],
    );
}

/// B4-23: `user get` takes `--expand`.
#[tokio::test]
async fn b4_23() {
    let argv = ["user", "get", "1", "--expand", "backgroundChecks", "identities"];
    has_query(
        &send_one(&argv).await,
        &[("expand[]", "backgroundChecks"), ("expand[]", "identities")],
    );
}

/// B4-24: `user roles` and `user role` take `--expand permissions`.
#[tokio::test]
async fn b4_24() {
    for argv in [
        vec!["user", "roles", "--expand", "permissions"],
        vec!["user", "role", "2", "--expand", "permissions"],
    ] {
        has_query(&send_one(&argv).await, &[("expand[]", "permissions")]);
    }
}

/// B4-25: `user role-users` filters on `firstName`, `lastName` and `expand[]`.
#[tokio::test]
async fn b4_25() {
    let argv = [
        "user",
        "role-users",
        "2",
        "--first-name",
        "Ada",
        "--last-name",
        "L",
        "--expand",
        "personnel",
    ];
    let req = send_one(&argv).await;
    assert_eq!(req.url.path(), "/roles/2/users");
    has_query(
        &req,
        &[("firstName", "Ada"), ("lastName", "L"), ("expand[]", "personnel")],
    );
}

/// B4-26: `event list` takes every filter the op declares; the date range
/// keeps a lookup from paging the whole tenant. `--type` takes a value the
/// live spec added (Appendix C).
#[tokio::test]
async fn b4_26() {
    let argv = [
        "event",
        "list",
        "--type",
        "ticket_routing_created",
        "--source",
        "PUBLIC_API",
        "--category",
        "POLICY",
        "--connection-id",
        "3",
        "--user-id",
        "4",
        "--workspace-id",
        "5",
        "--created-at-start",
        "2026-01-01T00:00:00.000Z",
        "--created-at-end",
        "2026-02-01T00:00:00.000Z",
        "--expand",
        "user",
    ];
    has_query(
        &send_one(&argv).await,
        &[
            ("type", "TICKET_ROUTING_CREATED"),
            ("source", "PUBLIC_API"),
            ("category", "POLICY"),
            ("connectionId", "3"),
            ("userId", "4"),
            ("workspaceId", "5"),
            ("createdAtStartDate", "2026-01-01T00:00:00.000Z"),
            ("createdAtEndDate", "2026-02-01T00:00:00.000Z"),
            ("expand[]", "user"),
        ],
    );
}

/// B4-27: `event get` takes `--expand` (and the `sort`/`sortDir` the op
/// declares).
#[tokio::test]
async fn b4_27() {
    let argv = [
        "event",
        "get",
        "e1",
        "--expand",
        "metadata",
        "testName",
        "--sort",
        "updatedAt",
    ];
    has_query(
        &send_one(&argv).await,
        &[
            ("expand[]", "metadata"),
            ("expand[]", "testName"),
            ("sort", "updatedAt"),
        ],
    );
}

/// B4-29: the `device` help no longer calls the group read-only: `device
/// upload` is a write.
#[test]
fn b4_29() {
    let about = help_about(&["device"]);
    assert!(!about.contains("read-only"), "{about}");
    assert!(about.contains("upload"), "{about}");
}

/// B4-30: `--not-human-reason` help explains OUT_OF_SCOPE, and does not offer
/// an employment status as a reason.
#[test]
fn b4_30() {
    let help = long_help_of(&["personnel", "update"], "not-human-reason");
    assert!(help.contains("OUT_OF_SCOPE"), "{help}");
    assert!(!help.contains("SERVICE_ACCOUNT"), "{help}");
}

/// B4-31: the `--file` with EXTERNAL error names the flag that carries the
/// file id.
#[tokio::test]
async fn b4_31() {
    let argv = policy_create(&[
        "--source-type",
        "EXTERNAL",
        "--external-file-id",
        "5",
        "--file",
        FIXTURE,
    ]);
    let err = exchange(&argv).await.refused(&argv);
    assert!(err.contains("--external-file-id"), "{err}");
    assert!(!err.contains("via --source-type external"), "{err}");
}

/// The `--example` output of `argv`, as JSON.
fn example(argv: &[&str]) -> Value {
    let cli = Cli::try_parse_from(
        std::iter::once("drata")
            .chain(argv.iter().copied())
            .chain(["--example"]),
    )
    .expect("--example parses");
    let text = drata_cli::example_if_requested(&cli)
        .expect("an example")
        .expect("example renders");
    serde_json::from_str(&text).expect("example is JSON")
}

/// `example` written to a file and sent through `--data @file` sends exactly
/// the example.
async fn example_round_trips(argv: &[&str]) -> Value {
    let skeleton = example(argv);
    let file = tempfile::NamedTempFile::new().expect("temp file");
    std::fs::write(file.path(), skeleton.to_string()).expect("write example");
    let data = format!("@{}", file.path().display());
    let full: Vec<&str> = argv.iter().copied().chain(["--data", &data]).collect();
    assert_eq!(body(&send_one(&full).await), skeleton, "{argv:?}");
    skeleton
}

/// Every scalar example key (not an array of objects) has a `--<kebab>` flag
/// on `argv`'s command.
fn scalar_keys_have_flags(argv: &[&str], skeleton: &Value) {
    let help = super::help_text(argv);
    for (key, value) in skeleton.as_object().expect("object") {
        let objects = value.as_array().is_some_and(|a| a.iter().any(Value::is_object));
        if objects {
            continue;
        }
        let mut flag = String::new();
        for c in key.chars() {
            if c.is_ascii_uppercase() {
                flag.push('-');
            }
            flag.push(c.to_ascii_lowercase());
        }
        let renamed = if key == "groupIds" { "group-id".to_string() } else { flag };
        assert!(
            help.contains(&format!("--{renamed}")),
            "{argv:?}: no --{renamed} for `{key}`"
        );
    }
}

/// B4-32: `policy create --example` is a body the command sends: through
/// `--data` it goes out as is, and every scalar key has a flag.
#[tokio::test]
async fn b4_32() {
    let skeleton = example_round_trips(&["policy", "create"]).await;
    scalar_keys_have_flags(&["policy", "create"], &skeleton);
}

/// B4-33: `asset create --example` is a body the command sends: through
/// `--data` it goes out as is, and every scalar key has a flag.
#[tokio::test]
async fn b4_33() {
    let skeleton = example_round_trips(&["asset", "create"]).await;
    scalar_keys_have_flags(&["asset", "create"], &skeleton);
}

/// B4-34: the five Evidence Library ops the spec supersedes say so, naming the
/// `evidence-item` verb; `remove` (not superseded) does not.
#[test]
fn b4_34() {
    for (verb, by) in [
        ("list", "evidence-item list"),
        ("create", "evidence-item create"),
        ("get", "evidence-item get"),
        ("update", "evidence-item update"),
        ("get-version", "evidence-item get --expand artifacts"),
    ] {
        let about = help_about(&["evidence", verb]);
        assert!(about.ends_with(&format!("(superseded by `{by}`)")), "{verb}: {about}");
    }
    assert!(!help_about(&["evidence", "remove"]).contains("superseded"));
    assert!(help_about(&["evidence"]).contains("evidence-item"));
}
