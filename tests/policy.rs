//! `drata policy version create | replace-file` and `drata policy-language` on
//! the wire: the multipart shape (field names are the spec's), the JSON shape
//! for EXTERNAL sources, and the kept `policy version <policy> <version>` get.

use clap::Parser;
use drata_cli::backend::Backend;
use drata_cli::cli::{Cli, OutputFormat};
use drata_cli::client::DrataClient;
use drata_cli::config::{Config, TokenSource};
use drata_cli::confirm::default_confirm;
use serde_json::json;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/LICENSE");

fn test_config() -> Config {
    Config {
        backend: Backend::Drata,
        api_key: "test-key".to_string(),
        region: Some("us".to_string()),
        allow_writes: true,
        profile: "test".to_string(),
        output_format: OutputFormat::Json,
        token_source: TokenSource::CliFlag,
        no_retry_429: false,
        requests_per_minute: drata_cli::client::budget::DEFAULT_REQUESTS_PER_MINUTE,
    }
}

#[derive(Clone, Copy)]
enum Response {
    Object,
    Page,
}

async fn sent(argv: &[&str], response: Response) -> wiremock::Request {
    let server = MockServer::start().await;
    let template = match response {
        Response::Object => ResponseTemplate::new(200).set_body_json(json!({"id": 1})),
        Response::Page => ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})),
    };
    Mock::given(any()).respond_with(template).mount(&server).await;
    let cli = Cli::try_parse_from(
        std::iter::once("drata")
            .chain(argv.iter().copied())
            .chain(std::iter::once("--yes")),
    )
    .expect("argv parses");
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    drata_cli::dispatch(&cli, &client, &config, &default_confirm(cli.yes))
        .await
        .expect("dispatch succeeds");
    let mut requests = server.received_requests().await.unwrap_or_default();
    assert_eq!(requests.len(), 1, "exactly one request");
    requests.remove(0)
}

fn body(req: &wiremock::Request) -> serde_json::Value {
    serde_json::from_slice(&req.body).expect("JSON body")
}

fn multipart_text(req: &wiremock::Request) -> String {
    let content_type = req
        .headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    assert!(content_type.starts_with("multipart/form-data"), "{content_type}");
    String::from_utf8_lossy(&req.body).into_owned()
}

#[tokio::test]
async fn policy_version_replace_file_puts_multipart_with_the_specs_file_field() {
    let req = sent(
        &[
            "policy",
            "version",
            "replace-file",
            "7",
            "9",
            "--file",
            FIXTURE,
            "--language",
            "fr-fr",
        ],
        Response::Object,
    )
    .await;
    assert_eq!(req.method.as_str(), "PUT");
    assert_eq!(req.url.path(), "/policies/7/policy-versions/9/file");
    let raw = multipart_text(&req);
    assert_eq!(raw.matches("name=\"file\"").count(), 1, "one file part");
    assert!(
        raw.contains("name=\"language\"\r\n\r\nfr-FR"),
        "language normalized to the spec value"
    );
}

#[tokio::test]
async fn policy_version_create_uploaded_posts_multipart() {
    let req = sent(
        &[
            "policy",
            "version",
            "create",
            "7",
            "--source-type",
            "uploaded",
            "--owner-id",
            "42",
            "--material-change",
            "true",
            "--renewal-date",
            "2027-01-01",
            "--file",
            FIXTURE,
            "--change-summary",
            "typo",
        ],
        Response::Object,
    )
    .await;
    assert_eq!(req.method.as_str(), "POST");
    assert_eq!(req.url.path(), "/policies/7/policy-versions");
    let raw = multipart_text(&req);
    assert_eq!(raw.matches("name=\"file\"").count(), 1);
    assert!(raw.contains("name=\"sourceType\"\r\n\r\nUPLOADED"));
    assert!(raw.contains("name=\"isMaterialChange\"\r\n\r\ntrue"));
    assert!(raw.contains("name=\"changeSummary\"\r\n\r\ntypo"));
}

