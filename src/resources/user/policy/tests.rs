#![allow(clippy::unwrap_used)]
use super::*;
use crate::path::is_path_id_error;
use serde_json::json;

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn user_takes_a_positive_id_or_the_email_form() {
    assert!(check_user("572").is_ok());
    assert!(check_user("email:a@b.test").is_ok());
}

#[test]
fn user_in_any_other_form_is_a_usage_error() {
    for bad in [
        "",
        "0",
        "x",
        "a@b.test",
        "email:",
        "email:a%40b.test",
        "-1",
        "role:ADMIN",
    ] {
        let err = check_user(bad).unwrap_err();
        assert!(is_path_id_error(&err), "{bad:?}: {err}");
    }
}

#[test]
fn list_path_encodes_the_user_and_expands() {
    assert_eq!(
        list_path(
            "email:a/b@c.d",
            &[UserPolicyExpand::Policy, UserPolicyExpand::PolicyVersion]
        )
        .unwrap(),
        "/users/email:a%2Fb@c.d/assigned-policies?expand%5B%5D=policy&expand%5B%5D=policyVersion"
    );
    assert!(is_path_id_error(&list_path("bob", &[]).unwrap_err()));
}

#[test]
fn acknowledge_paths_are_one_per_policy_in_order() {
    assert_eq!(
        acknowledge_paths("572", &ids(&["9", "10"])).unwrap(),
        vec![
            "/users/572/assigned-policies/9/action-acknowledge",
            "/users/572/assigned-policies/10/action-acknowledge",
        ]
    );
}

#[test]
fn one_non_numeric_policy_id_refuses_the_whole_batch() {
    let err = acknowledge_paths("572", &ids(&["9", "x"])).unwrap_err();
    assert!(is_path_id_error(&err), "{err}");
}

#[test]
fn body_is_accepted_at_plus_details_when_given() {
    assert_eq!(
        acknowledge_body(Some("2026-12-01T00:00:00.000Z"), None, None).unwrap(),
        json!({"acceptedAt": "2026-12-01T00:00:00.000Z"})
    );
    assert_eq!(
        acknowledge_body(Some("2026-12-01T00:00:00.000Z"), Some("d"), None).unwrap(),
        json!({"acceptedAt": "2026-12-01T00:00:00.000Z", "details": "d"})
    );
}

#[test]
fn body_without_accepted_at_is_refused() {
    let err = acknowledge_body(None, Some("d"), None).unwrap_err();
    assert!(err.to_string().contains("--accepted-at"), "{err}");
}

#[test]
fn accepted_at_from_data_satisfies_the_requirement_and_flags_overwrite_it() {
    let data = r#"{"acceptedAt": "2026-01-01T00:00:00.000Z"}"#;
    assert_eq!(
        acknowledge_body(None, None, Some(data)).unwrap(),
        json!({"acceptedAt": "2026-01-01T00:00:00.000Z"})
    );
    assert_eq!(
        acknowledge_body(Some("2026-12-01T00:00:00.000Z"), None, Some(data)).unwrap(),
        json!({"acceptedAt": "2026-12-01T00:00:00.000Z"})
    );
}

#[test]
fn preamble_names_the_policies_the_user_and_accepted_at() {
    let body = json!({"acceptedAt": "2026-12-01T00:00:00.000Z"});
    assert_eq!(
        preamble("572", &ids(&["9", "10"]), &body),
        "acknowledging policies 9 10 on behalf of user 572, acceptedAt 2026-12-01T00:00:00.000Z"
    );
}

#[test]
fn confirm_names_the_first_path_and_the_count() {
    let paths = acknowledge_paths("572", &ids(&["9", "10"])).unwrap();
    assert_eq!(
        confirm_target(&paths),
        "/users/572/assigned-policies/9/action-acknowledge (first of 2 policies)"
    );
    assert_eq!(
        confirm_target(&paths[..1]),
        "/users/572/assigned-policies/9/action-acknowledge"
    );
}

#[test]
fn item_key_is_a_number_when_the_id_is_one() {
    assert_eq!(item_key("9"), json!(9));
    assert_eq!(item_key("x"), json!("x"));
}

#[test]
fn example_is_the_spec_body() {
    use crate::cli::Cli;
    use clap::Parser;
    let cli = Cli::try_parse_from(["drata", "user", "assigned-policy", "acknowledge", "--example"]).unwrap();
    let crate::cli::Commands::User {
        action: crate::cli::UserAction::AssignedPolicy { action },
    } = &cli.command
    else {
        panic!("parsed to another command");
    };
    let text = example_if_requested(action).unwrap().unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        value,
        json!({"acceptedAt": "2023-01-01T00:00:00.000Z", "details": "Accepted in Confluence via plugin"})
    );
}
