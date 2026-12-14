//! The one table of flag renames.
//!
//! A flag for spec param or body field `fooBar` is `--foo-bar` (a trailing
//! `[]` dropped). Every flag that does not follow that rule is a row here, so
//! the conformance tests can find the flag a param or field maps to. A row
//! scoped to one op (`op: Some((METHOD, path))`) wins over a row for every op
//! (`op: None`).
//!
//! The same holds for the flag that clears a nullable body field: it is
//! `--clear-<field>` unless a `Role::Clear` row names another.

/// Which flag of a param or field a row names.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The flag that sets the value.
    Set,
    /// The flag that sends `null` (a nullable body field).
    Clear,
}

pub struct Rename {
    /// `None`: every op. `Some((method, path))`: only that op.
    pub op: Option<(&'static str, &'static str)>,
    /// The spec param or body field name, as the spec spells it.
    pub name: &'static str,
    /// The long flag, without `--`.
    pub flag: &'static str,
    pub role: Role,
}

const fn every(name: &'static str, flag: &'static str) -> Rename {
    Rename {
        op: None,
        name,
        flag,
        role: Role::Set,
    }
}

const fn on(method: &'static str, path: &'static str, name: &'static str, flag: &'static str) -> Rename {
    Rename {
        op: Some((method, path)),
        name,
        flag,
        role: Role::Set,
    }
}

const fn clear_on(method: &'static str, path: &'static str, name: &'static str, flag: &'static str) -> Rename {
    Rename {
        op: Some((method, path)),
        name,
        flag,
        role: Role::Clear,
    }
}

const VENDORS: &str = "/vendors";
const VENDOR: &str = "/vendors/{vendorId}";
const CONTROLS: &str = "/workspaces/{workspaceId}/controls";
const CONTROL: &str = "/workspaces/{workspaceId}/controls/{controlId}";
const TASKS: &str = "/workspaces/{workspaceId}/tasks";
const TASK: &str = "/workspaces/{workspaceId}/tasks/{taskId}";
const REQUIREMENT: &str = "/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}";
const AUDIT_REQUESTS: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests";
const AUDIT_REQUEST_CONTROLS: &str = "/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls";
const RISKS: &str = "/risk-registers/{riskRegisterId}/risks";
const RISK: &str = "/risk-registers/{riskRegisterId}/risks/{riskId}";

