#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

fn is_usage(err: &eyre::Report) -> bool {
    err.chain().any(|e| e.is::<UsageError>())
}

#[test]
fn reset_sync_sends_the_ids() {
    assert_eq!(
        build_body(Some(&PersonnelActionKind::ResetSync), &[1, 2], None).unwrap(),
        json!({"action": "reset-sync", "personnelIds": [1, 2]})
    );
}

#[test]
fn reset_sync_all_sends_only_the_action() {
    assert_eq!(
        build_body(Some(&PersonnelActionKind::ResetSyncAll), &[], None).unwrap(),
        json!({"action": "reset-sync-all"})
    );
}

#[test]
fn reset_sync_without_ids_is_a_usage_error() {
    let err = build_body(Some(&PersonnelActionKind::ResetSync), &[], None).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("--personnel-id"), "{err}");
    let err = build_body(None, &[], Some(r#"{"action": "reset-sync", "personnelIds": []}"#)).unwrap_err();
    assert!(is_usage(&err), "{err}");
}

#[test]
fn reset_sync_all_with_ids_is_a_usage_error() {
    let err = build_body(Some(&PersonnelActionKind::ResetSyncAll), &[3], None).unwrap_err();
    assert!(
        is_usage(&err) && err.to_string().contains("takes no --personnel-id"),
        "{err}"
    );
    let err = build_body(None, &[], Some(r#"{"action": "reset-sync-all", "personnelIds": [3]}"#)).unwrap_err();
    assert!(is_usage(&err), "{err}");
}

#[test]
fn action_is_required_and_flags_overwrite_data() {
    let err = build_body(None, &[], Some("{}")).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("--action"), "{err}");
    assert_eq!(
        build_body(
            Some(&PersonnelActionKind::ResetSync),
            &[],
            Some(r#"{"action": "reset-sync-all", "personnelIds": [4]}"#)
        )
        .unwrap(),
        json!({"action": "reset-sync", "personnelIds": [4]})
    );
}

#[test]
fn only_reset_sync_all_gets_the_account_wide_preamble() {
    let line = preamble(&json!({"action": "reset-sync-all"})).unwrap();
    assert!(
        line.contains("every personnel record in the account") && line.contains("irreversible"),
        "{line}"
    );
    assert!(preamble(&json!({"action": "reset-sync", "personnelIds": [1]})).is_none());
}

#[test]
fn example_is_the_spec_body() {
    let example: Value = serde_json::from_str(&example().unwrap()).unwrap();
    assert_eq!(example["action"], "reset-sync");
    assert!(example["personnelIds"].is_array());
}
