//! Appendix B1 (vendors), the rows Phase 5 closes. B1-07 and B1-13 sit in the
//! parent file.

use super::{
    FIXTURE, body, exchange, has_query, help_about, long_help_of, offered, rejected, send_one, spec_enum, test_config,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::Cli;
use drata_cli::client::DrataClient;
use drata_cli::confirm::default_confirm;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use wiremock::matchers::{header, header_regex, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

const WITH_FILE: &[&str] = &[
    "vendor",
    "security-review",
    "create-with-file",
    "7",
    "--title",
    "SOC 2",
    "--review-deadline-at",
    "2027-01-01",
    "--status",
    "IN_PROGRESS",
    "--type",
    "SOC_REPORT",
    "--document-type",
    "SOC_DOCUMENT",
];

/// Dispatch `argv` (with `--yes`) against `server` as mounted; the result
/// and every request the server saw.
async fn dispatch_on(server: &MockServer, argv: &[&str]) -> (eyre::Result<()>, Vec<wiremock::Request>) {
    let cli = Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()).chain(["--yes"]))
        .unwrap_or_else(|e| panic!("{argv:?} parses: {e}"));
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    let result = drata_cli::dispatch(&cli, &client, &config, &default_confirm(true)).await;
    (result, server.received_requests().await.unwrap_or_default())
}

fn media_type(req: &wiremock::Request) -> String {
    req.headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// The enum values of body field `field` of `method path` under content type `ct`.
fn body_enum(method: &str, path: &str, ct: &str, field: &str) -> BTreeSet<String> {
    let spec = Backend::Drata.spec().expect("spec parses");
    let resolve = |mut v: &'static Value| {
        while let Some(r) = v.get("$ref").and_then(Value::as_str) {
            v = spec
                .pointer(&format!("/components/schemas/{}", r.rsplit('/').next().unwrap_or(r)))
                .unwrap_or_else(|| panic!("dangling {r}"));
        }
        v
    };
    let schema = resolve(
        spec.pointer(&format!(
            "/paths/{}/{method}/requestBody/content/{}/schema",
            path.replace('/', "~1"),
            ct.replace('/', "~1")
        ))
        .unwrap_or_else(|| panic!("{method} {path} has no {ct} body")),
    );
    let mut prop = resolve(&schema["properties"][field]);
    if let Some(inner) = prop.pointer("/allOf/0") {
        prop = resolve(inner);
    }
    prop["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("{method} {path} `{field}` has no enum"))
        .iter()
        .map(|v| v.as_str().expect("string").to_string())
        .collect()
}

/// B1-01: `create-with-file` sends multipart; a 415 re-sends once as JSON
/// with `file` base64-encoded, so exactly two requests go out and the command
/// succeeds. Any other error is not retried. Without `--file`, `--data`
/// carries the base64 `file` and the body goes as JSON.
#[tokio::test]
async fn b1_01() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header_regex("content-type", "^multipart/form-data"))
        .respond_with(ResponseTemplate::new(415).set_body_json(json!({"message": "Unsupported Media Type"})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(header("content-type", "application/json"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 9})))
        .mount(&server)
        .await;
    let argv: Vec<&str> = WITH_FILE.iter().copied().chain(["--file", FIXTURE]).collect();
    let (result, requests) = dispatch_on(&server, &argv).await;
    result.unwrap_or_else(|e| panic!("415 then 201 succeeds: {e:#}"));
    assert_eq!(requests.len(), 2, "one multipart try, one JSON resend");
    assert_eq!(media_type(&requests[0]), "multipart/form-data");
    assert_eq!(media_type(&requests[1]), "application/json");
    for req in &requests {
        assert_eq!(req.url.path(), "/vendors/7/security-reviews/with-file");
    }
    let sent = body(&requests[1]);
    let bytes = std::fs::read(FIXTURE).expect("fixture reads");
    assert_eq!(sent["file"], json!(STANDARD.encode(bytes)));
    assert_eq!(sent["title"], json!("SOC 2"));
    assert_eq!(sent["reviewDeadlineAt"], json!("2027-01-01T00:00:00.000Z"));
    assert_eq!(sent["securityReviewStatus"], json!("IN_PROGRESS"));
    assert_eq!(sent["securityReviewType"], json!("SOC_REPORT"));
    assert_eq!(sent["documentType"], json!("SOC_DOCUMENT"));

    // A 400 is the server's answer, not a transport mismatch: no resend.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"message": "bad title"})))
        .mount(&server)
        .await;
    let (result, requests) = dispatch_on(&server, &argv).await;
    let err = format!("{:#}", result.expect_err("a 400 fails"));
    assert_eq!(requests.len(), 1, "a 400 is not retried");
    assert!(err.contains("bad title"), "{err}");
    assert!(!err.contains("drata raw"), "no raw hint: {err}");

    // No --file: --data carries `file` and the request is JSON.
    let data = json!({"file": "aGk=", "note": "n"}).to_string();
    let argv: Vec<&str> = WITH_FILE.iter().copied().chain(["--data", &data]).collect();
    let req = send_one(&argv).await;
    assert_eq!(media_type(&req), "application/json");
    let sent = body(&req);
    assert_eq!(sent["file"], json!("aGk="));
    assert_eq!(sent["note"], json!("n"));
    assert_eq!(sent["title"], json!("SOC 2"));
    // Neither --file nor a `file` in --data: refused before HTTP.
    let refused = exchange(WITH_FILE).await.refused(WITH_FILE);
    assert!(refused.contains("--file"), "{refused}");
}

