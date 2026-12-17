//! `--no-retry-429` / `DRATA_NO_RETRY_429` at the process level: a 429 fails
//! at once with the server's `Retry-After` named, and a malformed env value is
//! a usage error (exit 2) before anything is sent.

use std::process::{Command, Output};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Run the built binary with `argv` against `server`, with `envs` added, a
/// Drata key from the environment and an empty config home.
async fn run_binary(server: &MockServer, argv: &[&str], envs: &[(&str, &str)]) -> Output {
    let scratch = tempfile::tempdir().expect("tempdir");
    let uri = server.uri();
    let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    let envs: Vec<(String, String)> = envs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    tokio::task::spawn_blocking({
        let dir = scratch.path().to_path_buf();
        move || {
            Command::new(env!("CARGO_BIN_EXE_drata"))
                .args(&argv)
                .env("DRATA_TEST_BASE_URL", uri)
                .env("DRATA_API_KEY", "drata-test-key")
                .env_remove("DRATA_PROFILE")
                .env_remove("DRATA_NO_RETRY_429")
                .env("XDG_CONFIG_HOME", &dir)
                .env("XDG_DATA_HOME", &dir)
                .env("XDG_CACHE_HOME", &dir)
                .envs(envs)
                .output()
                .expect("run drata")
        }
    })
    .await
    .expect("join")
}

#[tokio::test]
async fn no_retry_429_env_fails_fast() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "120")
                .set_body_json(serde_json::json!({"message": "slow down"})),
        )
        .mount(&server)
        .await;

    let started = std::time::Instant::now();
    let out = run_binary(&server, &["user", "list"], &[("DRATA_NO_RETRY_429", "1")]).await;
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Retry-After: 120s"), "{stderr}");
    assert!(!stderr.contains("drata: rate limited, waiting"), "{stderr}");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn no_retry_429_flag_fails_fast() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "120"))
        .mount(&server)
        .await;

    let out = run_binary(&server, &["--no-retry-429", "user", "list"], &[]).await;
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Retry-After: 120s"), "{stderr}");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn bad_no_retry_429_env_exits_2() {
    let server = MockServer::start().await;
    let out = run_binary(&server, &["user", "list"], &[("DRATA_NO_RETRY_429", "maybe")]).await;
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("DRATA_NO_RETRY_429"), "{stderr}");
    assert_eq!(server.received_requests().await.unwrap().len(), 0);
}
