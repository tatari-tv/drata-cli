//! The vendor request body from `VendorBodyArgs`, shared by `vendor create`
//! (`POST /vendors`) and `vendor update` (`PUT /vendors/{vendorId}`). Only
//! given flags go in (`data::Flags`), so `--data` keeps every key no flag
//! names; each `--clear-*` sends `null`.

use crate::cli::VendorBodyArgs;
use crate::data::Flags;
use crate::query::wire_name;
use serde_json::{Value, json};

/// Which op the body is for: the spec spells the contact-email key
/// `contactEmail` on create and `contactsEmail` on update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Create,
    Update,
}

impl Op {
    fn contact_email_key(self) -> &'static str {
        match self {
            Op::Create => "contactEmail",
            Op::Update => "contactsEmail",
        }
    }
}

/// The given body flags as body keys. Pure.
pub fn flags(args: &VendorBodyArgs, op: Op) -> Flags {
    let a = args;
    let mut f = Flags::new();
    f.set_opt("name", a.name.as_deref())
        .set_opt("category", a.category.as_ref().map(wire_name))
        .set_if("category", a.clear_category, Value::Null)
        .set_opt("risk", a.risk.as_ref().map(wire_name))
        .set_opt("status", a.status.as_ref().map(wire_name))
        .set_if("status", a.clear_status, Value::Null)
        .set_opt("type", a.vendor_type.as_ref().map(wire_name))
        .set_if("type", a.clear_type, Value::Null)
        .set_opt("url", a.url.as_deref())
        .set_if("url", a.clear_url, Value::Null)
        .set_opt("notes", a.notes.as_deref())
        .set_opt("accountId", a.account_id.as_deref())
        .set_opt("confirmed", a.confirmed)
        .set_if("confirmed", a.clear_confirmed, Value::Null)
        .set_opt("contactAtVendor", a.contact_at_vendor.as_deref())
        .set_if("contactAtVendor", a.clear_contact_at_vendor, Value::Null)
        .set_opt(op.contact_email_key(), a.contact_email.as_deref())
        .set_if(op.contact_email_key(), a.clear_contact_email, Value::Null)
        .set_opt("cost", a.cost.as_deref())
        .set_if("cost", a.clear_cost, Value::Null)
        .set_opt("critical", a.critical)
        .set_if("critical", a.clear_critical, Value::Null)
        .set_if(
            "dataAccessedOrProcessedList",
            !a.data_accessed_or_processed_list.is_empty(),
            json!(
                a.data_accessed_or_processed_list
                    .iter()
                    .map(wire_name)
                    .collect::<Vec<_>>()
            ),
        )
        .set_if(
            "dataAccessedOrProcessedList",
            a.clear_data_accessed_or_processed_list,
            Value::Null,
        )
        .set_opt("dataStored", a.data_stored.as_deref())
        .set_if("dataStored", a.clear_data_stored, Value::Null)
        .set_opt("environmentAccess", a.environment_access.as_ref().map(wire_name))
        .set_if("environmentAccess", a.clear_environment_access, Value::Null)
        .set_opt("hasPii", a.has_pii)
        .set_opt("impactLevel", a.impact_level.as_ref().map(wire_name))
        .set_if("impactLevel", a.clear_impact_level, Value::Null)
        .set_opt("inherentRiskLevelId", a.inherent_risk_level_id)
        .set_if("inherentRiskLevelId", a.clear_inherent_risk_level_id, Value::Null)
        .set_if("integrations", !a.integration.is_empty(), json!(a.integration))
        .set_opt("isSubProcessor", a.sub_processor)
        .set_opt("isSubProcessorActive", a.sub_processor_active)
        .set_opt("location", a.location.as_deref())
        .set_opt("operationalImpact", a.operational_impact.as_ref().map(wire_name))
        .set_if("operationalImpact", a.clear_operational_impact, Value::Null)
        .set_opt("passwordMfaEnabled", a.password_mfa_enabled)
        .set_opt("passwordMinLength", a.password_min_length)
        .set_if("passwordMinLength", a.clear_password_min_length, Value::Null)
        .set_opt("passwordPolicy", a.password_policy.as_ref().map(wire_name))
        .set_if("passwordPolicy", a.clear_password_policy, Value::Null)
        .set_opt("passwordRequiresMinLength", a.password_requires_min_length)
        .set_opt("passwordRequiresNumber", a.password_requires_number)
        .set_opt("passwordRequiresSymbol", a.password_requires_symbol)
        .set_opt("privacyUrl", a.privacy_url.as_deref())
        .set_opt("renewalDate", a.renewal_date.as_deref())
        .set_if("renewalDate", a.clear_renewal_date, Value::Null)
        .set_opt("renewalScheduleType", a.renewal_schedule_type.as_ref().map(wire_name))
        .set_if("renewalScheduleType", a.clear_renewal_schedule_type, Value::Null)
        .set_opt("residualRiskLevelId", a.residual_risk_level_id)
        .set_if("residualRiskLevelId", a.clear_residual_risk_level_id, Value::Null)
        .set_opt("servicesProvided", a.services_provided.as_deref())
        .set_if("servicesProvided", a.clear_services_provided, Value::Null)
        .set_opt("termsUrl", a.terms_url.as_deref())
        .set_opt("trustCenterUrl", a.trust_center_url.as_deref())
        .set_opt("userId", a.user_id)
        .set_if("userId", a.clear_user_id, Value::Null);
    f
}

#[cfg(test)]
mod tests;
