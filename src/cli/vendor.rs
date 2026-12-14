//! Clap types for `drata vendor ...`, including the questionnaire and
//! security-review groups. Zero logic lives here.

use super::{ListArgs, RenewalScheduleType, VendorDocumentAction};
use clap::{Args, Subcommand, ValueEnum};

mod agent;
mod body;
mod deadline;
mod finding;
mod inherent;
mod reference;
mod search;
mod types;
pub use agent::*;
pub use body::*;
pub use deadline::review_deadline;
pub use finding::*;
pub use inherent::*;
pub use reference::*;
pub use search::*;
pub use types::*;

// ---------------------------------------------------------------------------
// Vendors
// ---------------------------------------------------------------------------

#[derive(Subcommand, Debug)]
pub enum VendorAction {
    /// List vendors (optional name patterns: exact -> starts-with -> contains)
    List {
        /// Zero or more name patterns
        patterns: Vec<String>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        filters: VendorListFilters,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a vendor by ID
    Get {
        id: String,
        /// Sub-collections to expand (space-separated, repeatable)
        #[arg(long, value_enum, num_args = 1..)]
        expand: Vec<VendorExpand>,
    },
    /// Create a vendor. `customFields` and `vendorRelationshipContact` ride --data
    Create {
        #[command(flatten)]
        body: VendorBodyArgs,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton of every body field and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update the given fields of a vendor; omitted fields keep their value. A
    /// --clear-* flag (or `null` in --data) clears a nullable field, `[]` in
    /// --data clears a list. `customFields` and `vendorRelationshipContact`
    /// ride --data
    Update {
        /// Vendor ID
        id: String,
        #[command(flatten)]
        body: VendorBodyArgs,
        /// Custom vendor type ID (honored only when custom vendor types are enabled)
        #[arg(long, conflicts_with = "clear_vendor_type_id")]
        vendor_type_id: Option<u64>,
        /// Clear the custom vendor type (sends `vendorTypeId: null`)
        #[arg(long)]
        clear_vendor_type_id: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Remove a vendor by ID
    Remove { id: String },
    /// Upload a document for a vendor (multipart)
    Upload {
        /// Vendor ID
        vendor_id: String,
        /// Path to the file to upload
        #[arg(long)]
        file: std::path::PathBuf,
        /// Vendor document type (optional)
        #[arg(long = "type", value_enum, ignore_case = true)]
        doc_type: Option<VendorDocumentType>,
        /// Associate with a security review by ID (optional)
        #[arg(long)]
        security_review_id: Option<u64>,
    },
    /// Search vendors (all pages as rows; --facet counts facets on one page)
    Search(VendorSearchArgs),
    /// Get a vendor's Trust Center overview
    TrustOverview {
        /// Vendor ID
        vendor_id: String,
    },
    /// Count vendors by the given scopes, such as status, risk or type
    Stats {
        /// Scopes to count (space-separated; at least one)
        #[arg(long, value_enum, num_args = 1.., required = true)]
        expand: Vec<VendorStatsExpand>,
        /// Count archived vendors too (default: excluded)
        #[arg(long)]
        include_archived: bool,
    },
    /// Set, classify and read a vendor's inherent risk (beta)
    InherentRisk {
        #[command(subcommand)]
        action: VendorInherentRiskAction,
    },
    /// Manage a vendor's questionnaires
    Questionnaire {
        #[command(subcommand)]
        action: VendorQuestionnaireAction,
    },
    /// Manage a vendor's security reviews
    SecurityReview {
        #[command(subcommand)]
        action: VendorSecurityReviewAction,
    },
    /// List and get a vendor's documents
    Document {
        #[command(subcommand)]
        action: VendorDocumentAction,
    },
}

/// The `GET /vendors` filters. The spec declares `status`, `category` and
/// `type` twice: as an array (`statuses[]`, `categories[]`, `types[]`, which
/// `--status`, `--category` and `--type` send) and as one scalar value (the
/// `--single-*` flags).
#[derive(Args, Clone, Debug, Default)]
pub struct VendorListFilters {
    /// Sub-collections to expand (space-separated, repeatable)
    #[arg(long, value_enum, num_args = 1..)]
    pub expand: Vec<VendorExpand>,
    /// Filter by vendor status (space-separated; spec param `statuses[]`)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub status: Vec<VendorListStatus>,
    /// Filter by one vendor status (spec param `status`)
    #[arg(long, value_enum, ignore_case = true)]
    pub single_status: Option<VendorStatus>,
    /// Filter by category (space-separated; spec param `categories[]`)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub category: Vec<VendorCategory>,
    /// Filter by one category (spec param `category`)
    #[arg(long, value_enum, ignore_case = true)]
    pub single_category: Option<VendorCategory>,
    /// Filter by vendor type (space-separated; spec param `types[]`)
    #[arg(long = "type", value_enum, ignore_case = true, num_args = 1..)]
    pub vendor_type: Vec<VendorType>,
    /// Filter by one vendor type (spec param `type`)
    #[arg(long, value_enum, ignore_case = true)]
    pub single_type: Option<VendorType>,
    /// Filter by risk level
    #[arg(long, value_enum, ignore_case = true)]
    pub risk: Option<VendorRisk>,
    /// Filter by impact level
    #[arg(long, value_enum, ignore_case = true)]
    pub impact_level: Option<ImpactLevel>,
    /// Filter by renewal date (YYYY-MM-DD)
    #[arg(long)]
    pub renewal_date: Option<String>,
    /// Filter by renewal schedule
    #[arg(long, value_enum, ignore_case = true)]
    pub renewal_schedule_type: Option<RenewalScheduleType>,
    /// Filter by custom vendor type ID (space-separated; spec param `vendorTypeIds[]`)
    #[arg(long, num_args = 1..)]
    pub vendor_type_id: Vec<u64>,
    /// Filter by vendor user ID (space-separated; spec param `vendorUserIds[]`)
    #[arg(long, num_args = 1..)]
    pub vendor_user_id: Vec<u64>,
    /// Filter on whether the vendor is a subprocessor (true or false)
    #[arg(long)]
    pub sub_processor: Option<bool>,
    /// Filter on whether the vendor needs action (true or false)
    #[arg(long)]
    pub action_required: Option<bool>,
    /// Filter by next review deadline status (space-separated; spec param
    /// `nextReviewDeadlineStatus[]`)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub review_deadline_status: Vec<ReviewDeadlineStatus>,
}

/// Sub-collections `vendor list` and `vendor get` can expand (spec `expand[]`
/// items on `GET /vendors` and `GET /vendors/{vendorId}`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum VendorExpand {
    CustomFields,
    Documents,
    Integrations,
    LastQuestionnaire,
    LatestSecurityReviews,
    Reviews,
    VendorUser,
    VendorRelationshipContact,
    DataAccessedOrProcessed,
    ScheduleConfiguration,
    CustomVendorType,
    InherentRiskLevel,
    ResidualRiskLevel,
}

/// Sub-collections a vendor's security review read can expand (spec
/// `expand[]` items on `GET /vendors/{vendorId}/security-reviews` and its
/// single-review op).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum SecurityReviewExpand {
    User,
    RequesterUser,
}

/// Vendor status filter for `vendor list --status` (spec `statuses[]`
/// items): `VendorStatus` plus `CURRENT`.
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VendorListStatus {
    Prospective,
    Active,
    Archived,
    Approved,
    Rejected,
    Flagged,
    OnHold,
    Offboarded,
    UnderReview,
    None,
    Current,
}

/// Vendor category filter for `vendor list` (spec `categories[]` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VendorCategory {
    Engineering,
    Product,
    Marketing,
    Cs,
    Sales,
    Finance,
    Hr,
    Administrative,
    Security,
    Legal,
    InformationTechnology,
    None,
}

