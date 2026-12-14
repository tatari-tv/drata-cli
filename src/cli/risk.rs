//! clap types for `drata risk ...`: risks in a register, their search,
//! insights, documents and tickets.

use super::{ListArgs, RiskDocumentAction, RiskSort, RiskTicketAction};
use clap::{Args, Subcommand, ValueEnum};

/// A risk's treatment plan (spec `RiskTreatmentPlanEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskTreatmentPlan {
    Untreated,
    Accept,
    Transfer,
    Avoid,
    Mitigate,
}

/// A risk's status (spec `RiskStatusTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskStatus {
    Active,
    Archived,
    Closed,
}

/// Risk kind filter (spec `RiskVersionTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskKind {
    Internal,
    External,
}

/// Sub-collections a risk list, get or search can expand (spec
/// `RiskExpandV2Enum`, `RiskExpandEnum` and `RiskSearchExpandEnum`, the same
/// values).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum RiskExpand {
    Owners,
    Reviewers,
    Controls,
    Categories,
    Documents,
    Notes,
    Tickets,
    Tasks,
    CustomFields,
}

/// Sub-collections a risk library list or get can expand (spec
/// `RiskLibraryExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum RiskLibraryExpand {
    Controls,
    Categories,
}

/// How `risk library copy` picks items (spec `bulkActionType`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskLibraryCopyType {
    CopyByIds,
    CopyByGroups,
}

/// The risk groups `risk library copy` can copy (spec `riskGroups` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskLibraryGroup {
    WizardCore,
    AiDevelopment,
    AiUse,
    PhysicalSite,
    CloudEnvironment,
    UnsecureDevices,
    DeviceDelivery,
    SoftwareDevelopment,
    RegulatoryRequirements,
}

/// Sub-objects a risk note can expand (spec `owner`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum RiskNoteExpand {
    Owner,
}

/// Classifications `risk stats` can count (spec `classifications[]`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskClassification {
    GeneralRisk,
    Findings,
    Exceptions,
    Issues,
    Contracts,
    Regulations,
}

/// The score `risk posture` counts bands for (spec `scoreType`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskScoreType {
    Inherent,
    Residual,
}

/// How many months `risk posture` looks back (spec `months`: 2, 3, 6, 9 or 12).
#[derive(ValueEnum, Clone, Debug)]
pub enum RiskPostureMonths {
    #[value(name = "2")]
    Two,
    #[value(name = "3")]
    Three,
    #[value(name = "6")]
    Six,
    #[value(name = "9")]
    Nine,
    #[value(name = "12")]
    Twelve,
}

/// Who owns a risk category (spec `source`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskCategorySource {
    Drata,
    Custom,
}

/// Facets `risk search` can count (spec `RiskSearchFacetEnum`). `RiskRegisterId`
/// is valid only across all registers (`RiskSearchInRegisterFacetEnum` omits it).
#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
#[clap(rename_all = "camelCase")]
pub enum RiskSearchFacet {
    Status,
    TreatmentPlan,
    Type,
    Categories,
    Controls,
    OwnerEmails,
    ReviewerEmails,
    VendorNames,
    RiskRegisterId,
}

