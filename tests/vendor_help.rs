//! `vendor update`'s help pinned to the live spec description (Appendix C, Phase 5).

use clap::CommandFactory;
use drata_cli::backend::Backend;
use drata_cli::cli::Cli;

/// The one-paragraph help of the command `path` names.
fn help_about(path: &[&str]) -> String {
    let mut cmd = Cli::command();
    cmd.build();
    let mut current = cmd;
    for token in path {
        current = current
            .find_subcommand(token)
            .unwrap_or_else(|| panic!("no subcommand {token} in {path:?}"))
            .clone();
    }
    current
        .get_about()
        .map(|a| a.to_string())
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Appendix C (Phase 5): `PUT /vendors/{vendorId}`'s description changed to
/// "update the given fields; omitted fields keep their value; null clears a
/// nullable field, [] clears a list". `vendor update`'s help says the same.
#[test]
fn vendor_update_help_matches_the_live_description() {
    let spec = Backend::Drata.spec().expect("spec parses");
    let description = spec["paths"]["/vendors/{vendorId}"]["put"]["description"]
        .as_str()
        .expect("description");
    assert!(description.starts_with("Update the given fields of a Vendor; omitted fields keep their value."));
    let about = help_about(&["vendor", "update"]);
    for want in [
        "Update the given fields",
        "omitted fields keep their value",
        "null",
        "[]",
    ] {
        assert!(about.contains(want), "`{want}` missing from {about:?}");
    }
}
