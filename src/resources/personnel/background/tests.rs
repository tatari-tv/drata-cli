#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn flags_build_the_three_required_fields() {
    assert_eq!(
        build_create(Some(7), Some("https://bg.example/1"), Some("2026-12-01"), None).unwrap(),
        json!({"userId": 7, "url": "https://bg.example/1", "filedAt": "2026-12-01"})
    );
}

#[test]
fn data_fills_what_flags_leave_out() {
    assert_eq!(
        build_create(
            Some(8),
            None,
            None,
            Some(r#"{"userId": 1, "url": "https://u", "filedAt": "2026-01-01"}"#)
        )
        .unwrap(),
        json!({"userId": 8, "url": "https://u", "filedAt": "2026-01-01"})
    );
}

#[test]
fn a_missing_field_is_a_usage_error_naming_its_flag() {
    for (body, flag) in [
        (build_create(None, Some("u"), Some("d"), None), "--user-id"),
        (build_create(Some(1), None, Some("d"), None), "--url"),
        (build_create(Some(1), Some("u"), None, None), "--filed-at"),
    ] {
        let err = body.unwrap_err();
        assert!(err.chain().any(|e| e.is::<UsageError>()), "{err}");
        assert!(err.to_string().contains(flag), "{err}");
    }
}

#[test]
fn example_has_the_required_keys() {
    let action = BackgroundCheckAction::Create {
        user_id: None,
        url: None,
        filed_at: None,
        data: None,
        example: true,
    };
    let example: Value = serde_json::from_str(&example_if_requested(&action).unwrap().unwrap()).unwrap();
    for key in ["userId", "url", "filedAt"] {
        assert!(example.get(key).is_some(), "{key} missing from {example}");
    }
}
