//! Appendix B3 (controls, monitoring, frameworks, audits, risks), the rows
//! Phase 4 closes. B3-01 and B3-02 sit in the parent file.

use super::{body, command_at, has_query, help_about, help_text, long_help_of, pairs, send_one, test_config};
use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::Cli;
use drata_cli::client::DrataClient;
use drata_cli::confirm::default_confirm;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Dispatch `argv` with `--yes` against a server answering `answer`; the
/// result, the requests and the client (pointed at the same server).
async fn exchange_with(argv: &[&str], answer: Value) -> (eyre::Result<()>, Vec<wiremock::Request>, MockServer) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(answer))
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
    (result, requests, server)
}

/// `argv` (with `--yes`) does not parse.
fn rejected(argv: &[&str]) -> clap::Error {
    Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()).chain(["--yes"]))
        .err()
        .unwrap_or_else(|| panic!("{argv:?} must not parse"))
}

/// The spec's enum values for query param `name` of `GET path`.
fn spec_enum(path: &str, name: &str) -> BTreeSet<String> {
    let spec = Backend::Drata.spec().expect("spec parses");
    let resolve = |mut v: &'static Value| {
        while let Some(r) = v.get("$ref").and_then(Value::as_str) {
            let kind = if r.contains("/parameters/") { "parameters" } else { "schemas" };
            v = spec
                .pointer(&format!("/components/{kind}/{}", r.rsplit('/').next().unwrap_or(r)))
                .unwrap_or_else(|| panic!("dangling {r}"));
        }
        v
    };
    let param = spec["paths"][path]["get"]["parameters"]
        .as_array()
        .unwrap_or_else(|| panic!("no GET {path}"))
        .iter()
        .map(resolve)
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("GET {path} has no {name}"));
    let mut schema = resolve(&param["schema"]);
    if let Some(items) = schema.get("items") {
        schema = resolve(items);
    }
    if let Some(inner) = schema.pointer("/allOf/0") {
        schema = resolve(inner);
    }
    schema["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("GET {path} {name} has no enum"))
        .iter()
        .map(|v| v.as_str().expect("string").to_string())
        .collect()
}

/// The possible values of `--flag` on the command `path` names.
fn offered(path: &[&str], flag: &str) -> BTreeSet<String> {
    command_at(path)
        .get_arguments()
        .find(|a| a.get_long() == Some(flag))
        .unwrap_or_else(|| panic!("no --{flag} on {path:?}"))
        .get_possible_values()
        .iter()
        .map(|v| v.get_name().to_string())
        .collect()
}

/// B3-03: `monitor list` filters on `checkResultStatus`, `checkStatus`,
/// `type`, `testSource` and `expand[]`.
#[tokio::test]
async fn b3_03() {
    let req = send_one(&[
        "monitor",
        "list",
        "1",
        "--check-result-status",
        "FAILED",
        "--check-status",
        "ENABLED",
        "--type",
        "INFRASTRUCTURE",
        "--test-source",
        "DRATA_LIBRARY",
        "--expand",
        "monitorInstances",
        "disablingUser",
    ])
    .await;
    has_query(
        &req,
        &[
            ("checkResultStatus", "FAILED"),
            ("checkStatus", "ENABLED"),
            ("type", "INFRASTRUCTURE"),
            ("testSource", "DRATA_LIBRARY"),
            ("expand[]", "monitorInstances"),
            ("expand[]", "disablingUser"),
        ],
    );
}

/// B3-04: `monitor get` takes `--expand`.
#[tokio::test]
async fn b3_04() {
    let req = send_one(&["monitor", "get", "1", "2", "--expand", "controls"]).await;
    assert_eq!(req.url.path(), "/workspaces/1/monitoring-tests/2");
    has_query(&req, &[("expand[]", "controls")]);
}

