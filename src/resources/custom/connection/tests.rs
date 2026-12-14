#![allow(clippy::unwrap_used)]
use super::*;

#[test]
fn ids_are_one_segment_each_and_names_keep_their_prefix() {
    assert_eq!(
        attributes_path("1", "2", "3").unwrap(),
        "/workspaces/1/custom-connections/2/resources/3/attributes"
    );
    assert_eq!(
        attributes_path("1", "name:HR System", "name:Emp/loyees").unwrap(),
        "/workspaces/1/custom-connections/name:HR%20System/resources/name:Emp%2Floyees/attributes"
    );
}

#[test]
fn item_path_takes_a_positive_integer() {
    assert_eq!(item_path("4").unwrap(), "/custom-connections/4");
    assert!(path::is_path_id_error(&item_path("x").unwrap_err()));
    assert!(path::is_path_id_error(&item_path("0").unwrap_err()));
}

#[test]
fn list_and_get_paths_carry_filters_and_expand() {
    let expand = [
        CustomConnectionExpand::CreatedByUser,
        CustomConnectionExpand::Workspaces,
    ];
    assert_eq!(
        list_path(Some("HR System"), Some(2), &expand),
        "/custom-connections?name=HR%20System&workspaceId=2&expand%5B%5D=createdByUser&expand%5B%5D=workspaces"
    );
    assert_eq!(list_path(None, None, &[]), "/custom-connections");
    assert_eq!(
        get_path("3", &[CustomConnectionExpand::CustomResources]).unwrap(),
        "/custom-connections/3?expand%5B%5D=customResources"
    );
}

#[test]
fn create_body_is_the_given_flags_and_requires_name_and_provider_types() {
    let flags = CreateFlags {
        name: Some("HR"),
        provider_types: &[CustomConnectionProviderType::Hris],
        clear_description: true,
        ..CreateFlags::default()
    };
    assert_eq!(
        build_create(&flags, None).unwrap(),
        serde_json::json!({"name": "HR", "providerTypes": ["HRIS"], "description": null})
    );
    let flags = CreateFlags {
        name: Some("Custom"),
        provider_types: &[CustomConnectionProviderType::Custom],
        display_name_key: Some("name"),
        workspace_ids: &[1, 2],
        ..CreateFlags::default()
    };
    let body = build_create(&flags, Some(r#"{"sampleData": {"name": "x"}}"#)).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"sampleData": {"name": "x"}, "name": "Custom", "providerTypes": ["CUSTOM"],
                           "displayNameKey": "name", "workspaceIds": [1, 2]})
    );
    let no_types = CreateFlags {
        name: Some("HR"),
        ..CreateFlags::default()
    };
    assert!(format!("{:#}", build_create(&no_types, None).unwrap_err()).contains("--provider-type"));
}

#[test]
fn update_body_needs_a_field_and_clears_the_alias() {
    assert_eq!(
        build_update(None, true, Some("d"), None).unwrap(),
        serde_json::json!({"clientAlias": null, "description": "d"})
    );
    assert!(build_update(None, false, None, None).is_err());
    assert!(build_update(None, false, None, Some("[1]")).is_err());
}