#[tokio::test]
async fn policy_version_create_external_posts_typed_json() {
    let req = sent(
        &[
            "policy",
            "version",
            "create",
            "7",
            "--source-type",
            "EXTERNAL",
            "--external-file-id",
            "2055",
            "--owner-id",
            "42",
            "--material-change",
            "false",
            "--renewal-date",
            "2027-01-01",
        ],
        Response::Object,
    )
    .await;
    assert_eq!(req.url.path(), "/policies/7/policy-versions");
    assert_eq!(
        body(&req),
        json!({
            "sourceType": "EXTERNAL",
            "ownerId": 42,
            "isMaterialChange": false,
            "renewalDate": "2027-01-01",
            "externalFileId": 2055,
        })
    );
}

#[tokio::test]
async fn policy_version_with_two_ids_still_gets_the_version() {
    let req = sent(&["policy", "version", "7", "9"], Response::Object).await;
    assert_eq!(req.method.as_str(), "GET");
    assert_eq!(req.url.path(), "/policies/7/policy-versions/9");
}

#[tokio::test]
async fn policy_language_list_and_versions_send_their_filters() {
    let req = sent(
        &["policy-language", "list", "7", "9", "--status", "draft", "published"],
        Response::Page,
    )
    .await;
    assert_eq!(req.url.path(), "/policies/7/policy-versions/9/languages");
    assert!(
        req.url.query().unwrap().contains("statuses%5B%5D=DRAFT"),
        "{:?}",
        req.url.query()
    );
    let req = sent(
        &["policy-language", "versions", "--policy-id", "7", "--expand", "policy"],
        Response::Page,
    )
    .await;
    let q = req.url.query().unwrap();
    assert!(q.contains("policyId=7") && q.contains("expand%5B%5D=policy"), "{q}");
}

#[tokio::test]
async fn policy_actions_sends_no_query_string() {
    let req = sent(&["policy", "actions", "7"], Response::Page).await;
    assert_eq!(req.method.as_str(), "GET");
    assert_eq!(req.url.path(), "/policies/7/actions");
    assert_eq!(req.url.query(), None, "the op takes no query params");
}

/// Appendix C (Phase 3): the live spec added `customFields` to the policy
/// create and modify bodies and to `expand[]` on list and get. The body field
/// rides `--data`, merged with the flags; `--expand customFields` is a value.
#[tokio::test]
async fn policy_custom_fields_ride_data_and_expand() {
    let fields = r#"{"customFields": [{"name": "Business unit", "value": "Finance"}]}"#;
    let req = sent(
        &[
            "policy",
            "create",
            "--name",
            "n",
            "--owner-id",
            "1",
            "--source-type",
            "EXTERNAL",
            "--external-file-id",
            "5",
            "--description",
            "d",
            "--renewal-date",
            "2027-01-01",
            "--data",
            fields,
        ],
        Response::Object,
    )
    .await;
    assert_eq!(body(&req)["customFields"][0]["value"], "Finance");
    let req = sent(
        &["policy", "update", "7", "--name", "n", "--data", fields],
        Response::Object,
    )
    .await;
    assert_eq!(
        body(&req),
        json!({"customFields": [{"name": "Business unit", "value": "Finance"}], "name": "n"})
    );
    for argv in [
        vec!["policy", "list", "--expand", "customFields"],
        vec!["policy", "get", "7", "--expand", "customFields"],
    ] {
        let req = sent(&argv, Response::Page).await;
        assert!(
            req.url
                .query()
                .unwrap_or_default()
                .contains("expand%5B%5D=customFields"),
            "{argv:?}: {:?}",
            req.url.query()
        );
    }
}

// ---------------------------------------------------------------------------
// run-action, approval-configuration, owner (Phase 10)
// ---------------------------------------------------------------------------

async fn dispatch_one(argv: &[&str], status: u16, reply: serde_json::Value) -> eyre::Result<Vec<wiremock::Request>> {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(status).set_body_json(reply))
        .mount(&server)
        .await;
    let cli = Cli::try_parse_from(
        std::iter::once("drata")
            .chain(argv.iter().copied())
            .chain(std::iter::once("--yes")),
    )
    .expect("argv parses");
    let config = test_config();
    let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
        .expect("client builds")
        .with_base_url(server.uri());
    drata_cli::dispatch(&cli, &client, &config, &default_confirm(cli.yes)).await?;
    Ok(server.received_requests().await.unwrap_or_default())
}