/// B1-02: `vendor list` filters on `risk`, `impactLevel`, `renewalDate`,
/// `renewalScheduleType`, and the scalar `status`, `category`, `type`.
#[tokio::test]
async fn b1_02() {
    let req = send_one(&[
        "vendor",
        "list",
        "--risk",
        "HIGH",
        "--impact-level",
        "CRITICAL",
        "--renewal-date",
        "2027-03-01",
        "--renewal-schedule-type",
        "SIX_MONTHS",
        "--single-status",
        "ACTIVE",
        "--single-category",
        "LEGAL",
        "--single-type",
        "CONTRACTOR",
    ])
    .await;
    has_query(
        &req,
        &[
            ("risk", "HIGH"),
            ("impactLevel", "CRITICAL"),
            ("renewalDate", "2027-03-01"),
            ("renewalScheduleType", "SIX_MONTHS"),
            ("status", "ACTIVE"),
            ("category", "LEGAL"),
            ("type", "CONTRACTOR"),
        ],
    );
}

/// The body fields B1-03 and B1-04 name, as flags, and what each sends.
const VENDOR_BODY_FLAGS: &[&str] = &[
    "--type",
    "PARTNER",
    "--impact-level",
    "MAJOR",
    "--sub-processor",
    "true",
    "--has-pii",
    "true",
    "--renewal-date",
    "2027-06-30",
    "--renewal-schedule-type",
    "ONE_YEAR",
    "--user-id",
    "12",
    "--contact-email",
    "a@v.test;b@v.test",
    "--trust-center-url",
    "https://trust.v.test",
    "--data-accessed-or-processed-list",
    "FINANCIAL",
    "PUBLIC",
];

fn vendor_body_sent(sent: &Value, contact_key: &str) {
    for (key, want) in [
        ("type", json!("PARTNER")),
        ("impactLevel", json!("MAJOR")),
        ("isSubProcessor", json!(true)),
        ("hasPii", json!(true)),
        ("renewalDate", json!("2027-06-30")),
        ("renewalScheduleType", json!("ONE_YEAR")),
        ("userId", json!(12)),
        (contact_key, json!("a@v.test;b@v.test")),
        ("trustCenterUrl", json!("https://trust.v.test")),
        ("dataAccessedOrProcessedList", json!(["FINANCIAL", "PUBLIC"])),
        ("customFields", json!([{"id": 3, "value": "x"}])),
        ("vendorRelationshipContact", json!({"userId": 4})),
    ] {
        assert_eq!(sent[key], want, "`{key}` in {sent}");
    }
}

const OBJECT_FIELDS: &str = r#"{"customFields":[{"id":3,"value":"x"}],"vendorRelationshipContact":{"userId":4}}"#;

/// B1-03: `vendor create` sets the body fields beyond the original six, with
/// the object fields through `--data`.
#[tokio::test]
async fn b1_03() {
    let argv: Vec<&str> = ["vendor", "create", "--name", "Acme"]
        .into_iter()
        .chain(VENDOR_BODY_FLAGS.iter().copied())
        .chain(["--data", OBJECT_FIELDS])
        .collect();
    let req = send_one(&argv).await;
    assert_eq!(req.url.path(), "/vendors");
    let sent = body(&req);
    assert_eq!(sent["name"], json!("Acme"));
    vendor_body_sent(&sent, "contactEmail");
}

