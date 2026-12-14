//! clap types for `drata audit ...`: audits, their personnel and request
//! owners, and under `audit request` the requests themselves, their controls,
//! evidence and evidence analysis, and the beta DCF suggestions.

use super::{CreatedAtSort, SortArgs};
use clap::{Args, Subcommand, ValueEnum};

/// Confidence levels a suggestion carries and a list or accept can narrow to
/// (spec `ConfidenceLevelEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DcfConfidenceLevel {
    High,
    Medium,
    Low,
}

/// Decision statuses a suggestion list can filter on (spec
/// `AuditRequestDcfSuggestionStatusFilterEnum`; rejected suggestions are never listed).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DcfSuggestionStatus {
    Pending,
    Accepted,
}

/// Decisions on one suggestion (spec `AuditRequestDcfSuggestionActionEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DcfSuggestionDecision {
    Accept,
    Reject,
}

/// Sub-collections `audit list` can expand (spec `AuditListExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum AuditListExpand {
    Auditors,
    InternalAuditors,
}

/// Sub-collections `audit get` can expand (spec `AuditExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum AuditExpand {
    Auditors,
    InternalAuditors,
    Controls,
    DcfSuggestionsSummary,
}

/// The framework an audit covers (spec `AuditorFrameworkTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
pub enum AuditFrameworkType {
    #[value(name = "SOC_2_TYPE_1")]
    Soc2Type1,
    #[value(name = "SOC_2_TYPE_2")]
    Soc2Type2,
    #[value(name = "ISO_27001")]
    Iso27001,
    #[value(name = "HIPAA")]
    Hipaa,
    #[value(name = "PCI")]
    Pci,
    #[value(name = "GDPR")]
    Gdpr,
    #[value(name = "SCF")]
    Scf,
    #[value(name = "NIST80053")]
    Nist80053,
    #[value(name = "NISTCSF")]
    Nistcsf,
    #[value(name = "CMMC")]
    Cmmc,
    #[value(name = "NIST800171")]
    Nist800171,
    #[value(name = "MSSSPA")]
    Mssspa,
    #[value(name = "FFIEC")]
    Ffiec,
    #[value(name = "CCPA")]
    Ccpa,
    #[value(name = "ISO_27701")]
    Iso27701,
    #[value(name = "COBIT")]
    Cobit,
    #[value(name = "SOX_ITGC")]
    SoxItgc,
    #[value(name = "ISO_27001_2022")]
    Iso270012022,
    #[value(name = "CCM")]
    Ccm,
    #[value(name = "CYBER_ESSENTIALS")]
    CyberEssentials,
    #[value(name = "ISO_27017_2015")]
    Iso270172015,
    #[value(name = "ISO_27018_2019")]
    Iso270182019,
    #[value(name = "NISTAI")]
    Nistai,
    #[value(name = "PCI4")]
    Pci4,
    #[value(name = "FEDRAMP")]
    Fedramp,
    #[value(name = "NISTCSF2")]
    Nistcsf2,
    #[value(name = "NIS2")]
    Nis2,
    #[value(name = "DORA")]
    Dora,
    #[value(name = "ISO_42001_2023")]
    Iso420012023,
    #[value(name = "DRATA_ESSENTIALS")]
    DrataEssentials,
    #[value(name = "NIST800171R3")]
    Nist800171r3,
    #[value(name = "CIS8")]
    Cis8,
    #[value(name = "CYBER_ESSENTIALS_32")]
    CyberEssentials32,
    #[value(name = "FEDRAMP20X")]
    Fedramp20x,
    #[value(name = "HITRUST")]
    Hitrust,
    #[value(name = "MSSSPA11")]
    Mssspa11,
    #[value(name = "ESSENTIAL_EIGHT")]
    EssentialEight,
    #[value(name = "NYDFS")]
    Nydfs,
    #[value(name = "TISAX")]
    Tisax,
    #[value(name = "ISO_27018_2025")]
    Iso270182025,
    #[value(name = "CCPA2026")]
    Ccpa2026,
    #[value(name = "ISO_27701_2025")]
    Iso277012025,
    #[value(name = "CPS230")]
    Cps230,
    #[value(name = "CYFUN")]
    Cyfun,
    #[value(name = "AIUC_1")]
    Aiuc1,
    #[value(name = "EU_CRA")]
    EuCra,
    #[value(name = "AIUC_1_26Q3")]
    Aiuc126q3,
    #[value(name = "AIUC_1_26Q4")]
    Aiuc126q4,
    #[value(name = "ISO_27017_2026")]
    Iso270172026,
    #[value(name = "CUSTOM")]
    Custom,
}

