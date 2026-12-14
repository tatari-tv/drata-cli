//! clap types for `drata policy ...` and `drata policy-language ...`.
//!
//! `policy version <policy> <version>` already means "get one version", so the
//! `version` command keeps those two positionals and gains subcommands beside
//! them (`PolicyAction::Version`); the first token decides.

use super::ListArgs;
use clap::{Args, Subcommand, ValueEnum};
use std::path::PathBuf;

/// Where a policy's content comes from (spec `CreatePolicySourceTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicySourceType {
    Uploaded,
    External,
}

/// Sub-collections a policy list can expand (spec `PolicyListExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PolicyListExpand {
    Groups,
    WeekTimeFrameSlas,
    GracePeriodSlas,
    #[value(name = "p3MatrixSlas")]
    P3MatrixSlas,
    Owner,
    CustomFields,
}

/// Sub-collections one policy can expand (spec `PolicyExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PolicyExpand {
    Groups,
    Controls,
    WeekTimeFrameSlas,
    GracePeriodSlas,
    #[value(name = "p3MatrixSlas")]
    P3MatrixSlas,
    Owner,
    CustomFields,
}

/// Sub-collections a policy version list can expand (spec `PolicyVersionListExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PolicyVersionListExpand {
    Owner,
    WeekTimeFrameSlas,
    #[value(name = "p3MatrixSlas")]
    P3MatrixSlas,
    GracePeriodSlas,
    DownloadUrl,
    DownloadPdfUrl,
}

/// Sub-collections one policy version can expand (spec `PolicyVersionExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PolicyVersionExpand {
    Owner,
    WeekTimeFrameSlas,
    #[value(name = "p3MatrixSlas")]
    P3MatrixSlas,
    GracePeriodSlas,
    DownloadUrl,
    DownloadPdfUrl,
    Languages,
}

/// Policy statuses a list filters on (spec `PolicyStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyStatus {
    Active,
    Archived,
    Replaced,
    Unacceptable,
    Outdated,
}

/// Reviewer statuses a policy list filters on (spec `ReviewStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewStatus {
    ReadyForReview,
    Approved,
    ChangesRequested,
    DeadlineExceeded,
}

/// Who must acknowledge a policy (spec `PolicyScopeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyScope {
    All,
    Group,
    None,
}

/// A policy renewal schedule (spec `RenewalScheduleEnum`); sets `renewalDate` to today plus N months.
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyRenewalSchedule {
    OneMonth,
    TwoMonths,
    ThreeMonths,
    SixMonths,
    OneYear,
}

#[derive(Args, Debug)]
pub struct PolicyCreateArgs {
    /// Policy name (required unless --data or --example)
    #[arg(long)]
    pub name: Option<String>,
    /// Owner user ID (required unless --data or --example)
    #[arg(long)]
    pub owner_id: Option<u64>,
    /// Where the content comes from: UPLOADED needs --file, EXTERNAL needs
    /// --external-file-id (required unless --data or --example)
    #[arg(long, value_enum, ignore_case = true)]
    pub source_type: Option<PolicySourceType>,
    /// Description (required unless --data or --example)
    #[arg(long)]
    pub description: Option<String>,
    /// Renewal date, YYYY-MM-DD, today or later (required unless --data or --example)
    #[arg(long)]
    pub renewal_date: Option<String>,
    /// ID of an existing external file record (EXTERNAL source)
    #[arg(long)]
    pub external_file_id: Option<u64>,
    /// File to upload (UPLOADED source; sent multipart)
    #[arg(long, conflicts_with = "data")]
    pub file: Option<PathBuf>,
    /// Display name for the file
    #[arg(long)]
    pub file_name: Option<String>,
    /// Legal disclaimer shown with the policy
    #[arg(long)]
    pub disclaimer: Option<String>,
    /// Users must acknowledge the policy once published (true|false)
    #[arg(long)]
    pub requires_acknowledgement: Option<bool>,
    /// Who must acknowledge it (GROUP needs --group-id)
    #[arg(long, value_enum, ignore_case = true)]
    pub assigned_to: Option<PolicyScope>,
    /// Groups who must acknowledge it, with --assigned-to GROUP (space-separated)
    #[arg(long = "group-id", num_args = 1..)]
    pub group_ids: Vec<u64>,
    /// JSON request body (EXTERNAL source; custom fields go here as `customFields`):
    /// inline JSON, @file, or - for stdin; flags given with it overwrite its keys
    #[arg(long)]
    pub data: Option<String>,
    /// Print a JSON skeleton and exit (no API call)
    #[arg(long)]
    pub example: bool,
}

