# Drata API v2 - Endpoint Index

Generated from `spec/drata-openapi-v2.json` (OpenAPI 3.0.0, spec version V2), one table per operation tag. An operation with two tags is listed under both.

Servers:
- `https://public-api.drata.com/public/v2`
- `https://public-api.eu.drata.com/public/v2`
- `https://public-api.apac.drata.com/public/v2`

## Access Reviews

| Method | Path | Summary |
|---|---|---|
| `GET` | `/access-review-applications` | List Access Review Applications |
| `POST` | `/access-review-applications` | Create Access Review Application |
| `GET` | `/access-review-applications/{applicationId}` | Get Access Review Application |
| `PUT` | `/access-review-applications/{applicationId}` | Update Access Review Application |
| `DELETE` | `/access-review-applications/{applicationId}` | Delete Access Review Application |
| `GET` | `/access-review-applications/{applicationId}/users` | List Access Review Application Users |
| `PUT` | `/access-review-applications/{applicationId}/users` | Create or Update Access Review Application Users |
| `GET` | `/access-review-periods` | List Access Reviews |
| `POST` | `/access-review-periods` | Conduct Access Review |
| `GET` | `/access-review-periods/{periodId}` | Get Access Review |
| `POST` | `/access-review-periods/{periodId}/actions` | Perform Access Review Action |
| `GET` | `/access-review-periods/{periodId}/applications/{reviewAppId}` | Get Application in Access Review |
| `PUT` | `/access-review-periods/{periodId}/applications/{reviewAppId}` | Update Application Reviewers in Access Review |
| `POST` | `/access-review-periods/{periodId}/applications/{reviewAppId}/actions` | Perform Access Review Application Action |
| `GET` | `/access-review-periods/{periodId}/applications/{reviewAppId}/users` | List Application Users in Access Review |
| `GET` | `/access-review-periods/{periodId}/evidence-package` | Download Access Review Evidence Package |

## Assets

| Method | Path | Summary |
|---|---|---|
| `GET` | `/assets` | List Assets |
| `POST` | `/assets` | Create Asset |
| `GET` | `/assets/{assetId}` | Get Asset |
| `PUT` | `/assets/{assetId}` | Update Asset |
| `DELETE` | `/assets/{assetId}` | Remove Asset |

## Audit Requests

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests` | List Audit Requests |
| `POST` | `/workspaces/{workspaceId}/audits/{auditId}/requests/action-accept-dcf-suggestions` | Accept Audit Request DCF Suggestions 🧪 |
| `POST` | `/workspaces/{workspaceId}/audits/{auditId}/requests/action-evaluate-evidence` | Evaluate Audit Request Evidence 🧪 |
| `POST` | `/workspaces/{workspaceId}/audits/{auditId}/requests/action-generate-dcf-suggestions` | Generate Audit Request DCF Suggestions 🧪 |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}` | Get Audit Request |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | List Audit Request Controls |
| `PUT` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | Map Audit Request Controls 🧪 |
| `DELETE` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | Unmap Audit Request Controls 🧪 |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions` | List Audit Request DCF Suggestions 🧪 |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}` | Get Audit Request DCF Suggestion 🧪 |
| `POST` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}/actions` | Decide an Audit Request DCF Suggestion 🧪 |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence` | List Audit Request Evidence |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis` | Get Audit Request Evidence Analysis 🧪 |
| `POST` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis/actions` | Decide an Audit Request Evidence Analysis 🧪 |

## Audits

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/audits` | List Audits |
| `POST` | `/workspaces/{workspaceId}/audits` | Create Audit |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}` | Get Audit |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/personnel` | List Audit Personnel |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/request-owners` | List Audit Request Owners |

## Background Checks

| Method | Path | Summary |
|---|---|---|
| `POST` | `/background-checks` | Create Manual Background Check |

## Company

| Method | Path | Summary |
|---|---|---|
| `GET` | `/company` | Get Company |

