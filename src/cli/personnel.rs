//! clap types for `drata personnel ...` (records, search, scoped groups) and
//! `drata group ...` (the account's personnel groups).

use super::{ListArgs, PersonnelSort, SortArgs};
use clap::{Args, Subcommand, ValueEnum};

#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EmploymentStatus {
    CurrentEmployee,
    FormerEmployee,
    CurrentContractor,
    FormerContractor,
    OutOfScope,
    Unknown,
    SpecialFormerEmployee,
    SpecialFormerContractor,
    FutureHire,
    ServiceAccount,
}

/// A personnel compliance check's status (spec `ComplianceCheckStatusPublicV2Enum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ComplianceCheckStatus {
    Pass,
    Fail,
    Misconfigured,
    Excluded,
    OutOfScope,
    NotAssessed,
}

/// A compliance status `personnel list` filters on (spec `ComplianceCheckStatusEnum`;
/// `personnel search` takes the wider `ComplianceCheckStatusPublicV2Enum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PersonnelComplianceStatus {
    Misconfigured,
    Pass,
    Fail,
    Excluded,
    NotAssessed,
}

/// Sub-collections a personnel read can expand (spec `PersonnelExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PersonnelExpand {
    CustomFields,
    ComplianceChecks,
    ReasonProvider,
    User,
}

/// Spec `PersonnelSyncStatusPublicV2Enum`.
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PersonnelSyncStatus {
    Synced,
    NotSynced,
}

/// Sub-collections `personnel search` can expand (spec `PersonnelSearchExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PersonnelSearchExpand {
    CustomFields,
    ComplianceChecks,
    ReasonProvider,
    User,
    Groups,
    IdpConnection,
    HrisConnection,
}

/// Facets `personnel search` can count (spec `PersonnelSearchFacetEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PersonnelSearchFacet {
    EmploymentStatus,
    ComplianceStatus,
    SyncStatus,
    GroupIds,
    AcceptedPoliciesStatus,
    BgCheckStatus,
    IdentityMfaStatus,
    SecurityTrainingStatus,
    HipaaTrainingStatus,
    AiAwarenessTrainingStatus,
    OffboardingStatus,
    AgentInstalledStatus,
    PasswordManagerStatus,
    DiskEncryptionStatus,
    AntivirusStatus,
    AutoUpdatesStatus,
    LockScreenStatus,
}

#[derive(Args, Debug)]
pub struct PersonnelSearchArgs {
    /// Search one workspace; omit to search across all workspaces
    #[arg(long)]
    pub workspace_id: Option<String>,
    /// Free-text query over name, email and job title (max 191 chars)
    #[arg(long)]
    pub q: Option<String>,
    /// First-name prefix (max 191 chars)
    #[arg(long)]
    pub first_name: Option<String>,
    /// Last-name prefix (max 191 chars)
    #[arg(long)]
    pub last_name: Option<String>,
    /// Employment statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub employment_status: Vec<EmploymentStatus>,
    /// Overall compliance statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub compliance_status: Vec<ComplianceCheckStatus>,
    /// Accepted-policies check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub accepted_policies_status: Vec<ComplianceCheckStatus>,
    /// Background-check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub bg_check_status: Vec<ComplianceCheckStatus>,
    /// Identity MFA check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub identity_mfa_status: Vec<ComplianceCheckStatus>,
    /// Security-training check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub security_training_status: Vec<ComplianceCheckStatus>,
    /// HIPAA-training check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub hipaa_training_status: Vec<ComplianceCheckStatus>,
    /// AI-awareness-training check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub ai_awareness_training_status: Vec<ComplianceCheckStatus>,
    /// Offboarding check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub offboarding_status: Vec<ComplianceCheckStatus>,
    /// Agent-installed check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub agent_installed_status: Vec<ComplianceCheckStatus>,
    /// Password-manager check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub password_manager_status: Vec<ComplianceCheckStatus>,
    /// Disk-encryption check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub disk_encryption_status: Vec<ComplianceCheckStatus>,
    /// Antivirus check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub antivirus_status: Vec<ComplianceCheckStatus>,
    /// Auto-updates check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub auto_updates_status: Vec<ComplianceCheckStatus>,
    /// Lock-screen check statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub lock_screen_status: Vec<ComplianceCheckStatus>,
    /// Group IDs to match, from `group list` (space-separated)
    #[arg(long, num_args = 1..)]
    pub group_id: Vec<u64>,
    /// Identity-connection sync status
    #[arg(long, value_enum, ignore_case = true)]
    pub sync_status: Option<PersonnelSyncStatus>,
    /// Identity-provider connection IDs to match (space-separated)
    #[arg(long, num_args = 1..)]
    pub idp_connection_id: Vec<u64>,
    /// HRIS connection IDs to match (space-separated)
    #[arg(long, num_args = 1..)]
    pub hris_connection_id: Vec<u64>,
    /// Custom field equality filters as `<id|name>=<value>` (space-separated; a numeric
    /// left side is a customFieldId, anything else a field name; AND-ed)
    #[arg(long, num_args = 1..)]
    pub custom_field: Vec<String>,
    /// Custom field range filters as `<id|name>=<gte>..<lte>` (space-separated; either bound
    /// may be empty, one is required; AND-ed)
    #[arg(long, num_args = 1..)]
    pub custom_range_field: Vec<String>,
    /// Sub-collections to expand (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub expand: Vec<PersonnelSearchExpand>,
    /// Count these facets: fetches one page and prints the whole
    /// {data, pagination, facets} envelope as JSON (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true, conflicts_with = "count")]
    pub facet: Vec<PersonnelSearchFacet>,
    #[command(flatten)]
    pub list: ListArgs<PersonnelSort>,
}