/// B1-04: `vendor update` sets the same fields; the contact emails go under
/// the update body's own key, `contactsEmail`. A `--clear-*` sends `null`.
#[tokio::test]
async fn b1_04() {
    let argv: Vec<&str> = ["vendor", "update", "5"]
        .into_iter()
        .chain(VENDOR_BODY_FLAGS.iter().copied())
        .chain(["--clear-url", "--data", OBJECT_FIELDS])
        .collect();
    let req = send_one(&argv).await;
    assert_eq!(req.url.path(), "/vendors/5");
    let sent = body(&req);
    vendor_body_sent(&sent, "contactsEmail");
    assert!(sent.get("contactEmail").is_none(), "{sent}");
    assert_eq!(sent["url"], Value::Null);
}

/// B1-05: `vendor search` filters on `renewalScheduleType`,
/// `scheduledQuestionnaireStatus[]`, `customFields` and `customRangeFields`.
#[tokio::test]
async fn b1_05() {
    let req = send_one(&[
        "vendor",
        "search",
        "--renewal-schedule-type",
        "TWO_MONTHS",
        "--scheduled-questionnaire-status",
        "ENABLED",
        "DISABLED",
        "--custom-field",
        "7=yes",
        "--custom-range-field",
        "Tier=1..3",
    ])
    .await;
    has_query(
        &req,
        &[
            ("renewalScheduleType", "TWO_MONTHS"),
            ("scheduledQuestionnaireStatus[]", "ENABLED"),
            ("scheduledQuestionnaireStatus[]", "DISABLED"),
            ("customFields[0][customFieldId]", "7"),
            ("customFields[0][value]", "yes"),
            ("customRangeFields[0][name]", "Tier"),
            ("customRangeFields[0][gte]", "1"),
            ("customRangeFields[0][lte]", "3"),
        ],
    );
}

/// B1-06: `upload-url create` reaches the browser-upload, replace-artifact
/// and add-to-evidence modes; `createEvidence` rides `--data`.
#[tokio::test]
async fn b1_06() {
    let req = send_one(&[
        "upload-url",
        "create",
        "--purpose",
        "evidence",
        "--workspace",
        "1",
        "--include-web-upload-url",
        "--add-to-evidence-id",
        "8",
        "--multi-artifact",
    ])
    .await;
    assert_eq!(
        body(&req),
        json!({"purpose": "evidence", "workspaceId": 1, "includeWebUploadUrl": true, "addToEvidenceId": 8, "multiArtifact": true})
    );
    let req = send_one(&[
        "upload-url",
        "create",
        "--purpose",
        "evidence",
        "--workspace",
        "1",
        "--include-web-upload-url",
        "--existing-artifact-id",
        "4",
    ])
    .await;
    assert_eq!(body(&req)["existingArtifactId"], json!(4));
    let data = r#"{"createEvidence":{"name":"E","ownerId":2}}"#;
    let req = send_one(&[
        "upload-url",
        "create",
        "--purpose",
        "evidence",
        "--workspace",
        "1",
        "--multi-artifact",
        "--data",
        data,
    ])
    .await;
    assert_eq!(body(&req)["createEvidence"], json!({"name": "E", "ownerId": 2}));
    // REPLACE is single-file only: the spec makes the two exclusive.
    rejected(&[
        "upload-url",
        "create",
        "--purpose",
        "evidence",
        "--existing-artifact-id",
        "4",
        "--add-to-evidence-id",
        "8",
    ]);
}

/// B1-08: `--expand` on vendor list/get and security review list/get offers
/// exactly the spec's values; a typo never reaches the server.
#[tokio::test]
async fn b1_08() {
    let review = "/vendors/{vendorId}/security-reviews";
    for (cmd, path) in [
        (&["vendor", "list"][..], "/vendors"),
        (&["vendor", "get"][..], "/vendors/{vendorId}"),
        (&["vendor", "security-review", "list"][..], review),
        (
            &["vendor", "security-review", "get"][..],
            "/vendors/{vendorId}/security-reviews/{securityReviewId}",
        ),
    ] {
        assert_eq!(offered(cmd, "expand"), spec_enum(path, "expand[]"), "{cmd:?}");
    }
    rejected(&["vendor", "get", "1", "--expand", "document"]);
    rejected(&["vendor", "security-review", "get", "1", "2", "--expand", "users"]);
    let req = send_one(&["vendor", "get", "1", "--expand", "inherentRiskLevel"]).await;
    has_query(&req, &[("expand[]", "inherentRiskLevel")]);
}

