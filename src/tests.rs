#![allow(clippy::unwrap_used)]
use super::*;
use cli::{Cli, Commands, VendorAction};

fn cli_with(command: Commands) -> Cli {
    Cli {
        config: None,
        api_key: None,
        region: None,
        profile: None,
        allow_writes: false,
        no_retry_429: false,
        requests_per_minute: None,
        yes: false,
        output: None,
        log_level: None,
        command,
    }
}

#[test]
fn is_auth_command_detects_onboarding() {
    assert!(is_auth_command(&cli_with(Commands::Auth)));
    assert!(is_auth_command(&cli_with(Commands::Whoami)));
    assert!(is_auth_command(&cli_with(Commands::Logout)));
    assert!(is_auth_command(&cli_with(Commands::Login {
        api_key: "k".to_string(),
        region: "us".to_string(),
        allow_writes: false,
    })));
    assert!(!is_auth_command(&cli_with(Commands::Vendor {
        action: VendorAction::List {
            list: Default::default(),
            patterns: vec![],
            filters: Default::default(),
        }
    })));
}

#[test]
fn example_if_requested_for_vendor_create() {
    let cli = cli_with(Commands::Vendor {
        action: VendorAction::Create {
            body: Default::default(),
            data: None,
            example: true,
        },
    });
    assert!(example_if_requested(&cli).is_some());
}

#[test]
fn example_if_requested_none_for_list() {
    let cli = cli_with(Commands::Vendor {
        action: VendorAction::List {
            list: Default::default(),
            patterns: vec![],
            filters: Default::default(),
        },
    });
    assert!(example_if_requested(&cli).is_none());
}

#[test]
fn example_bypasses_required_path_positional() {
    use clap::Parser;
    // `--example` must work without the workspace/register positional...
    let cli = Cli::try_parse_from(["drata", "control", "create", "--example"]).expect("--example should parse");
    assert!(example_if_requested(&cli).is_some());

    // ...but omitting both the positional AND --example is a parse error.
    assert!(
        Cli::try_parse_from(["drata", "control", "create"]).is_err(),
        "workspace_id is required unless --example"
    );

    // Same contract for risk/framework/evidence create: parses without the
    // positional AND actually yields a skeleton via example_if_requested.
    for argv in [
        ["drata", "risk", "create", "--example"],
        ["drata", "framework", "create", "--example"],
        ["drata", "evidence", "create", "--example"],
    ] {
        let cli = Cli::try_parse_from(argv).unwrap_or_else(|e| panic!("{argv:?} should parse with --example: {e}"));
        let skeleton = example_if_requested(&cli)
            .unwrap_or_else(|| panic!("{argv:?} should produce a skeleton"))
            .unwrap_or_else(|e| panic!("{argv:?} skeleton generation failed: {e}"));
        assert!(!skeleton.is_empty(), "{argv:?} skeleton must be non-empty");
    }
}

#[test]
fn log_level_parses_case_insensitively() {
    use clap::Parser;
    let cli = Cli::try_parse_from(["drata", "-l", "DEBUG", "company", "get"]).expect("DEBUG should parse");
    assert_eq!(cli.log_level.map(|l| l.as_str()), Some("debug"));
    // An invalid level is rejected.
    assert!(Cli::try_parse_from(["drata", "--log-level", "bogus", "company", "get"]).is_err());
}

#[test]
fn variant_identifiers_skip_string_and_char_literals() {
    let debug = r#"Vendor { action: Create { name: Some("Evil \"Quoted\" Name"), c: 'X' } }"#;
    assert_eq!(variant_identifiers(debug), vec!["Vendor", "Create", "Some"]);
}

#[test]
fn kebab_matches_the_clap_derive_names() {
    assert_eq!(kebab("CreateWithFile"), "create-with-file");
    assert_eq!(kebab("Vendor"), "vendor");
    assert_eq!(kebab("Base64Files"), "base64-files");
}

#[test]
fn command_path_stops_at_the_leaf_and_drops_values() {
    use cli::VendorAction;
    let command = Commands::Vendor {
        action: VendorAction::Get {
            id: "Raw".to_string(),
            expand: vec![],
        },
    };
    assert_eq!(command_path(&command), "vendor get");
    assert_eq!(
        command_path(&Commands::Company {
            action: cli::CompanyAction::Get
        }),
        "company get"
    );
}

#[test]
fn safebase_login_and_logout_are_auth_commands() {
    use clap::Parser;
    let login = Cli::try_parse_from(["drata", "safebase", "login", "--api-key", "k", "--allow-writes"]).unwrap();
    match &login.command {
        Commands::Safebase {
            action: cli::SafebaseAction::Login { api_key, allow_writes },
        } => {
            assert_eq!(api_key, "k");
            assert!(*allow_writes);
        }
        other => panic!("parsed as {other:?}"),
    }
    assert!(is_auth_command(&login));
    let logout = Cli::try_parse_from(["drata", "safebase", "logout"]).unwrap();
    assert!(is_auth_command(&logout));
    assert_eq!(command_path(&logout.command), "safebase logout");
    // `safebase login` without a key is a parse error, as `drata login` is.
    assert!(Cli::try_parse_from(["drata", "safebase", "login"]).is_err());
}

#[test]
fn command_backend_routes_safebase_namespace_only() {
    use clap::Parser;
    let safebase = Cli::try_parse_from(["drata", "safebase", "logout"]).unwrap();
    assert_eq!(command_backend(&safebase.command), Backend::Safebase);
    let drata = Cli::try_parse_from(["drata", "company", "get"]).unwrap();
    assert_eq!(command_backend(&drata.command), Backend::Drata);
    assert_eq!(command_backend(&Commands::Logout), Backend::Drata);
}
