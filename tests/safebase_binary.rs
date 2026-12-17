//! Process-level checks: the built `drata` binary against a wiremock SafeBase.
//! The mock is reached through `DRATA_TEST_BASE_URL`, honored in debug builds only.

use serde_json::{Value, json};
use std::process::Command;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test(flavor = "multi_thread")]
async fn member_list_answered_404_prints_an_empty_list_and_exits_0() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/accounts/members"))
        .and(query_param("email", "nobody@example.com"))
        .respond_with(ResponseTemplate::new(404).set_body_json(
            json!({"statusCode": 404, "cause": "not_found", "name": "ApiError", "message": "Not found", "error": "not_found"}),
        ))
        .expect(1)
        .mount(&server)
        .await;

    let scratch = tempfile::tempdir().expect("tempdir");
    let uri = server.uri();
    let out = tokio::task::spawn_blocking({
        let dir = scratch.path().to_path_buf();
        move || {
            Command::new(env!("CARGO_BIN_EXE_drata"))
                .args(["safebase", "member", "list", "--email", "nobody@example.com"])
                .env("DRATA_TEST_BASE_URL", uri)
                .env("SAFEBASE_API_KEY", "sb-test-key")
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
    .expect("join");

    let stdout = String::from_utf8(out.stdout).expect("utf8");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stdout: {stdout}\nstderr: {stderr}");
    let printed: Value = serde_json::from_str(&stdout).expect("stdout is JSON");
    assert_eq!(printed, json!({"data": []}), "{stdout}");
    eprintln!("observed stdout: {}", stdout.trim());
}