## Compliance Check Exclusions

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/compliance-check-exclusions` | List Compliance Check Exclusions |
| `POST` | `/workspaces/{workspaceId}/compliance-check-exclusions` | Exclude Personnel Compliance Checks |
| `POST` | `/workspaces/{workspaceId}/compliance-check-exclusions/action-delete` | Delete Personnel Compliance Check Exclusions |

## Control Notes

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}/notes` | List Control Notes |
| `POST` | `/workspaces/{workspaceId}/controls/{controlId}/notes` | Create Control Note |
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` | Get Control Note |
| `PUT` | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` | Update Control Note |
| `DELETE` | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` | Delete Control Note |

## Control Owners

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}/owners` | List Control Owners |
| `POST` | `/workspaces/{workspaceId}/controls/{controlId}/owners` | Add Control Owner |
| `PUT` | `/workspaces/{workspaceId}/controls/{controlId}/owners` | Modify Control Owners |
| `DELETE` | `/workspaces/{workspaceId}/controls/{controlId}/owners/{ownerId}` | Delete Control Owner |

## Control Tickets

| Method | Path | Summary |
|---|---|---|
| `POST` | `/workspaces/{workspaceId}/controls/{controlId}/ticket-links` | Link Control Ticket |
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}/tickets` | List Control Tickets |
| `POST` | `/workspaces/{workspaceId}/controls/{controlId}/tickets` | Create Control Ticket |
| `DELETE` | `/workspaces/{workspaceId}/controls/{controlId}/tickets/{ticketId}` | Unlink Control Ticket |

## Controls

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/controls` | List Controls |
| `POST` | `/workspaces/{workspaceId}/controls` | Create Control |
| `GET` | `/workspaces/{workspaceId}/controls-requirement-comparison` | Compare Control Requirements |
| `POST` | `/workspaces/{workspaceId}/controls/action-reset-mappings` | Reset Control Requirement Mappings |
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}` | Get Control |
| `PUT` | `/workspaces/{workspaceId}/controls/{controlId}` | Modify Control |
| `POST` | `/workspaces/{workspaceId}/controls/{controlId}/actions` | Perform Control Action |
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}/requirements` | List Requirements for Control |
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}/workspace-group` | Get Control Workspace Group 🧪 |

## Custom Connections

| Method | Path | Summary |
|---|---|---|
| `GET` | `/custom-connections` | List Custom Connections |
| `POST` | `/custom-connections` | Create Custom Connection |
| `GET` | `/custom-connections/{connectionId}` | Get Custom Connection |
| `PUT` | `/custom-connections/{connectionId}` | Update Custom Connection |
| `DELETE` | `/custom-connections/{connectionId}` | Delete Custom Connection |
| `GET` | `/workspaces/{workspaceId}/custom-connections/{connectionId}/resources/{resourceId}/attributes` | Get Custom Connection Resource Attributes |

## Custom Data Records

| Method | Path | Summary |
|---|---|---|
| `GET` | `/custom-connections/{connectionId}/resources/{resourceId}/records` | List Custom Data Records |
| `POST` | `/custom-connections/{connectionId}/resources/{resourceId}/records` | Upsert Custom Data Records |
| `PUT` | `/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}` | Update Custom Data Record |
| `DELETE` | `/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}` | Delete Custom Connection Data Record |
| `GET` | `/custom-connections/{connectionId}/resources/{resourceId}/sessions` | List Custom Data Sessions |
| `POST` | `/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}` | Upsert Custom Data Records with Session Management |
| `POST` | `/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}/actions` | Perform Session Action |

## Custom Field Definitions

| Method | Path | Summary |
|---|---|---|
| `GET` | `/custom-field-definitions` | List Custom Field Definitions |
| `POST` | `/custom-field-definitions` | Create Custom Field Definition |
| `GET` | `/custom-field-definitions/{customFieldId}` | Get Custom Field Definition |

## Device Documents

| Method | Path | Summary |
|---|---|---|
| `GET` | `/devices/{deviceId}/documents` | List Device Documents |
| `POST` | `/devices/{deviceId}/documents` | Upload Device Document |
| `GET` | `/devices/{deviceId}/documents/{documentId}` | Get Device Document |
| `DELETE` | `/devices/{deviceId}/documents/{documentId}` | Delete Device Document |

## Devices

| Method | Path | Summary |
|---|---|---|
| `GET` | `/connections/{connectionId}/devices` | List Devices for Connection 🧪 |
| `GET` | `/connections/{connectionId}/devices` | List Devices for Connection 🧪 |
| `POST` | `/custom-connections/{connectionId}/devices` | Create or update Device for Custom Connection 🧪 |
| `DELETE` | `/custom-connections/{connectionId}/devices/{deviceId}` | Delete Device |
| `GET` | `/devices` | List Devices |
| `GET` | `/devices/{deviceId}` | Get Device |
| `GET` | `/devices/{deviceId}/apps` | List Apps for Device |
| `GET` | `/personnel/{personnelId}/devices` | List Devices for Personnel |

## Events

| Method | Path | Summary |
|---|---|---|
| `GET` | `/events` | List Events |
| `GET` | `/events/{eventId}` | Get Event |
| `POST` | `/events/{eventId}/download-jobs` | Create Event PDF Download Job |
| `GET` | `/events/{eventId}/download-jobs/{jobId}` | Get Event PDF Export |

## Evidence

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/evidence` | List Evidence Items |
| `POST` | `/workspaces/{workspaceId}/evidence` | Create Evidence |
| `POST` | `/workspaces/{workspaceId}/evidence-files` | Upload Evidence Artifact File |
| `GET` | `/workspaces/{workspaceId}/evidence/{evidenceId}` | Get Evidence Item |
| `PUT` | `/workspaces/{workspaceId}/evidence/{evidenceId}` | Update Evidence |
| `DELETE` | `/workspaces/{workspaceId}/evidence/{evidenceId}` | Delete Evidence |
| `GET` | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts` | List Evidence Artifacts |
| `PUT` | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}` | Update Evidence Artifact |
| `DELETE` | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}` | Delete Evidence Artifact |
| `POST` | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}/actions` | Perform Evidence Artifact Action |