/// Vendor type filter for `vendor list` (spec `types[]` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VendorType {
    Vendor,
    Supplier,
    Contractor,
    Partner,
    Other,
    None,
}

/// Next-review-deadline filter for `vendor list` (spec
/// `nextReviewDeadlineStatus[]` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewDeadlineStatus {
    NoRenewal,
    DueSoon,
    Overdue,
}

#[derive(Subcommand, Debug)]
pub enum VendorQuestionnaireAction {
    /// List questionnaires sent to a vendor
    List {
        /// Vendor ID
        vendor_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a single questionnaire by ID
    Get {
        /// Vendor ID
        vendor_id: String,
        /// Questionnaire ID
        questionnaire_id: String,
    },
    /// List the questions of a vendor's questionnaire, with the vendor's answers
    Questions {
        /// Vendor ID
        vendor_id: String,
        /// Questionnaire ID
        questionnaire_id: String,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Send a questionnaire to a vendor
    Send {
        /// Vendor ID
        vendor_id: String,
        /// Recipient email (required unless --data)
        #[arg(long, required_unless_present = "data")]
        email: Option<String>,
        /// Questionnaire template ID (required unless --data)
        #[arg(long, required_unless_present = "data")]
        questionnaire_id: Option<u64>,
        /// Security review ID this questionnaire belongs to (required unless --data)
        #[arg(long, required_unless_present = "data")]
        security_review_id: Option<u64>,
        /// Email body sent to the recipient (required unless --data)
        #[arg(long, required_unless_present = "data")]
        email_content: Option<String>,
        /// Optional email subject
        #[arg(long)]
        email_subject: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
}

/// Status filter / create field for security reviews.
/// Serializes to SCREAMING_SNAKE_CASE per the Drata spec
/// (`VendorSecurityReviewStatusEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SecurityReviewStatus {
    NotYetStarted,
    InProgress,
    Completed,
    NotRequired,
}

/// Type filter / create field for security reviews.
/// Serializes to SCREAMING_SNAKE_CASE per the Drata spec
/// (`VendorSecurityReviewTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SecurityReviewType {
    Security,
    SocReport,
    UploadReport,
}

/// Action for `vendor security-review run-action`.
/// Serializes to lowercase per the Drata spec
/// (`SecurityReviewActionEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "lowercase")]
pub enum SecurityReviewAction {
    Finalize,
    Reopen,
}

/// Decision filter for `vendor security-review list`.
/// Serializes to SCREAMING_SNAKE_CASE per the Drata spec
/// (`VendorSecurityReviewDecisionEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SecurityReviewDecision {
    Pending,
    Approved,
    ApprovedWithConditions,
    Rejected,
}

