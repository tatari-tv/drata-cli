#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn mapping_path_takes_a_positive_integer() {
    assert_eq!(mapping_path("7").unwrap(), "/connections/7/vendor-mapping");
    assert!(path::is_path_id_error(&mapping_path("x").unwrap_err()));
    assert!(path::is_path_id_error(&mapping_path("0").unwrap_err()));
}

#[test]
fn set_body_is_the_given_flags() {
    let body = build_set(
        Some(false),
        &["vendor".to_string(), "supplier".to_string()],
        false,
        None,
    )
    .unwrap();
    assert_eq!(body, json!({"dryRun": false, "vendorTypes": ["vendor", "supplier"]}));
    let body = build_set(None, &[], true, None).unwrap();
    assert_eq!(body, json!({"vendorTypes": null}));
}

#[test]
fn set_flags_overwrite_data_and_data_fills_the_rest() {
    let body = build_set(
        Some(true),
        &[],
        false,
        Some(r#"{"dryRun": false, "vendorMapping": {"name": "properties.name"}}"#),
    )
    .unwrap();
    assert_eq!(
        body,
        json!({"dryRun": true, "vendorMapping": {"name": "properties.name"}})
    );
}

#[test]
fn set_with_nothing_or_a_non_object_is_refused() {
    assert!(build_set(None, &[], false, None).is_err());
    assert!(build_set(None, &[], false, Some("[1]")).is_err());
}

#[test]
fn set_example_is_every_body_field() {
    let action = VendorMappingAction::Set {
        connection_id: None,
        dry_run_mode: None,
        vendor_type: Vec::new(),
        clear_vendor_types: false,
        data: None,
        example: true,
    };
    let text = example_if_requested(&action).unwrap().unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    for key in ["dryRun", "vendorMapping", "vendorTypes"] {
        assert!(value.get(key).is_some(), "`{key}` missing from {value}");
    }
}
