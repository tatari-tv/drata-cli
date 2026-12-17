//! `event download-job create | get` at the process level: polling with
//! `--wait`, the `--save` download through the credential-free presigned
//! client, the timeout, `Failed`, and the refusals that send nothing.

use serde_json::{Value, json};
use std::process::{Command, Output};
use wiremock::matchers::{method, path};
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

async fn requests(server: &MockServer) -> Vec<wiremock::Request> {
    server.received_requests().await.unwrap_or_default()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

const JOBS: &str = "/events/1/download-jobs";
const JOB: &str = "/events/1/download-jobs/j1";
const PDF: &[u8] = b"%PDF-1.7 event pdf bytes";
const SIGNATURE: &str = "X-Amz-Signature=sekrit";

fn job(status: &str, result: Option<&str>) -> Value {
    json!({
        "jobId": "j1",
        "status": status,
        "result": result,
        "createdAt": "2026-12-13T00:00:00.000Z",
        "completedAt": null,
    })
}

async fn mount_create(server: &MockServer, status: &str) {
    Mock::given(method("POST"))
        .and(path(JOBS))
        .respond_with(ResponseTemplate::new(201).set_body_json(job(status, None)))
        .mount(server)
        .await;
}

async fn mount_get(server: &MockServer, body: Value) {
    Mock::given(method("GET"))
        .and(path(JOB))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

/// The signed-URL server: serves the PDF at `/event.pdf`.
async fn presigned() -> (MockServer, String) {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/event.pdf"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(PDF))
        .mount(&server)
        .await;
    let url = format!("{}/event.pdf?{SIGNATURE}", server.uri());
    (server, url)
}

#[tokio::test]
async fn create_save_polls_pending_to_completed_and_downloads_without_the_key() {
    let api = MockServer::start().await;
    let (s3, url) = presigned().await;
    mount_create(&api, "Pending").await;
    mount_get(&api, job("Completed", Some(&url))).await;
    let dir = tempfile::tempdir().expect("tempdir");
    let dest = dir.path().join("event.pdf");

    let out = run_binary(
        &api,
        &[
            "event",
            "download-job",
            "create",
            "1",
            "--save",
            dest.to_str().expect("utf-8 path"),
            "--allow-writes",
            "--yes",
        ],
    )
    .await;

    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(0), "stderr: {err}");
    assert!(err.contains("download job j1: Pending"), "{err}");
    assert!(err.contains("download job j1: Completed"), "{err}");
    assert!(
        err.find("j1: Pending") < err.find("j1: Completed"),
        "statuses out of order: {err}"
    );
    assert_eq!(std::fs::read(&dest).expect("saved file"), PDF);
    assert!(!dest.with_extension("pdf.partial").exists());

    let api_requests = requests(&api).await;
    let calls: Vec<(String, String)> = api_requests
        .iter()
        .map(|r| (r.method.to_string(), r.url.path().to_string()))
        .collect();
    assert_eq!(
        calls,
        [
            ("POST".to_string(), JOBS.to_string()),
            ("GET".to_string(), JOB.to_string())
        ]
    );
    let s3_requests = requests(&s3).await;
    assert_eq!(s3_requests.len(), 1);
    assert!(
        s3_requests[0].headers.get("authorization").is_none(),
        "the presigned server saw an Authorization header"
    );

    let printed: Value = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert_eq!(printed["jobId"], "j1");
    assert_eq!(printed["status"], "Completed");
    assert_eq!(printed["bytes"], PDF.len());
    assert!(!stdout(&out).contains("sekrit") && !err.contains("sekrit"));
}

#[tokio::test]
async fn create_wait_failed_prints_the_job_and_exits_1() {
    let api = MockServer::start().await;
    mount_create(&api, "Pending").await;
    let mut failed = job("Failed", None);
    failed["errorMessage"] = json!("no pdf for you");
    mount_get(&api, failed).await;

    let out = run_binary(
        &api,
        &[
            "event",
            "download-job",
            "create",
            "1",
            "--wait",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;

    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "stderr: {err}");
    assert!(err.contains("download job j1: Failed"), "{err}");
    assert!(err.contains("no pdf for you"), "{err}");
    let printed: Value = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert_eq!(printed["status"], "Failed");
}

#[tokio::test]
async fn create_wait_timeout_exits_1_naming_the_job() {
    let api = MockServer::start().await;
    mount_create(&api, "Pending").await;
    mount_get(&api, job("Running", None)).await;

    let out = run_binary(
        &api,
        &[
            "event",
            "download-job",
            "create",
            "1",
            "--wait",
            "--timeout",
            "1",
            "--allow-writes",
            "--yes",
        ],
    )
    .await;

    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "stderr: {err}");
    assert!(err.contains("download job j1 did not finish within 1s"), "{err}");
}

#[tokio::test]
async fn create_without_wait_prints_the_job_after_one_post() {
    let api = MockServer::start().await;
    mount_create(&api, "Pending").await;

    let out = run_binary(
        &api,
        &["event", "download-job", "create", "1", "--allow-writes", "--yes"],
    )
    .await;

    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let printed: Value = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert_eq!(printed["jobId"], "j1");
    assert_eq!(requests(&api).await.len(), 1);
}

#[tokio::test]
async fn create_on_a_read_only_key_sends_nothing() {
    let api = MockServer::start().await;
    mount_create(&api, "Pending").await;

    let out = run_binary(&api, &["event", "download-job", "create", "1", "--yes"]).await;

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("--allow-writes"), "{}", stderr(&out));
    assert!(requests(&api).await.is_empty());
}