#[derive(Subcommand, Debug)]
pub enum PersonnelAction {
    /// List all personnel
    List {
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Only personnel with these employment statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        employment_status: Vec<EmploymentStatus>,
        /// Only personnel with these overall compliance statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        compliance_status: Vec<PersonnelComplianceStatus>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<PersonnelExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a personnel record by ID (or `email:<address>`)
    Get {
        /// Personnel ID, or `email:<address>`
        personnel_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<PersonnelExpand>,
    },
    /// Update a personnel record (custom fields go in --data `customFields`)
    Update {
        /// Personnel ID, or `email:<address>`
        personnel_id: String,
        /// Employment status (OUT_OF_SCOPE requires --not-human-reason)
        #[arg(long, value_enum, ignore_case = true)]
        employment_status: Option<EmploymentStatus>,
        /// Start date (ISO 8601)
        #[arg(long)]
        started_at: Option<String>,
        /// Separation date (ISO 8601)
        #[arg(long)]
        separated_at: Option<String>,
        /// Free text explaining why the person is OUT_OF_SCOPE (required with
        /// --employment-status OUT_OF_SCOPE)
        #[arg(long)]
        not_human_reason: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Search personnel (all pages as rows; --facet counts facets on one page)
    Search(Box<PersonnelSearchArgs>),
    /// A workspace's personnel scope: the personnel groups it covers (beta)
    Group {
        #[command(subcommand)]
        action: PersonnelGroupAction,
    },
    /// Reset personnel IdP/HRIS sync status; reset-sync-all is account-wide and irreversible
    #[command(after_help = RUN_ACTION_HELP)]
    RunAction {
        /// The action (required unless --data carries `action`)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<PersonnelActionKind>,
        /// Personnel IDs to reset (space-separated; required with reset-sync, refused with reset-sync-all)
        #[arg(long, num_args = 1..)]
        personnel_id: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print the request-body skeleton and exit
        #[arg(long)]
        example: bool,
    },
}

/// A personnel action (spec `PersonnelActionEnum`).
#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
#[clap(rename_all = "kebab-case")]
pub enum PersonnelActionKind {
    ResetSync,
    ResetSyncAll,
}

const RUN_ACTION_HELP: &str = "reset-sync resets the IdP/HRIS sync status of the personnel given with \
--personnel-id. reset-sync-all resets it for every personnel record in the account and takes no \
--personnel-id.\n\n\
Irreversible: reset-sync-all is account-wide, prints a preamble saying so (also under --yes) before the \
confirm, and there is no op to restore the previous sync status. The server answers the number of \
records it reset.";

const BACKGROUND_CHECK_CREATE_HELP: &str = "Irreversible: the record marks the user compliant for the \
Background Check requirement, and the API has no op to delete or edit it. Every call creates another \
record, so read the user's personnel record back (`personnel get --expand complianceChecks`) before \
retrying after a lost response.";

#[derive(Subcommand, Debug)]
pub enum BackgroundCheckAction {
    /// Record a manual background check for a user and mark them compliant (irreversible)
    #[command(after_help = BACKGROUND_CHECK_CREATE_HELP)]
    Create {
        /// The user ID the check is for (required unless --data carries `userId`)
        #[arg(long)]
        user_id: Option<u64>,
        /// URL of the background check document or report (max 768 chars)
        #[arg(long)]
        url: Option<String>,
        /// The date the check was completed (YYYY-MM-DD)
        #[arg(long)]
        filed_at: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print the request-body skeleton and exit
        #[arg(long)]
        example: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum PersonnelGroupAction {
    /// List the personnel groups in a workspace's scope (beta)
    List {
        /// Workspace ID
        workspace_id: String,
        #[command(flatten)]
        order: SortArgs,
    },
    /// Count the personnel the workspace's scoped groups reach, and the tenant total (beta)
    Counts {
        /// Workspace ID
        workspace_id: String,
    },
    /// Add one personnel group to a workspace's scope (beta)
    Add {
        /// Workspace ID
        workspace_id: String,
        /// Group ID from `group list` (required unless --data carries `groupId`)
        #[arg(required_unless_present = "data")]
        group_id: Option<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Replace a workspace's whole scope with exactly these groups; groups not listed are removed (beta)
    Replace {
        /// Workspace ID
        workspace_id: String,
        /// The groups the scope holds afterwards (space-separated)
        #[arg(long, num_args = 1.., required_unless_present_any = ["clear", "data"], conflicts_with = "clear")]
        group_id: Vec<u64>,
        /// Clear the scope entirely (sends an empty group list)
        #[arg(long)]
        clear: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Remove one personnel group from a workspace's scope (beta)
    Remove {
        /// Workspace ID
        workspace_id: String,
        /// Group ID from `personnel group list`
        group_id: u64,
    },
}

#[derive(Subcommand, Debug)]
pub enum GroupAction {
    /// List personnel groups, optionally filtered by a name substring
    List {
        /// Case-insensitive name substring (max 191 chars)
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        list: ListArgs,
    },
}
