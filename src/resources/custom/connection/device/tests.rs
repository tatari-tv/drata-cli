#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn list_hits_the_connections_path_with_filters() {
    let filters = ListFilters {
        external_id: Some("e1"),
        mac_address: Some("01-23,45-67"),
        serial_number: Some("SN"),
        personnel_id: Some(9),
        expand: &[DeviceExpand::Asset],
    };
    assert_eq!(
        list_path("4", &filters).unwrap(),
        "/connections/4/devices?externalId=e1&macAddress=01-23,45-67&serialNumber=SN&personnelId=9&expand%5B%5D=asset"
    );
    assert_eq!(
        list_path("4", &ListFilters::default()).unwrap(),
        "/connections/4/devices"
    );
    assert!(path::is_path_id_error(
        &list_path("x", &ListFilters::default()).unwrap_err()
    ));
}

#[test]
fn personnel_id_is_a_number_or_an_email_string() {
    assert_eq!(personnel_value("12"), json!(12));
    assert_eq!(personnel_value("email:a@b.c"), json!("email:a@b.c"));
}

#[test]
fn upsert_body_merges_flags_and_requires_the_spec_set() {
    let flags = UpsertFlags {
        personnel_id: Some("email:a@b.c"),
        platform_name: Some(&AgentPlatform::Macos),
        platform_version: Some("15.1"),
        clear_mac_address: true,
        ..UpsertFlags::default()
    };
    assert_eq!(
        build_upsert(&flags, Some(r#"{"serialNumber": "SN", "platformVersion": "14"}"#)).unwrap(),
        json!({"serialNumber": "SN", "personnelId": "email:a@b.c", "platformName": "MACOS",
               "platformVersion": "15.1", "macAddress": null})
    );
    let missing = UpsertFlags {
        personnel_id: Some("1"),
        platform_name: Some(&AgentPlatform::Linux),
        ..UpsertFlags::default()
    };
    assert!(format!("{:#}", build_upsert(&missing, None).unwrap_err()).contains("--platform-version"));
}
