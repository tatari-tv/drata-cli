//! clap types for `drata access-review ...`: the spec's Access Reviews tag.
//! `app` is an Access Review Application (a system whose user access is
//! reviewed, `/access-review-applications`); `period` is a review period
//! (`/access-review-periods`), which scopes applications in and assigns their
//! reviewers. Only one review period may be active on the account at a time.

use super::ListArgs;
use clap::{Args, Subcommand, ValueEnum};

/// Review period statuses a list can filter on (spec `AccessReviewPeriodStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AccessReviewPeriodStatus {
    Active,
    Completed,
}

/// Actions on a review period and on an application within one (spec
/// `AccessReviewPeriodActionEnum` and `AccessReviewPeriodApplicationActionEnum`;
/// the two carry the same values).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum AccessReviewActionKind {
    Complete,
}

/// One reviewable user for `app users set`, taken from `--user IDENTITY_ID
/// USERNAME EMAIL`. Roles come from `--role`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewUser {
    pub identity_id: String,
    pub username: String,
    pub email: String,
}

/// One role for one `app users set` user, taken from `--role IDENTITY_ID ROLE`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleGrant {
    pub identity_id: String,
    pub role: String,
}

/// One application scoped into a new review period, parsed from
/// `APPLICATION_ID:REVIEWER_ID[:REVIEWER_ID...]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewedApplication {
    pub application_id: u64,
    pub reviewer_ids: Vec<u64>,
}

/// Group the flat values of a repeatable `--user IDENTITY_ID USERNAME EMAIL`
/// into users. Each value is one argv word, taken whole: a `:` or a `,` in an
/// identity id (an AWS ARN) is never split. Clap hands over exactly three words
/// per occurrence; an empty one is refused here.
pub fn review_users(raw: &[String]) -> Result<Vec<ReviewUser>, String> {
    raw.chunks(3)
        .map(|chunk| {
            let [identity_id, username, email] = chunk else {
                return Err(format!(
                    "--user needs IDENTITY_ID USERNAME EMAIL, got {} values",
                    chunk.len()
                ));
            };
            for (what, part) in [("identity id", identity_id), ("username", username), ("email", email)] {
                if part.trim().is_empty() {
                    return Err(format!("--user `{identity_id}` has an empty {what}"));
                }
            }
            Ok(ReviewUser {
                identity_id: identity_id.trim().to_string(),
                username: username.clone(),
                email: email.clone(),
            })
        })
        .collect()
}

/// Group the flat values of a repeatable `--role IDENTITY_ID ROLE` into role
/// grants. The spec's roles are free-form strings (no enum), so each value is
/// taken literally: a role may contain `:` or `,`, and neither is ever split.
pub fn role_grants(raw: &[String]) -> Result<Vec<RoleGrant>, String> {
    raw.chunks(2)
        .map(|chunk| {
            let [identity_id, role] = chunk else {
                return Err(format!("--role needs IDENTITY_ID ROLE, got {} values", chunk.len()));
            };
            if identity_id.trim().is_empty() || role.is_empty() {
                return Err(format!("--role `{identity_id}` has an empty identity id or role"));
            }
            Ok(RoleGrant {
                identity_id: identity_id.trim().to_string(),
                role: role.clone(),
            })
        })
        .collect()
}

/// Parse `--application APPLICATION_ID:REVIEWER_ID[:REVIEWER_ID...]`. Every
/// application in a period needs at least one reviewer (the spec requires
/// `reviewersIds`), so a bare id is rejected. Ids are numeric, so a comma is
/// never a separator: `10,11` fails as one non-numeric id.
pub fn reviewed_application(raw: &str) -> Result<ReviewedApplication, String> {
    let usage = "expected APPLICATION_ID:REVIEWER_ID[:REVIEWER_ID...]";
    let mut parts = raw.split(':');
    let app = parts.next().unwrap_or_default();
    let application_id = app
        .trim()
        .parse::<u64>()
        .map_err(|_| format!("`{app}` is not a numeric application id; {usage}"))?;
    let reviewer_ids = parts
        .map(|r| {
            r.trim()
                .parse::<u64>()
                .map_err(|_| format!("`{r}` is not a numeric reviewer id; {usage}"))
        })
        .collect::<Result<Vec<u64>, String>>()?;
    if reviewer_ids.is_empty() {
        return Err(format!("`{raw}` names no reviewers; {usage}"));
    }
    Ok(ReviewedApplication {
        application_id,
        reviewer_ids,
    })
}

