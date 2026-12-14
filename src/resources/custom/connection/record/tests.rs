#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

fn is_usage(err: &eyre::Report) -> bool {
    err.downcast_ref::<UsageError>().is_some()
}

#[test]
fn records_path_for_post_takes_ids_and_names_as_one_segment_each() {
    assert_eq!(
        records_path("POST", "1", "2").unwrap(),
        "/custom-connections/1/resources/2/records"
    );
    assert_eq!(
        records_path("POST", "name:HR System", "name:Emp/loyees").unwrap(),
        "/custom-connections/name:HR%20System/resources/name:Emp%2Floyees/records"
    );
}

/// Audit round 3, cheap-win 4: GET types both ids as numbers, so the list
/// path refuses a name or zero before any request.
#[test]
fn records_path_for_get_wants_positive_integers() {
    assert_eq!(
        records_path("GET", "1", "2").unwrap(),
        "/custom-connections/1/resources/2/records"
    );
    for (c, r) in [("0", "2"), ("1", "x"), ("name:HR", "2")] {
        let err = records_path("GET", c, r).unwrap_err();
        assert!(path::is_path_id_error(&err), "{c} {r}: {err}");
        assert!(path::is_path_id_error(&list_path(c, r, None).unwrap_err()), "{c} {r}");
    }
}

#[test]
fn record_path_encodes_the_record_id_and_wants_numeric_parents() {
    assert_eq!(
        record_path("1", "2", "employee/001").unwrap(),
        "/custom-connections/1/resources/2/records/employee%2F001"
    );
    assert!(path::is_path_id_error(&record_path("x", "2", "r").unwrap_err()));
    assert!(path::is_path_id_error(&record_path("1", "0", "r").unwrap_err()));
}

#[test]
fn list_path_carries_the_session_filter() {
    assert_eq!(
        list_path("1", "2", None).unwrap(),
        "/custom-connections/1/resources/2/records"
    );
    assert_eq!(
        list_path("1", "2", Some("s 1")).unwrap(),
        "/custom-connections/1/resources/2/records?sessionId=s%201"
    );
}

#[test]
fn check_upsert_takes_one_record_or_an_array_of_records() {
    assert_eq!(check_upsert(&json!({"data": {"id": "e1"}})).unwrap(), 1);
    assert_eq!(check_upsert(&json!({"data": [{"id": "e1"}, {"id": "e2"}]})).unwrap(), 2);
}

#[test]
fn check_upsert_refuses_other_shapes_as_usage_errors() {
    for body in [
        json!([{"id": "e1"}]),
        json!({"records": []}),
        json!({"data": []}),
        json!({"data": [{"id": "e1"}, 3]}),
        json!({"data": "e1"}),
        json!({"data": null}),
    ] {
        let err = check_upsert(&body).unwrap_err();
        assert!(is_usage(&err), "{body}: {err}");
    }
    let err = check_upsert(&json!({"data": []})).unwrap_err().to_string();
    assert!(err.contains("no records"), "{err}");
}

#[test]
fn build_update_wants_an_object_under_data() {
    assert_eq!(
        build_update(r#"{"data": {"name": "J"}}"#).unwrap(),
        json!({"data": {"name": "J"}})
    );
    assert!(is_usage(&build_update(r#"{"name": "J"}"#).unwrap_err()));
    assert!(is_usage(&build_update(r#"{"data": [{"name": "J"}]}"#).unwrap_err()));
}

#[test]
fn examples_are_the_spec_bodies() {
    let upsert = CustomRecordAction::Upsert {
        connection_id: None,
        resource_id: None,
        data: None,
        example: true,
    };
    let body: Value = serde_json::from_str(&example_if_requested(&upsert).unwrap().unwrap()).unwrap();
    assert!(body.get("data").is_some(), "{body}");
    let remove = CustomRecordAction::Remove {
        connection_id: "1".to_string(),
        resource_id: "2".to_string(),
        record_id: "r".to_string(),
    };
    assert!(example_if_requested(&remove).is_none());
}