#[derive(Args, Debug)]
pub struct PolicyUpdateArgs {
    /// Policy ID
    pub policy_id: String,
    /// New name (custom policies only; Drata template policies answer 400)
    #[arg(long)]
    pub name: Option<String>,
    /// New description
    #[arg(long)]
    pub description: Option<String>,
    /// New legal disclaimer
    #[arg(long, conflicts_with = "clear_disclaimer")]
    pub disclaimer: Option<String>,
    /// Clear the disclaimer (sends `disclaimer: null`)
    #[arg(long)]
    pub clear_disclaimer: bool,
    /// New renewal date, YYYY-MM-DD
    #[arg(long, conflicts_with = "renewal_schedule")]
    pub renewal_date: Option<String>,
    /// Renew on a schedule: the server sets the renewal date to today plus N months
    #[arg(long, value_enum, ignore_case = true)]
    pub renewal_schedule: Option<PolicyRenewalSchedule>,
    /// Who must acknowledge it (GROUP needs --group-id)
    #[arg(long, value_enum, ignore_case = true)]
    pub assigned_to: Option<PolicyScope>,
    /// Replace the acknowledging groups, with --assigned-to GROUP (space-separated)
    #[arg(long = "group-id", num_args = 1..)]
    pub group_ids: Vec<u64>,
    /// Notify the groups' members, with --assigned-to GROUP (true|false)
    #[arg(long)]
    pub notify_groups: Option<bool>,
    /// Replace the linked controls (space-separated)
    #[arg(long = "control-id", num_args = 1..)]
    pub control_ids: Vec<u64>,
    /// Request body (custom fields go here as `customFields`): inline JSON,
    /// @file, or - for stdin; flags given with it overwrite its keys
    #[arg(long)]
    pub data: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum PolicyAction {
    /// List all policies
    List {
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Only policies with this name
        #[arg(long)]
        name: Option<String>,
        /// Only policies with these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<PolicyStatus>,
        /// Only policies this user reviews
        #[arg(long)]
        reviewer_user_id: Option<String>,
        /// Only policies whose review has these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        reviewer_status: Vec<ReviewStatus>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<PolicyListExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a policy by ID
    Get {
        /// Policy ID
        policy_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<PolicyExpand>,
    },
    /// Create a policy: UPLOADED with --file (multipart), EXTERNAL with --external-file-id (JSON)
    Create(Box<PolicyCreateArgs>),
    /// Update a policy (the owner changes through its own op, not here)
    Update(Box<PolicyUpdateArgs>),
    /// List available actions on a policy
    Actions {
        /// Policy ID
        policy_id: String,
    },
    /// List policy versions
    Versions {
        /// Policy ID
        policy_id: String,
        /// Only this version number
        #[arg(long)]
        version: Option<u64>,
        /// Only the current version (true) or only past ones (false)
        #[arg(long)]
        current: Option<bool>,
        /// Only versions with these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<PolicyVersionStatus>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<PolicyVersionListExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a specific policy version, or create one / replace its file
    #[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
    Version {
        /// Policy ID
        #[arg(required = true)]
        policy_id: Option<String>,
        /// Version ID
        #[arg(required = true)]
        version_id: Option<String>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<PolicyVersionExpand>,
        #[command(subcommand)]
        action: Option<PolicyVersionAction>,
    },
}

/// Policy version statuses (spec `PolicyVersionStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyVersionStatus {
    NeedsApproval,
    Approved,
    Published,
    Draft,
    Discarded,
}

/// Sub-collections a policy language version list can expand (spec `PolicyLanguageVersionListExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PolicyLanguageVersionListExpand {
    PolicyVersion,
    Policy,
}

/// Sub-collections one policy language version can expand (spec `PolicyLanguageVersionExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PolicyLanguageVersionExpand {
    PolicyVersion,
    Policy,
    DownloadUrl,
    DownloadPdfUrl,
}

