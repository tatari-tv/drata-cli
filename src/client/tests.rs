#![allow(clippy::unwrap_used)]
use super::*;
use crate::backend::Backend;
use std::io::Write;
use tempfile::NamedTempFile;

#[test]
fn test_new_succeeds() {
    let client = DrataClient::new(Backend::Drata, "test-key".to_string(), Some("us"), false);
    assert!(client.is_ok());
}

#[test]
fn test_with_base_url() {
    let client = DrataClient::new(Backend::Drata, "test-key".to_string(), Some("us"), false)
        .unwrap()
        .with_base_url("https://custom.example.com".to_string());
    assert_eq!(client.base_url, "https://custom.example.com");
}

#[test]
fn test_new_rejects_unknown_region() {
    let result = DrataClient::new(Backend::Drata, "test-key".to_string(), Some("mars"), false);
    assert!(result.is_err(), "unknown region should return Err");
    if let Err(e) = result {
        let msg = e.to_string();
        assert!(msg.contains("mars"), "error should name the bad region: {msg}");
        assert!(msg.contains("us, eu, apac"), "error should list valid regions: {msg}");
    }
}

#[test]
fn test_allow_writes_reflects_construction() {
    let ro = DrataClient::new(Backend::Drata, "k".to_string(), Some("us"), false).unwrap();
    assert!(!ro.allow_writes());
    let rw = DrataClient::new(Backend::Drata, "k".to_string(), Some("us"), true).unwrap();
    assert!(rw.allow_writes());
}

#[test]
fn test_encode_query_escapes_reserved() {
    assert_eq!(encode_query("a b"), "a%20b");
    assert_eq!(encode_query("a&b=c"), "a%26b%3Dc");
    // Plain ASCII passes through untouched.
    assert_eq!(encode_query("simple"), "simple");
}

#[test]
fn encode_path_segment_keeps_one_segment() {
    assert_eq!(encode_path_segment("name:MFA check"), "name:MFA%20check");
    assert_eq!(encode_path_segment("a/b?c#d%"), "a%2Fb%3Fc%23d%25");
    assert_eq!(encode_path_segment("42"), "42");
}

// ---------------------------------------------------------------------------
// Phase 4: NDJSON streaming, multipart upload
// ---------------------------------------------------------------------------

use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn rw_client(server: &MockServer) -> DrataClient {
    DrataClient::new(Backend::Drata, "test-key".to_string(), Some("us"), true)
        .unwrap()
        .with_base_url(server.uri())
}

async fn ro_client_for_stream(server: &MockServer) -> DrataClient {
    DrataClient::new(Backend::Drata, "test-key".to_string(), Some("us"), false)
        .unwrap()
        .with_base_url(server.uri())
}

#[tokio::test]
async fn stream_all_writes_ndjson_lines() {
    let server = MockServer::start().await;
    // Two-page response.
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .and(query_param("size", CURSOR_SIZE_MAX.to_string()))
        .and(query_param_is_missing("cursor"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{"id": 1, "name": "A"}, {"id": 2, "name": "B"}],
            "pagination": {"cursor": "next"}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .and(query_param("size", CURSOR_SIZE_MAX.to_string()))
        .and(query_param("cursor", "next"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{"id": 3, "name": "C"}],
            "pagination": {"cursor": null}
        })))
        .mount(&server)
        .await;

    let client = ro_client_for_stream(&server).await;
    let mut out: Vec<u8> = Vec::new();
    let count = client.stream_all("/vendors", CURSOR_SIZE_MAX, &mut out).await.unwrap();
    assert_eq!(count, 3, "should stream 3 items");

    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "each item should be on its own line");

    // Each line is valid JSON
    for line in &lines {
        let parsed: serde_json::Value = serde_json::from_str(line).unwrap();
        assert!(parsed["id"].is_number(), "each line has an id: {line}");
    }

    // Lines are in order
    let ids: Vec<i64> = lines
        .iter()
        .map(|l| {
            serde_json::from_str::<serde_json::Value>(l).unwrap()["id"]
                .as_i64()
                .unwrap()
        })
        .collect();
    assert_eq!(ids, vec![1, 2, 3]);
}

#[tokio::test]
async fn stream_all_aborts_on_repeated_cursor() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/items"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{"id": 1}],
            "pagination": {"cursor": "stuck"}
        })))
        .mount(&server)
        .await;

    let client = ro_client_for_stream(&server).await;
    let mut out: Vec<u8> = Vec::new();
    // A repeated cursor now returns Err (fail-closed) instead of partial data.
    let result = client.stream_all("/items", CURSOR_SIZE_MAX, &mut out).await;
    assert!(result.is_err(), "repeated cursor should return Err, not partial data");
    let msg = result.unwrap_err().to_string();
    assert!(
        msg.contains("repeated cursor"),
        "error should mention repeated cursor: {msg}"
    );
}