#[derive(Args, Debug)]
pub struct RiskSearchArgs {
    /// Search one risk register; omit to search every register
    #[arg(long)]
    pub register_id: Option<String>,
    /// Search only these risk registers (space-separated IDs); the one-register search takes --register-id instead
    #[arg(long = "risk-register-id", num_args = 1.., conflicts_with = "register_id")]
    pub risk_register_ids: Vec<u64>,
    /// Free-text query (max 191 chars)
    #[arg(long)]
    pub q: Option<String>,
    /// Statuses to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub status: Vec<RiskStatus>,
    /// Treatment plans to match (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
    pub treatment_plan: Vec<RiskTreatmentPlan>,
    /// Risk kinds to match (space-separated)
    #[arg(long = "type", num_args = 1.., value_enum, ignore_case = true)]
    pub kinds: Vec<RiskKind>,
    /// Minimum inherent score
    #[arg(long)]
    pub inherent_score_gte: Option<f64>,
    /// Maximum inherent score
    #[arg(long)]
    pub inherent_score_lte: Option<f64>,
    /// Minimum residual score
    #[arg(long)]
    pub residual_score_gte: Option<f64>,
    /// Maximum residual score
    #[arg(long)]
    pub residual_score_lte: Option<f64>,
    /// Category names to match (space-separated)
    #[arg(long = "category", num_args = 1..)]
    pub categories: Vec<String>,
    /// Control codes to match (space-separated)
    #[arg(long = "control", num_args = 1..)]
    pub controls: Vec<String>,
    /// Owner emails to match (space-separated)
    #[arg(long = "owner-email", num_args = 1..)]
    pub owner_emails: Vec<String>,
    /// Reviewer emails to match (space-separated)
    #[arg(long = "reviewer-email", num_args = 1..)]
    pub reviewer_emails: Vec<String>,
    /// Vendor names to match (space-separated)
    #[arg(long = "vendor-name", num_args = 1..)]
    pub vendor_names: Vec<String>,
    /// Only risks linked to a vendor
    #[arg(long)]
    pub vendor_linked: bool,
    /// Only risks whose anticipated completion date is on or after this ISO 8601 date-time
    #[arg(long)]
    pub anticipated_completion_date_gte: Option<String>,
    /// Only risks whose anticipated completion date is on or before this ISO 8601 date-time
    #[arg(long)]
    pub anticipated_completion_date_lte: Option<String>,
    /// Only risks completed on or after this ISO 8601 date-time
    #[arg(long)]
    pub completed_date_gte: Option<String>,
    /// Only risks completed on or before this ISO 8601 date-time
    #[arg(long)]
    pub completed_date_lte: Option<String>,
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
    pub expand: Vec<RiskExpand>,
    /// Count these facets: fetches one page and prints the whole
    /// {data, pagination, facets} envelope as JSON (space-separated)
    #[arg(long, num_args = 1.., value_enum, ignore_case = true, conflicts_with = "count")]
    pub facet: Vec<RiskSearchFacet>,
    #[command(flatten)]
    pub list: ListArgs<RiskSort>,
}

/// The body fields of a risk, shared by create and update. `customFields` (an
/// array of objects) has no flag: send it in `--data`.
#[derive(Args, Clone, Debug, Default)]
pub struct RiskBodyArgs {
    /// Risk title (required on create)
    #[arg(long)]
    pub title: Option<String>,
    /// Risk description (required on create)
    #[arg(long)]
    pub description: Option<String>,
    /// Treatment plan
    #[arg(long, value_enum, ignore_case = true)]
    pub treatment_plan: Option<RiskTreatmentPlan>,
    /// What is being done to treat the risk (not with treatment plan UNTREATED)
    #[arg(long)]
    pub treatment_details: Option<String>,
    /// Impact score (1-5 by default; the register's scale sets the maximum)
    #[arg(long)]
    pub impact: Option<f64>,
    /// Likelihood score (1-5 by default; the register's scale sets the maximum)
    #[arg(long)]
    pub likelihood: Option<f64>,
    /// Residual impact score after treatment
    #[arg(long)]
    pub residual_impact: Option<f64>,
    /// Residual likelihood score after treatment
    #[arg(long)]
    pub residual_likelihood: Option<f64>,
    /// Status
    #[arg(long, value_enum, ignore_case = true)]
    pub status: Option<RiskStatus>,
    /// Date the risk was identified (YYYY-MM-DD)
    #[arg(long, conflicts_with = "clear_identified_at")]
    pub identified_at: Option<String>,
    /// Clear the identified date (sends `identifiedAt: null`)
    #[arg(long)]
    pub clear_identified_at: bool,
    /// Target date to complete treatment (not with treatment plan UNTREATED)
    #[arg(long)]
    pub anticipated_completion_date: Option<String>,
    /// Date treatment was completed (not with treatment plan UNTREATED)
    #[arg(long)]
    pub completion_date: Option<String>,
    /// Category IDs, sent as `categories: [{"id": N}]` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub category_id: Vec<u64>,
    /// Owner user IDs, sent as `owners: [{"id": N}]` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub owner_id: Vec<u64>,
    /// Reviewer user IDs, sent as `reviewers: [{"id": N}]` (not with treatment plan UNTREATED)
    #[arg(long, num_args = 1..)]
    pub reviewer_id: Vec<u64>,
    /// Control IDs, sent as `controls: [{"id": N}]` (space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub control_id: Vec<u64>,
}

