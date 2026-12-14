#![allow(clippy::unwrap_used)]
use super::*;
use crate::backend::Backend;
use serde_json::json;
use wiremock::matchers::{method, path as url_path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> DrataClient {
    DrataClient::new(Backend::Drata, "test-key".to_string(), Some("us"), false)
        .unwrap()
        .with_base_url(server.uri())
}

fn job(status: &str) -> Value {
    json!({"jobId": "j1", "status": status, "result": null, "createdAt": "t", "completedAt": null})
}

#[test]
fn status_is_read_case_insensitively_and_unknown_fails() {
    assert_eq!(status_of(&job("Pending")).unwrap(), JobStatus::Pending);
    assert_eq!(status_of(&job("COMPLETED")).unwrap(), JobStatus::Completed);
    assert!(status_of(&job("Failed")).unwrap().is_terminal());
    assert!(!status_of(&job("Running")).unwrap().is_terminal());
    let err = status_of(&job("Queued")).unwrap_err().to_string();
    assert!(err.contains("Queued"), "{err}");
    assert!(status_of(&json!({"jobId": "j1"})).is_err());
}

#[test]
fn job_id_and_signed_url_are_required() {
    assert_eq!(job_id_of(&job("Pending")).unwrap(), "j1");
    assert!(job_id_of(&json!({"jobId": ""})).is_err());
    assert!(job_id_of(&json!({})).is_err());
    assert_eq!(
        signed_url(&json!({"result": "https://s3/x.pdf?sig=1"})).unwrap(),
        "https://s3/x.pdf?sig=1"
    );
    assert!(signed_url(&job("Completed")).is_err());
}

#[test]
fn an_existing_dest_is_refused_unless_forced() {
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("e.pdf");
    check_dest(&dest, false).unwrap();
    std::fs::write(&dest, b"old").unwrap();
    let err = check_dest(&dest, false).unwrap_err().to_string();
    assert!(err.contains("--force"), "{err}");
    check_dest(&dest, true).unwrap();
}

#[test]
fn paths_encode_both_ids() {
    assert_eq!(path::build(JOBS, &[&"e/1"]).unwrap(), "/events/e%2F1/download-jobs");
    assert_eq!(
        path::build(JOB, &[&"1", &"j?1"]).unwrap(),
        "/events/1/download-jobs/j%3F1"
    );
}

#[tokio::test]
async fn wait_for_polls_until_a_terminal_status() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(url_path("/events/1/download-jobs/j1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(job("Running")))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(url_path("/events/1/download-jobs/j1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(job("Completed")))
        .with_priority(2)
        .mount(&server)
        .await;
    let done = wait_for(
        &client(&server),
        "/events/1/download-jobs/j1",
        "j1",
        job("Pending"),
        Duration::from_millis(5),
        Duration::from_secs(10),
    )
    .await
    .unwrap();
    assert_eq!(status_of(&done).unwrap(), JobStatus::Completed);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn wait_for_returns_a_terminal_job_without_polling() {
    let server = MockServer::start().await;
    let done = wait_for(
        &client(&server),
        "/events/1/download-jobs/j1",
        "j1",
        job("Failed"),
        Duration::from_millis(5),
        Duration::from_secs(10),
    )
    .await
    .unwrap();
    assert_eq!(status_of(&done).unwrap(), JobStatus::Failed);
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn wait_for_expires_naming_the_job_and_its_last_status() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(job("Running")))
        .mount(&server)
        .await;
    let err = wait_for(
        &client(&server),
        "/events/1/download-jobs/j1",
        "j1",
        job("Pending"),
        Duration::from_millis(20),
        Duration::from_millis(100),
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(err.contains("download job j1 did not finish"), "{err}");
    assert!(err.contains("last status: Running"), "{err}");
}

#[tokio::test]
async fn the_deadline_cuts_a_poll_waiting_on_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "30"))
        .mount(&server)
        .await;
    let started = std::time::Instant::now();
    let err = wait_for(
        &client(&server),
        "/events/1/download-jobs/j1",
        "j1",
        job("Pending"),
        Duration::from_millis(10),
        Duration::from_millis(300),
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(err.contains("did not finish"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
}

#[test]
fn redacted_keeps_the_url_path_and_drops_the_query() {
    let job = json!({"jobId": "j1", "result": "https://h.test/a.pdf?X-Amz-Signature=s3cr3t"});
    assert_eq!(redacted(&job)["result"], json!("https://h.test/a.pdf?[redacted]"));
    assert_eq!(redacted(&job)["jobId"], json!("j1"));
    let none = json!({"jobId": "j1", "result": null});
    assert_eq!(redacted(&none), none);
}