## Evidence Library

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/evidence-library` | List Evidence Library Items |
| `POST` | `/workspaces/{workspaceId}/evidence-library` | Create Evidence Library Item |
| `GET` | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | Get Evidence Library Item |
| `PUT` | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | Update Evidence Library Item |
| `DELETE` | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | Delete Evidence Library Item |
| `GET` | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}/versions/{versionId}` | Get Evidence Library Version |

## Frameworks

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/framework-requirements` | List Framework Requirements |
| `PUT` | `/workspaces/{workspaceId}/framework-requirements/{frameworkRequirementId}` | Update Framework Requirement |
| `GET` | `/workspaces/{workspaceId}/frameworks` | List Frameworks |
| `POST` | `/workspaces/{workspaceId}/frameworks` | Create Custom Framework |
| `PUT` | `/workspaces/{workspaceId}/frameworks/{frameworkId}` | Update Custom Framework |
| `GET` | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements` | List Framework Requirements |
| `POST` | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements` | Create Framework Requirements |
| `PUT` | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}` | Update Framework Requirement |
| `GET` | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}/controls` | List Controls for a Framework Requirement |

## Groups

| Method | Path | Summary |
|---|---|---|
| `GET` | `/groups` | List Groups |

## HRIS User Identities

| Method | Path | Summary |
|---|---|---|
| `GET` | `/custom-connections/{connectionId}/hris-user-identities` | List HRIS User Identities |
| `POST` | `/custom-connections/{connectionId}/hris-user-identities` | Create or Update HRIS User Identities |
| `GET` | `/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}` | Get HRIS User Identity |
| `DELETE` | `/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}` | Delete HRIS User Identity |

## Infrastructure User Identities

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/infrastructure-user-identities` | List Infrastructure User Identities |
| `GET` | `/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}` | Get Infrastructure User Identity |
| `GET` | `/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}/actions` | List Infrastructure User Identity Actions |
| `POST` | `/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}/actions` | Perform Infrastructure User Identity Action |

## Monitoring Test Tickets

