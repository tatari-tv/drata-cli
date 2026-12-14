//! The one table of flag renames.
//!
//! A flag for spec param or body field `fooBar` is `--foo-bar` (a trailing
//! `[]` dropped). Every flag that does not follow that rule is a row here, so
//! the conformance tests can find the flag a param or field maps to. A row
//! scoped to one op (`op: Some((METHOD, path))`) wins over a row for every op
//! (`op: None`).

pub struct Rename {
    /// `None`: every op. `Some((method, path))`: only that op.
    pub op: Option<(&'static str, &'static str)>,
    /// The spec param or body field name, as the spec spells it.
    pub name: &'static str,
    /// The long flag, without `--`.
    pub flag: &'static str,
}

const fn every(name: &'static str, flag: &'static str) -> Rename {
    Rename { op: None, name, flag }
}

const fn on(method: &'static str, path: &'static str, name: &'static str, flag: &'static str) -> Rename {
    Rename {
        op: Some((method, path)),
        name,
        flag,
    }
}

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
    every("frameworkIds[]", "framework-id"),
    every("artifactTypes[]", "artifact-type"),
    every("facets[]", "facet"),
    every("groupIds[]", "group-id"),
    every("groupIds", "group-id"),
    every("idpConnectionIds[]", "idp-connection-id"),
    every("hrisConnectionIds[]", "hris-connection-id"),
    // Indexed object filters (`customFields[0][customFieldId]=...`) take one
    // `<id|name>=<value>` (or `=<gte>..<lte>`) per flag value.
    every("customFields", "custom-field"),
    every("customRangeFields", "custom-range-field"),
    // Boolean filters drop the `is` prefix.
    every("isDraft", "draft"),
    every("isDone", "done"),
    every("isArchived", "archived"),
    // The related assessment of a security-review note or observation.
    every("vendorAssessmentId", "assessment-id"),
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
    // Evidence items filter on their computed status.
    on(
        "GET",
        "/workspaces/{workspaceId}/evidence",
        "evidenceStatuses[]",
        "status",
    ),
];