#[tokio::test]
async fn run_action_request_changes_sends_exactly_action_and_reason() {
    let sent = dispatch_one(
        &[
            "policy",
            "run-action",
            "1",
            "--action",
            "RequestChanges",
            "--reason",
            "r",
        ],
        200,
        json!({"id": 1}),
    )
    .await
    .expect("dispatch");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].method.as_str(), "POST");
    assert_eq!(sent[0].url.path(), "/policies/1/actions");
    assert_eq!(
        String::from_utf8_lossy(&sent[0].body),
        r#"{"action":"RequestChanges","reason":"r"}"#
    );
}

#[tokio::test]
async fn run_action_missing_required_reason_sends_nothing() {
    for (argv, needle) in [
        (
            vec!["policy", "run-action", "1", "--action", "RequestChanges"],
            "--reason",
        ),
        (
            vec!["policy", "run-action", "1", "--action", "OverrideApprove"],
            "--override-reason",
        ),
    ] {
        let server = MockServer::start().await;
        let cli =
            Cli::try_parse_from(std::iter::once("drata").chain(argv.iter().copied()).chain(["--yes"])).expect("parses");
        let config = test_config();
        let client = DrataClient::new(Backend::Drata, config.api_key.clone(), config.region.as_deref(), true)
            .expect("client")
            .with_base_url(server.uri());
        let err = drata_cli::dispatch(&cli, &client, &config, &default_confirm(true))
            .await
            .unwrap_err();
        assert!(format!("{err:#}").contains(needle), "{err:#}");
        assert!(server.received_requests().await.unwrap_or_default().is_empty());
    }
}

#[tokio::test]
async fn owner_set_puts_user_id() {
    let sent = dispatch_one(&["policy", "owner", "set", "1", "5"], 204, json!(null))
        .await
        .expect("dispatch");
    assert_eq!(sent[0].method.as_str(), "PUT");
    assert_eq!(sent[0].url.path(), "/policies/1/owner");
    assert_eq!(String::from_utf8_lossy(&sent[0].body), r#"{"userId":5}"#);
}

#[tokio::test]
async fn approval_configuration_add_sends_the_tier_and_422_prints_the_server_message() {
    let argv = [
        "policy",
        "approval-configuration",
        "add",
        "1",
        "--name",
        "Legal",
        "--user-id",
        "12",
        "34",
        "--consensus-rule",
        "one_of",
        "--timeline",
        "7",
    ];
    let sent = dispatch_one(&argv, 201, json!({"id": 9})).await.expect("dispatch");
    let body: serde_json::Value = serde_json::from_slice(&sent[0].body).expect("json");
    assert_eq!(
        body,
        json!({"name": "Legal", "userIds": [12, 34], "consensusRule": "ONE_OF", "timeline": 7})
    );
    let err = dispatch_one(
        &argv,
        422,
        json!({"name": "UnprocessableEntity", "statusCode": 422, "code": 422, "message": "approver lacks the Policy Manager role"}),
    )
    .await
    .unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("422") && msg.contains("approver lacks the Policy Manager role"),
        "{msg}"
    );
}

#[tokio::test]
async fn approval_configuration_update_422_prints_the_server_message() {
    let err = dispatch_one(
        &[
            "policy",
            "approval-configuration",
            "update",
            "1",
            "2",
            "--data",
            r#"{"name":"n","userIds":[1],"consensusRule":"ALL","timeline":3}"#,
        ],
        422,
        json!({"name": "UnprocessableEntity", "statusCode": 422, "code": 422, "message": "tier two is locked"}),
    )
    .await
    .unwrap_err();
    assert!(format!("{err:#}").contains("tier two is locked"), "{err:#}");
}

#[tokio::test]
async fn approval_configuration_add_without_a_required_field_sends_nothing() {
    let err = dispatch_one(
        &["policy", "approval-configuration", "add", "1", "--name", "n"],
        201,
        json!({}),
    )
    .await
    .unwrap_err();
    assert!(format!("{err:#}").contains("--user-id"), "{err:#}");
}

#[tokio::test]
async fn approval_configuration_remove_deletes_the_tier() {
    let sent = dispatch_one(
        &["policy", "approval-configuration", "remove", "1", "2"],
        204,
        json!(null),
    )
    .await
    .expect("dispatch");
    assert_eq!(sent[0].method.as_str(), "DELETE");
    assert_eq!(sent[0].url.path(), "/policies/1/approval-configuration/2");
}
