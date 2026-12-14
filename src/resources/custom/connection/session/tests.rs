#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn list_path_carries_the_status_filter() {
    assert_eq!(
        list_path("1", "2", None).unwrap(),
        "/custom-connections/1/resources/2/sessions"
    );
    assert_eq!(
        list_path("1", "2", Some(&CustomSessionStatus::InProgress)).unwrap(),
        "/custom-connections/1/resources/2/sessions?status=IN_PROGRESS"
    );
    assert!(path::is_path_id_error(&list_path("x", "2", None).unwrap_err()));
}

#[test]
fn session_paths_encode_the_session_id() {
    assert_eq!(
        session_path("1", "2", "up/2026 12").unwrap(),
        "/custom-connections/1/resources/2/sessions/up%2F2026%2012"
    );
    assert_eq!(
        actions_path("1", "2", "s1").unwrap(),
        "/custom-connections/1/resources/2/sessions/s1/actions"
    );
    assert!(path::is_path_id_error(&actions_path("1", "0", "s1").unwrap_err()));
}

#[test]
fn build_action_sends_the_spec_value_and_requires_one() {
    assert_eq!(
        build_action(Some(&CustomSessionActionKind::Complete), None).unwrap(),
        json!({"action": "complete"})
    );
    assert_eq!(
        build_action(None, Some(r#"{"action": "cancel"}"#)).unwrap(),
        json!({"action": "cancel"})
    );
    assert_eq!(
        build_action(
            Some(&CustomSessionActionKind::Cancel),
            Some(r#"{"action": "complete"}"#)
        )
        .unwrap(),
        json!({"action": "cancel"})
    );
    let err = build_action(None, Some("{}")).unwrap_err().to_string();
    assert!(err.contains("--action"), "{err}");
}

#[test]
fn complete_gets_the_permanent_delete_preamble_and_cancel_none() {
    let line = preamble("1", "2", "s1", &json!({"action": "complete"})).unwrap();
    assert!(line.contains("permanently deletes every record"), "{line}");
    assert!(line.contains("session s1") && line.contains("irreversible"), "{line}");
    assert!(preamble("1", "2", "s1", &json!({"action": "cancel"})).is_none());
    assert!(preamble("1", "2", "s1", &json!({})).is_none());
}

#[test]
fn examples_are_the_spec_bodies() {
    let run = CustomSessionAction::RunAction {
        connection_id: None,
        resource_id: None,
        session_id: None,
        action: None,
        data: None,
        example: true,
    };
    let body: Value = serde_json::from_str(&example_if_requested(&run).unwrap().unwrap()).unwrap();
    assert!(body.get("action").is_some(), "{body}");
    let upsert = CustomSessionAction::Upsert {
        connection_id: None,
        resource_id: None,
        session_id: None,
        data: None,
        example: true,
    };
    assert!(example_if_requested(&upsert).unwrap().is_ok());
}