#[tokio::test]
async fn create_save_onto_an_existing_file_sends_nothing() {
    let api = MockServer::start().await;
    mount_create(&api, "Pending").await;
    let dir = tempfile::tempdir().expect("tempdir");
    let dest = dir.path().join("event.pdf");
    std::fs::write(&dest, b"keep me").expect("write");

    let out = run_binary(
        &api,
        &[
            "event",
            "download-job",
            "create",
            "1",
            "--save",
            dest.to_str().expect("utf-8 path"),
            "--allow-writes",
            "--yes",
        ],
    )
    .await;

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("--force"), "{}", stderr(&out));
    assert!(requests(&api).await.is_empty());
    assert_eq!(std::fs::read(&dest).expect("file"), b"keep me");
}

#[tokio::test]
async fn get_save_with_force_overwrites_a_completed_job() {
    let api = MockServer::start().await;
    let (s3, url) = presigned().await;
    mount_get(&api, job("Completed", Some(&url))).await;
    let dir = tempfile::tempdir().expect("tempdir");
    let dest = dir.path().join("event.pdf");
    std::fs::write(&dest, b"old").expect("write");

    let out = run_binary(
        &api,
        &[
            "event",
            "download-job",
            "get",
            "1",
            "j1",
            "--save",
            dest.to_str().expect("utf-8 path"),
            "--force",
        ],
    )
    .await;

    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(std::fs::read(&dest).expect("saved"), PDF);
    assert_eq!(requests(&s3).await.len(), 1);
}

#[tokio::test]
async fn get_save_on_a_job_not_completed_exits_1_naming_the_status() {
    let api = MockServer::start().await;
    let (s3, _) = presigned().await;
    mount_get(&api, job("Running", None)).await;
    let dir = tempfile::tempdir().expect("tempdir");
    let dest = dir.path().join("event.pdf");

    let out = run_binary(
        &api,
        &[
            "event",
            "download-job",
            "get",
            "1",
            "j1",
            "--save",
            dest.to_str().expect("utf-8 path"),
        ],
    )
    .await;

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("is Running, not Completed"), "{}", stderr(&out));
    assert!(requests(&s3).await.is_empty());
    assert!(!dest.exists());
}

#[tokio::test]
async fn get_without_save_prints_any_status() {
    let api = MockServer::start().await;
    mount_get(&api, job("Running", None)).await;

    let out = run_binary(&api, &["event", "download-job", "get", "1", "j1"]).await;

    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let printed: Value = serde_json::from_slice(&out.stdout).expect("stdout is JSON");
    assert_eq!(printed["status"], "Running");
}

#[tokio::test]
async fn force_and_timeout_need_the_flags_they_modify() {
    let api = MockServer::start().await;
    for argv in [
        &["event", "download-job", "create", "1", "--force"][..],
        &["event", "download-job", "create", "1", "--timeout", "5"][..],
        &["event", "download-job", "get", "1", "j1", "--force"][..],
        &["event", "download-job", "create", "1", "--wait", "--timeout", "0"][..],
    ] {
        let out = run_binary(&api, argv).await;
        assert_eq!(out.status.code(), Some(2), "{argv:?}: {}", stderr(&out));
    }
    assert!(requests(&api).await.is_empty());
}

#[tokio::test]
async fn create_help_describes_wait_save_and_timeout() {
    let api = MockServer::start().await;
    let out = run_binary(&api, &["event", "download-job", "create", "--help"]).await;
    let help = stdout(&out);
    for needle in ["--wait", "--save", "--timeout", "every 2 seconds", "--allow-writes"] {
        assert!(help.contains(needle), "missing {needle}: {help}");
    }
}

/// Audit round 3, fold 10(c): no `--save` error path prints the signed URL's
/// query, even for a malformed or Failed job that carries one.
#[tokio::test]
async fn save_error_paths_never_print_the_signed_query() {
    let signed = "https://example.test/file.pdf?marker=review&X-Amz-Signature=sekrit";
    let cases = [
        ("no status", json!({"jobId": "j1", "result": signed})),
        (
            "unknown status",
            json!({"jobId": "j1", "status": "Weird", "result": signed}),
        ),
        ("no jobId", json!({"status": "Pending", "result": signed})),
        (
            "Failed",
            json!({"jobId": "j1", "status": "Failed", "errorMessage": "boom", "result": signed}),
        ),
    ];
    for (label, body) in cases {
        let api = MockServer::start().await;
        mount_get(&api, body).await;
        let dir = tempfile::tempdir().expect("tempdir");
        let dest = dir.path().join("event.pdf");
        let out = run_binary(
            &api,
            &[
                "event",
                "download-job",
                "get",
                "1",
                "j1",
                "--save",
                dest.to_str().expect("utf-8 path"),
            ],
        )
        .await;
        let (err, printed) = (stderr(&out), stdout(&out));
        assert_ne!(out.status.code(), Some(0), "{label}: {err}");
        for leaked in ["marker=review", "sekrit"] {
            assert!(
                !err.contains(leaked) && !printed.contains(leaked),
                "{label}: `{leaked}` leaked\nstderr: {err}\nstdout: {printed}"
            );
        }
        assert!(!dest.exists(), "{label}: nothing saved");
    }
}