| Method | Path | Summary |
|---|---|---|
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/ticket-links` | Link Monitoring Test Ticket |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets` | List Monitoring Test Tickets |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets` | Create Monitoring Test Ticket |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets/{ticketId}` | Get Monitoring Test Ticket |
| `DELETE` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets/{ticketId}` | Unlink Monitoring Test Ticket |

## Monitoring Tests

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/monitoring-tests` | List Monitoring Tests |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests` | Create Custom Monitoring Test |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/action-validate-recipe` | Validate Custom Monitoring Test Recipe |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}` | Get Monitoring Test |
| `PUT` | `/workspaces/{workspaceId}/monitoring-tests/{testId}` | Update Monitoring Test |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/action-retest` | Run Monitoring Test |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/codebase-exclusions` | List Monitoring Test Codebase Exclusions |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/codebase-exclusions` | Create Monitoring Test Codebase Exclusions |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/codebase-exclusions/action-delete` | Delete Monitoring Test Codebase Exclusions |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/exclusions` | List Monitoring Test Exclusions |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/exclusions` | Create Monitoring Test Exclusions |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/exclusions/action-delete` | Delete Monitoring Test Exclusions |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/failures` | List Monitoring Test Failures |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/passes` | List Monitoring Test Passes |
| `PUT` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/recipe` | Update Custom Monitoring Test Recipe |

## Personnel

| Method | Path | Summary |
|---|---|---|
| `GET` | `/personnel` | List Personnel |
| `GET` | `/personnel-search` | Search Personnel across all workspaces |
| `POST` | `/personnel/actions` | Reset Personnel Sync |
| `GET` | `/personnel/{personnelId}` | Get Personnel |
| `PUT` | `/personnel/{personnelId}` | Update Personnel |
| `GET` | `/workspaces/{workspaceId}/personnel-search` | Search Personnel within a workspace |
| `GET` | `/workspaces/{workspaceId}/scoped-personnel-counts` | Get Workspace Scoped Personnel Counts 🧪 |
| `GET` | `/workspaces/{workspaceId}/scoped-personnel-groups` | List Workspace Scoped Personnel Groups 🧪 |
| `POST` | `/workspaces/{workspaceId}/scoped-personnel-groups` | Add Personnel Group To Workspace Scope 🧪 |
| `PUT` | `/workspaces/{workspaceId}/scoped-personnel-groups` | Replace Workspace Scoped Personnel Groups 🧪 |
| `DELETE` | `/workspaces/{workspaceId}/scoped-personnel-groups/{groupId}` | Remove Personnel Group From Workspace Scope 🧪 |

## Policies

| Method | Path | Summary |
|---|---|---|
| `GET` | `/policies` | List Policies |
| `POST` | `/policies` | Create Policy |
| `GET` | `/policies/{policyId}` | Get Policy |
| `PUT` | `/policies/{policyId}` | Modify Policy |
| `GET` | `/policies/{policyId}/actions` | List Policy Actions |
| `POST` | `/policies/{policyId}/actions` | Perform Policy Action |
| `GET` | `/policies/{policyId}/approval-configuration` | Get Policy Approval Configuration |
| `POST` | `/policies/{policyId}/approval-configuration` | Add Review Group Configuration |
| `PUT` | `/policies/{policyId}/approval-configuration/{approvalConfigurationTier}` | Update Review Group Configuration |
| `DELETE` | `/policies/{policyId}/approval-configuration/{approvalConfigurationTier}` | Remove Review Group Configuration |
| `PUT` | `/policies/{policyId}/owner` | Assign Policy Owner |
| `GET` | `/policies/{policyId}/policy-versions` | List Policy Versions |
| `POST` | `/policies/{policyId}/policy-versions` | Create Policy Version |
| `GET` | `/policies/{policyId}/policy-versions/{policyVersionId}` | Get Policy Version |
| `PUT` | `/policies/{policyId}/policy-versions/{policyVersionId}/file` | Replace Policy Version File |

## Policy Languages

| Method | Path | Summary |
|---|---|---|
| `GET` | `/policies/{policyId}/policy-versions/{policyVersionId}/languages` | List Policy Version Languages |
| `GET` | `/policy-language-settings` | List Policy Language Settings |
| `GET` | `/policy-language-versions` | List Policy Language Versions |
| `GET` | `/policy-language-versions/{policyLanguageVersionId}` | Get Policy Language Version |

## Procurement Connection Mappings

| Method | Path | Summary |
|---|---|---|
| `GET` | `/connections/{connectionId}/vendor-mapping` | Get Vendor Mapping |
| `PUT` | `/connections/{connectionId}/vendor-mapping` | Update Vendor Mapping |

## Risk Documents

| Method | Path | Summary |
|---|---|---|
| `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents` | List Risk Documents |
| `POST` | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents` | Upload Risk Documents |
| `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents/{documentId}` | Get Risk Document |
| `DELETE` | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents/{documentId}` | Delete Risk Document |

## Risk Library

| Method | Path | Summary |
|---|---|---|
| `POST` | `/risk-library/action-copy` | Copies Risk Library Items to a Risk Register. |
| `GET` | `/risk-registers/{riskRegisterId}/risk-library` | List Risk Libraries |
| `GET` | `/risk-registers/{riskRegisterId}/risk-library/{riskLibraryId}` | Get Risk Library Item by ID. |

## Risk Notes

| Method | Path | Summary |
|---|---|---|
| `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes` | List Risk Notes |
| `POST` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes` | Create Risk Note |
| `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` | Get Risk Note |
| `PUT` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` | Update Risk Note |
| `DELETE` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` | Delete Risk Note |