/// Parse `--language` against the spec's `PolicyLanguageEnum` (BCP-47 codes),
/// case-insensitively. The embedded spec is the list: the organization's
/// languages come from `drata policy-language settings`, and Drata adds codes.
pub fn policy_language(raw: &str) -> Result<String, String> {
    let values =
        crate::spec::enum_values(crate::backend::Backend::Drata, "PolicyLanguageEnum").map_err(|e| e.to_string())?;
    values
        .into_iter()
        .find(|v| v.eq_ignore_ascii_case(raw))
        .ok_or_else(|| format!("`{raw}` is not a PolicyLanguageEnum value in the spec (e.g. en-US, fr-FR)"))
}

#[derive(Subcommand, Debug)]
pub enum PolicyVersionAction {
    /// Create a policy version (multipart with --file for UPLOADED, JSON for EXTERNAL)
    Create(PolicyVersionCreateArgs),
    /// Replace a policy version's file, or one language variant of it (multipart with --file, JSON with --data)
    ReplaceFile {
        /// Policy ID
        policy_id: String,
        /// Policy version ID
        version_id: String,
        /// Replacement file (sent multipart; required unless --data)
        #[arg(long, required_unless_present = "data", conflicts_with = "data")]
        file: Option<PathBuf>,
        /// Replace only this language variant (BCP-47 code from `policy-language settings`)
        #[arg(long, value_parser = policy_language)]
        language: Option<String>,
        /// JSON request body: inline JSON, @file, or - for stdin; --language, when given, overwrites its `language`
        #[arg(long)]
        data: Option<String>,
    },
}

#[derive(Args, Debug)]
pub struct PolicyVersionCreateArgs {
    /// Policy ID
    #[arg(required_unless_present = "example")]
    pub policy_id: Option<String>,
    /// Where the content comes from: UPLOADED needs --file, EXTERNAL needs --external-file-id
    #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
    pub source_type: Option<PolicySourceType>,
    /// Owner user ID
    #[arg(long, required_unless_present_any = ["data", "example"])]
    pub owner_id: Option<u64>,
    /// Substantive change: bumps the major version and always needs approval (true|false)
    #[arg(long, required_unless_present_any = ["data", "example"])]
    pub material_change: Option<bool>,
    /// Review/renewal date, YYYY-MM-DD, today or later
    #[arg(long, required_unless_present_any = ["data", "example"])]
    pub renewal_date: Option<String>,
    /// A non-material version needs approval before it publishes (true|false)
    #[arg(long)]
    pub requires_approval: Option<bool>,
    /// Existing external file ID (EXTERNAL source)
    #[arg(long)]
    pub external_file_id: Option<u64>,
    /// File to upload (UPLOADED source)
    #[arg(long, conflicts_with = "data")]
    pub file: Option<PathBuf>,
    /// Display name for the file (max 191 chars)
    #[arg(long)]
    pub file_name: Option<String>,
    /// Short description (max 30000 chars)
    #[arg(long)]
    pub description: Option<String>,
    /// Short summary of the changes (max 30000 chars)
    #[arg(long)]
    pub change_summary: Option<String>,
    /// Detailed explanation of the changes (max 768 chars)
    #[arg(long)]
    pub changes_explanation: Option<String>,
    /// Users must acknowledge the version once published (true|false)
    #[arg(long)]
    pub requires_acknowledgement: Option<bool>,
    /// JSON request body (no file part; EXTERNAL source): inline JSON, @file, or - for stdin;
    /// flags given with it overwrite its keys
    #[arg(long)]
    pub data: Option<String>,
    /// Print a JSON skeleton and exit (no API call)
    #[arg(long)]
    pub example: bool,
}

#[derive(Subcommand, Debug)]
pub enum PolicyLanguageAction {
    /// List the language variants of a policy version
    List {
        /// Policy ID
        policy_id: String,
        /// Policy version ID
        version_id: String,
        /// Only variants whose version has these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<PolicyVersionStatus>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// List the organization's configured policy languages
    Settings,
    /// List policy language versions across policies
    Versions {
        /// Only this policy version
        #[arg(long)]
        policy_version_id: Option<u64>,
        /// Only this policy
        #[arg(long)]
        policy_id: Option<u64>,
        /// Only variants whose version has these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<PolicyVersionStatus>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<PolicyLanguageVersionListExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one policy language version (JSON; the HTML representation is not curated)
    Get {
        /// Policy language version ID (the `id` from `list` or `versions`)
        id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<PolicyLanguageVersionExpand>,
    },
}
