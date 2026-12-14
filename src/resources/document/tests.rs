#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::DocumentExpand;
use serde_json::json;

#[test]
fn user_list_path_carries_name_type_and_expand() {
    let path = user_list_path(
        "7",
        Some("Sec training"),
        Some("SEC_TRAINING"),
        &[DocumentExpand::DownloadUrl],
    )
    .unwrap();
    assert_eq!(
        path,
        "/users/7/documents?name=Sec%20training&type=SEC_TRAINING&expand%5B%5D=downloadUrl"
    );
}

#[test]
fn user_list_path_with_no_filters_is_bare() {
    assert_eq!(user_list_path("7", None, None, &[]).unwrap(), "/users/7/documents");
}

#[test]
fn a_non_numeric_user_id_is_refused_before_any_request() {
    assert!(user_list_path("x", None, None, &[]).is_err());
    assert!(user_list_path("0", None, None, &[]).is_err());
}

#[test]
fn typed_appends_type_then_expand() {
    assert_eq!(
        typed(
            "/d".to_string(),
            Some("ANTIVIRUS_EVIDENCE"),
            &[DocumentExpand::DownloadUrl]
        ),
        "/d?type=ANTIVIRUS_EVIDENCE&expand%5B%5D=downloadUrl"
    );
    assert_eq!(expanded("/d".to_string(), &[]), "/d");
}

#[test]
fn exactly_one_artifact_source_passes() {
    check_source(&json!({"fileKey": "k"})).unwrap();
    check_source(&json!({"base64File": "b"})).unwrap();
}

#[test]
fn no_source_or_two_sources_are_refused() {
    let none = check_source(&json!({"type": "SEC_TRAINING"})).unwrap_err().to_string();
    assert!(none.contains("--file-key"), "{none}");
    let both = check_source(&json!({"fileKey": "k", "base64File": "b"}))
        .unwrap_err()
        .to_string();
    assert!(both.contains("mutually exclusive"), "{both}");
    assert!(check_source(&json!({"fileKey": null})).is_err());
}

#[test]
fn upload_example_keeps_one_source_and_the_required_type() {
    let text = upload_example().unwrap();
    let example: Value = serde_json::from_str(&text).unwrap();
    assert!(example.get("base64File").is_none());
    assert!(example.get("fileKey").is_some());
    assert!(example.get("type").is_some());
    check_source(&example).unwrap();
}