pub const RENAMES: &[Rename] = &[
    // `--count` asks for the total only: one request with `size=1` and
    // `includeTotalCount=true` (design doc, Overview: Lists).
    every("includeTotalCount", "count"),
    // Array filters take one singular flag repeated or space-separated.
    every("statuses[]", "status"),
    every("severities[]", "severity"),
    every("categories[]", "category"),
    every("riskLevels[]", "risk-level"),
    every("impactLevels[]", "impact-level"),
    every("criterionTypes[]", "criterion-type"),
    every("vendorRiskLevelIds[]", "vendor-risk-level-id"),
    every("vendorTypeIds[]", "vendor-type-id"),
    every("ownerIds[]", "owner-id"),
    every("workspaceIds[]", "workspace-id"),
    every("excludeIds", "exclude-id"),
    every("includeUserIds[]", "include-user-id"),
    every("excludeUserIds", "exclude-user-id"),
    every("ownerUserIds", "owner-user-id"),
    every("frameworkIds[]", "framework-id"),
    every("artifactTypes[]", "artifact-type"),
    every("facets[]", "facet"),
    every("groupIds[]", "group-id"),
    every("groupIds", "group-id"),
    every("idpConnectionIds[]", "idp-connection-id"),
    every("hrisConnectionIds[]", "hris-connection-id"),
    every("types[]", "type"),
    every("vendorUserIds[]", "vendor-user-id"),
    every("vendorIds[]", "vendor-id"),
    every("nextReviewDeadlineStatus[]", "review-deadline-status"),
    // Indexed object filters (`customFields[0][customFieldId]=...`) take one
    // `<id|name>=<value>` (or `=<gte>..<lte>`) per flag value.
    every("customFields", "custom-field"),
    every("customRangeFields", "custom-range-field"),
    // Boolean filters drop the `is` prefix.
    every("isDraft", "draft"),
    every("isDone", "done"),
    every("isArchived", "archived"),
    every("isReady", "ready"),
    every("isEnabled", "enabled"),
    every("isInScope", "in-scope"),
    every("isMonitored", "monitored"),
    every("isSubProcessor", "sub-processor"),
    every("isSubProcessorActive", "sub-processor-active"),
    // Security review date bounds: the `At` adds nothing to a flag.
    every("createdAtFrom", "created-from"),
    every("createdAtTo", "created-to"),
    every("updatedAtFrom", "updated-from"),
    every("updatedAtTo", "updated-to"),
    // Risk search's membership filters take one singular flag repeated or
    // space-separated.
    every("controls[]", "control"),
    every("ownerEmails[]", "owner-email"),
    every("reviewerEmails[]", "reviewer-email"),
    every("vendorNames[]", "vendor-name"),
    // The related assessment of a security-review note or observation.
    every("vendorAssessmentId", "assessment-id"),
    // `GET /vendors` declares `status`, `category` and `type` both as an array
    // (the plain flags) and as one value (the `--single-*` flags).
    on("GET", VENDORS, "status", "single-status"),
    on("GET", VENDORS, "category", "single-category"),
    on("GET", VENDORS, "type", "single-type"),
    // The custom field list's visibility filter is `--hidden`, as on create.
    on("GET", "/custom-field-definitions", "isHidden", "hidden"),
    // Vendor search's renewal date range.
    on("GET", "/vendors-search", "renewalDateGte", "renewal-from"),
    on("GET", "/vendors-search", "renewalDateLte", "renewal-to"),
    // A vendor's integrations take one singular flag repeated or space-separated.
    on("POST", VENDORS, "integrations", "integration"),
    on("PUT", VENDOR, "integrations", "integration"),
    // The update body spells it `contactsEmail`; create's `--contact-email`
    // sets and clears it on both.
    on("PUT", VENDOR, "contactsEmail", "contact-email"),
    clear_on("PUT", VENDOR, "contactsEmail", "clear-contact-email"),
    // `q` on `/groups` is a name substring.
    on("GET", "/groups", "q", "name"),
    // The event list's date range: the `Date` suffix adds nothing to a flag.
    on("GET", "/events", "createdAtStartDate", "created-at-start"),
    on("GET", "/events", "createdAtEndDate", "created-at-end"),
    // Linked controls take one singular flag repeated or space-separated.
    on(
        "POST",
        "/workspaces/{workspaceId}/evidence-library",
        "controlIds",
        "control-id",
    ),
    on(
        "PUT",
        "/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}",
        "controlIds",
        "control-id",
    ),
    on("PUT", "/policies/{policyId}", "controlIds", "control-id"),
    on(
        "POST",
        "/workspaces/{workspaceId}/controls/action-reset-mappings",
        "controlIds",
        "control-id",
    ),
    // A task's link lists take one singular flag repeated or space-separated.
    on("POST", TASKS, "controlIds", "control-id"),
    on("POST", TASKS, "policyIds", "policy-id"),
    on("POST", TASKS, "riskIds", "risk-id"),
    on("PUT", TASK, "controlIds", "control-id"),
    on("PUT", TASK, "policyIds", "policy-id"),
    on("PUT", TASK, "riskIds", "risk-id"),
    // A requirement's control mapping.
    on("PUT", REQUIREMENT, "controlIds", "control-id"),
    // Evidence items filter on their computed status.
    on(
        "GET",
        "/workspaces/{workspaceId}/evidence",
        "evidenceStatuses[]",
        "status",
    ),
    // A control's id lists take one singular flag repeated or space-separated.
    on("POST", CONTROLS, "reportIds", "report-id"),
    on("POST", CONTROLS, "policyIds", "policy-id"),
    on("POST", CONTROLS, "requirementIds", "requirement-id"),
    on("POST", CONTROLS, "ownersIds", "owner-id"),
    on("POST", CONTROLS, "testIds", "test-id"),
    on("PUT", CONTROL, "reportIds", "report-id"),
    on("PUT", CONTROL, "policyIds", "policy-id"),
    on("PUT", CONTROL, "requirementIds", "requirement-id"),
    on("PUT", CONTROL, "ownersIds", "owner-id"),
    on("PUT", CONTROL, "testIds", "test-id"),
    // A risk's `[{"id": N}]` arrays take the ids, one singular flag each.
    on("POST", RISKS, "categories", "category-id"),
    on("POST", RISKS, "owners", "owner-id"),
    on("POST", RISKS, "reviewers", "reviewer-id"),
    on("POST", RISKS, "controls", "control-id"),
    on("PUT", RISK, "categories", "category-id"),
    on("PUT", RISK, "owners", "owner-id"),
    on("PUT", RISK, "reviewers", "reviewer-id"),
    on("PUT", RISK, "controls", "control-id"),
    // `vendorId: null` detaches the vendor: the flag names the link, not the id
    // (design doc, Appendix B3-19).
    clear_on("PUT", RISK, "vendorId", "clear-vendor"),
    // Audit personnel: which personnel, named by the noun already in the command.
    on(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/personnel",
        "auditPersonnelType",
        "type",
    ),
    // Audit request id lists take one singular flag repeated or space-separated.
    on(
        "GET",
        "/workspaces/{workspaceId}/audits/{auditId}/request-owners",
        "excludeUserIds[]",
        "exclude-user-id",
    ),
    on("GET", AUDIT_REQUESTS, "userIds[]", "user-id"),
    on("PUT", AUDIT_REQUEST_CONTROLS, "controlIds", "control-id"),
    on("DELETE", AUDIT_REQUEST_CONTROLS, "controlIds", "control-id"),
    on(
        "POST",
        "/workspaces/{workspaceId}/audits/{auditId}/requests/action-evaluate-evidence",
        "requestIds",
        "request-id",
    ),
    // Risk id lists and category ids take one singular flag repeated or
    // space-separated; `classifications[]` is a filter of the same shape.
    on(
        "POST",
        "/risk-registers/{riskRegisterId}/risks/action-delete",
        "riskIds",
        "risk-id",
    ),
    on("POST", "/risk-library/action-copy", "riskIds", "risk-id"),
    on("POST", "/risk-library/action-copy", "riskGroups", "risk-group"),
    on("POST", "/risk-categories/action-delete", "ids", "id"),
    every("classifications[]", "classification"),
    // Criterion id lists take one singular flag, repeated or space-separated.
    on("POST", "/vendor-criteria", "vendorRiskLevelIds", "vendor-risk-level-id"),
    on("POST", "/vendor-criteria", "vendorTypeIds", "vendor-type-id"),
    on(
        "PUT",
        "/vendor-criteria/{criterionId}",
        "vendorRiskLevelIds",
        "vendor-risk-level-id",
    ),
    on(
        "PUT",
        "/vendor-criteria/{criterionId}",
        "vendorTypeIds",
        "vendor-type-id",
    ),
    // Custom connection id lists and provider types take one singular flag,
    // repeated or space-separated.
    on("POST", "/custom-connections", "providerTypes", "provider-type"),
    on("POST", "/custom-connections", "workspaceIds", "workspace-id"),
    // `--dry-run` on a write would read as "send nothing"; the body field is a
    // mode the write sets.
    on(
        "PUT",
        "/connections/{connectionId}/vendor-mapping",
        "dryRun",
        "dry-run-mode",
    ),
    on(
        "PUT",
        "/connections/{connectionId}/vendor-mapping",
        "vendorTypes",
        "vendor-type",
    ),
];