/// B3-05: `monitor failures` sends `includeExclusions=true` and `expand[]=tags`;
/// without the switch it sends no `includeExclusions`.
#[tokio::test]
async fn b3_05() {
    let req = send_one(&[
        "monitor",
        "failures",
        "1",
        "2",
        "--include-exclusions",
        "--expand",
        "tags",
    ])
    .await;
    has_query(&req, &[("includeExclusions", "true"), ("expand[]", "tags")]);
    let req = send_one(&["monitor", "failures", "1", "2"]).await;
    assert!(
        !pairs(&req).iter().any(|(k, _)| k == "includeExclusions"),
        "{:?}",
        req.url.query()
    );
}

/// B3-06: `monitor failures | passes` print the top-level `lastCheck` beside
/// `data`, from the very request the command sends.
#[tokio::test]
async fn b3_06() {
    let page = json!({
        "data": [{"id": "f1", "status": "EXCLUDED"}],
        "pagination": {"cursor": null},
        "lastCheck": "2026-12-01T00:00:00.000Z"
    });
    for (verb, extra) in [("failures", Some("--include-exclusions")), ("passes", None)] {
        let argv: Vec<&str> = ["monitor", verb, "1", "2"].into_iter().chain(extra).collect();
        let (result, requests, server) = exchange_with(&argv, page.clone()).await;
        result.unwrap_or_else(|e| panic!("{argv:?}: {e:#}"));
        assert_eq!(requests.len(), 1, "{argv:?}");
        let sent = &requests[0].url;
        if verb == "failures" {
            has_query(&requests[0], &[("includeExclusions", "true")]);
        }
        let client = DrataClient::new(Backend::Drata, "k".into(), Some("us"), true)
            .expect("client builds")
            .with_base_url(server.uri());
        let path = format!("{}?{}", sent.path(), sent.query().unwrap_or_default());
        let printed = drata_cli::resources::monitor::fetch_results(&client, &path)
            .await
            .expect("drains");
        assert_eq!(
            printed,
            json!({"data": [{"id": "f1", "status": "EXCLUDED"}], "lastCheck": "2026-12-01T00:00:00.000Z"}),
            "{argv:?}"
        );
    }
}

/// B3-07: `monitor exclusions` takes `--expand` and `--target-id`.
#[tokio::test]
async fn b3_07() {
    let req = send_one(&[
        "monitor",
        "exclusions",
        "1",
        "2",
        "--target-id",
        "sg-1",
        "--expand",
        "connection",
        "exclusionDesignator",
    ])
    .await;
    has_query(
        &req,
        &[
            ("targetId", "sg-1"),
            ("expand[]", "connection"),
            ("expand[]", "exclusionDesignator"),
        ],
    );
}

/// B3-08: `control list` sends all nine missing filters.
#[tokio::test]
async fn b3_08() {
    let req = send_one(&[
        "control",
        "list",
        "1",
        "--monitored",
        "true",
        "--ready",
        "false",
        "--has-evidence",
        "true",
        "--has-policy",
        "false",
        "--has-passing-test",
        "true",
        "--ticket-status",
        "IN_PROGRESS",
        "--policy-id",
        "5",
        "--enabled",
        "true",
        "--archived",
        "false",
    ])
    .await;
    has_query(
        &req,
        &[
            ("isMonitored", "true"),
            ("isReady", "false"),
            ("hasEvidence", "true"),
            ("hasPolicy", "false"),
            ("hasPassingTest", "true"),
            ("ticketStatus", "IN_PROGRESS"),
            ("policyId", "5"),
            ("isEnabled", "true"),
            ("isArchived", "false"),
        ],
    );
}

/// The id-list flags of a control body and the keys they send.
const CONTROL_IDS: [&str; 15] = [
    "--report-id",
    "1",
    "--policy-id",
    "2",
    "--requirement-id",
    "3",
    "4",
    "--owner-id",
    "5",
    "--test-id",
    "6",
    "--data",
    r#"{"customFields": [{"customFieldId": 9, "value": "x"}]}"#,
    "--question",
    "q",
];

