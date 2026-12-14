//! clap types for `drata user ...`: users, roles and a user's assigned
//! policies.

use super::{ListArgs, UserDocumentAction};
use clap::{Args, Subcommand, ValueEnum};

/// Sub-collections a user read can expand (spec `UserExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum UserExpand {
    BackgroundChecks,
    Documents,
    Personnel,
    Identities,
    Roles,
}

/// Sub-collections a role read can expand (spec `RoleExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum RoleExpand {
    Permissions,
}

/// Sub-objects an assigned-policy read can expand (spec `UserPoliciesExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum UserPolicyExpand {
    Policy,
    PolicyVersion,
}

/// The filters `user list` and `user role-users` share.
#[derive(Args, Clone, Debug, Default)]
pub struct UserFilters {
    /// Only users whose first name starts with this
    #[arg(long)]
    pub first_name: Option<String>,
    /// Only users whose last name starts with this
    #[arg(long)]
    pub last_name: Option<String>,
    /// Sub-collections to expand (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub expand: Vec<UserExpand>,
}

#[derive(Subcommand, Debug)]
pub enum UserAction {
    /// List all users
    List {
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        filters: UserFilters,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a user by ID (or `email:<address>`)
    Get {
        /// User ID, or `email:<address>`
        user_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<UserExpand>,
    },
    /// List all roles
    Roles {
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RoleExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a role by ID (or `role:<name>`)
    Role {
        /// Role ID, or `role:<name>`
        role_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RoleExpand>,
    },
    /// List users assigned to a role
    RoleUsers {
        /// Role ID, or `role:<name>`
        role_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        filters: UserFilters,
        #[command(flatten)]
        list: ListArgs,
    },
    /// List a user's assigned policies, or acknowledge them on the user's behalf
    AssignedPolicy {
        #[command(subcommand)]
        action: AssignedPolicyAction,
    },
    /// List, get, upload and remove a user's documents
    Document {
        #[command(subcommand)]
        action: UserDocumentAction,
    },
}

/// What `acknowledge` does and does not do, shown under its `--help`.
const ACKNOWLEDGE_HELP: &str = "\
Irreversible: Drata has no op to un-acknowledge a policy.

The key acts for any user it reaches: <USER> names whose acknowledgement this \
records, and it need not be the key's owner. A preamble naming the user, the \
policies and acceptedAt prints on stderr (also under --yes), then one confirm \
covers the batch.

One POST per <POLICY_ID>, in order. Every result prints; a failure (a 409 \
prints the server's message) does not stop the rest, and the command exits 1 \
if any failed.

On a lost response, read back with `drata user assigned-policy list <USER>` \
before retrying.";

#[derive(Subcommand, Debug)]
pub enum AssignedPolicyAction {
    /// List the policies assigned to a user, with their acceptedAt
    List {
        /// User ID, or `email:<address>`
        user: String,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<UserPolicyExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Acknowledge policies on behalf of a user (irreversible)
    #[command(after_help = ACKNOWLEDGE_HELP)]
    Acknowledge {
        /// User ID, or `email:<address>`, whose acknowledgement this records
        #[arg(required_unless_present = "example")]
        user: Option<String>,
        /// Policy IDs to acknowledge (space-separated), one request each, in order
        #[arg(required_unless_present = "example", num_args = 1..)]
        policy_id: Vec<String>,
        /// When the user accepted, RFC 3339 (e.g. 2026-12-01T00:00:00.000Z); the
        /// server refuses one older than a year (required unless --data or --example)
        #[arg(long)]
        accepted_at: Option<String>,
        /// How and where the user acknowledged the policies
        #[arg(long)]
        details: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
}
