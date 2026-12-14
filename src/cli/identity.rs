//! clap types for `drata infrastructure-identity ...` and
//! `drata version-control-identity ...`. The two nouns share their argument
//! structs; only the `--action` enum differs, because the two specs list
//! different actions.

use super::ListArgs;
use clap::builder::{PossibleValue, TypedValueParser};
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Args, Subcommand, ValueEnum};
use std::ffi::OsStr;

/// Sub-collections an identity read can expand (spec `UserIdentityExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum IdentityExpand {
    User,
    ServiceAccountDesignator,
    Connection,
}

/// Actions on an Infrastructure User Identity (spec `InfrastructureUserIdentityActionEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum InfrastructureIdentityActionKind {
    LinkUser,
    UnlinkUser,
    MarkServiceAccount,
    UnmarkServiceAccount,
}

/// Actions on a Version Control User Identity (spec `VersionControlUserIdentityActionEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum VersionControlIdentityActionKind {
    LinkUser,
    UnlinkUser,
    MarkServiceAccount,
    UnmarkServiceAccount,
    AcknowledgeWriteAccess,
    RetractWriteAccess,
    AcknowledgePushProductionCodeAccess,
    RetractPushProductionCodeAccess,
}

/// The identity a verb addresses.
#[derive(Args, Clone, Debug)]
pub struct IdentityRef {
    /// Workspace ID
    pub workspace_id: String,
    /// Identity ID (the numeric `id` from `list`, not the external `identityId`)
    pub identity_id: String,
}

/// The same ids, optional in clap only so `--example` runs without them.
#[derive(Args, Clone, Debug)]
pub struct ExampleIdentityRef {
    /// Workspace ID
    #[arg(required_unless_present = "example")]
    pub workspace_id: Option<String>,
    /// Identity ID (the numeric `id` from `list`, not the external `identityId`)
    #[arg(required_unless_present = "example")]
    pub identity_id: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct IdentityListArgs {
    /// Workspace ID
    pub workspace_id: String,
    /// Only the identity with this external service ID
    #[arg(long)]
    pub identity_id: Option<String>,
    /// Only this external username
    #[arg(long)]
    pub username: Option<String>,
    /// Only this external email
    #[arg(long)]
    pub email: Option<String>,
    /// Only identities synced from this client type (the spec's ClientTypeEnum, e.g. GITHUB)
    #[arg(long, value_parser = ClientTypeParser, hide_possible_values = true)]
    pub client_type: Option<String>,
    /// Only identities synced from this connection
    #[arg(long)]
    pub connection_id: Option<u64>,
    /// Sub-collections to expand (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub expand: Vec<IdentityExpand>,
    #[command(flatten)]
    pub list: ListArgs,
}

#[derive(Args, Clone, Debug)]
pub struct IdentityGetArgs {
    #[command(flatten)]
    pub target: IdentityRef,
    /// Sub-collections to expand (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub expand: Vec<IdentityExpand>,
}

/// The `run-action` fields every kind shares, plus the full-body escape hatch.
#[derive(Args, Clone, Debug)]
pub struct IdentityBodyArgs {
    /// Drata user ID to link (linkUser only)
    #[arg(long)]
    pub user_id: Option<u64>,
    /// Why this identity is a service account (markServiceAccount only, max 30000 chars)
    #[arg(long)]
    pub reason: Option<String>,
    /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
    #[arg(long)]
    pub data: Option<String>,
    /// Print the request body skeleton from the spec and exit
    #[arg(long)]
    pub example: bool,
}

/// `ClientTypeEnum` values from the embedded spec, in spec order. The enum
/// runs to hundreds of values and grows with each Drata release, so the spec is
/// the list rather than a hand-copied clap enum. Empty when the spec cannot be
/// read, which makes every `--client-type` value an error.
fn client_types() -> Vec<&'static str> {
    let Ok(spec) = crate::backend::Backend::Drata.spec() else {
        return Vec::new();
    };
    spec.pointer("/components/schemas/ClientTypeEnum/enum")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect()
}

/// Parse `--client-type` against the spec's `ClientTypeEnum`, case-insensitively,
/// to the spec's spelling.
pub fn client_type(raw: &str) -> Result<String, String> {
    client_types()
        .into_iter()
        .find(|v| v.eq_ignore_ascii_case(raw))
        .map(str::to_string)
        .ok_or_else(|| format!("`{raw}` is not a ClientTypeEnum value in the spec (e.g. GITHUB, AWS, GITLAB)"))
}

/// `--client-type`'s value parser: `client_type`, with the spec's values as
/// its possible values.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClientTypeParser;

impl TypedValueParser for ClientTypeParser {
    type Value = String;

    fn parse_ref(&self, cmd: &clap::Command, arg: Option<&clap::Arg>, value: &OsStr) -> Result<String, clap::Error> {
        let raw = value.to_string_lossy();
        client_type(&raw).map_err(|_| {
            let mut err = clap::Error::new(ErrorKind::InvalidValue).with_cmd(cmd);
            if let Some(arg) = arg {
                err.insert(ContextKind::InvalidArg, ContextValue::String(arg.to_string()));
            }
            err.insert(ContextKind::InvalidValue, ContextValue::String(raw.into_owned()));
            err
        })
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        Some(Box::new(client_types().into_iter().map(PossibleValue::new)))
    }
}

#[derive(Subcommand, Debug)]
pub enum InfrastructureIdentityAction {
    /// List Infrastructure User Identities in a workspace
    List(IdentityListArgs),
    /// Get one Infrastructure User Identity
    Get(IdentityGetArgs),
    /// List the actions available on an Infrastructure User Identity now
    Actions(IdentityRef),
    /// Link or unlink a Drata user, or mark or unmark a service account
    RunAction {
        #[command(flatten)]
        target: ExampleIdentityRef,
        /// Action to run (required unless --data/--example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<InfrastructureIdentityActionKind>,
        #[command(flatten)]
        body: IdentityBodyArgs,
    },
}

#[derive(Subcommand, Debug)]
pub enum VersionControlIdentityAction {
    /// List Version Control User Identities in a workspace
    List(IdentityListArgs),
    /// Get one Version Control User Identity
    Get(IdentityGetArgs),
    /// List the actions available on a Version Control User Identity now
    Actions(IdentityRef),
    /// Link or unlink a Drata user, mark or unmark a service account, or acknowledge or retract access
    RunAction {
        #[command(flatten)]
        target: ExampleIdentityRef,
        /// Action to run (required unless --data/--example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<VersionControlIdentityActionKind>,
        #[command(flatten)]
        body: IdentityBodyArgs,
    },
}