/// The type of an audit (spec `AuditTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuditType {
    FullAudit,
    DownloadOnlyAudit,
}

/// Which personnel an auditor samples (spec `AuditPersonnelTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuditPersonnelType {
    HiredWithinDateRange,
    FiredWithinDateRange,
    CurrentWithinDateRange,
}

/// Sub-collections `audit personnel` can expand (spec `AuditPersonnelExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum AuditPersonnelExpand {
    User,
}

/// Audit request statuses a list can filter on (spec `CustomerRequestStatus`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuditRequestStatus {
    Outstanding,
    InReview,
    Accepted,
    ChangesRequested,
}

/// Sub-collections `audit request list` can expand (spec `AuditRequestListExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum AuditRequestListExpand {
    Owners,
    Messages,
    DcfSuggestionsSummary,
    EvidenceAnalysisSummary,
}

/// Sub-collections `audit request get` can expand (spec `AuditRequestExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum AuditRequestExpand {
    Owners,
    Messages,
    Controls,
    DcfSuggestionsSummary,
    EvidenceAnalysisSummary,
}

/// Evidence sources `audit request evidence` can filter on (spec
/// `AuditRequestEvidenceTypeEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuditRequestEvidenceType {
    Assets,
    BoardOfDirectors,
    CompanyInfo,
    Control,
    EvidenceLibrary,
    MiscellaneousEvidence,
    Personnel,
    Policies,
    TestEvidence,
    Vendors,
    TermsOfServiceUrl,
    PrivacyPolicyUrl,
    EmploymentAgreements,
    JobDescription,
    PolicyAcknowledgement,
}

/// Sub-collections `audit request evidence` can expand (spec
/// `AuditRequestEvidenceExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum AuditRequestEvidenceExpand {
    Controls,
}

/// Decisions on an evidence analysis (spec `AuditRequestEvidenceAnalysisActionEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceAnalysisDecision {
    AcceptAsIs,
}

/// An audit, addressed by workspace and audit id.
#[derive(Args, Clone, Debug)]
pub struct AuditRef {
    /// Workspace ID
    pub workspace_id: String,
    /// Audit ID
    pub audit_id: String,
}

/// The same ids, optional in clap only so `--example` runs without them.
#[derive(Args, Clone, Debug)]
pub struct ExampleAuditRef {
    /// Workspace ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub workspace_id: Option<String>,
    /// Audit ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub audit_id: Option<String>,
}

/// One audit request within an audit.
#[derive(Args, Clone, Debug)]
pub struct AuditRequestRef {
    /// Workspace ID
    pub workspace_id: String,
    /// Audit ID
    pub audit_id: String,
    /// Audit request ID
    pub request_id: u64,
}

/// The same ids, optional in clap only so `--example` runs without them.
#[derive(Args, Clone, Debug)]
pub struct ExampleAuditRequestRef {
    /// Workspace ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub workspace_id: Option<String>,
    /// Audit ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub audit_id: Option<String>,
    /// Audit request ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub request_id: Option<u64>,
}

/// One DCF suggestion on an audit request.
#[derive(Args, Clone, Debug)]
pub struct DcfSuggestionRef {
    /// Workspace ID
    pub workspace_id: String,
    /// Audit ID
    pub audit_id: String,
    /// Audit request ID
    pub request_id: u64,
    /// DCF suggestion ID
    pub suggestion_id: u64,
}

/// The same ids, optional in clap only so `--example` runs without them.
#[derive(Args, Clone, Debug)]
pub struct ExampleDcfSuggestionRef {
    /// Workspace ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub workspace_id: Option<String>,
    /// Audit ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub audit_id: Option<String>,
    /// Audit request ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub request_id: Option<u64>,
    /// DCF suggestion ID (required unless --example)
    #[arg(required_unless_present = "example")]
    pub suggestion_id: Option<u64>,
}

/// `audit create --help`: the create cannot be undone, and what a retry does.
pub const AUDIT_CREATE_HELP: &str = "\
This cannot be undone: the API has no op that deletes an audit. The audit
starts as Preparing; evidence sampling is not set here.

Retrying a create without --connection-id creates another audit. Retrying with
the same --connection-id and --external-engagement-id returns the audit already
linked (409 if it is in another workspace). Only Fieldguide connections are
supported, and each of those two flags requires the other. --custom-framework-id
is required when --framework-type is CUSTOM. The pre-audit package `config`
object goes through --data (see --example).";