#[tokio::test]
async fn post_multipart_sends_file() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/vendors/1/documents"))
        .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({"id": 10, "fileName": "test.txt"})))
        .expect(1)
        .mount(&server)
        .await;

    let client = rw_client(&server).await;

    // Create a temp file to upload.
    let mut tmp = NamedTempFile::new().unwrap();
    writeln!(tmp, "hello drata").unwrap();
    let path = tmp.path().to_path_buf();

    let form = Multipart::single("file", path);
    let result = client.post_multipart("/vendors/1/documents", &form).await.unwrap();
    assert_eq!(result["id"].as_u64(), Some(10));
}

#[tokio::test]
async fn post_multipart_blocked_on_readonly_client() {
    let server = MockServer::start().await;
    let client = DrataClient::new(Backend::Drata, "test-key".to_string(), Some("us"), false)
        .unwrap()
        .with_base_url(server.uri());

    let mut tmp = NamedTempFile::new().unwrap();
    writeln!(tmp, "data").unwrap();

    let form = Multipart::single("file", tmp.path());
    let err = client.post_multipart("/vendors/1/documents", &form).await.unwrap_err();
    let downcast = err.downcast_ref::<WriteGuardError>();
    assert!(downcast.is_some(), "expected WriteGuardError, got: {err}");
}

#[test]
fn multipart_builder_collects_files_and_fields() {
    let mut form = Multipart::single("file", "/tmp/a.pdf");
    form.add_file("files", "/tmp/b.pdf")
        .add_field("type", "ANTIVIRUS_EVIDENCE")
        .add_opt_field("description", Some("d"))
        .add_opt_field("skip", None::<String>);

    assert_eq!(form.files.len(), 2);
    assert_eq!(form.files[0].field, "file");
    assert_eq!(form.files[1].field, "files");
    // The None field is dropped; only `type` and `description` survive.
    assert_eq!(form.fields.len(), 2);
    assert!(
        form.fields
            .iter()
            .any(|(k, v)| k == "type" && v == "ANTIVIRUS_EVIDENCE")
    );
    assert!(form.fields.iter().any(|(k, v)| k == "description" && v == "d"));
    assert!(!form.is_empty());
}

fn cooldown_429() -> ResponseTemplate {
    // Retry-After: 0 keeps a retrying client fast; the count is what matters.
    ResponseTemplate::new(429)
        .insert_header("Retry-After", "0")
        .set_body_json(serde_json::json!({"message": "test is cooling down"}))
}

#[tokio::test]
async fn retry_never_sends_once() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/retest"))
        .respond_with(cooldown_429())
        .mount(&server)
        .await;

    let client = rw_client(&server).await;
    let err = client
        .send_inner(Method::POST, "/retest", Some(serde_json::json!({})), Retry429::Never)
        .await
        .unwrap_err();

    assert_eq!(server.received_requests().await.unwrap().len(), 1);
    let api = err.downcast_ref::<ApiError>().expect("429 surfaces as ApiError");
    assert_eq!(api.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(format!("{err:#}").contains("test is cooling down"), "{err:#}");
}

fn long_429() -> ResponseTemplate {
    ResponseTemplate::new(429)
        .insert_header("Retry-After", "120")
        .set_body_json(serde_json::json!({"message": "slow down"}))
}

#[tokio::test]
async fn no_retry_429_returns_429_without_sleeping() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .respond_with(long_429())
        .mount(&server)
        .await;

    let client = rw_client(&server).await.with_retry_429(Retry429::Never);
    let started = std::time::Instant::now();
    // The call itself says Default: the client-wide Never must override it.
    let err = client
        .send_inner(Method::GET, "/vendors", None, Retry429::Default)
        .await
        .unwrap_err();

    assert_eq!(server.received_requests().await.unwrap().len(), 1);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "slept: {:?}",
        started.elapsed()
    );
    let msg = err.to_string();
    assert!(msg.contains("429"), "{msg}");
    assert!(msg.contains("Retry-After: 120s"), "{msg}");
    let api = err.downcast_ref::<ApiError>().expect("still an ApiError");
    assert_eq!(api.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn never_without_retry_after_header_says_absent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .respond_with(ResponseTemplate::new(429).set_body_json(serde_json::json!({"message": "x"})))
        .mount(&server)
        .await;

    let client = rw_client(&server).await.with_retry_429(Retry429::Never);
    let err = client.get("/vendors").await.unwrap_err();
    assert!(err.to_string().contains("Retry-After: absent"), "{err}");
}

