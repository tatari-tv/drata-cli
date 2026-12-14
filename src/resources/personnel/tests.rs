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