fn control_ids_sent(sent: &Value) {
    assert_eq!(sent["reportIds"], json!([1]));
    assert_eq!(sent["policyIds"], json!([2]));
    assert_eq!(sent["requirementIds"], json!([3, 4]));
    assert_eq!(sent["ownersIds"], json!([5]));
    assert_eq!(sent["testIds"], json!([6]));
    assert_eq!(sent["customFields"], json!([{"customFieldId": 9, "value": "x"}]));
    assert_eq!(sent["question"], "q");
}

/// B3-09: `control create` sends `reportIds`, `policyIds`, `requirementIds`,
/// `ownersIds`, `testIds`, and `customFields` from `--data`.
#[tokio::test]
async fn b3_09() {
    let argv: Vec<&str> = [
        "control",
        "create",
        "1",
        "--name",
        "n",
        "--description",
        "d",
        "--code",
        "C-1",
    ]
    .into_iter()
    .chain(CONTROL_IDS)
    .collect();
    let sent = body(&send_one(&argv).await);
    control_ids_sent(&sent);
    assert_eq!(sent["code"], "C-1");
}

/// B3-10: `control update` sends `code`, the id lists and `customFields`.
#[tokio::test]
async fn b3_10() {
    let argv: Vec<&str> = ["control", "update", "1", "2", "--code", "C-9"]
        .into_iter()
        .chain(CONTROL_IDS)
        .collect();
    let req = send_one(&argv).await;
    assert_eq!(req.method.as_str(), "PUT");
    let sent = body(&req);
    control_ids_sent(&sent);
    assert_eq!(sent["code"], "C-9");
}

/// B3-11: `control requirements` filters on `frameworkTag` (the spec's enum,
/// `ISO270172026` included: Appendix C), `excludeIds` and `frameworkSlug`.
#[tokio::test]
async fn b3_11() {
    let req = send_one(&[
        "control",
        "requirements",
        "1",
        "2",
        "--framework-tag",
        "SOC_2",
        "ISO270172026",
        "--exclude-id",
        "7",
        "8",
        "--framework-slug",
        "my-fw",
    ])
    .await;
    has_query(
        &req,
        &[
            ("frameworkTag", "SOC_2"),
            ("frameworkTag", "ISO270172026"),
            ("excludeIds", "7"),
            ("excludeIds", "8"),
            ("frameworkSlug", "my-fw"),
        ],
    );
    let path = "/workspaces/{workspaceId}/controls/{controlId}/requirements";
    assert_eq!(
        offered(&["control", "requirements"], "framework-tag"),
        spec_enum(path, "frameworkTag")
    );
}

/// B3-12: `framework list` filters on `name`, `excludeIds`, `isReady` and
/// `isEnabled`.
#[tokio::test]
async fn b3_12() {
    let req = send_one(&[
        "framework",
        "list",
        "1",
        "--name",
        "SOC",
        "--exclude-id",
        "3",
        "--ready",
        "true",
        "--enabled",
        "false",
    ])
    .await;
    has_query(
        &req,
        &[
            ("name", "SOC"),
            ("excludeIds", "3"),
            ("isReady", "true"),
            ("isEnabled", "false"),
        ],
    );
}

/// B3-13: `framework update` sends `shortName`.
#[tokio::test]
async fn b3_13() {
    let sent = body(&send_one(&["framework", "update", "1", "2", "--short-name", "S2", "--name", "n"]).await);
    assert_eq!(sent, json!({"shortName": "S2", "name": "n"}));
}

/// B3-14: `framework requirements` filters on `expand[]`, `isReady`,
/// `isInScope` and `excludeIds`.
#[tokio::test]
async fn b3_14() {
    let req = send_one(&[
        "framework",
        "requirements",
        "1",
        "2",
        "--expand",
        "controls",
        "customFields",
        "--ready",
        "true",
        "--in-scope",
        "false",
        "--exclude-id",
        "4",
    ])
    .await;
    has_query(
        &req,
        &[
            ("expand[]", "controls"),
            ("expand[]", "customFields"),
            ("isReady", "true"),
            ("isInScope", "false"),
            ("excludeIds", "4"),
        ],
    );
}

