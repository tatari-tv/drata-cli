//! clap types for the vendor request body (`POST /vendors`, `PUT
//! /vendors/{vendorId}`), shared by `vendor create` and `vendor update`.
//! Every scalar and id-list field of the spec body has a flag; each nullable
//! one has a `--clear-*` that sends `null`. `customFields` and
//! `vendorRelationshipContact` (objects) ride `--data`.

use super::super::RenewalScheduleType;
use super::{ImpactLevel, VendorCategory, VendorRisk, VendorStatus, VendorType};
use clap::{Args, ValueEnum};

/// Vendor environment access (spec `environmentAccess`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EnvironmentAccess {
    No,
    ReadOnly,
    ReadWrite,
}

/// Vendor operational impact (spec `operationalImpact`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OperationalImpact {
    None,
    Low,
    Normal,
    Important,
    Critical,
}

/// Vendor password policy (spec `passwordPolicy`).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PasswordPolicy {
    UsernamePassword,
    Sso,
    Ldap,
    None,
    NotApplicable,
    Scim,
    Other,
}

/// A class of data the vendor accesses or processes (spec
/// `dataAccessedOrProcessedList` items).
#[derive(ValueEnum, Clone, Debug)]
#[clap(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DataAccessedOrProcessed {
    General,
    Public,
    ControlledUnclassified,
    Financial,
    Proprietary,
    EmployeePersonnel,
    PersonalIdentifiableInformation,
    ProtectedHealthInformation,
    OtherPersonalOrSensitive,
    CardholderData,
}

