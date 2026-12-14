#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

fn args(identity_id: Option<&str>) -> HrisIdentityItemArgs {
    HrisIdentityItemArgs {
        identity_id: identity_id.map(str::to_string),
        email: None,
        clear_email: false,
        first_name: None,
        clear_first_name: false,
        last_name: None,
        clear_last_name: false,
        job_title: None,
        clear_job_title: false,
        started_at: None,
        clear_started_at: false,
        separated_at: None,
        clear_separated_at: false,
    }
}

#[test]
fn identity_id_is_numeric_or_prefixed() {
    assert!(check_identity_id("1001").is_ok());
    assert!(check_identity_id("identity-id:emp-001").is_ok());
    for bad in ["0", "emp-001", "identity-id:", "identity-id:a%2Fb"] {
        let err = check_identity_id(bad).unwrap_err();
        assert!(path::is_path_id_error(&err), "{bad}");
    }
}

#[test]
fn item_path_encodes_the_identity_as_one_segment() {
    assert_eq!(
        item_path("3", "identity-id:a/b").unwrap(),
        "/custom-connections/3/hris-user-identities/identity-id:a%2Fb"
    );
    assert!(path::is_path_id_error(&item_path("x", "1").unwrap_err()));
}

#[test]
fn item_flags_build_a_one_record_array() {
    let mut a = args(Some("emp-1"));
    a.email = Some("j@acme.test".to_string());
    a.clear_separated_at = true;
    assert_eq!(
        build_upsert(&a, None).unwrap(),
        json!([{"identityId": "emp-1", "email": "j@acme.test", "separatedAt": null}])
    );
}

#[test]
fn data_is_taken_whole() {
    let body = build_upsert(
        &args(None),
        Some(r#"[{"identityId": "a"}, {"identityId": "b", "isContractor": true}]"#),
    )
    .unwrap();
    assert_eq!(
        body,
        json!([{"identityId": "a"}, {"identityId": "b", "isContractor": true}])
    );
}

#[test]
fn records_must_be_a_bounded_array_of_identified_objects() {
    let usage = |body: Value| {
        let err = check_records(&body).unwrap_err();
        assert!(err.chain().any(|e| e.is::<UsageError>()), "{body}");
    };
    usage(json!({"identityId": "a"}));
    usage(json!([]));
    usage(json!([{"email": "a@b.c"}]));
    usage(json!([{"identityId": ""}]));
    usage(json!(["a"]));
    usage(Value::Array(vec![json!({"identityId": "a"}); MAX_RECORDS + 1]));
    assert_eq!(
        check_records(&Value::Array(vec![json!({"identityId": "a"}); MAX_RECORDS])).unwrap(),
        MAX_RECORDS
    );
    assert!(build_upsert(&args(None), None).is_err());
}