/// B3-15: `audit list` takes `--expand`.
#[tokio::test]
async fn b3_15() {
    let req = send_one(&["audit", "list", "1", "--expand", "auditors", "internalAuditors"]).await;
    has_query(&req, &[("expand[]", "auditors"), ("expand[]", "internalAuditors")]);
}

/// B3-16: `register list` filters on `name`, `ownerIds[]`, `workspaceIds[]`
/// and `expand[]`.
#[tokio::test]
async fn b3_16() {
    let req = send_one(&[
        "register",
        "list",
        "--name",
        "Ops",
        "--owner-id",
        "1",
        "2",
        "--workspace-id",
        "3",
        "--expand",
        "workspaces",
    ])
    .await;
    has_query(
        &req,
        &[
            ("name", "Ops"),
            ("ownerIds[]", "1"),
            ("ownerIds[]", "2"),
            ("workspaceIds[]", "3"),
            ("expand[]", "workspaces"),
        ],
    );
}

/// B3-17: `risk list` filters on `title`, `status`, `treatmentPlan`,
/// `minScore`/`maxScore` (1-25) and `vendorId`.
#[tokio::test]
async fn b3_17() {
    let req = send_one(&[
        "risk",
        "list",
        "1",
        "--title",
        "pw",
        "--status",
        "CLOSED",
        "--treatment-plan",
        "ACCEPT",
        "--min-score",
        "1",
        "--max-score",
        "25",
        "--vendor-id",
        "8",
    ])
    .await;
    has_query(
        &req,
        &[
            ("title", "pw"),
            ("status", "CLOSED"),
            ("treatmentPlan", "ACCEPT"),
            ("minScore", "1"),
            ("maxScore", "25"),
            ("vendorId", "8"),
        ],
    );
    rejected(&["risk", "list", "1", "--max-score", "26"]);
}

/// The risk body flags B3-18 and B3-19 name, and the keys they send.
const RISK_FIELDS: [&str; 26] = [
    "--identified-at",
    "2026-01-02",
    "--treatment-plan",
    "MITIGATE",
    "--treatment-details",
    "mfa",
    "--anticipated-completion-date",
    "2026-06-01",
    "--completion-date",
    "2026-07-01",
    "--residual-impact",
    "2",
    "--residual-likelihood",
    "3",
    "--category-id",
    "4",
    "--owner-id",
    "5",
    "--reviewer-id",
    "6",
    "--control-id",
    "7",
    "--data",
    r#"{"customFields": [{"customFieldId": 9, "value": "x"}]}"#,
    "--title",
    "t",
];

fn risk_fields_sent(sent: &Value) {
    assert_eq!(sent["identifiedAt"], "2026-01-02");
    assert_eq!(sent["treatmentDetails"], "mfa");
    assert_eq!(sent["anticipatedCompletionDate"], "2026-06-01");
    assert_eq!(sent["completionDate"], "2026-07-01");
    assert_eq!(sent["residualImpact"], 2.0);
    assert_eq!(sent["residualLikelihood"], 3.0);
    assert_eq!(sent["categories"], json!([{"id": 4}]));
    assert_eq!(sent["owners"], json!([{"id": 5}]));
    assert_eq!(sent["reviewers"], json!([{"id": 6}]));
    assert_eq!(sent["controls"], json!([{"id": 7}]));
    assert_eq!(sent["customFields"], json!([{"customFieldId": 9, "value": "x"}]));
}

/// B3-18: `risk create` sends the 11 fields `--example` prints.
#[tokio::test]
async fn b3_18() {
    let argv: Vec<&str> = ["risk", "create", "1", "--description", "d"]
        .into_iter()
        .chain(RISK_FIELDS)
        .collect();
    risk_fields_sent(&body(&send_one(&argv).await));
}

