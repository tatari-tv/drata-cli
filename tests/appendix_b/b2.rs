//! Appendix B2 (connections, access reviews, identities, custom fields), the
//! rows Phase 6 closes. B2-01 sits in the parent file.

use super::{body, exchange, has_query, offered, rejected, send_one, spec_enum};
use serde_json::{Value, json};

const ARN: &str = "arn:aws:iam::1:user/a";

/// B2-02: `workspace list --expand` takes the spec's `frameworks` and
/// `personnelScope`, and sends each as `expand[]`.
#[tokio::test]
async fn b2_02() {
    assert_eq!(
        offered(&["workspace", "list"], "expand"),
        spec_enum("/workspaces", "expand[]")
    );
    let req = send_one(&["workspace", "list", "--expand", "frameworks", "personnelScope"]).await;
    has_query(&req, &[("expand[]", "frameworks"), ("expand[]", "personnelScope")]);
}

/// B2-03: `--field-type CURRENCY` and `OPTIONS_NUMERIC` with nothing in the
/// body for the field the spec requires are refused before any request, and
/// accepted once `--data` carries it.
#[tokio::test]
async fn b2_03() {
    for (field_type, key, data) in [
        ("CURRENCY", "currency", r#"{"currency": {"code": "USD"}}"#),
        ("OPTIONS_NUMERIC", "numericOptions", r#"{"numericOptions": [1, 2]}"#),
    ] {
        let argv = ["custom-field", "create", "--name", "n", "--field-type", field_type];
        let err = exchange(&argv).await.refused(&argv);
        assert!(err.contains(&format!("`{key}`")), "{field_type}: {err}");

        let with_data = [&argv[..], &["--data", data]].concat();
        let sent = body(&send_one(&with_data).await);
        assert!(sent.get(key).is_some_and(|v| !v.is_null()), "{field_type}: {sent}");
    }
}

/// B2-04: `--user` and `--role` take their parts as separate argv values, so
/// an identity id with `:` (an AWS ARN) is sent whole, and a role with `:` or
/// `,` is taken literally.
#[tokio::test]
async fn b2_04() {
    let argv = [
        "access-review",
        "app",
        "users",
        "set",
        "1",
        "--user",
        ARN,
        "a",
        "a@b.c",
        "--user",
        "x:y",
        "b",
        "b@b.c",
        "--role",
        ARN,
        "org:admin,ro",
    ];
    let sent = body(&send_one(&argv).await);
    assert_eq!(
        sent,
        json!({"identities": [
            {"identityId": ARN, "username": "a", "email": "a@b.c", "roles": ["org:admin,ro"]},
            {"identityId": "x:y", "username": "b", "email": "b@b.c"},
        ]})
    );
    // The old colon-joined form is no longer a user.
    for flags in [&["--user", "a:b:c@d.e"][..], &["--user", "a", "b"], &["--role", ARN]] {
        let argv = [&["access-review", "app", "users", "set", "1"][..], flags].concat();
        rejected(&argv);
    }
}

/// B2-05: the `--example` skeleton of both identity `run-action` verbs is a
/// request the verb accepts: fed back through `--data` it goes out unchanged,
/// and a `reason` with `linkUser` is refused on the `--data` path as it is on
/// the flag path.
#[tokio::test]
async fn b2_05() {
    for noun in ["infrastructure-identity", "version-control-identity"] {
        let cli = <drata_cli::cli::Cli as clap::Parser>::try_parse_from(["drata", noun, "run-action", "--example"])
            .expect("parses");
        let text = drata_cli::example_if_requested(&cli)
            .expect("example requested")
            .expect("example builds");
        let example: Value = serde_json::from_str(&text).expect("example is JSON");
        assert_eq!(example["action"], json!("linkUser"), "{noun}: {example}");
        assert!(example.get("reason").is_none(), "{noun}: {example}");

        let file = tempfile::NamedTempFile::new().expect("temp file");
        std::fs::write(file.path(), &text).expect("write example");
        let data = format!("@{}", file.path().display());
        let sent = body(&send_one(&[noun, "run-action", "1", "2", "--data", &data]).await);
        assert_eq!(sent, example, "{noun}");

        let argv = [
            noun,
            "run-action",
            "1",
            "2",
            "--data",
            r#"{"action": "linkUser", "userId": 1, "reason": "x"}"#,
        ];
        let err = exchange(&argv).await.refused(&argv);
        assert!(err.contains("reason"), "{noun}: {err}");
    }
}
