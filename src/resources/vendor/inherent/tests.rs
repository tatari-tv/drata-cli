#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn set_body_carries_the_level() {
    assert_eq!(build_set(Some(4), None).unwrap(), json!({"inherentRiskLevelId": 4}));
}

#[test]
fn set_without_a_level_names_the_flag() {
    let err = build_set(None, None).unwrap_err().to_string();
    assert!(err.contains("--inherent-risk-level-id"), "{err}");
}

#[test]
fn set_takes_the_level_from_data() {
    assert_eq!(
        build_set(None, Some(r#"{"inherentRiskLevelId": 9}"#)).unwrap(),
        json!({"inherentRiskLevelId": 9})
    );
}

#[test]
fn classify_without_flags_sends_an_empty_object() {
    assert_eq!(build_classify(None, None).unwrap(), json!({}));
}

#[test]
fn classify_sends_an_explicit_false() {
    assert_eq!(
        build_classify(Some(false), None).unwrap(),
        json!({"applyToVendor": false})
    );
}
