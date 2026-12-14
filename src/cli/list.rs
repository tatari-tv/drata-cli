//! clap types shared by every cursor list: `--sort`, `--sort-dir` and
//! `--count`.
//!
//! `SortArgs<S>` carries the two sort flags; `S` is the op's spec sort enum
//! (most lists take `SortTypeLimitedEnum`, `createdAt | updatedAt`). A list
//! whose op also declares `includeTotalCount` flattens `ListArgs<S>`, which
//! adds `--count`.

use clap::{Args, ValueEnum};

/// Fields most lists sort by (spec `SortTypeLimitedEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum SortTypeLimited {
    CreatedAt,
    UpdatedAt,
}

/// The one field event and compliance-check-exclusion lists sort by (spec
/// `EventSortTypeLimitedEnum`, `ComplianceCheckExclusionSortTypeLimitedEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum CreatedAtSort {
    CreatedAt,
}

/// Fields a personnel search sorts by (spec `PersonnelSortEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum PersonnelSort {
    CreatedAt,
    UpdatedAt,
    Name,
    StartDate,
}

/// Fields a risk search sorts by (spec `RiskSortEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum RiskSort {
    ResidualScore,
    InherentScore,
    AnticipatedCompletionDate,
    CompletedDate,
    Title,
    RiskId,
    Status,
    VendorName,
    CreatedAt,
    UpdatedAt,
}

/// Fields a vendor search sorts by (spec `VendorSortEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "camelCase")]
pub enum VendorSort {
    CreatedAt,
    UpdatedAt,
    Name,
    RenewalDate,
}

/// Sort direction (spec `SortDirectionEnum`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SortDirection {
    Asc,
    Desc,
}

/// `--sort` and `--sort-dir`, sent as the spec's `sort` and `sortDir`.
#[derive(Args, Clone, Debug)]
pub struct SortArgs<S: ValueEnum + Clone + Send + Sync + 'static = SortTypeLimited> {
    /// Field to sort by
    #[arg(long, value_enum, ignore_case = true)]
    pub sort: Option<S>,
    /// Sort direction
    #[arg(long, value_enum, ignore_case = true)]
    pub sort_dir: Option<SortDirection>,
}

/// `SortArgs` plus `--count`, for a list whose op declares `includeTotalCount`.
#[derive(Args, Clone, Debug)]
pub struct ListArgs<S: ValueEnum + Clone + Send + Sync + 'static = SortTypeLimited> {
    #[command(flatten)]
    pub order: SortArgs<S>,
    /// Print only the total number of matching items, `{"totalCount": N}`:
    /// one request (`size=1&includeTotalCount=true`), no listing
    #[arg(long)]
    pub count: bool,
}

impl<S: ValueEnum + Clone + Send + Sync + 'static> Default for SortArgs<S> {
    /// No sort flags: the server's default order.
    fn default() -> Self {
        Self {
            sort: None,
            sort_dir: None,
        }
    }
}

impl<S: ValueEnum + Clone + Send + Sync + 'static> Default for ListArgs<S> {
    /// No sort flags and no `--count`.
    fn default() -> Self {
        Self {
            order: SortArgs::default(),
            count: false,
        }
    }
}
