//! `custom-connection` (connections, `hris-identity`, `device`) and
//! `connection vendor-mapping` at the process level: exit codes, per-item
//! results, exact bodies and paths, the confirm and the write guard.

use serde_json::{Value, json};
use std::process::{Command, Output};
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Run the built binary with `argv` against `server` through the debug-only
/// `DRATA_TEST_BASE_URL`, a key from the environment and an empty config home.
async fn run_binary(server: &MockServer, argv: &[&str]) -> Output {
    let scratch = tempfile::tempdir().expect("tempdir");
    let uri = server.uri();
    let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    tokio::task::spawn_blocking({
        let dir = scratch.path().to_path_buf();
        move || {
            Command::new(env!("CARGO_BIN_EXE_drata"))
                .args(&argv)
                .env("DRATA_TEST_BASE_URL", uri)
                .env("DRATA_API_KEY", "drata-test-key")
                .env_remove("DRATA_PROFILE")
                .env("XDG_CONFIG_HOME", &dir)
                .env("XDG_DATA_HOME", &dir)
                .env("XDG_CACHE_HOME", &dir)
                .env_remove("DRATA_NO_RETRY_429")
                .env_remove("DRATA_REQUESTS_PER_MINUTE")
                .output()
                .expect("run drata")
        }
    })
    .await
    .expect("join")
}

/// `--help` of a command: no server, no request.
fn help(argv: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_drata"))
        .args(argv)
        .arg("--help")
        .output()
        .expect("run drata");
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8_lossy(&out.stdout).to_string()
}

async fn requests(server: &MockServer) -> Vec<wiremock::Request> {
    server.received_requests().await.unwrap_or_default()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn stdout_json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).expect("stdout is JSON")
}

const IDENTITIES: &str = "/custom-connections/3/hris-user-identities";

async fn upsert_answering(status: u16, rows: Value) -> (MockServer, Output) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(IDENTITIES))
        .respond_with(ResponseTemplate::new(status).set_body_json(rows))
        .expect(1)
        .mount(&server)
        .await;
    let data = r#"[{"identityId": "e1"}, {"identityId": "e2", "email": "bad"}, {"identityId": "e3"}]"#;
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "hris-identity",
            "upsert",
            "3",
            "--data",
            data,
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    (server, out)
}

#[tokio::test]
async fn hris_upsert_207_with_a_400_row_prints_every_row_and_exits_1() {
    let rows = json!([
        {"statusCode": 201, "data": {"id": 1, "identityId": "e1"}},
        {"statusCode": 400, "data": null, "error": {"message": "email must be an email"}},
        {"statusCode": 200, "data": null},
    ]);
    let (_server, out) = upsert_answering(207, rows.clone()).await;
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr(&out));
    assert_eq!(stdout_json(&out), rows);
    assert!(stderr(&out).contains("1 of 3 items failed"), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn hris_upsert_with_every_row_2xx_exits_0() {
    let rows = json!([
        {"statusCode": 201, "data": {"id": 1, "identityId": "e1"}},
        {"statusCode": 200, "data": {"id": 2, "identityId": "e2"}},
        {"statusCode": 200, "data": null},
    ]);
    let (_server, out) = upsert_answering(207, rows.clone()).await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout_json(&out), rows);
}

/// Audit round 3, must-fix 3: three identities sent and fewer rows back
/// (`[]` included) exits 1 naming both counts, even when every returned row
/// is 2xx.
#[tokio::test]
async fn hris_upsert_answered_with_fewer_rows_than_sent_exits_1() {
    for (rows, returned) in [
        (json!([{"statusCode": 201, "data": {"id": 1, "identityId": "e1"}}]), 1),
        (json!([]), 0),
    ] {
        let (_server, out) = upsert_answering(200, rows.clone()).await;
        assert_eq!(out.status.code(), Some(1), "{rows}: stderr: {}", stderr(&out));
        assert_eq!(stdout_json(&out), rows);
        let want = format!("sent 3 items, the response accounts for {returned}");
        assert!(stderr(&out).contains(&want), "stderr: {}", stderr(&out));
    }
}

#[tokio::test]
async fn hris_upsert_item_flags_send_one_record() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(IDENTITIES))
        .and(body_json(json!([{
            "identityId": "e1",
            "email": "j@acme.test",
            "separatedAt": null,
        }])))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!([{"statusCode": 201, "data": {"id": 1}}])))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "hris-identity",
            "upsert",
            "3",
            "--identity-id",
            "e1",
            "--email",
            "j@acme.test",
            "--clear-separated-at",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn hris_upsert_item_flag_with_data_exits_2_and_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "hris-identity",
            "upsert",
            "3",
            "--data",
            r#"[{"identityId": "e1"}]"#,
            "--email",
            "j@acme.test",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert!(stderr(&out).contains("--email"), "stderr: {}", stderr(&out));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn hris_upsert_data_that_is_not_an_identified_array_exits_2() {
    let server = MockServer::start().await;
    for data in [r#"{"identityId": "e1"}"#, "[]", r#"[{"email": "a@b.c"}]"#] {
        let out = run_binary(
            &server,
            &[
                "custom-connection",
                "hris-identity",
                "upsert",
                "3",
                "--data",
                data,
                "--allow-writes",
                "--yes",
            ],
        )
        .await;
        assert_eq!(out.status.code(), Some(2), "{data}: stderr: {}", stderr(&out));
    }
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn hris_identity_get_takes_the_prefixed_form_whole_and_refuses_a_bare_one() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{IDENTITIES}/identity-id:emp%2F1")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 9})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["custom-connection", "hris-identity", "get", "3", "identity-id:emp/1"],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let out = run_binary(&server, &["custom-connection", "hris-identity", "get", "3", "emp-1"]).await;
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr(&out));
    assert_eq!(requests(&server).await.len(), 1);
}

