#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::EmploymentStatus;

#[test]
fn employment_status_str_roundtrips() {
    assert_eq!(
        employment_status_str(&EmploymentStatus::CurrentEmployee),
        "CURRENT_EMPLOYEE"
    );
    assert_eq!(
        employment_status_str(&EmploymentStatus::FormerEmployee),
        "FORMER_EMPLOYEE"
    );
    assert_eq!(
        employment_status_str(&EmploymentStatus::ServiceAccount),
        "SERVICE_ACCOUNT"
    );
    assert_eq!(employment_status_str(&EmploymentStatus::FutureHire), "FUTURE_HIRE");
}

#[test]
fn out_of_scope_needs_a_reason() {
    use serde_json::json;
    assert!(check_update_body(&json!({"employmentStatus": "OUT_OF_SCOPE"})).is_err());
    assert!(check_update_body(&json!({"employmentStatus": "OUT_OF_SCOPE", "notHumanReason": ""})).is_err());
    check_update_body(&json!({"employmentStatus": "OUT_OF_SCOPE", "notHumanReason": "bot"})).unwrap();
    check_update_body(&json!({"employmentStatus": "CURRENT_EMPLOYEE"})).unwrap();
    check_update_body(&json!({})).unwrap();
}