#[derive(Subcommand, Debug)]
pub enum AccessReviewAction {
    /// Manage Access Review Applications and their loaded users
    App {
        #[command(subcommand)]
        action: AccessReviewAppAction,
    },
    /// Start, inspect and complete review periods and the applications in them
    Period {
        #[command(subcommand)]
        action: AccessReviewPeriodAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum AccessReviewAppAction {
    /// List Access Review Applications
    List {
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one Access Review Application
    Get {
        /// Application ID
        application_id: u64,
    },
    /// Create a manually-managed Access Review Application (load users with `users set`)
    Create {
        /// Application name (max 191 chars)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        name: Option<String>,
        /// Vendor URL (max 191 chars)
        #[arg(long)]
        website_url: Option<String>,
        /// Drata user IDs to assign as the default reviewers (space-separated)
        #[arg(long = "reviewer-id", num_args = 1.., required_unless_present_any = ["data", "example"])]
        reviewer_ids: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update an application's name, vendor URL or default reviewers (omitted fields unchanged)
    Update {
        /// Application ID (required unless --example)
        #[arg(required_unless_present = "example")]
        application_id: Option<u64>,
        /// New name (manually-managed applications only)
        #[arg(long)]
        name: Option<String>,
        /// New vendor URL (manually-managed applications only)
        #[arg(long, conflicts_with = "clear_website_url")]
        website_url: Option<String>,
        /// Clear the vendor URL (sends null)
        #[arg(long)]
        clear_website_url: bool,
        /// Drata user IDs that replace the default reviewers (space-separated)
        #[arg(long = "reviewer-id", num_args = 1..)]
        reviewer_ids: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete a manually-managed application (also removed from periods it has not completed in)
    Remove {
        /// Application ID
        application_id: u64,
    },
    /// List or replace the users loaded into an application
    Users {
        #[command(subcommand)]
        action: AccessReviewAppUsersAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum AccessReviewAppUsersAction {
    /// List the users currently loaded into an application
    List {
        /// Application ID
        application_id: u64,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Replace the application's full user list: users omitted from it are removed
    Set {
        /// Application ID (required unless --example)
        #[arg(required_unless_present = "example")]
        application_id: Option<u64>,
        /// A user as three values: <IDENTITY_ID> <USERNAME> <EMAIL>. Repeatable; the complete set. Values are taken whole, `:` included
        #[arg(long = "user", num_args = 3, value_names = ["IDENTITY_ID", "USERNAME", "EMAIL"], action = clap::ArgAction::Append, required_unless_present_any = ["data", "example"])]
        users: Vec<String>,
        /// A role as two values: <IDENTITY_ID> <ROLE>. Repeatable; the identity must be named by a --user. The role is taken literally
        #[arg(long = "role", num_args = 2, value_names = ["IDENTITY_ID", "ROLE"], action = clap::ArgAction::Append)]
        roles: Vec<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
}

/// A review period's id, optional in clap only so `--example` runs without it.
#[derive(Args, Clone, Debug)]
pub struct ExamplePeriodRef {
    /// Review period ID
    #[arg(required_unless_present = "example")]
    pub period_id: Option<u64>,
}

/// An application within a review period.
#[derive(Args, Clone, Debug)]
pub struct PeriodAppRef {
    /// Review period ID
    pub period_id: u64,
    /// Review application ID (the period's own id for the application, not the application ID)
    pub review_app_id: u64,
}

/// The same ids, optional in clap only so `--example` runs without them.
#[derive(Args, Clone, Debug)]
pub struct ExamplePeriodAppRef {
    /// Review period ID
    #[arg(required_unless_present = "example")]
    pub period_id: Option<u64>,
    /// Review application ID (the period's own id for the application, not the application ID)
    #[arg(required_unless_present = "example")]
    pub review_app_id: Option<u64>,
}

#[derive(Subcommand, Debug)]
pub enum AccessReviewPeriodAction {
    /// List review periods
    List {
        /// Only active or only completed periods
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<AccessReviewPeriodStatus>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a review period and the applications scoped into it
    Get {
        /// Review period ID
        period_id: u64,
    },
    /// Start a review period (only one may be active on the account at a time)
    Create {
        /// Starting date-time, e.g. 2026-11-01T00:00:00Z
        #[arg(long, required_unless_present_any = ["data", "example"])]
        starting_date: Option<String>,
        /// Ending date-time, e.g. 2026-12-01T00:00:00Z
        #[arg(long, required_unless_present_any = ["data", "example"])]
        ending_date: Option<String>,
        /// Applications to review, as APPLICATION_ID:REVIEWER_ID[:REVIEWER_ID...] (space-separated)
        #[arg(long = "application", value_name = "APPLICATION", num_args = 1.., value_parser = reviewed_application, required_unless_present_any = ["data", "example"])]
        applications: Vec<ReviewedApplication>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Complete a review period (every application in it must be completed first)
    RunAction {
        #[command(flatten)]
        target: ExamplePeriodRef,
        /// Action to run (required unless --data/--example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<AccessReviewActionKind>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Inspect, reassign and complete one application within a review period
    App {
        #[command(subcommand)]
        action: AccessReviewPeriodAppAction,
    },
    /// Print the signed URL of a period's evidence package ZIP (not downloaded)
    EvidencePackage {
        /// Review period ID
        period_id: u64,
    },
}

#[derive(Subcommand, Debug)]
pub enum AccessReviewPeriodAppAction {
    /// Get an application in a review period: reviewers and user counts by decision
    Get(PeriodAppRef),
    /// Replace an application's reviewers in a review period (also added to its default reviewers)
    Update {
        #[command(flatten)]
        target: ExamplePeriodAppRef,
        /// Drata user IDs that replace the reviewers (space-separated)
        #[arg(long = "reviewer-id", num_args = 1.., required_unless_present_any = ["data", "example"])]
        reviewer_ids: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Mark an application in a review period as reviewed
    RunAction {
        #[command(flatten)]
        target: ExamplePeriodAppRef,
        /// Action to run (required unless --data/--example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<AccessReviewActionKind>,
        /// Mark every still NOT_REVIEWED user OUT_OF_SCOPE (without it, the server answers 409 while any remain)
        #[arg(long)]
        mark_unreviewed_out_of_scope: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// List the users under review in an application, with each user's decision
    Users {
        #[command(flatten)]
        target: PeriodAppRef,
        #[command(flatten)]
        list: ListArgs,
    },
}
