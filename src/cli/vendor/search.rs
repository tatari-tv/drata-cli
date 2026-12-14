//! clap types for `drata vendor search` (`GET /vendors-search`).

use super::super::{ListArgs, RenewalScheduleType, VendorSort};
use super::{ReviewDeadlineStatus, SecurityReviewDecision, SecurityReviewStatus, VendorCategory};
use clap::{Args, ValueEnum};

/// Vendor status: the vendor body's `status`, `vendor search`'s `status[]`
/// items and `vendor list`'s scalar `status`. `vendor list --status`
/// (`statuses[]`) also accepts `CURRENT`: that is `VendorListStatus`.
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VendorStatus {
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
}

/// Vendor risk level (spec `risk` param and `riskLevels[]` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VendorRisk {
    None,
    Low,
    Moderate,
    High,
}

/// Impact level (spec `impactLevel` param and `impactLevels[]` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ImpactLevel {
    Insignificant,
    Minor,
    Moderate,
    Major,
    Critical,
    Unscored,
}

/// Scheduled questionnaire status (spec `scheduledQuestionnaireStatus[]` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScheduledQuestionnaireStatus {
    Enabled,
    Disabled,
}

/// Sub-collections `vendor search` can expand (spec `expand[]` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum VendorSearchExpand {
    CustomFields,
    Documents,
    LatestSecurityReviews,
    VendorUser,
    LastQuestionnaire,
}

/// Facets `vendor search` can count (spec `facets[]` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum VendorSearchFacet {
    Status,
    Category,
    VendorTypeId,
    Risk,
    ImpactLevel,
    IsSubProcessor,
    SecurityReviewStatus,
    SecurityReviewDecision,
    ScheduledQuestionnaireStatus,
}

#[derive(Args, Debug)]
pub struct VendorSearchArgs {
    /// Free-text query
    #[arg(long)]
    pub q: Option<String>,
    /// Vendor statuses to match (space-separated)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub status: Vec<VendorStatus>,
    /// Categories to match (space-separated)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub category: Vec<VendorCategory>,
    /// Custom vendor type IDs to match (space-separated)
    #[arg(long, num_args = 1..)]
    pub vendor_type_id: Vec<u64>,
    /// Vendor owner user IDs to match (space-separated)
    #[arg(long, num_args = 1..)]
    pub vendor_user_id: Vec<u64>,
    /// Risk level to match
    #[arg(long, value_enum, ignore_case = true)]
    pub risk: Option<VendorRisk>,
    /// Impact level to match
    #[arg(long, value_enum, ignore_case = true)]
    pub impact_level: Option<ImpactLevel>,
    /// Match on whether the vendor is a subprocessor (true or false)
    #[arg(long)]
    pub sub_processor: Option<bool>,
    /// Match on whether the vendor needs action (true or false)
    #[arg(long)]
    pub action_required: Option<bool>,
    /// Renewal date on or after this date (YYYY-MM-DD; spec param `renewalDateGte`)
    #[arg(long)]
    pub renewal_from: Option<String>,
    /// Renewal date on or before this date (YYYY-MM-DD; spec param `renewalDateLte`)
    #[arg(long)]
    pub renewal_to: Option<String>,
    /// Renewal schedule to match
    #[arg(long, value_enum, ignore_case = true)]
    pub renewal_schedule_type: Option<RenewalScheduleType>,
    /// Scheduled questionnaire status (space-separated)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub scheduled_questionnaire_status: Vec<ScheduledQuestionnaireStatus>,
    /// Custom field equality filters as `<id|name>=<value>` (space-separated; a numeric
    /// left side is a customFieldId, anything else a field name; AND-ed)
    #[arg(long, num_args = 1..)]
    pub custom_field: Vec<String>,
    /// Custom field range filters as `<id|name>=<gte>..<lte>` (space-separated; either bound
    /// may be empty, one is required; AND-ed)
    #[arg(long, num_args = 1..)]
    pub custom_range_field: Vec<String>,
    /// Next review deadline status (space-separated)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub review_deadline_status: Vec<ReviewDeadlineStatus>,
    /// Latest security review status (space-separated)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub security_review_status: Vec<SecurityReviewStatus>,
    /// Latest security review decision (space-separated)
    #[arg(long, value_enum, ignore_case = true, num_args = 1..)]
    pub security_review_decision: Vec<SecurityReviewDecision>,
    /// Sub-collections to expand (space-separated)
    #[arg(long, value_enum, num_args = 1..)]
    pub expand: Vec<VendorSearchExpand>,
    /// Count these facets: fetches one page and prints the whole
    /// `{data, pagination, facets}` envelope as JSON (space-separated)
    #[arg(long, value_enum, num_args = 1.., conflicts_with_all = ["count", "all"])]
    pub facet: Vec<VendorSearchFacet>,
    #[command(flatten)]
    pub list: ListArgs<VendorSort>,
}