#[tokio::test]
async fn no_retry_429_multipart_sends_once() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/vendors/1/documents"))
        .respond_with(long_429())
        .mount(&server)
        .await;

    let client = rw_client(&server).await.with_retry_429(Retry429::Never);
    let mut tmp = NamedTempFile::new().unwrap();
    writeln!(tmp, "hello drata").unwrap();
    let form = Multipart::single("file", tmp.path().to_path_buf());
    let started = std::time::Instant::now();
    let err = client.post_multipart("/vendors/1/documents", &form).await.unwrap_err();

    assert_eq!(server.received_requests().await.unwrap().len(), 1);
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(err.to_string().contains("Retry-After: 120s"), "{err}");
}

#[tokio::test]
async fn exhausted_retries_report_real_send_count_and_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "0")
                .set_body_json(serde_json::json!({})),
        )
        .mount(&server)
        .await;

    let client = rw_client(&server).await;
    let err = client.get("/vendors").await.unwrap_err();

    let sent = server.received_requests().await.unwrap().len();
    assert_eq!(sent as u32, MAX_RETRY_ATTEMPTS + 1);
    let msg = err.to_string();
    assert!(msg.contains(&format!("after {sent} attempts")), "{msg}");
    assert!(msg.contains("last Retry-After: 0s"), "{msg}");
}

#[tokio::test]
async fn post_once_sends_one_bodiless_post_on_429() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/retest"))
        .respond_with(cooldown_429())
        .mount(&server)
        .await;

    let client = rw_client(&server).await;
    let err = client.post_once("/retest").await.unwrap_err();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1, "a 429 is not retried");
    assert!(requests[0].body.is_empty(), "no body is sent");
    let api = err.downcast_ref::<ApiError>().expect("429 surfaces as ApiError");
    assert_eq!(api.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn post_once_is_write_guarded() {
    let server = MockServer::start().await;
    let client = ro_client_for_stream(&server).await;
    let err = client.post_once("/retest").await.unwrap_err();
    assert!(err.downcast_ref::<WriteGuardError>().is_some(), "{err}");
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn retry_default_retries_429() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .respond_with(cooldown_429())
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": 1})))
        .mount(&server)
        .await;

    let client = rw_client(&server).await;
    let v = client
        .send_inner(Method::GET, "/vendors", None, Retry429::Default)
        .await
        .unwrap();

    assert_eq!(v["id"], 1);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[test]
fn retry_delay_honors_a_long_retry_after_up_to_the_cap() {
    // Drata's edge sent 162 during the v0.2.0 shakedown; a 60s cap wasted every retry.
    assert_eq!(retry_delay(Some("162")), 162);
    assert_eq!(retry_delay(Some("99999")), MAX_RETRY_DELAY_SECS);
    assert_eq!(retry_delay(None), DEFAULT_RETRY_DELAY_SECS);
    assert_eq!(retry_delay(Some("soon")), DEFAULT_RETRY_DELAY_SECS);
}

async fn three_page_server(route: &str) -> MockServer {
    let server = MockServer::start().await;
    for (cursor_in, cursor_out, ids) in [
        (None, Some("p2"), [1, 2]),
        (Some("p2"), Some("p3"), [3, 4]),
        (Some("p3"), None, [5, 6]),
    ] {
        let mut m = Mock::given(method("GET")).and(path(route));
        m = match cursor_in {
            Some(c) => m.and(query_param("cursor", c)),
            None => m.and(query_param_is_missing("cursor")),
        };
        m.respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": ids.iter().map(|i| serde_json::json!({"id": i})).collect::<Vec<_>>(),
            "pagination": {"cursor": cursor_out}
        })))
        .mount(&server)
        .await;
    }
    server
}

