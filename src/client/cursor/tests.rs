#![allow(clippy::unwrap_used)]
use super::*;
use crate::backend::Backend;
use serde_json::json;
use std::time::Duration;
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PATH: &str = "/users/572/assigned-policies";

fn client(server: &MockServer) -> DrataClient {
    DrataClient::new(Backend::Drata, "k".to_string(), Some("us"), false)
        .unwrap()
        .with_base_url(server.uri())
        .with_page_interval(Duration::ZERO)
}

/// The malformed page-two fixtures from soc2-policy-docs `bin/tests/test_acks.py`.
fn malformed_pages() -> Vec<Value> {
    vec![
        json!({}),
        json!([]),
        json!({"data": []}),
        json!({"data": [], "pagination": {}}),
        json!({"data": [], "pagination": {"cursor": ""}}),
        json!({"data": {}, "pagination": {"cursor": null}}),
    ]
}

#[test]
fn read_page_takes_a_cursor_or_the_end() {
    let page = json!({"data": [{"id": 1}], "pagination": {"cursor": "c2"}});
    let (items, next) = read_page(PATH, 1, &page).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(next.as_deref(), Some("c2"));
    let last = json!({"data": [], "pagination": {"cursor": null}});
    assert_eq!(read_page(PATH, 1, &last).unwrap().1, None);
}

#[test]
fn read_page_rejects_every_malformed_page_naming_path_and_page() {
    let mut bad = malformed_pages();
    bad.push(json!({"data": [], "pagination": {"cursor": 7}}));
    bad.push(json!({"data": [], "pagination": null}));
    for page in bad {
        let err = read_page(PATH, 2, &page).unwrap_err().to_string();
        assert!(err.contains(PATH) && err.contains("page 2"), "{page}: {err}");
    }
}

#[test]
fn page_url_adds_size_then_the_encoded_cursor() {
    assert_eq!(page_url("/p", 500, None), "/p?size=500");
    assert_eq!(page_url("/p?x=1", 50, None), "/p?x=1&size=50");
    assert_eq!(page_url("/p", 500, Some("a=b+c")), "/p?size=500&cursor=a%3Db%2Bc");
}

async fn page_one(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param_is_missing("cursor"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": 1}], "pagination": {"cursor": "c2"}})),
        )
        .mount(server)
        .await;
}

/// Each malformed fixture as page two: the drain errors naming path and page
/// 2, buffers nothing for print, and an NDJSON stream writes no line from the
/// bad page.
#[tokio::test]
async fn drain_rejects_malformed_page() {
    for bad in malformed_pages() {
        let server = MockServer::start().await;
        page_one(&server).await;
        Mock::given(method("GET"))
            .and(path(PATH))
            .and(query_param("cursor", "c2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(bad.clone()))
            .mount(&server)
            .await;
        let c = client(&server);

        let err = c.get_all(PATH, CURSOR_SIZE_MAX).await.unwrap_err().to_string();
        assert!(err.contains(PATH) && err.contains("page 2"), "{bad}: {err}");

        let mut out: Vec<u8> = Vec::new();
        let err = c
            .stream_all(PATH, CURSOR_SIZE_MAX, &mut out)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("page 2"), "{bad}: {err}");
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "{\"id\":1}\n",
            "{bad}: only page one streamed"
        );
    }
}

#[tokio::test]
async fn requests_the_callers_page_size() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param("size", "50"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})))
        .expect(1)
        .mount(&server)
        .await;
    assert!(client(&server).get_all(PATH, 50).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_limit_under_the_page_size_shrinks_the_page() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param("size", "2"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data": [{"id": 1}, {"id": 2}], "pagination": {"cursor": "c2"}})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let items = client(&server).get_all_limited(PATH, 50, Some(2)).await.unwrap();
    assert_eq!(items.len(), 2);
}

#[tokio::test]
async fn envelope_keeps_the_first_pages_other_keys() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param_is_missing("cursor"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": 1}],
            "pagination": {"cursor": "c2"},
            "lastCheck": "2026-12-01T00:00:00.000Z"
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param("cursor", "c2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": 2}],
            "pagination": {"cursor": null},
            "lastCheck": "later page, ignored"
        })))
        .mount(&server)
        .await;
    let (items, envelope) = client(&server).get_all_envelope(PATH, CURSOR_SIZE_MAX).await.unwrap();
    assert_eq!(items, vec![json!({"id": 1}), json!({"id": 2})]);
    assert_eq!(envelope.len(), 1, "{envelope:?}");
    assert_eq!(envelope["lastCheck"], "2026-12-01T00:00:00.000Z");
}

#[tokio::test]
async fn envelope_is_empty_when_the_page_has_only_data_and_pagination() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [], "pagination": {"cursor": null}})))
        .mount(&server)
        .await;
    let (items, envelope) = client(&server).get_all_envelope(PATH, CURSOR_SIZE_MAX).await.unwrap();
    assert!(items.is_empty() && envelope.is_empty());
}