## Risk Registers

| Method | Path | Summary |
|---|---|---|
| `GET` | `/risk-registers` | List Risk Registers |
| `POST` | `/risk-registers` | Create Risk Register |
| `GET` | `/risk-registers/{riskRegisterId}` | Get Risk Register |
| `PUT` | `/risk-registers/{riskRegisterId}` | Update Risk Register |
| `DELETE` | `/risk-registers/{riskRegisterId}` | Delete Risk Register |

## Risk Tickets

| Method | Path | Summary |
|---|---|---|
| `POST` | `/risk-registers/{riskRegisterId}/risks/{riskId}/ticket-links` | Link Risk Ticket |
| `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/tickets` | List Risk Tickets |
| `POST` | `/risk-registers/{riskRegisterId}/risks/{riskId}/tickets` | Create Risk Ticket |
| `DELETE` | `/risk-registers/{riskRegisterId}/risks/{riskId}/tickets/{ticketId}` | Unlink Risk Ticket |

## Risks

| Method | Path | Summary |
|---|---|---|
| `GET` | `/risk-categories` | List Risk Categories |
| `POST` | `/risk-categories` | Create Risk Category |
| `POST` | `/risk-categories/action-delete` | Delete Risk Categories |
| `GET` | `/risk-registers/{riskRegisterId}/insights` | Get Risk Insights |
| `GET` | `/risk-registers/{riskRegisterId}/risks` | List Risks |
| `POST` | `/risk-registers/{riskRegisterId}/risks` | Create Risk |
| `GET` | `/risk-registers/{riskRegisterId}/risks-posture-over-time` | Get Risk posture over time |
| `GET` | `/risk-registers/{riskRegisterId}/risks-report` | Download Risks report |
| `GET` | `/risk-registers/{riskRegisterId}/risks-search` | Search Risks by Risk Register |
| `GET` | `/risk-registers/{riskRegisterId}/risks-stats` | Get Risk statistics |
| `POST` | `/risk-registers/{riskRegisterId}/risks/action-delete` | Delete Risks |
| `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}` | Get Risk |
| `PUT` | `/risk-registers/{riskRegisterId}/risks/{riskId}` | Update Risk |
| `DELETE` | `/risk-registers/{riskRegisterId}/risks/{riskId}` | Delete Risk |
| `GET` | `/risk-settings` | Get Risk settings |
| `GET` | `/risks-search` | Search Risks |

## Standard Connections

| Method | Path | Summary |
|---|---|---|
| `GET` | `/aws-connections` | List AWS Connections |
| `POST` | `/aws-connections` | Create AWS Connection |
| `GET` | `/aws-connections/{connectionId}` | Get AWS Connection |
| `PUT` | `/aws-connections/{connectionId}` | Update AWS Connection |
| `DELETE` | `/aws-connections/{connectionId}` | Delete AWS Connection |
| `GET` | `/azure-connections` | List Azure Connections |
| `POST` | `/azure-connections` | Create Azure Connection |
| `GET` | `/azure-connections/{connectionId}` | Get Azure Connection |
| `PUT` | `/azure-connections/{connectionId}` | Update Azure Connection |
| `DELETE` | `/azure-connections/{connectionId}` | Delete Azure Connection |
| `GET` | `/gcp-connections` | List GCP Connections |
| `POST` | `/gcp-connections` | Create GCP Connection |
| `GET` | `/gcp-connections/{connectionId}` | Get GCP Connection |
| `PUT` | `/gcp-connections/{connectionId}` | Update GCP Connection |
| `DELETE` | `/gcp-connections/{connectionId}` | Delete GCP Connection |
| `GET` | `/gitlab-connections` | List GitLab Connections |
| `POST` | `/gitlab-connections` | Create GitLab Connection |
| `GET` | `/gitlab-connections/{connectionId}` | Get GitLab Connection |
| `PUT` | `/gitlab-connections/{connectionId}` | Update GitLab Connection |
| `DELETE` | `/gitlab-connections/{connectionId}` | Delete GitLab Connection |

