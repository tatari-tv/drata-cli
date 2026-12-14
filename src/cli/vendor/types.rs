//! clap types for `drata vendor-type ...` and `drata vendor stats`. Zero logic.

use super::super::ListArgs;
use clap::{Subcommand, ValueEnum};

/// Scopes `vendor stats` counts (spec `VendorStatsExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum VendorStatsExpand {
    Reminder,
    HasPii,
    BusinessUnits,
    PasswordPolicy,
    Status,
    IsCritical,
    IsSubProcessor,
    Type,
    Risk,
    ImpactLevel,
}

#[derive(Subcommand, Debug)]
pub enum VendorTypeAction {
    /// List the vendor types configured for the account
    List {
        /// Stream all pages as NDJSON instead of buffering
        #[arg(long, conflicts_with = "count")]
        all: bool,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Create a vendor type
    Create {
        /// Type name (max 191 chars; required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        name: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton of every body field and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Rename a vendor type
    Update {
        /// Vendor type ID (required unless --example)
        #[arg(required_unless_present = "example")]
        id: Option<String>,
        /// New name (max 191 chars; required unless --data or --example)
        #[arg(long, required_unless_present_any = ["data", "example"])]
        name: Option<String>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton of every body field and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Delete a vendor type (a soft delete: the server keeps the record)
    Remove {
        /// Vendor type ID
        id: String,
    },
}