/// `audit request evaluate-evidence --help`: the per-request result rule.
pub const EVALUATE_EVIDENCE_HELP: &str = "\
Answers 202 with one row per request: STARTED, SKIPPED (an evaluation is already
running, or a person accepted the evidence as-is and --replace-accepted-results
was not given) or FAILED (could not start; see `error`). Every row prints; the
command exits 1 if any row is FAILED. SKIPPED is not a failure. The evaluation
is not waited on: follow it with `audit request evidence-analysis`, or
`audit request list --expand evidenceAnalysisSummary`.";

#[derive(Subcommand, Debug)]
pub enum AuditAction {
    /// List audits in a workspace
    List {
        /// Workspace ID
        workspace_id: String,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long)]
        all: bool,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<AuditListExpand>,
        #[command(flatten)]
        order: SortArgs,
    },
    /// Get an audit by ID
    Get {
        /// Workspace ID
        workspace_id: String,
        /// Audit ID
        audit_id: String,
        /// Sub-collections to expand (space-separated, e.g. dcfSuggestionsSummary)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<AuditExpand>,
    },
    /// Create an audit in a workspace; it cannot be undone (no delete op)
    #[command(after_help = AUDIT_CREATE_HELP)]
    Create {
        /// Workspace ID (required unless --example)
        #[arg(required_unless_present = "example")]
        workspace_id: Option<String>,
        /// The framework the audit covers (required unless --data/--example)
        #[arg(long, value_enum, ignore_case = true)]
        framework_type: Option<AuditFrameworkType>,
        /// Start of the audit period, YYYY-MM-DD (required unless --data/--example)
        #[arg(long)]
        start_date: Option<String>,
        /// End of the audit period, YYYY-MM-DD (required unless --data/--example)
        #[arg(long)]
        end_date: Option<String>,
        /// Audit type (server default FULL_AUDIT)
        #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_audit_type")]
        audit_type: Option<AuditType>,
        /// Send `auditType: null` (the server default)
        #[arg(long)]
        clear_audit_type: bool,
        /// The organization runs the audit itself (server default: an external auditor)
        #[arg(long)]
        is_internal_audit: bool,
        /// Custom framework UUID; required when --framework-type is CUSTOM
        #[arg(long, conflicts_with = "clear_custom_framework_id")]
        custom_framework_id: Option<String>,
        /// Send `customFrameworkId: null`
        #[arg(long)]
        clear_custom_framework_id: bool,
        /// Fieldguide connection to link; requires --external-engagement-id
        #[arg(long, conflicts_with = "clear_connection_id")]
        connection_id: Option<u64>,
        /// Send `connectionId: null`
        #[arg(long)]
        clear_connection_id: bool,
        /// Fieldguide engagement UUID to link; requires --connection-id
        #[arg(long, conflicts_with = "clear_external_engagement_id")]
        external_engagement_id: Option<String>,
        /// Send `externalEngagementId: null`
        #[arg(long)]
        clear_external_engagement_id: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// List the personnel an auditor can sample for an audit
    Personnel {
        #[command(flatten)]
        audit: AuditRef,
        /// Which personnel to list
        #[arg(long = "type", value_enum, ignore_case = true)]
        personnel_type: AuditPersonnelType,
        /// Only personnel whose name matches
        #[arg(long)]
        name: Option<String>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<AuditPersonnelExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        order: SortArgs,
    },
    /// List the users who can own the audit's requests
    RequestOwners {
        #[command(flatten)]
        audit: AuditRef,
        /// Only users whose name matches
        #[arg(long)]
        name: Option<String>,
        /// Leave these user IDs out (space-separated)
        #[arg(long = "exclude-user-id", num_args = 1..)]
        exclude_user_ids: Vec<u64>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        order: SortArgs,
    },
    /// Audit requests
    Request {
        #[command(subcommand)]
        action: AuditRequestAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum AuditRequestAction {
    /// List the requests of an audit
    List {
        #[command(flatten)]
        audit: AuditRef,
        /// Only requests with these statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<AuditRequestStatus>,
        /// Only requests owned by these user IDs (space-separated)
        #[arg(long = "user-id", num_args = 1..)]
        user_ids: Vec<u64>,
        /// Sub-collections to expand (space-separated, e.g. evidenceAnalysisSummary)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<AuditRequestListExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        order: SortArgs,
    },
    /// Get one audit request
    Get {
        #[command(flatten)]
        request: AuditRequestRef,
        /// Sub-collections to expand (space-separated, e.g. evidenceAnalysisSummary)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<AuditRequestExpand>,
    },
    /// List the controls mapped to an audit request
    Controls {
        #[command(flatten)]
        request: AuditRequestRef,
        /// Only controls whose name matches
        #[arg(long)]
        name: Option<String>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        order: SortArgs,
    },
    /// Map controls to an audit request; ineligible ids come back under `skipped` (beta)
    MapControls {
        #[command(flatten)]
        target: ExampleAuditRequestRef,
        /// Control IDs to map, 1 to 100 (space-separated)
        #[arg(long = "control-id", num_args = 1.., required_unless_present_any = ["data", "example"])]
        control_ids: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Unmap controls from an audit request; ids not mapped come back under `skipped` (beta)
    UnmapControls {
        #[command(flatten)]
        target: ExampleAuditRequestRef,
        /// Control IDs to unmap, 1 to 100 (space-separated)
        #[arg(long = "control-id", num_args = 1.., required_unless_present_any = ["data", "example"])]
        control_ids: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// List the evidence collected for an audit request
    Evidence {
        #[command(flatten)]
        request: AuditRequestRef,
        /// Only evidence whose name matches (at most 191 characters)
        #[arg(long)]
        name: Option<String>,
        /// Only evidence from these sources (space-separated)
        #[arg(long = "type", num_args = 1.., value_enum, ignore_case = true)]
        types: Vec<AuditRequestEvidenceType>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<AuditRequestEvidenceExpand>,
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        order: SortArgs<CreatedAtSort>,
    },
    /// Start AI evidence evaluation on audit requests; a FAILED row exits 1 (beta)
    #[command(after_help = EVALUATE_EVIDENCE_HELP)]
    EvaluateEvidence {
        #[command(flatten)]
        audit: ExampleAuditRef,
        /// Audit request IDs to evaluate, 1 to 5 (space-separated)
        #[arg(long = "request-id", num_args = 1.., required_unless_present_any = ["data", "example"])]
        request_ids: Vec<u64>,
        /// Also re-evaluate requests whose evidence a person accepted as-is
        #[arg(long)]
        replace_accepted_results: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Get the AI evaluation of an audit request's evidence (beta)
    EvidenceAnalysis(AuditRequestRef),
    /// Override the AI verdict on an audit request's evidence (beta)
    DecideEvidenceAnalysis {
        #[command(flatten)]
        target: ExampleAuditRequestRef,
        /// Decision to make; ACCEPT_AS_IS raises the verdict to SATISFIED (required unless --data/--example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<EvidenceAnalysisDecision>,
        /// Why the evidence is accepted as-is
        #[arg(long, conflicts_with = "clear_reason")]
        reason: Option<String>,
        /// Send `reason: null`
        #[arg(long)]
        clear_reason: bool,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// AI-suggested controls (DCFs) for audit requests (beta)
    DcfSuggestion {
        #[command(subcommand)]
        action: DcfSuggestionAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum DcfSuggestionAction {
    /// Start generating suggestions for audit requests; answers 202, status is in `audit get --expand dcfSuggestionsSummary` (beta)
    Generate {
        #[command(flatten)]
        audit: ExampleAuditRef,
        /// Audit request IDs to generate for, 1 to 100 (space-separated)
        #[arg(long = "request-id", num_args = 1.., required_unless_present_any = ["data", "example"])]
        request_ids: Vec<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Accept pending suggestions on audit requests, by request or on every request in the audit (beta)
    Accept {
        #[command(flatten)]
        audit: ExampleAuditRef,
        /// Audit request IDs whose pending suggestions to accept, 1 to 500 (space-separated)
        #[arg(long = "request-id", num_args = 1.., conflicts_with = "all_requests")]
        request_ids: Vec<u64>,
        /// Accept on every request in the audit with a matching pending suggestion (up to 500)
        #[arg(long)]
        all_requests: bool,
        /// Accept only suggestions at these confidence levels (space-separated; default: every level)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        confidence_level: Vec<DcfConfidenceLevel>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// List the suggestions on an audit request (beta)
    List {
        #[command(flatten)]
        request: AuditRequestRef,
        /// Only suggestions with these decision statuses (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        status: Vec<DcfSuggestionStatus>,
        /// Only suggestions at these confidence levels (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        confidence_level: Vec<DcfConfidenceLevel>,
        #[command(flatten)]
        order: SortArgs,
    },
    /// Get one suggestion (beta)
    Get(DcfSuggestionRef),
    /// Accept or reject one suggestion (beta)
    RunAction {
        #[command(flatten)]
        target: ExampleDcfSuggestionRef,
        /// Decision to make (required unless --data/--example)
        #[arg(long, value_enum, ignore_case = true, required_unless_present_any = ["data", "example"])]
        action: Option<DcfSuggestionDecision>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
}
