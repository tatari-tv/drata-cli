//! clap types for `drata user ...`: users and roles.

use super::ListArgs;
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
}