#[tokio::test]
async fn remove_without_yes_off_a_tty_is_refused_before_any_request() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["custom-connection", "remove", "4", "--allow-writes"]).await;
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr(&out));
    assert!(
        stderr(&out).contains("requires confirmation"),
        "stderr: {}",
        stderr(&out)
    );
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn create_with_a_read_only_key_sends_nothing() {
    let server = MockServer::start().await;
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "create",
            "--name",
            "HR",
            "--provider-type",
            "HRIS",
            "--yes",
        ],
    )
    .await;
    assert_ne!(out.status.code(), Some(0));
    assert!(requests(&server).await.is_empty());
}

#[tokio::test]
async fn create_sends_the_flags_merged_with_data() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/custom-connections"))
        .and(body_json(json!({
            "sampleData": {"name": "x"},
            "name": "Inventory",
            "providerTypes": ["CUSTOM"],
            "displayNameKey": "name",
            "workspaceIds": [1, 2],
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 7})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "create",
            "--name",
            "Inventory",
            "--provider-type",
            "custom",
            "--display-name-key",
            "name",
            "--workspace-id",
            "1",
            "2",
            "--data",
            r#"{"sampleData": {"name": "x"}}"#,
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout_json(&out)["id"], 7);
}

#[tokio::test]
async fn device_list_reads_the_connections_path_and_upsert_writes_the_custom_one() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/connections/4/devices"))
        .and(query_param("personnelId", "9"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": 1}], "pagination": {"cursor": null}})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/custom-connections/4/devices"))
        .and(body_json(json!({
            "personnelId": "email:a@b.test",
            "platformName": "LINUX",
            "platformVersion": "6.8",
            "serialNumber": "SN1",
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 2})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &["custom-connection", "device", "list", "4", "--personnel-id", "9"],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout_json(&out), json!({"data": [{"id": 1}]}));
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "device",
            "upsert",
            "4",
            "--personnel-id",
            "email:a@b.test",
            "--platform-name",
            "linux",
            "--platform-version",
            "6.8",
            "--serial-number",
            "SN1",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[tokio::test]
async fn device_remove_answered_204_exits_0() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/custom-connections/4/devices/8"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "custom-connection",
            "device",
            "remove",
            "4",
            "8",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[test]
fn device_list_and_upsert_are_beta_and_remove_is_not() {
    assert!(help(&["custom-connection", "device", "list"]).contains("(beta)"));
    assert!(help(&["custom-connection", "device", "upsert"]).contains("(beta)"));
    assert!(!help(&["custom-connection", "device", "remove"]).contains("(beta)"));
}

#[tokio::test]
async fn vendor_mapping_get_prints_the_grown_response_whole() {
    let server = MockServer::start().await;
    let body = json!({
        "connectionId": 5,
        "clientType": "IRONCLAD",
        "credentialType": "OAUTH",
        "aiMappingSuggested": true,
        "dryRun": true,
        "vendorMapping": {"name": "properties.counterpartyName.value"},
        "vendorTypes": ["vendor"],
    });
    Mock::given(method("GET"))
        .and(path("/connections/5/vendor-mapping"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body.clone()))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(&server, &["connection", "vendor-mapping", "get", "5"]).await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout_json(&out), body);
}

#[tokio::test]
async fn vendor_mapping_set_sends_the_given_fields() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/connections/5/vendor-mapping"))
        .and(body_json(json!({
            "vendorMapping": {"externalId": "id"},
            "dryRun": false,
            "vendorTypes": ["vendor", "supplier"],
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"connectionId": 5, "dryRun": false})))
        .expect(1)
        .mount(&server)
        .await;
    let out = run_binary(
        &server,
        &[
            "connection",
            "vendor-mapping",
            "set",
            "5",
            "--dry-run-mode",
            "false",
            "--vendor-type",
            "vendor",
            "supplier",
            "--data",
            r#"{"vendorMapping": {"externalId": "id"}}"#,
            "--allow-writes",
            "--yes",
        ],
    )
    .await;
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let out = run_binary(
        &server,
        &["connection", "vendor-mapping", "set", "5", "--allow-writes", "--yes"],
    )
    .await;
    assert_ne!(out.status.code(), Some(0));
    assert_eq!(requests(&server).await.len(), 1);
}
