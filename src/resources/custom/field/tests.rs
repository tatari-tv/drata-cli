#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

fn opts(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| s.to_string()).collect()
}

/// `build_create_body` from flags alone, no `--data`.
fn create(
    name: Option<&str>,
    description: Option<&str>,
    field_type: Option<&CustomFieldType>,
    hidden: bool,
    required: bool,
    options: &[String],
) -> Result<Value> {
    let flags = CreateFlags {
        name,
        description,
        clear_description: false,
        field_type,
        hidden,
        required,
        options,
    };
    build_create_body(&flags, None)
}

#[test]
fn create_takes_numeric_options_from_data_and_defaults_the_booleans() {
    let flags = CreateFlags {
        name: Some("Score"),
        ..CreateFlags::default()
    };
    let data = r#"{"fieldType": "OPTIONS_NUMERIC", "numericOptions": [1, 2], "isHidden": true}"#;
    let body = build_create_body(&flags, Some(data)).unwrap();
    assert_eq!(body["name"], json!("Score"));
    assert_eq!(body["isHidden"], json!(true));
    assert_eq!(body["isRequired"], json!(false));
    assert_eq!(body["numericOptions"], json!([1, 2]));
}

#[test]
fn list_path_encodes_entity_type_and_hidden() {
    assert_eq!(list_path(None, None), "/custom-field-definitions");
    assert_eq!(
        list_path(Some(&CustomFieldEntityType::FrameworkRequirements), Some(false)),
        "/custom-field-definitions?entityType=FRAMEWORK_REQUIREMENTS&isHidden=false"
    );
}

#[test]
fn get_path_keeps_name_prefix_and_encodes_the_name() {
    assert_eq!(get_path("42").unwrap(), "/custom-field-definitions/42");
    assert_eq!(
        get_path("name:Regulatory Owner").unwrap(),
        "/custom-field-definitions/name:Regulatory%20Owner"
    );
    assert_eq!(get_path("name:a/b").unwrap(), "/custom-field-definitions/name:a%2Fb");
}

#[test]
fn create_body_always_sends_hidden_and_required() {
    let body = create(Some("Owner"), None, Some(&CustomFieldType::Text), false, false, &[]).unwrap();
    assert_eq!(
        body,
        json!({"name": "Owner", "fieldType": "TEXT", "isHidden": false, "isRequired": false})
    );
    let body = create(
        Some("Owner"),
        Some("who owns it"),
        Some(&CustomFieldType::LongText),
        true,
        true,
        &[],
    )
    .unwrap();
    assert_eq!(body["fieldType"], json!("LONG_TEXT"));
    assert_eq!(body["description"], json!("who owns it"));
    assert_eq!(body["isHidden"], json!(true));
    assert_eq!(body["isRequired"], json!(true));
}

#[test]
fn options_field_builds_ordered_options_from_position_one() {
    let body = create(
        Some("Color"),
        None,
        Some(&CustomFieldType::Options),
        false,
        false,
        &opts(&["RED", "BLUE"]),
    )
    .unwrap();
    assert_eq!(
        body["options"],
        json!([
            {"value": "RED", "position": 1, "isHidden": false},
            {"value": "BLUE", "position": 2, "isHidden": false}
        ])
    );
}

#[test]
fn options_rules_follow_the_spec() {
    let make = |t: CustomFieldType, o: &[&str]| {
        create(Some("n"), None, Some(&t), false, false, &opts(o)).map_err(|e| e.to_string())
    };
    assert!(
        make(CustomFieldType::Options, &[])
            .unwrap_err()
            .contains("requires --option")
    );
    assert!(
        make(CustomFieldType::Options, &["only"])
            .unwrap_err()
            .contains("2 to 100")
    );
    let many: Vec<String> = (0..101).map(|i| i.to_string()).collect();
    assert!(
        create(Some("n"), None, Some(&CustomFieldType::Options), false, false, &many)
            .unwrap_err()
            .to_string()
            .contains("2 to 100")
    );
    assert!(
        make(CustomFieldType::Text, &["a", "b"])
            .unwrap_err()
            .contains("only for an OPTIONS")
    );
}

#[test]
fn create_requires_name_and_type_and_bounds_lengths() {
    let e = |r: Result<Value>| r.unwrap_err().to_string();
    assert!(e(create(None, None, Some(&CustomFieldType::Text), false, false, &[])).contains("--name"));
    assert!(e(create(Some("n"), None, None, false, false, &[])).contains("--field-type"));
    assert!(
        e(create(
            Some(&"x".repeat(192)),
            None,
            Some(&CustomFieldType::Text),
            false,
            false,
            &[]
        ))
        .contains("191")
    );
}

#[test]
fn currency_and_numeric_options_fields_require_their_body_key() {
    let flags = CreateFlags {
        name: Some("n"),
        field_type: Some(&CustomFieldType::Currency),
        ..CreateFlags::default()
    };
    let err = build_create_body(&flags, None).unwrap_err().to_string();
    assert!(err.contains("CURRENCY") && err.contains("`currency`"), "{err}");
    let body = build_create_body(&flags, Some(r#"{"currency": {"code": "USD"}}"#)).unwrap();
    assert_eq!(body["currency"], json!({"code": "USD"}));
    let null = build_create_body(&flags, Some(r#"{"currency": null}"#))
        .unwrap_err()
        .to_string();
    assert!(null.contains("`currency`"), "{null}");

    let flags = CreateFlags {
        name: Some("n"),
        field_type: Some(&CustomFieldType::OptionsNumeric),
        ..CreateFlags::default()
    };
    let err = build_create_body(&flags, None).unwrap_err().to_string();
    assert!(
        err.contains("OPTIONS_NUMERIC") && err.contains("`numericOptions`"),
        "{err}"
    );
    assert!(build_create_body(&flags, Some(r#"{"numericOptions": [1, 2]}"#)).is_ok());
}

#[test]
fn clear_description_sends_null() {
    let flags = CreateFlags {
        name: Some("n"),
        clear_description: true,
        field_type: Some(&CustomFieldType::Text),
        ..CreateFlags::default()
    };
    assert_eq!(build_create_body(&flags, None).unwrap()["description"], Value::Null);
}