/// The vendor body fields, shared by create and update.
#[derive(Args, Clone, Debug, Default)]
pub struct VendorBodyArgs {
    /// Vendor name (required on create)
    #[arg(long)]
    pub name: Option<String>,
    /// Category
    #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_category")]
    pub category: Option<VendorCategory>,
    /// Clear the category (sends `category: null`)
    #[arg(long)]
    pub clear_category: bool,
    /// Risk level for customer data
    #[arg(long, value_enum, ignore_case = true)]
    pub risk: Option<VendorRisk>,
    /// Status
    #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_status")]
    pub status: Option<VendorStatus>,
    /// Clear the status (sends `status: null`)
    #[arg(long)]
    pub clear_status: bool,
    /// Vendor type
    #[arg(long = "type", value_enum, ignore_case = true, conflicts_with = "clear_type")]
    pub vendor_type: Option<VendorType>,
    /// Clear the vendor type (sends `type: null`)
    #[arg(long)]
    pub clear_type: bool,
    /// Vendor homepage URL
    #[arg(long, conflicts_with = "clear_url")]
    pub url: Option<String>,
    /// Clear the URL (sends `url: null`)
    #[arg(long)]
    pub clear_url: bool,
    /// Free-form notes
    #[arg(long)]
    pub notes: Option<String>,
    /// Account ID
    #[arg(long)]
    pub account_id: Option<String>,
    /// Whether all vendor data is confirmed (true or false)
    #[arg(long, conflicts_with = "clear_confirmed")]
    pub confirmed: Option<bool>,
    /// Clear the confirmed flag (sends `confirmed: null`)
    #[arg(long)]
    pub clear_confirmed: bool,
    /// Name of the account manager at the vendor
    #[arg(long, conflicts_with = "clear_contact_at_vendor")]
    pub contact_at_vendor: Option<String>,
    /// Clear the vendor contact name (sends `contactAtVendor: null`)
    #[arg(long)]
    pub clear_contact_at_vendor: bool,
    /// Semicolon-separated vendor contact emails (`contactEmail` on create,
    /// `contactsEmail` on update, as the spec spells each)
    #[arg(long, conflicts_with = "clear_contact_email")]
    pub contact_email: Option<String>,
    /// Clear the vendor contact emails (sends `null`)
    #[arg(long)]
    pub clear_contact_email: bool,
    /// Annual contract value, in cents
    #[arg(long, conflicts_with = "clear_cost")]
    pub cost: Option<String>,
    /// Clear the annual contract value (sends `cost: null`)
    #[arg(long)]
    pub clear_cost: bool,
    /// Whether the vendor is critical (true or false)
    #[arg(long, conflicts_with = "clear_critical")]
    pub critical: Option<bool>,
    /// Clear the critical flag (sends `critical: null`)
    #[arg(long)]
    pub clear_critical: bool,
    /// Data the vendor accesses or processes (space-separated)
    #[arg(
        long,
        value_enum,
        ignore_case = true,
        num_args = 1..,
        conflicts_with = "clear_data_accessed_or_processed_list"
    )]
    pub data_accessed_or_processed_list: Vec<DataAccessedOrProcessed>,
    /// Clear the data list (sends `dataAccessedOrProcessedList: null`)
    #[arg(long)]
    pub clear_data_accessed_or_processed_list: bool,
    /// What data the vendor stores
    #[arg(long, conflicts_with = "clear_data_stored")]
    pub data_stored: Option<String>,
    /// Clear the stored-data description (sends `dataStored: null`)
    #[arg(long)]
    pub clear_data_stored: bool,
    /// Access the vendor has to your environment
    #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_environment_access")]
    pub environment_access: Option<EnvironmentAccess>,
    /// Clear the environment access (sends `environmentAccess: null`)
    #[arg(long)]
    pub clear_environment_access: bool,
    /// Whether the vendor stores PII (true or false)
    #[arg(long)]
    pub has_pii: Option<bool>,
    /// Overall impact level
    #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_impact_level")]
    pub impact_level: Option<ImpactLevel>,
    /// Clear the impact level (sends `impactLevel: null`)
    #[arg(long)]
    pub clear_impact_level: bool,
    /// Custom inherent risk level ID
    #[arg(long, conflicts_with = "clear_inherent_risk_level_id")]
    pub inherent_risk_level_id: Option<u64>,
    /// Clear the inherent risk level (sends `inherentRiskLevelId: null`)
    #[arg(long)]
    pub clear_inherent_risk_level_id: bool,
    /// Integration IDs (spec `integrations`; space-separated or repeated)
    #[arg(long, num_args = 1..)]
    pub integration: Vec<u64>,
    /// Whether the vendor is a subprocessor (true or false)
    #[arg(long)]
    pub sub_processor: Option<bool>,
    /// Whether the subprocessor is active (true or false; deprecated in the spec)
    #[arg(long)]
    pub sub_processor_active: Option<bool>,
    /// Where the vendor's services are provided
    #[arg(long)]
    pub location: Option<String>,
    /// Level of operational impact
    #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_operational_impact")]
    pub operational_impact: Option<OperationalImpact>,
    /// Clear the operational impact (sends `operationalImpact: null`)
    #[arg(long)]
    pub clear_operational_impact: bool,
    /// Whether the vendor enforces MFA (true or false)
    #[arg(long)]
    pub password_mfa_enabled: Option<bool>,
    /// Minimum password length
    #[arg(long, conflicts_with = "clear_password_min_length")]
    pub password_min_length: Option<u64>,
    /// Clear the minimum password length (sends `passwordMinLength: null`)
    #[arg(long)]
    pub clear_password_min_length: bool,
    /// Password policy
    #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_password_policy")]
    pub password_policy: Option<PasswordPolicy>,
    /// Clear the password policy (sends `passwordPolicy: null`)
    #[arg(long)]
    pub clear_password_policy: bool,
    /// Whether passwords have a minimum length (true or false)
    #[arg(long)]
    pub password_requires_min_length: Option<bool>,
    /// Whether passwords require a number (true or false)
    #[arg(long)]
    pub password_requires_number: Option<bool>,
    /// Whether passwords require a symbol (true or false)
    #[arg(long)]
    pub password_requires_symbol: Option<bool>,
    /// Privacy policy URL
    #[arg(long)]
    pub privacy_url: Option<String>,
    /// Renewal date (YYYY-MM-DD)
    #[arg(long, conflicts_with = "clear_renewal_date")]
    pub renewal_date: Option<String>,
    /// Clear the renewal date (sends `renewalDate: null`)
    #[arg(long)]
    pub clear_renewal_date: bool,
    /// Renewal schedule
    #[arg(long, value_enum, ignore_case = true, conflicts_with = "clear_renewal_schedule_type")]
    pub renewal_schedule_type: Option<RenewalScheduleType>,
    /// Clear the renewal schedule (sends `renewalScheduleType: null`)
    #[arg(long)]
    pub clear_renewal_schedule_type: bool,
    /// Custom residual risk level ID
    #[arg(long, conflicts_with = "clear_residual_risk_level_id")]
    pub residual_risk_level_id: Option<u64>,
    /// Clear the residual risk level (sends `residualRiskLevelId: null`)
    #[arg(long)]
    pub clear_residual_risk_level_id: bool,
    /// What services the vendor provides
    #[arg(long, conflicts_with = "clear_services_provided")]
    pub services_provided: Option<String>,
    /// Clear the services description (sends `servicesProvided: null`)
    #[arg(long)]
    pub clear_services_provided: bool,
    /// Terms of use URL
    #[arg(long)]
    pub terms_url: Option<String>,
    /// Trust Center URL
    #[arg(long)]
    pub trust_center_url: Option<String>,
    /// User ID of the person responsible for the vendor's compliance
    #[arg(long, conflicts_with = "clear_user_id")]
    pub user_id: Option<u64>,
    /// Clear the responsible user (sends `userId: null`)
    #[arg(long)]
    pub clear_user_id: bool,
}