#[derive(Subcommand, Debug)]
pub enum RiskAction {
    /// List risks in a risk register
    List {
        /// Risk register ID
        register_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RiskExpand>,
        /// Only risks whose title contains this text (case-insensitive)
        #[arg(long)]
        title: Option<String>,
        /// Only risks with this status
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<RiskStatus>,
        /// Only risks with this treatment plan
        #[arg(long, value_enum, ignore_case = true)]
        treatment_plan: Option<RiskTreatmentPlan>,
        /// Only risks scoring at least this (impact x likelihood, 1-25)
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=25))]
        min_score: Option<u8>,
        /// Only risks scoring at most this (impact x likelihood, 1-25)
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=25))]
        max_score: Option<u8>,
        /// Only risks linked to this vendor ID
        #[arg(long)]
        vendor_id: Option<u64>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a single risk by ID
    Get {
        /// Risk register ID
        register_id: String,
        /// Risk ID (a number or a risk code such as RISK-001)
        risk_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RiskExpand>,
    },
    /// Create a risk in a register (`customFields` rides --data)
    Create {
        /// Risk register ID (required unless --example)
        #[arg(required_unless_present = "example")]
        register_id: Option<String>,
        #[command(flatten)]
        body: RiskBodyArgs,
        /// Vendor this risk relates to (makes it an external risk)
        #[arg(long)]
        vendor_id: Option<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a risk (`customFields` rides --data)
    Update {
        /// Risk register ID
        register_id: String,
        /// Risk ID (a number or a risk code such as RISK-001)
        risk_id: String,
        #[command(flatten)]
        body: RiskBodyArgs,
        /// Vendor this risk relates to (makes it an external risk)
        #[arg(long, conflicts_with = "clear_vendor")]
        vendor_id: Option<u64>,
        /// Detach the vendor, making the risk internal again (sends `vendorId: null`)
        #[arg(long)]
        clear_vendor: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Get a register's risk analytics: posture distribution, treatment overview, heatmap, category breakdown,
    /// scoring progress and historical trends
    Insights {
        /// Risk register ID
        register_id: String,
        /// Only risks owned by these user IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        owner_id: Vec<u64>,
        /// Only risks with these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<RiskStatus>,
    },
    /// Upload one or more documents to a risk (multipart)
    Upload {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
        /// Path(s) to the file(s) to upload (space-separated or repeated; at
        /// least one required). Sent as the spec's `files` multipart parts.
        #[arg(long = "file", num_args = 1..)]
        files: Vec<std::path::PathBuf>,
    },
    /// Delete a risk
    Remove {
        /// Risk register ID
        register_id: String,
        /// Risk ID
        risk_id: String,
    },
    /// Delete several risks from a register in one call: all or none, irreversible
    #[command(after_help = REMOVE_MANY_HELP)]
    RemoveMany {
        /// Risk register ID (required unless --example)
        #[arg(required_unless_present = "example")]
        register_id: Option<String>,
        /// Risks to delete, 1 to 300 (space-separated or repeated; a number or a code such as RISK-001)
        #[arg(long = "risk-id", num_args = 1.., required_unless_present_any = ["data", "example"])]
        risk_ids: Vec<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Count a register's risks and how many are assessed and scored
    Stats {
        /// Risk register ID
        register_id: String,
        /// Only these classifications (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        classification: Vec<RiskClassification>,
        /// Only risks linked to a vendor
        #[arg(long)]
        vendor_linked: bool,
    },
    /// Count a register's risks in each threshold band at the end of each month
    Posture {
        /// Risk register ID
        register_id: String,
        /// Only risks owned by these user IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        owner_id: Vec<u64>,
        /// Only risks with these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<RiskStatus>,
        /// Which score to band
        #[arg(long, value_enum, ignore_case = true)]
        score_type: Option<RiskScoreType>,
        /// Months to look back
        #[arg(long, value_enum)]
        months: Option<RiskPostureMonths>,
    },
    /// Get a short-lived signed URL for a CSV report of a register's risks
    Report {
        /// Risk register ID
        register_id: String,
        /// Only risks linked to a vendor
        #[arg(long)]
        vendor_linked: bool,
    },
    /// Notes on a risk
    Note {
        #[command(subcommand)]
        action: RiskNoteAction,
    },
    /// The risk library: browse items and copy them into a register
    Library {
        #[command(subcommand)]
        action: RiskLibraryAction,
    },
    /// Search risks across all registers, or within one with --register-id
    Search(RiskSearchArgs),
    /// Tickets linked to a risk
    Ticket {
        #[command(subcommand)]
        action: RiskTicketAction,
    },
    /// List, get and remove a risk's documents
    Document {
        #[command(subcommand)]
        action: RiskDocumentAction,
    },
}

const REMOVE_MANY_HELP: &str = "Irreversible: nothing is deleted unless every risk is in the register, and \
there is no undo. The server answers 204 with no body, and the call is atomic, not per item.";

const LIBRARY_COPY_HELP: &str = "Irreversible: copies library items into a register as new risks, and there is \
no op to undo it (delete each copy with `risk remove`). Every call copies again, so a retry after a lost \
response makes duplicates; read the register back with `risk list` first.\n\n\
COPY_BY_IDS needs --risk-id (library item IDs, see `risk library list`); COPY_BY_GROUPS needs --risk-group.";

const CATEGORY_REMOVE_MANY_HELP: &str = "Irreversible: nothing is deleted unless every category exists, and there \
is no undo. The server answers 204 with no body, and the call is atomic, not per item.";

#[derive(Subcommand, Debug)]
pub enum RiskNoteAction {
    /// List a risk's notes
    List {
        /// Risk register ID
        register_id: String,
        /// Risk ID (a number or a risk code such as RISK-001)
        risk_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RiskNoteExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Add a note to a risk
    Create {
        /// Risk register ID (required unless --example)
        #[arg(required_unless_present = "example")]
        register_id: Option<String>,
        /// Risk ID (required unless --example)
        #[arg(required_unless_present = "example")]
        risk_id: Option<String>,
        /// The note text (max 768 chars; required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        comment: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Get one risk note
    Get {
        /// Risk register ID
        register_id: String,
        /// Risk ID (a number or a risk code such as RISK-001)
        risk_id: String,
        /// Note ID
        note_id: String,
        /// Sub-objects to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RiskNoteExpand>,
    },
    /// Replace a risk note's text
    Update {
        /// Risk register ID (required unless --example)
        #[arg(required_unless_present = "example")]
        register_id: Option<String>,
        /// Risk ID (required unless --example)
        #[arg(required_unless_present = "example")]
        risk_id: Option<String>,
        /// Note ID (required unless --example)
        #[arg(required_unless_present = "example")]
        note_id: Option<String>,
        /// The note text (max 768 chars; required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        comment: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete a risk note
    Remove {
        /// Risk register ID
        register_id: String,
        /// Risk ID (a number or a risk code such as RISK-001)
        risk_id: String,
        /// Note ID
        note_id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum RiskLibraryAction {
    /// List the risk library items a register can copy
    List {
        /// Risk register ID
        register_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Only the library item with this risk ID
        #[arg(long)]
        risk_id: Option<String>,
        /// Only items whose title contains this text
        #[arg(long)]
        title: Option<String>,
        /// Only items whose description contains this text
        #[arg(long)]
        description: Option<String>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RiskLibraryExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get one risk library item
    Get {
        /// Risk register ID
        register_id: String,
        /// Risk library item ID (a number or a library risk ID)
        library_id: String,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RiskLibraryExpand>,
    },
    /// Copy risk library items into a register (irreversible)
    #[command(after_help = LIBRARY_COPY_HELP)]
    Copy {
        /// How to pick the items
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        bulk_action_type: Option<RiskLibraryCopyType>,
        /// Register to copy into
        #[arg(long, required_unless_present_any = ["data", "example"])]
        register_id: Option<u64>,
        /// Library item IDs to copy, for COPY_BY_IDS (space-separated or repeated)
        #[arg(long = "risk-id", num_args = 1..)]
        risk_ids: Vec<String>,
        /// Groups to copy, for COPY_BY_GROUPS (space-separated)
        #[arg(long = "risk-group", num_args = 1.., value_enum, ignore_case = true)]
        risk_groups: Vec<RiskLibraryGroup>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum RiskCategoryAction {
    /// List risk categories
    List {
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        /// Only categories from this source
        #[arg(long, value_enum, ignore_case = true)]
        source: Option<RiskCategorySource>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create a custom risk category
    Create {
        /// Category name (max 191 chars; required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        name: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete several risk categories in one call: all or none, irreversible
    #[command(after_help = CATEGORY_REMOVE_MANY_HELP)]
    RemoveMany {
        /// Categories to delete, 1 to 300 (space-separated or repeated)
        #[arg(long = "id", num_args = 1.., required_unless_present_any = ["data", "example"])]
        ids: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum RiskSettingsAction {
    /// Get the risk scoring settings: impact and likelihood levels, definitions and thresholds
    Get,
}
