#![allow(clippy::unwrap_used)]
use super::*;
use crate::backend::Backend;
use serde_json::json;
use std::time::Duration;
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PATH: &str = "/ticketing-connections/1/projects";

fn client(server: &MockServer) -> DrataClient {
    DrataClient::new(Backend::Drata, "k".to_string(), Some("us"), false)
        .unwrap()
        .with_base_url(server.uri())
        .with_page_interval(Duration::ZERO)
}

#[test]
fn read_page_takes_a_token_or_the_end() {
    let page = json!({"data": [{"id": "1"}], "nextPage": "t2"});
    let (items, next) = read_page(PATH, 1, &page).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(next, NextPage::Token("t2".into()));
    for last in [json!({"data": [], "nextPage": null}), json!({"data": []})] {
        assert_eq!(read_page(PATH, 1, &last).unwrap().1, NextPage::End, "{last}");
    }
}

#[test]
fn read_page_rejects_every_malformed_page_naming_path_and_page() {
    for bad in [
        json!([]),
        json!({}),
        json!({"data": {}}),
        json!({"data": [], "nextPage": ""}),
        json!({"data": [], "nextPage": 7}),
        json!({"data": [], "nextPage": {}}),
    ] {
        let err = read_page(PATH, 3, &bad).unwrap_err().to_string();
        assert!(err.contains(PATH) && err.contains("page 3"), "{bad}: {err}");
    }
}

#[test]
fn page_url_adds_size_then_the_encoded_token() {
    assert_eq!(page_url("/p", 500, None), "/p?size=500");
    assert_eq!(page_url("/p?search=x", 500, None), "/p?search=x&size=500");
    assert_eq!(page_url("/p", 500, Some("a=b+c")), "/p?size=500&nextPage=a%3Db%2Bc");
}

#[tokio::test]
async fn follows_next_page_tokens_to_the_last_page() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param("size", "500"))
        .and(query_param_is_missing("nextPage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "1"}], "nextPage": "t2"})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param("nextPage", "t2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "2"}], "nextPage": null})))
        .expect(1)
        .mount(&server)
        .await;
    let items = client(&server).get_all_next_page(PATH, 500).await.unwrap();
    assert_eq!(items, vec![json!({"id": "1"}), json!({"id": "2"})]);
}

#[tokio::test]
async fn a_repeated_token_is_an_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "1"}], "nextPage": "stuck"})))
        .mount(&server)
        .await;
    let err = client(&server)
        .get_all_next_page(PATH, 500)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("repeated token") && err.contains("page 2"), "{err}");
}

#[tokio::test]
async fn a_malformed_second_page_is_an_error_not_a_short_list() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param_is_missing("nextPage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "1"}], "nextPage": "t2"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(PATH))
        .and(query_param("nextPage", "t2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"nextPage": null})))
        .mount(&server)
        .await;
    let err = client(&server)
        .get_all_next_page(PATH, 500)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("page 2") && err.contains("array `data`"), "{err}");
}
