#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{AuditRequestEvidenceType, AuditRequestStatus};
use serde_json::json;

fn request() -> AuditRequestRef {
    AuditRequestRef {
        workspace_id: "1".to_string(),
        audit_id: "a/b".to_string(),
        request_id: 3,
    }
}

fn is_usage(err: &eyre::Report) -> bool {
    err.downcast_ref::<UsageError>().is_some()
}

#[test]
fn list_path_sends_every_filter_and_encodes_the_audit_id() {
    let audit = AuditRef {
        workspace_id: "1".to_string(),
        audit_id: "a/b".to_string(),
    };
    let path = list_path(
        &audit,
        &[AuditRequestStatus::InReview],
        &[7, 8],
        &[AuditRequestListExpand::EvidenceAnalysisSummary],
    )
    .unwrap();
    assert_eq!(
        path,
        "/workspaces/1/audits/a%2Fb/requests?status%5B%5D=IN_REVIEW&userIds%5B%5D=7&userIds%5B%5D=8&expand%5B%5D=evidenceAnalysisSummary"
    );
}

#[test]
fn list_path_rejects_a_non_numeric_workspace() {
    let audit = AuditRef {
        workspace_id: "x".to_string(),
        audit_id: "a".to_string(),
    };
    let err = list_path(&audit, &[], &[], &[]).unwrap_err();
    assert!(path::is_path_id_error(&err), "{err}");
}

#[test]
fn get_path_takes_evidence_analysis_summary() {
    let path = get_path(&request(), &[AuditRequestExpand::EvidenceAnalysisSummary]).unwrap();
    assert_eq!(
        path,
        "/workspaces/1/audits/a%2Fb/requests/3?expand%5B%5D=evidenceAnalysisSummary"
    );
}

#[test]
fn controls_path_carries_the_name_filter_only_when_given() {
    assert_eq!(
        controls_path(&request(), None).unwrap(),
        "/workspaces/1/audits/a%2Fb/requests/3/controls"
    );
    assert_eq!(
        controls_path(&request(), Some("x")).unwrap(),
        "/workspaces/1/audits/a%2Fb/requests/3/controls?name=x"
    );
}

#[test]
fn controls_page_size_is_the_spec_maximum() {
    assert_eq!(CONTROLS_PAGE_SIZE, 50);
}

#[test]
fn evidence_path_sends_types_and_expand() {
    let path = evidence_path(
        &request(),
        Some("n"),
        &[AuditRequestEvidenceType::TestEvidence],
        &[AuditRequestEvidenceExpand::Controls],
    )
    .unwrap();
    assert_eq!(
        path,
        "/workspaces/1/audits/a%2Fb/requests/3/evidence?name=n&types%5B%5D=TEST_EVIDENCE&expand%5B%5D=controls"
    );
}

#[test]
fn controls_body_is_the_ids() {
    assert_eq!(
        build_controls_body(&[4, 5], None).unwrap(),
        json!({"controlIds": [4, 5]})
    );
}

#[test]
fn controls_body_refuses_none_a_repeat_or_over_100() {
    assert!(is_usage(&build_controls_body(&[], None).unwrap_err()));
    let err = build_controls_body(&[4, 4], None).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("twice"), "{err}");
    let many: Vec<u64> = (1..=101).collect();
    let err = build_controls_body(&many, None).unwrap_err();
    assert!(err.to_string().contains("1 to 100"), "{err}");
}

#[test]
fn controls_body_from_data_is_checked_too() {
    let err = build_controls_body(&[], Some(r#"{"controlIds": ["x"]}"#)).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("non-id"), "{err}");
    assert_eq!(
        build_controls_body(&[], Some(r#"{"controlIds": [9]}"#)).unwrap(),
        json!({"controlIds": [9]})
    );
}

#[test]
fn evaluate_body_sends_replace_only_when_given() {
    assert_eq!(
        build_evaluate_body(&[1, 2], false, None).unwrap(),
        json!({"requestIds": [1, 2]})
    );
    assert_eq!(
        build_evaluate_body(&[1], true, None).unwrap(),
        json!({"requestIds": [1], "replaceAcceptedResults": true})
    );
}

#[test]
fn evaluate_body_refuses_more_than_5_requests() {
    let err = build_evaluate_body(&[1, 2, 3, 4, 5, 6], false, None).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("1 to 5"), "{err}");
}

#[test]
fn decide_body_requires_action_and_clears_reason() {
    let err = build_decide_body(None, None, false, None).unwrap_err();
    assert!(is_usage(&err) && err.to_string().contains("--action"), "{err}");
    assert_eq!(
        build_decide_body(Some(&EvidenceAnalysisDecision::AcceptAsIs), None, true, None).unwrap(),
        json!({"action": "ACCEPT_AS_IS", "reason": null})
    );
    assert_eq!(
        build_decide_body(Some(&EvidenceAnalysisDecision::AcceptAsIs), Some("ok"), false, None).unwrap(),
        json!({"action": "ACCEPT_AS_IS", "reason": "ok"})
    );
}

#[test]
fn examples_are_offered_for_the_body_verbs_only() {
    let map = AuditRequestAction::MapControls {
        target: ExampleAuditRequestRef {
            workspace_id: None,
            audit_id: None,
            request_id: None,
        },
        control_ids: vec![],
        data: None,
        example: true,
    };
    let text = example_if_requested(&map).expect("requested").expect("builds");
    assert!(text.contains("controlIds"), "{text}");
    assert!(example_if_requested(&AuditRequestAction::EvidenceAnalysis(request())).is_none());
}
