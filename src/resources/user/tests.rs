#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{RoleExpand, UserExpand};

#[test]
fn user_filters_use_the_spec_names() {
    let filters = UserFilters {
        first_name: Some("An".to_string()),
        last_name: Some("Le e".to_string()),
        expand: vec![UserExpand::BackgroundChecks, UserExpand::Roles],
    };
    assert_eq!(
        filtered("/users", &filters),
        "/users?firstName=An&lastName=Le%20e&expand%5B%5D=backgroundChecks&expand%5B%5D=roles"
    );
}

#[test]
fn no_filters_and_no_expand_leave_the_path_alone() {
    assert_eq!(filtered("/users", &UserFilters::default()), "/users");
    assert_eq!(expanded::<RoleExpand>("/roles/1", &[]), "/roles/1");
    assert_eq!(
        expanded("/roles/1", &[RoleExpand::Permissions]),
        "/roles/1?expand%5B%5D=permissions"
    );
}