/// B1-09: `--category`, `--risk` and `--status` on vendor create and update,
/// and `--type` on vendor upload, offer exactly the spec's values.
#[tokio::test]
async fn b1_09() {
    for (verb, method, path) in [("create", "post", "/vendors"), ("update", "put", "/vendors/{vendorId}")] {
        for flag in ["category", "risk", "status"] {
            assert_eq!(
                offered(&["vendor", verb], flag),
                body_enum(method, path, "application/json", flag),
                "vendor {verb} --{flag}"
            );
        }
    }
    assert_eq!(
        offered(&["vendor", "upload"], "type"),
        body_enum("post", "/vendors/{vendorId}/documents", "multipart/form-data", "type")
    );
    rejected(&["vendor", "create", "--name", "x", "--status", "active-ish"]);
    rejected(&["vendor", "upload", "1", "--file", FIXTURE, "--type", "SOC2"]);
    let req = send_one(&[
        "vendor",
        "create",
        "--name",
        "x",
        "--category",
        "security",
        "--risk",
        "low",
    ])
    .await;
    let sent = body(&req);
    assert_eq!(sent["category"], json!("SECURITY"));
    assert_eq!(sent["risk"], json!("LOW"));
}

/// B1-10: `vendor create --example` is generated from the spec: every body
/// property, not a hand-written subset.
#[test]
fn b1_10() {
    let cli = Cli::try_parse_from(["drata", "vendor", "create", "--example"]).expect("parses");
    let text = drata_cli::example_if_requested(&cli)
        .expect("an example")
        .expect("renders");
    let example: Value = serde_json::from_str(&text).expect("JSON");
    let got: BTreeSet<String> = example.as_object().expect("object").keys().cloned().collect();
    let spec = Backend::Drata.spec().expect("spec parses");
    let want: BTreeSet<String> = spec["components"]["schemas"]["VendorCreateRequestPublicV2Dto"]["properties"]
        .as_object()
        .expect("properties")
        .keys()
        .cloned()
        .collect();
    assert_eq!(got, want);
}

/// B1-11: `--review-deadline-at` takes `YYYY-MM-DD` (sent as midnight UTC)
/// or an RFC 3339 date-time; anything else exits 2 before HTTP; help says so.
#[tokio::test]
async fn b1_11() {
    let create = [
        "vendor",
        "security-review",
        "create",
        "3",
        "--status",
        "IN_PROGRESS",
        "--type",
        "SECURITY",
    ];
    for (given, sent) in [
        ("2026-12-31", "2026-12-31T00:00:00.000Z"),
        ("2026-12-31T09:30:00.000-08:00", "2026-12-31T09:30:00.000-08:00"),
    ] {
        let argv: Vec<&str> = create.iter().copied().chain(["--review-deadline-at", given]).collect();
        assert_eq!(body(&send_one(&argv).await)["reviewDeadlineAt"], json!(sent), "{given}");
    }
    for bad in ["12/31/2026", "2026-12-31T09:30", "2026-02-30", "soon"] {
        for argv in [
            create
                .iter()
                .copied()
                .chain(["--review-deadline-at", bad])
                .collect::<Vec<_>>(),
            WITH_FILE
                .iter()
                .map(|t| if *t == "2027-01-01" { bad } else { *t })
                .chain(["--file", FIXTURE])
                .collect(),
        ] {
            let err = rejected(&argv);
            assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation, "{bad}");
            assert_eq!(err.exit_code(), 2, "{bad}");
        }
    }
    for path in [
        &["vendor", "security-review", "create"][..],
        &["vendor", "security-review", "create-with-file"][..],
    ] {
        let help = long_help_of(path, "review-deadline-at");
        for want in ["YYYY-MM-DD", "YYYY-MM-DDT00:00:00.000Z", "RFC 3339"] {
            assert!(help.contains(want), "{path:?} help lacks `{want}`: {help}");
        }
    }
}

/// B1-12: the five security review verbs the spec marks beta say so.
#[test]
fn b1_12() {
    for verb in ["get", "update", "actions", "run-action", "questionnaires"] {
        let about = help_about(&["vendor", "security-review", verb]);
        assert!(about.ends_with("(beta)"), "security-review {verb}: {about:?}");
    }
}

/// Appendix C (Phase 5): `PUT /vendors/{vendorId}`'s description changed to
/// "update the given fields; omitted fields keep their value; null clears a
/// nullable field, [] clears a list". `vendor update`'s help says the same.
#[test]
fn vendor_update_help_matches_the_live_description() {
    let spec = Backend::Drata.spec().expect("spec parses");
    let description = spec["paths"]["/vendors/{vendorId}"]["put"]["description"]
        .as_str()
        .expect("description");
    assert!(description.starts_with("Update the given fields of a Vendor; omitted fields keep their value."));
    let about = help_about(&["vendor", "update"]);
    for want in [
        "Update the given fields",
        "omitted fields keep their value",
        "null",
        "[]",
    ] {
        assert!(about.contains(want), "`{want}` missing from {about:?}");
    }
}