## Tasks

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/tasks` | List Tasks |
| `POST` | `/workspaces/{workspaceId}/tasks` | Create Task |
| `GET` | `/workspaces/{workspaceId}/tasks/{taskId}` | Get Task |
| `PUT` | `/workspaces/{workspaceId}/tasks/{taskId}` | Update Task |
| `POST` | `/workspaces/{workspaceId}/tasks/{taskId}/actions` | Perform Task Action |
| `GET` | `/workspaces/{workspaceId}/upcoming-tasks` | List Upcoming Tasks |

## Ticketing Connections

| Method | Path | Summary |
|---|---|---|
| `GET` | `/ticketing-connections` | List Ticketing Connections |
| `GET` | `/ticketing-connections/{connectionId}/issue-types` | List Ticketing Connection Issue Types |
| `GET` | `/ticketing-connections/{connectionId}/issue-types/{issueTypeId}/fields` | List Ticketing Connection Issue Type Fields |
| `GET` | `/ticketing-connections/{connectionId}/lists` | List Ticketing Connection Lists |
| `GET` | `/ticketing-connections/{connectionId}/projects` | List Ticketing Connection Projects |
| `GET` | `/ticketing-connections/{connectionId}/teams` | List Ticketing Connection Teams |

## Uploads

| Method | Path | Summary |
|---|---|---|
| `POST` | `/upload-urls` | Request Upload URL |

## User Documents

| Method | Path | Summary |
|---|---|---|
| `GET` | `/users/{userId}/documents` | List User Documents |
| `POST` | `/users/{userId}/documents` | Upload User Document |
| `GET` | `/users/{userId}/documents/{documentId}` | Get User Document |
| `DELETE` | `/users/{userId}/documents/{documentId}` | Delete User Document |

## User's Assigned Policies

| Method | Path | Summary |
|---|---|---|
| `GET` | `/users/{userId}/assigned-policies` | Get User's Assigned Policy details |
| `POST` | `/users/{userId}/assigned-policies/{policyId}/action-acknowledge` | Acknowledge User's Assigned Policy |

## Users and Roles

| Method | Path | Summary |
|---|---|---|
| `GET` | `/roles` | List Roles |
| `GET` | `/roles/{roleId}` | Get Role |
| `GET` | `/roles/{roleId}/users` | List Users with Role |
| `GET` | `/users` | List Users |
| `GET` | `/users/{userId}` | Get User |

## Vendor Agent Reviews

| Method | Path | Summary |
|---|---|---|
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-links` | Provide Agent Review Trust Center Access Link 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-request-requirements` | Get Agent Review Trust Center Access Request Requirements 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-request-skips` | Skip Agent Review Trust Center Access Request 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-requests` | Request Agent Review Trust Center Access 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/agent` | Start Agent Review on Security Review 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessment-runs` | Start Agent Review Assessment 🧪 |
| `DELETE` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessment-runs/current` | Stop Agent Review Assessment 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/criteria-confirmations` | Confirm Agent Review Criteria 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/documents` | Add Agent Review Documents 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/finalizations` | Finalize Agent Review 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaire` | Get Agent Review Follow-up Questionnaire 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaire-sends` | Send Agent Review Follow-up Questionnaire 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaires` | Generate Agent Review Follow-up Questionnaire 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observation-suggestions` | Get Agent Review Observation Suggestions 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observation-suggestions` | Suggest Agent Review Observations 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/public-document-collections` | Collect Agent Review Public Trust Center Documents 🧪 |

## Vendor Criteria

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendor-criteria` | List Vendor Criteria |
| `POST` | `/vendor-criteria` | Create Vendor Criterion |
| `GET` | `/vendor-criteria/{criterionId}` | Get Vendor Criterion |
| `PUT` | `/vendor-criteria/{criterionId}` | Update Vendor Criterion |
| `DELETE` | `/vendor-criteria/{criterionId}` | Delete Vendor Criterion |
| `GET` | `/workspaces/{workspaceId}/vendor-criteria-creations` | List Vendor Criteria Creations |

## Vendor Documents

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendors/{vendorId}/documents` | List Vendor Documents |
| `POST` | `/vendors/{vendorId}/documents` | Upload Vendor Document |
| `GET` | `/vendors/{vendorId}/documents/{documentId}` | Get Vendor Document |

## Vendor Questionnaires

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendor-questionnaire-templates` | List Vendor Questionnaire Templates |
| `GET` | `/vendor-questionnaire-templates/{questionnaireId}/questions` | List Vendor Questionnaire Template Questions |
| `GET` | `/vendors/{vendorId}/questionnaires` | List Vendor Questionnaires |
| `POST` | `/vendors/{vendorId}/questionnaires` | Send Questionnaire to Vendor |
| `GET` | `/vendors/{vendorId}/questionnaires/{questionnaireId}` | Get Vendor Questionnaire |
| `GET` | `/vendors/{vendorId}/questionnaires/{questionnaireId}/questions` | List Vendor Questionnaire Questions |

