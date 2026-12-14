#![allow(clippy::unwrap_used)]
use super::*;
use std::collections::BTreeSet;

#[test]
fn fills_each_position_in_order() {
    let path = build("/workspaces/{workspaceId}/controls/{controlId}", &[&1, &"code:DCF-37"]).unwrap();
    assert_eq!(path, "/workspaces/1/controls/code:DCF-37");
}

#[test]
fn template_without_params_is_unchanged() {
    assert_eq!(build("/vendors", &[]).unwrap(), "/vendors");
}

#[test]
fn string_position_is_encoded_as_one_segment() {
    let path = build("/risk-registers/{riskRegisterId}/risks/{riskId}", &[&7, &"a/b?c#d%e"]).unwrap();
    assert_eq!(path, "/risk-registers/7/risks/a%2Fb%3Fc%23d%25e");
}

#[test]
fn numeric_position_rejects_non_digits_and_zero() {
    for bad in ["x", "0", "00", "", "1/documents", "1?x=y", "-1", "1.5"] {
        let err = build("/vendors/{vendorId}", &[&bad]).unwrap_err();
        let id = err
            .downcast_ref::<PathIdError>()
            .unwrap_or_else(|| panic!("{bad:?}: {err}"));
        assert_eq!(id.name, "vendorId");
        assert_eq!(id.value, bad);
    }
}

#[test]
fn numeric_position_accepts_a_positive_integer() {
    assert_eq!(build("/vendors/{vendorId}", &[&"10"]).unwrap(), "/vendors/10");
    assert_eq!(build("/vendors/{vendorId}", &[&42u64]).unwrap(), "/vendors/42");
}

#[test]
fn a_position_one_op_types_as_string_takes_strings() {
    // GET types `connectionId` oneOf number/string (`name:` form); POST types
    // it number. The builder does not know the method, so it takes the wider.
    let path = build(
        "/custom-connections/{connectionId}/resources/{resourceId}/records",
        &[&"name:HR System", &"name:Employees"],
    )
    .unwrap();
    assert_eq!(
        path,
        "/custom-connections/name:HR%20System/resources/name:Employees/records"
    );
}

#[test]
fn email_and_role_forms_pass_through_encoded() {
    assert_eq!(
        build("/users/{userId}", &[&"email:a@b.c"]).unwrap(),
        "/users/email:a@b.c"
    );
    assert_eq!(build("/roles/{roleId}", &[&"role:ADMIN"]).unwrap(), "/roles/role:ADMIN");
}

#[test]
fn safebase_templates_resolve() {
    assert_eq!(build("/document/{id}", &[&"../x"]).unwrap(), "/document/..%2Fx");
}

#[test]
fn template_no_spec_has_is_an_error() {
    let err = build("/no-such/{thing}", &[&1]).unwrap_err();
    assert!(err.downcast_ref::<PathIdError>().is_none());
    assert!(err.to_string().contains("not a path in any embedded spec"), "{err}");
}

#[test]
fn wrong_id_count_is_an_error() {
    let err = build("/vendors/{vendorId}", &[]).unwrap_err();
    assert!(err.to_string().contains("has 1 parameters, got 0 ids"), "{err}");
}

#[test]
fn no_template_is_in_both_specs() {
    let keys = |b: Backend| -> BTreeSet<String> {
        b.spec().unwrap()["paths"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    };
    let shared: Vec<String> = keys(Backend::Drata)
        .intersection(&keys(Backend::Safebase))
        .cloned()
        .collect();
    assert!(shared.is_empty(), "ambiguous templates: {shared:?}");
}

#[test]
fn is_positive_integer_cases() {
    assert!(is_positive_integer("1"));
    assert!(is_positive_integer("0010"));
    assert!(!is_positive_integer("0"));
    assert!(!is_positive_integer(""));
    assert!(!is_positive_integer("1a"));
}