#[tokio::test]
async fn get_all_limited_stops_fetching_once_the_limit_is_reached() {
    let server = three_page_server("/assets").await;
    let client = ro_client_for_stream(&server).await;
    let items = client
        .get_all_limited("/assets", CURSOR_SIZE_MAX, Some(3))
        .await
        .unwrap();
    let ids: Vec<i64> = items.iter().map(|v| v["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, vec![1, 2, 3]);
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 2, "page 3 must not be fetched");
    assert!(
        reqs[0].url.query().unwrap().contains("size=3"),
        "page size shrinks to the limit: {}",
        reqs[0].url
    );
}

#[tokio::test]
async fn stream_all_limited_writes_exactly_limit_lines() {
    let server = three_page_server("/events").await;
    let client = ro_client_for_stream(&server).await;
    let mut out: Vec<u8> = Vec::new();
    let n = client
        .stream_all_limited("/events", CURSOR_SIZE_MAX, Some(1), &mut out)
        .await
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(String::from_utf8(out).unwrap().lines().count(), 1);
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn page_requests_are_paced_under_the_rate_limit() {
    // Local request latency alone runs into the hundreds of ms in a debug build,
    // so a 150ms floor is not measurable here; a 1s interval is, and the drain
    // uses the same code path whatever the interval.
    assert_eq!(MIN_PAGE_INTERVAL, Duration::from_millis(150));
    let server = three_page_server("/events").await;
    let interval = Duration::from_secs(1);
    let client = ro_client_for_stream(&server).await.with_page_interval(interval);
    let start = std::time::Instant::now();
    let items = client.get_all("/events", CURSOR_SIZE_MAX).await.unwrap();
    assert_eq!(items.len(), 6);
    assert!(
        start.elapsed() >= interval * 2,
        "3 pages took {:?}, under two {:?} intervals",
        start.elapsed(),
        interval
    );
}

#[test]
fn body_fields_flatten_scalars_and_arrays() {
    let mut form = Multipart::new();
    form.add_body_fields(&serde_json::json!({"name": "n", "ownerId": 7, "groupIds": [1, 2], "on": true}))
        .unwrap();
    let mut fields = form.fields.clone();
    fields.sort();
    assert_eq!(
        fields,
        vec![
            ("groupIds".to_string(), "1".to_string()),
            ("groupIds".to_string(), "2".to_string()),
            ("name".to_string(), "n".to_string()),
            ("on".to_string(), "true".to_string()),
            ("ownerId".to_string(), "7".to_string()),
        ]
    );
}

#[test]
fn body_fields_refuse_null_and_objects() {
    for body in [
        serde_json::json!({"disclaimer": null}),
        serde_json::json!({"customFields": [{"id": 1, "value": 2}]}),
        serde_json::json!({"x": {"a": 1}}),
    ] {
        let err = Multipart::new().add_body_fields(&body).unwrap_err().to_string();
        let key = body.as_object().unwrap().keys().next().unwrap().clone();
        assert!(err.contains(&format!("`{key}`")), "{err}");
    }
    assert!(Multipart::new().add_body_fields(&serde_json::json!([1])).is_err());
}

// ---------------------------------------------------------------------------
// The host-wide budget at the `transmit` seam
// ---------------------------------------------------------------------------

/// The tokens left in `dir`'s `drata-us` bucket.
fn budget_tokens(dir: &std::path::Path) -> f64 {
    let state: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("drata-us.json")).unwrap()).unwrap();
    state["tokens"].as_f64().unwrap()
}

fn budgeted(client: DrataClient, dir: &std::path::Path) -> DrataClient {
    // 60/min: a test's few milliseconds refill a negligible sliver of a token.
    client.with_budget(Budget::new(dir.to_path_buf(), "drata-us".into(), 60).unwrap())
}

#[tokio::test]
async fn every_send_attempt_takes_a_budget_token_retries_included() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .respond_with(cooldown_429())
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": 1})))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let client = budgeted(rw_client(&server).await, dir.path());

    client.get("/vendors").await.unwrap();

    assert_eq!(server.received_requests().await.unwrap().len(), 2);
    let tokens = budget_tokens(dir.path());
    assert!(
        (8.0..8.5).contains(&tokens),
        "two sends from a burst of 10 left {tokens}"
    );
}

#[tokio::test]
async fn a_multipart_send_takes_a_budget_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/vendors/1/documents"))
        .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({"id": 10})))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let client = budgeted(rw_client(&server).await, dir.path());
    let mut file = NamedTempFile::new().unwrap();
    writeln!(file, "hello drata").unwrap();

    client
        .post_multipart("/vendors/1/documents", &Multipart::single("file", file.path()))
        .await
        .unwrap();

    let tokens = budget_tokens(dir.path());
    assert!(
        (9.0..9.5).contains(&tokens),
        "one send from a burst of 10 left {tokens}"
    );
}

#[tokio::test]
async fn a_budget_error_sends_nothing() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("drata-us.json");
    std::fs::write(&state, "garbage").unwrap();
    let client = budgeted(rw_client(&server).await, dir.path());

    let err = format!("{:#}", client.get("/vendors").await.unwrap_err());

    assert!(err.contains(&state.display().to_string()), "{err}");
    assert!(
        !err.contains("HTTP request failed"),
        "a budget error is not a send error: {err}"
    );
    assert_eq!(server.received_requests().await.unwrap().len(), 0);
}
