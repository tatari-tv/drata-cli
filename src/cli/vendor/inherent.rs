//! clap types for `drata vendor inherent-risk ...` and the beta review verbs
//! `observation-suggestion` and `residual-risk set`. Zero logic.

use super::{ExampleReviewIds, ReviewActionArgs, ReviewIds};
use clap::{Args, Subcommand};

#[derive(Subcommand, Debug)]
pub enum VendorInherentRiskAction {
    /// Set a vendor's inherent risk level (beta)
    Set {
        /// Vendor ID (required unless --example)
        #[arg(required_unless_present = "example")]
        vendor_id: Option<String>,
        /// Risk level ID to set (see `vendor-risk-level list`; required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        inherent_risk_level_id: Option<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton of every body field and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Start an AI classification of a vendor's inherent risk; poll with `classification` (beta)
    Classify {
        /// Vendor ID (required unless --example)
        #[arg(required_unless_present = "example")]
        vendor_id: Option<String>,
        /// Also write the recommended level to the vendor when the classification finishes (true or false)
        #[arg(long)]
        apply_to_vendor: Option<bool>,
        /// Request body: inline JSON, @file, or - for stdin (default `{}`); flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton of every body field and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Get the status and last recommendation of a vendor's inherent risk classification (beta)
    Classification {
        /// Vendor ID
        vendor_id: String,
    },
}

#[derive(Subcommand, Clone, Debug)]
pub enum ObservationSuggestionAction {
    /// Read the review's latest observation suggestions and whether they are stale (beta)
    List(ReviewIds),
    /// Have the agent draft observations for the assessment's gaps; runs in the background (beta)
    Create(ReviewActionArgs),
}

/// `vendor security-review residual-risk`: with the two ids it reads the
/// review's recommended residual risk (the verb's first form); `set` writes it.
#[derive(Args, Clone, Debug)]
#[command(subcommand_negates_reqs = true, subcommand_precedence_over_arg = true)]
pub struct ResidualRiskArgs {
    /// Vendor ID
    #[arg(required = true)]
    pub vendor_id: Option<String>,
    /// Security review ID
    #[arg(required = true)]
    pub security_review_id: Option<u64>,
    #[command(subcommand)]
    pub action: Option<ResidualRiskAction>,
}

#[derive(Subcommand, Clone, Debug)]
pub enum ResidualRiskAction {
    /// Set the vendor's residual risk level as the outcome of a security review (beta)
    Set {
        #[command(flatten)]
        ids: ExampleReviewIds,
        /// Risk level ID to set (see `vendor-risk-level list`; required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        residual_risk_level_id: Option<u64>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton of every body field and exit (no API call)
        #[arg(long)]
        example: bool,
    },
}
