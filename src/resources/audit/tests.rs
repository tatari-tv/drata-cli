#![allow(clippy::unwrap_used)]
#[cfg(test)]
use super::*;

#[test]
fn audit_actions_are_constructible() {
    let list = AuditAction::List {
        order: Default::default(),
        workspace_id: "ws1".to_string(),
        all: false,
        expand: vec![],
    };
    assert!(matches!(list, AuditAction::List { .. }));

    let get = AuditAction::Get {
        workspace_id: "ws1".to_string(),
        audit_id: "a1".to_string(),
        expand: vec![],
    };
    assert!(matches!(get, AuditAction::Get { .. }));
}

#[test]
fn dcf_example_is_requested_for_body_verbs_only() {
    use crate::cli::{AuditRequestAction, DcfSuggestionAction, ExampleAuditRef};
    let generate = |example| AuditAction::Request {
        action: AuditRequestAction::DcfSuggestion {
            action: DcfSuggestionAction::Generate {
                audit: ExampleAuditRef {
                    workspace_id: None,
                    audit_id: None,
                },
                request_ids: vec![],
                data: None,
                example,
            },
        },
    };
    let skeleton = example_if_requested(&generate(true))
        .expect("example requested")
        .expect("skeleton builds");
    assert!(skeleton.contains("requestIds"), "{skeleton}");
    assert!(example_if_requested(&generate(false)).is_none());
}

fn create_flags(framework: &str) -> Flags {
    let mut flags = Flags::new();
    flags
        .set("frameworkType", framework)
        .set("startDate", "2026-01-01")
        .set("endDate", "2026-12-31");
    flags
}

fn is_usage(err: &eyre::Report) -> bool {
    err.downcast_ref::<UsageError>().is_some()
}

#[test]
fn create_body_is_exactly_the_flags() {
    let body = build_create(create_flags("SOC_2_TYPE_2"), None).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"frameworkType": "SOC_2_TYPE_2", "startDate": "2026-01-01", "endDate": "2026-12-31"})
    );
}

#[test]
fn create_requires_framework_type_and_dates() {
    let err = build_create(Flags::new(), None).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("--framework-type"), "{err}");
    let mut flags = Flags::new();
    flags.set("frameworkType", "HIPAA").set("startDate", "2026-01-01");
    let err = build_create(flags, None).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("--end-date"), "{err}");
}

#[test]
fn create_custom_requires_custom_framework_id() {
    let err = build_create(create_flags("CUSTOM"), None).unwrap_err();
    assert!(
        is_usage(&err) && err.to_string().contains("--custom-framework-id"),
        "{err}"
    );
    let mut flags = create_flags("CUSTOM");
    flags.set("customFrameworkId", "u");
    assert!(build_create(flags, None).is_ok());
}

#[test]
fn create_connection_and_engagement_each_require_the_other() {
    let mut flags = create_flags("HIPAA");
    flags.set("connectionId", 4);
    let err = build_create(flags, None).unwrap_err();
    assert!(
        is_usage(&err) && err.to_string().contains("--external-engagement-id"),
        "{err}"
    );
    let mut flags = create_flags("HIPAA");
    flags.set("externalEngagementId", "e");
    let err = build_create(flags, None).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("--connection-id"), "{err}");
    let mut flags = create_flags("HIPAA");
    flags.set("connectionId", 4).set("externalEngagementId", "e");
    assert!(build_create(flags, None).is_ok());
}

#[test]
fn create_checks_a_body_from_data_too() {
    let err = build_create(
        Flags::new(),
        Some(r#"{"frameworkType": "CUSTOM", "startDate": "a", "endDate": "b"}"#),
    )
    .unwrap_err();
    assert!(err.to_string().contains("--custom-framework-id"), "{err}");
}

#[test]
fn personnel_path_sends_the_type_name_and_expand() {
    let audit = AuditRef {
        workspace_id: "1".to_string(),
        audit_id: "a".to_string(),
    };
    let path = personnel_path(
        &audit,
        &AuditPersonnelType::HiredWithinDateRange,
        Some("jo"),
        &[AuditPersonnelExpand::User],
    )
    .unwrap();
    assert_eq!(
        path,
        "/workspaces/1/audits/a/personnel?auditPersonnelType=HIRED_WITHIN_DATE_RANGE&name=jo&expand%5B%5D=user"
    );
}

#[test]
fn request_owners_path_sends_each_excluded_user() {
    let audit = AuditRef {
        workspace_id: "1".to_string(),
        audit_id: "a".to_string(),
    };
    assert_eq!(
        request_owners_path(&audit, None, &[3, 4]).unwrap(),
        "/workspaces/1/audits/a/request-owners?excludeUserIds%5B%5D=3&excludeUserIds%5B%5D=4"
    );
}

#[test]
fn create_example_is_the_spec_body() {
    let action = AuditAction::Create {
        workspace_id: None,
        framework_type: None,
        start_date: None,
        end_date: None,
        audit_type: None,
        clear_audit_type: false,
        is_internal_audit: false,
        custom_framework_id: None,
        clear_custom_framework_id: false,
        connection_id: None,
        clear_connection_id: false,
        external_engagement_id: None,
        clear_external_engagement_id: false,
        data: None,
        example: true,
    };
    let text = example_if_requested(&action).expect("requested").expect("builds");
    assert!(text.contains("frameworkType") && text.contains("startDate"), "{text}");
}
