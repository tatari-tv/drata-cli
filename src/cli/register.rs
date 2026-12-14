//! clap types for `drata register ...`: risk registers.

use super::ListArgs;
use clap::{Subcommand, ValueEnum};

/// Sub-collections `register list` can expand (spec `RiskRegisterExpandEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum RegisterExpand {
    Workspaces,
}

#[derive(Subcommand, Debug)]
pub enum RegisterAction {
    /// List all risk registers
    List {
        /// Only registers whose name matches this search text
        #[arg(long)]
        name: Option<String>,
        /// Only registers owned by these user IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        owner_id: Vec<u64>,
        /// Only registers in these workspace IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        workspace_id: Vec<u64>,
        /// Sub-collections to expand (space-separated)
        #[arg(long, num_args = 1.., value_enum, ignore_case = true)]
        expand: Vec<RegisterExpand>,
        #[command(flatten)]
        list: ListArgs,
    },
    /// Get a risk register by ID
    Get {
        /// Risk register ID
        register_id: String,
    },
    /// Create a risk register
    Create {
        /// Register name, unique (required unless --data or --example)
        #[arg(long)]
        name: Option<String>,
        /// Description
        #[arg(long, conflicts_with = "clear_description")]
        description: Option<String>,
        /// Send `description: null` (no description)
        #[arg(long)]
        clear_description: bool,
        /// Owner user IDs (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        owner_ids: Option<Vec<u64>>,
        /// Workspace IDs to associate (space-separated or repeated)
        #[arg(long, num_args = 1..)]
        workspace_ids: Option<Vec<u64>>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
        /// Print a JSON skeleton and exit (no API call)
        #[arg(long)]
        example: bool,
    },
    /// Update a risk register
    Update {
        /// Risk register ID
        register_id: String,
        /// New register name, unique
        #[arg(long)]
        name: Option<String>,
        /// New description
        #[arg(long, conflicts_with = "clear_description")]
        description: Option<String>,
        /// Clear the description (sends `description: null`)
        #[arg(long)]
        clear_description: bool,
        /// Owner user IDs (space-separated or repeated).
        /// Omit to leave unset; pass with no values (`--owner-ids`) to clear all.
        #[arg(long, num_args = 0..)]
        owner_ids: Option<Vec<u64>>,
        /// Workspace IDs to associate (space-separated or repeated).
        /// Omit to leave unset; pass with no values (`--workspace-ids`) to clear all.
        #[arg(long, num_args = 0..)]
        workspace_ids: Option<Vec<u64>>,
        /// Request body: inline JSON, @file, or - for stdin; flags given with it overwrite its keys
        #[arg(long)]
        data: Option<String>,
    },
    /// Delete a risk register by ID
    Remove {
        /// Risk register ID
        register_id: String,
    },
}