## Vendor Risk Levels

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendor-risk-levels` | List Vendor Risk Levels |

## Vendor Security Review Assessments

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessments` | List Assessments 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessments-stats` | Get Assessments Stats 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessments/{assessmentId}` | Get Assessment 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/residual-risk` | Get Security Review Residual Risk 🧪 |
| `PUT` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/residual-risk` | Update Security Review Residual Risk 🧪 |

## Vendor Security Review Notes

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes` | List Notes 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes` | Create Note 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes/{securityReviewNoteId}` | Get Note 🧪 |
| `PUT` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes/{securityReviewNoteId}` | Update Note 🧪 |
| `DELETE` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes/{securityReviewNoteId}` | Delete Note 🧪 |

## Vendor Security Review Observations

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations` | List Observations 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations` | Create Observation 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations/{observationId}` | Get Observation 🧪 |
| `PUT` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations/{observationId}` | Update Observation 🧪 |
| `DELETE` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations/{observationId}` | Delete Observation 🧪 |

## Vendor Security Reviews

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendor-security-reviews` | List Vendor Security Reviews Across Vendors |
| `POST` | `/vendors/{vendorId}/security-questionnaires` | Upload Security Questionnaire |
| `GET` | `/vendors/{vendorId}/security-reviews` | List Vendor Security Reviews |
| `POST` | `/vendors/{vendorId}/security-reviews` | Create Vendor Security Review |
| `POST` | `/vendors/{vendorId}/security-reviews/with-file` | Create Vendor Security Review with File |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}` | Get Vendor Security Review 🧪 |
| `PUT` | `/vendors/{vendorId}/security-reviews/{securityReviewId}` | Update Vendor Security Review 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/actions` | List Security Review Actions 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/actions` | Perform Security Review Action 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/security-questionnaires` | List Security Review Questionnaires 🧪 |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/security-questionnaires` | Upload Security Questionnaire |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/summary/status` | Get Vendor Security Review Summary 🧪 |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/workflow` | Get Vendor Security Review Workflow 🧪 |

## Vendor Types

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendor-types` | List Vendor Types |
| `POST` | `/vendor-types` | Create Vendor Type |
| `PUT` | `/vendor-types/{vendorTypeId}` | Update Vendor Type |
| `DELETE` | `/vendor-types/{vendorTypeId}` | Delete Vendor Type |

## Vendors

| Method | Path | Summary |
|---|---|---|
| `GET` | `/vendors` | List Vendors |
| `POST` | `/vendors` | Create Vendor |
| `GET` | `/vendors-search` | Search Vendors |
| `GET` | `/vendors-stats` | Get Vendor Statistics |
| `GET` | `/vendors/{vendorId}` | Get Vendor |
| `PUT` | `/vendors/{vendorId}` | Update Vendor |
| `DELETE` | `/vendors/{vendorId}` | Remove Vendor |
| `PUT` | `/vendors/{vendorId}/inherent-risk` | Update Vendor Inherent Risk 🧪 |
| `POST` | `/vendors/{vendorId}/inherent-risk/action-classify` | Classify Vendor Inherent Risk 🧪 |
| `GET` | `/vendors/{vendorId}/inherent-risk/classification` | Get Vendor Inherent Risk Classification 🧪 |
| `GET` | `/vendors/{vendorId}/trust-overview` | Get Vendor Trust Center Overview |

## Version Control User Identities

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces/{workspaceId}/version-control-user-identities` | List Version Control User Identities |
| `GET` | `/workspaces/{workspaceId}/version-control-user-identities/{identityId}` | Get Version Control User Identity |
| `GET` | `/workspaces/{workspaceId}/version-control-user-identities/{identityId}/actions` | List Version Control User Identity Actions |
| `POST` | `/workspaces/{workspaceId}/version-control-user-identities/{identityId}/actions` | Perform Version Control User Identity Action |

## Workspaces

| Method | Path | Summary |
|---|---|---|
| `GET` | `/workspaces` | List Workspaces |
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}/workspace-group` | Get Control Workspace Group 🧪 |
