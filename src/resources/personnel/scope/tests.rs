#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn paths_encode_the_workspace_and_name_the_group() {
    assert_eq!(groups_path("1").unwrap(), "/workspaces/1/scoped-personnel-groups");
    assert_eq!(counts_path("1").unwrap(), "/workspaces/1/scoped-personnel-counts");
    assert_eq!(group_path("1", 42).unwrap(), "/workspaces/1/scoped-personnel-groups/42");
    assert!(groups_path("a/b").is_err(), "workspaceId is a number");
}

#[test]
fn add_body_is_one_group_id() {
    assert_eq!(add_body(Some(42), None).unwrap(), json!({"groupId": 42}));
    assert_eq!(
        add_body(None, Some(r#"{"groupId": 7}"#)).unwrap(),
        json!({"groupId": 7})
    );
    assert!(add_body(None, Some("{}")).is_err());
}

#[test]
fn replace_body_carries_every_group_and_nothing_else() {
    assert_eq!(
        replace_body(&[1, 2, 3], false, None).unwrap(),
        json!({"groupIds": [1, 2, 3]})
    );
    assert_eq!(replace_body(&[], true, None).unwrap(), json!({"groupIds": []}));
    assert!(replace_body(&[], false, None).is_err());
}

#[test]
fn replace_prompt_says_unlisted_groups_are_removed() {
    let p = replace_prompt("/workspaces/1/scoped-personnel-groups", &json!({"groupIds": [1, 2]}));
    assert!(p.contains("exactly groups 1, 2"), "{p}");
    assert!(p.contains("groups not listed are removed"), "{p}");
    assert!(replace_prompt("/p", &json!({"groupIds": []})).contains("the scope is cleared"));
}