/// B3-19: `risk update` sends the same fields; `--clear-vendor` sends
/// `{"vendorId": null}` and conflicts with `--vendor-id`.
#[tokio::test]
async fn b3_19() {
    let argv: Vec<&str> = ["risk", "update", "1", "2"].into_iter().chain(RISK_FIELDS).collect();
    risk_fields_sent(&body(&send_one(&argv).await));
    let req = send_one(&["risk", "update", "1", "2", "--clear-vendor"]).await;
    assert_eq!(req.method.as_str(), "PUT");
    assert_eq!(body(&req), json!({"vendorId": null}));
    let err = rejected(&["risk", "update", "1", "2", "--clear-vendor", "--vendor-id", "3"]);
    assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict, "{err}");
}

/// B3-20: `risk search` (both ops) sends the completion-date bounds, the
/// custom-field filters and `vendorLinked` (Appendix C), and sorts.
#[tokio::test]
async fn b3_20() {
    for scope in [&[][..], &["--register-id", "4"][..]] {
        let argv: Vec<&str> = ["risk", "search"]
            .into_iter()
            .chain(scope.iter().copied())
            .chain([
                "--anticipated-completion-date-gte",
                "2026-01-01T00:00:00Z",
                "--anticipated-completion-date-lte",
                "2026-02-01T00:00:00Z",
                "--completed-date-gte",
                "2026-03-01T00:00:00Z",
                "--completed-date-lte",
                "2026-04-01T00:00:00Z",
                "--custom-field",
                "42=Fin",
                "--custom-range-field",
                "Score=5..10",
                "--vendor-linked",
                "--sort",
                "residualScore",
                "--sort-dir",
                "DESC",
            ])
            .collect();
        let req = send_one(&argv).await;
        has_query(
            &req,
            &[
                ("anticipatedCompletionDateGte", "2026-01-01T00:00:00Z"),
                ("anticipatedCompletionDateLte", "2026-02-01T00:00:00Z"),
                ("completedDateGte", "2026-03-01T00:00:00Z"),
                ("completedDateLte", "2026-04-01T00:00:00Z"),
                ("customFields[0][customFieldId]", "42"),
                ("customFields[0][value]", "Fin"),
                ("customRangeFields[0][name]", "Score"),
                ("customRangeFields[0][gte]", "5"),
                ("customRangeFields[0][lte]", "10"),
                ("vendorLinked", "true"),
                ("sort", "residualScore"),
                ("sortDir", "DESC"),
            ],
        );
    }
}

/// B3-21: `risk insights` filters on `ownerIds[]` and `status[]`; its help
/// follows the live spec's description (Appendix C).
#[tokio::test]
async fn b3_21() {
    let req = send_one(&[
        "risk",
        "insights",
        "1",
        "--owner-id",
        "3",
        "--status",
        "ACTIVE",
        "CLOSED",
    ])
    .await;
    assert_eq!(req.url.path(), "/risk-registers/1/insights");
    has_query(
        &req,
        &[("ownerIds[]", "3"), ("status[]", "ACTIVE"), ("status[]", "CLOSED")],
    );
    let about = help_about(&["risk", "insights"]);
    for topic in ["posture", "treatment", "heatmap", "category", "scoring", "trends"] {
        assert!(about.contains(topic), "`{topic}` missing from {about:?}");
    }
}

/// B3-22: `monitor update --clear-description` sends `{"description": null}`
/// and conflicts with `--description`.
#[tokio::test]
async fn b3_22() {
    let req = send_one(&["monitor", "update", "1", "2", "--clear-description"]).await;
    assert_eq!(body(&req), json!({"description": null}));
    let err = rejected(&[
        "monitor",
        "update",
        "1",
        "2",
        "--clear-description",
        "--description",
        "d",
    ]);
    assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict, "{err}");
}

/// B3-23: `control create` help no longer promises a `--file` it lacks; the
/// command sends JSON.
#[tokio::test]
async fn b3_23() {
    assert!(!help_text(&["control", "create"]).contains("--file"));
    assert!(!help_about(&["control", "create"]).contains("multipart"));
    let err = rejected(&["control", "create", "1", "--file", "x"]);
    assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument, "{err}");
    let req = send_one(&[
        "control",
        "create",
        "1",
        "--name",
        "n",
        "--description",
        "d",
        "--code",
        "C",
    ])
    .await;
    let ct = req
        .headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert!(ct.starts_with("application/json"), "{ct}");
}