/// Vendor document type: `vendor upload --type`, `vendor security-review
/// create-with-file --document-type` and the agent's document upload. The
/// spec's 8-value enum on each of those bodies.
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VendorDocumentType {
    ComplianceReport,
    ComplianceReportReview,
    BridgeLetter,
    UploadedComplianceReportReview,
    QuestionnaireAttachment,
    SocDocument,
    QuestionnaireReport,
    TrustCenterPage,
}

#[derive(Subcommand, Clone, Debug)]
pub enum VendorSecurityReviewAction {
    /// List security reviews for a vendor
    List {
        /// Vendor ID
        vendor_id: String,
        /// Filter by status (space-separated, repeatable; spec param `status[]`)
        #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
        status: Vec<SecurityReviewStatus>,
        /// Filter by type (space-separated, repeatable; spec param `type[]`)
        #[arg(long = "type", value_enum, ignore_case = true, num_args = 1..)]
        review_type: Vec<SecurityReviewType>,
        /// Filter by decision (space-separated, repeatable; spec param `decision[]`)
        #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
        decision: Vec<SecurityReviewDecision>,
        /// Only reviews created on or after this date (YYYY-MM-DD; spec param `createdAtFrom`)
        #[arg(long)]
        created_from: Option<String>,
        /// Only reviews created on or before this date (YYYY-MM-DD; spec param `createdAtTo`)
        #[arg(long)]
        created_to: Option<String>,
        /// Only reviews updated on or after this date (YYYY-MM-DD; spec param `updatedAtFrom`)
        #[arg(long)]
        updated_from: Option<String>,
        /// Only reviews updated on or before this date (YYYY-MM-DD; spec param `updatedAtTo`)
        #[arg(long)]
        updated_to: Option<String>,
        /// Sub-collections to expand (space-separated, repeatable)
        #[arg(long, value_enum, num_args = 1..)]
        expand: Vec<SecurityReviewExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create a security review for a vendor
    Create {
        /// Vendor ID
        #[arg(required_unless_present = "example")]
        vendor_id: Option<String>,
        /// Review deadline: YYYY-MM-DD (sent as midnight UTC,
        /// YYYY-MM-DDT00:00:00.000Z) or an RFC 3339 date-time; anything else
        /// is refused. Required unless --data/--example.
        #[arg(long, value_parser = review_deadline)]
        review_deadline_at: Option<String>,
        /// Review status. Required unless --data/--example.
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<SecurityReviewStatus>,
        /// Review type. Required unless --data/--example.
        #[arg(long = "type", value_enum, ignore_case = true)]
        review_type: Option<SecurityReviewType>,
        /// Optional title
        #[arg(long, conflicts_with = "clear_title")]
        title: Option<String>,
        /// Send `title: null`
        #[arg(long)]
        clear_title: bool,
        /// Optional note
        #[arg(long, conflicts_with = "clear_note")]
        note: Option<String>,
        /// Send `note: null`
        #[arg(long)]
        clear_note: bool,
        /// Requested-at timestamp (ISO 8601)
        #[arg(long)]
        requested_at: Option<String>,
        /// Requester user ID
        #[arg(long, conflicts_with = "clear_requester_user_id")]
        requester_user_id: Option<u64>,
        /// Send `requesterUserId: null`
        #[arg(long)]
        clear_requester_user_id: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Get a single security review by ID (beta)
    Get {
        /// Vendor ID
        vendor_id: String,
        /// Security review ID
        security_review_id: u64,
        /// Sub-collections to expand (space-separated, repeatable)
        #[arg(long, value_enum, num_args = 1..)]
        expand: Vec<SecurityReviewExpand>,
    },
    /// Update a security review (title, soc-form, updated-at) (beta)
    Update {
        /// Vendor ID
        #[arg(required_unless_present = "example")]
        vendor_id: Option<String>,
        /// Security review ID
        #[arg(required_unless_present = "example")]
        security_review_id: Option<u64>,
        /// New title
        #[arg(long)]
        title: Option<String>,
        /// SOC form as a JSON object (per spec `SocReviewFormSaveRequestPublicV2Dto`)
        #[arg(long, conflicts_with = "clear_soc_form")]
        soc_form: Option<String>,
        /// Clear the SOC form (sends `socForm: null`)
        #[arg(long)]
        clear_soc_form: bool,
        /// Override the last-updated timestamp (ISO 8601 date-time); the only
        /// field the spec allows on a completed review
        #[arg(long)]
        updated_at: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// List available actions for a security review (beta)
    Actions {
        /// Vendor ID
        vendor_id: String,
        /// Security review ID
        security_review_id: u64,
    },
    /// Run a lifecycle action (finalize or reopen) on a security review (beta)
    RunAction {
        /// Vendor ID
        vendor_id: String,
        /// Security review ID
        security_review_id: u64,
        /// Action to run (required unless --data carries `action`)
        #[arg(long, value_enum, ignore_case = true, required_unless_present = "data")]
        action: Option<SecurityReviewAction>,
        /// Finalization decision (finalize only; the server defaults to APPROVED)
        #[arg(long, value_enum, ignore_case = true)]
        decision: Option<SecurityReviewDecision>,
        /// Reviewer note captured with the finalization (finalize only)
        #[arg(long)]
        note: Option<String>,
        /// Reset the decision to PENDING as part of the reopen (reopen only)
        #[arg(long)]
        reset_decision: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// List security questionnaires attached to a security review (beta)
    Questionnaires {
        /// Vendor ID
        vendor_id: String,
        /// Security review ID
        security_review_id: u64,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create a security review with an attached file. Sent as multipart; on
    /// a 415 it is re-sent once as JSON with `file` base64-encoded. Without
    /// --file, --data must carry `file` (base64) and the body goes as JSON
    CreateWithFile {
        /// Vendor ID
        vendor_id: String,
        /// Path to the file to upload (required unless --data carries `file`)
        #[arg(long)]
        file: Option<std::path::PathBuf>,
        /// Review title (required unless --data)
        #[arg(long)]
        title: Option<String>,
        /// Review deadline: YYYY-MM-DD (sent as midnight UTC,
        /// YYYY-MM-DDT00:00:00.000Z) or an RFC 3339 date-time; anything else
        /// is refused. Required unless --data.
        #[arg(long, value_parser = review_deadline)]
        review_deadline_at: Option<String>,
        /// Review status (required unless --data)
        #[arg(long, value_enum, ignore_case = true)]
        status: Option<SecurityReviewStatus>,
        /// Review type (required unless --data)
        #[arg(long = "type", value_enum, ignore_case = true)]
        review_type: Option<SecurityReviewType>,
        /// Document type of the uploaded file (required unless --data)
        #[arg(long, value_enum, ignore_case = true)]
        document_type: Option<VendorDocumentType>,
        /// Optional note
        #[arg(long)]
        note: Option<String>,
        /// Requested-at timestamp (ISO 8601)
        #[arg(long)]
        requested_at: Option<String>,
        /// Requester user ID
        #[arg(long)]
        requester_user_id: Option<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Upload one or more completed questionnaire files for a vendor (multipart)
    UploadQuestionnaire {
        /// Vendor ID
        vendor_id: String,
        /// Path(s) to questionnaire file(s) (space-separated, repeatable)
        #[arg(long, num_args = 1.., required = true)]
        file: Vec<std::path::PathBuf>,
    },
    /// Manage a security review's internal notes (beta)
    Note {
        #[command(subcommand)]
        action: SecurityReviewNoteAction,
    },
    /// Manage a security review's observations (beta)
    Observation {
        #[command(subcommand)]
        action: SecurityReviewObservationAction,
    },
    /// Read a security review's criteria assessments (beta)
    Assessment {
        #[command(subcommand)]
        action: SecurityReviewAssessmentAction,
    },
    /// Upload one or more completed questionnaire files to a security review (multipart)
    UploadQuestionnaireToReview {
        /// Vendor ID
        vendor_id: String,
        /// Security review ID
        security_review_id: u64,
        /// Path(s) to questionnaire file(s) (space-separated, repeatable)
        #[arg(long, num_args = 1.., required = true)]
        file: Vec<std::path::PathBuf>,
    },
    /// The agent review workflow verbs (beta), flattened into this group
    #[command(flatten)]
    Agent(SecurityReviewAgentAction),
}