/// B3-24: `control create --example` describes a body the command can send:
/// the two evidence fields are JSON strings, no binary `externalEvidence`,
/// and feeding it back through `--data @file` sends it unchanged.
#[tokio::test]
async fn b3_24() {
    let cli = Cli::try_parse_from(["drata", "control", "create", "--example"]).expect("parses");
    let text = drata_cli::example_if_requested(&cli)
        .expect("example requested")
        .expect("example builds");
    let example: Value = serde_json::from_str(&text).expect("example is JSON");
    assert!(example.get("externalEvidence").is_none(), "{example}");
    for key in ["base64Files", "externalEvidenceMetadata"] {
        let inner = example[key]
            .as_str()
            .unwrap_or_else(|| panic!("{key} is a string: {example}"));
        assert!(serde_json::from_str::<Value>(inner).expect("JSON").is_array(), "{key}");
    }
    let file = tempfile::NamedTempFile::new().expect("temp file");
    std::fs::write(file.path(), &text).expect("write example");
    let data = format!("@{}", file.path().display());
    let sent = body(&send_one(&["control", "create", "1", "--data", &data]).await);
    assert_eq!(sent, example);
}

/// B3-25: every body flag of `control update`, `framework update`, `register
/// update` and `risk update` has help text.
#[test]
fn b3_25() {
    for path in [
        &["control", "update"][..],
        &["framework", "update"],
        &["register", "update"],
        &["risk", "update"],
    ] {
        let cmd = command_at(path);
        for arg in cmd.get_arguments().filter(|a| a.get_long().is_some()) {
            let flag = arg.get_long().unwrap_or_default();
            if ["help", "yes"].contains(&flag) || arg.is_global_set() {
                continue;
            }
            assert!(
                !long_help_of(path, flag).trim().is_empty(),
                "{path:?} --{flag} has no help"
            );
        }
    }
}

/// B3-26: `--expand` on `control list|get`, `risk list|get` and `audit get`
/// offers exactly the spec's values; a typo never reaches the server.
#[tokio::test]
async fn b3_26() {
    for (cmd, path) in [
        (&["control", "list"][..], "/workspaces/{workspaceId}/controls"),
        (&["control", "get"], "/workspaces/{workspaceId}/controls/{controlId}"),
        (&["risk", "list"], "/risk-registers/{riskRegisterId}/risks"),
        (&["risk", "get"], "/risk-registers/{riskRegisterId}/risks/{riskId}"),
        (&["audit", "get"], "/workspaces/{workspaceId}/audits/{auditId}"),
    ] {
        assert_eq!(offered(cmd, "expand"), spec_enum(path, "expand[]"), "{cmd:?}");
    }
    let err = rejected(&["control", "get", "1", "2", "--expand", "ownerz"]);
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue, "{err}");
    let err = rejected(&["audit", "get", "1", "2", "--expand", "auditorz"]);
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue, "{err}");
}

/// B3-27: `<CONTROL_ID>` help on `control get | update` documents the
/// `code:` form, and that form reaches the wire.
#[tokio::test]
async fn b3_27() {
    for verb in ["get", "update"] {
        let help = help_text(&["control", verb]);
        assert!(help.contains("code:"), "control {verb}: {help}");
    }
    let req = send_one(&["control", "get", "1", "code:DCF-37"]).await;
    assert_eq!(req.url.path(), "/workspaces/1/controls/code:DCF-37");
}

/// B3-28: `register create` help says nothing about clearing; the empty-list
/// form that only update means is refused on create.
#[test]
fn b3_28() {
    for flag in ["owner-ids", "workspace-ids"] {
        let help = long_help_of(&["register", "create"], flag);
        assert!(!help.contains("clear"), "--{flag}: {help}");
        assert!(
            long_help_of(&["register", "update"], flag).contains("clear"),
            "--{flag} on update"
        );
    }
    let err = rejected(&["register", "create", "--name", "n", "--owner-ids"]);
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue, "{err}");
}
