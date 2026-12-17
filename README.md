# drata-cli

One CLI for both Drata products: the Drata GRC API and the SafeBase Trust Center
API. Every Drata v2 operation has a curated command (the coverage test holds
it equal to the spec), and a generic `raw` namespace reaches every operation of
both APIs. Drata commands are top-level; SafeBase
commands live under `drata safebase` (see [SafeBase](#safebase)).

## Installation

```
cargo install --path .
```

The crate is `drata-cli`; the binary is named `drata`. After install it is on `$PATH` via `~/.cargo/bin`.

## Authentication

Credentials are stored in `~/.config/drata/credentials.json` as named profiles.
Each profile holds one block per backend (`drata`, `safebase`), each with an API
key and an explicit write-enable flag. This section covers the Drata block;
SafeBase is in [SafeBase](#safebase).

### Save a credential profile

```
# Read-only profile (default)
drata login --api-key YOUR_API_KEY --region us

# Write-enabled profile (required for any POST/PUT/DELETE)
drata login --api-key YOUR_API_KEY --region us --allow-writes --profile write

# EU tenant
drata login --api-key YOUR_API_KEY --region eu
```

### Verify your credential

```
drata whoami
drata auth     # shows diagnostics even without a configured key
```

### Credential precedence

1. `--api-key` CLI flag
2. `DRATA_API_KEY` environment variable
3. Profile from `credentials.json` (selected by `--profile` or `DRATA_PROFILE`, defaulting to `default`)

Regions: `us` (default), `eu`, `apac`.

### Write gate

Non-GET requests fail unless the resolved credential has `allow-writes: true`.
This prevents accidental mutation from a stray `DRATA_API_KEY` environment variable.
All mutating operations (POST/PUT/DELETE) also prompt for confirmation unless `--yes` is set.

```
# Writes require an allow-writes credential
drata --profile write vendor create --name "Acme Corp"

# Or pass --allow-writes at invocation time
drata --api-key $DRATA_API_KEY --allow-writes vendor create --name "Acme Corp"

# Skip confirmation for scripting
drata --profile write --yes vendor remove 42
```

## Logs

Logs are written to `~/.local/share/drata/logs/drata.log`. Control the level with
`-l / --log-level` (trace, debug, info, warn, error).

## Output format

Use `--output json`, `--output table`, or `--output auto` (default: table when TTY,
JSON when piped). Pass `--output json` to pipe results to `jq`.

## Curated resource commands

Each resource supports `--help` on both the resource and the verb.

### Vendors

```
drata vendor list
drata vendor list acme corp          # filter by name pattern
drata vendor get 123
drata vendor list --risk HIGH --impact-level MAJOR --expand documents customVendorType
drata vendor get 123 --expand latestSecurityReviews
drata vendor create --example        # every body field, from the spec
drata vendor create --name "Acme" --category SECURITY --risk LOW --type VENDOR --has-pii true
drata vendor create --name "Acme" --data @vendor.json    # customFields, vendorRelationshipContact
drata vendor update 123 --risk HIGH --clear-renewal-date
drata vendor remove 123
drata vendor upload 123 --file ./contract.pdf --type COMPLIANCE_REPORT
drata vendor questionnaire list 123
drata vendor questionnaire send 123 --email sec@vendor.com --questionnaire-id 5 --security-review-id 7 --email-content "Please complete"
drata vendor questionnaire get 123 5
drata vendor questionnaire questions 123 5
drata vendor search                  # all pages as rows
drata vendor search --facet <name>   # one page, whole {data, pagination, facets} envelope
drata vendor search --scheduled-questionnaire-status ENABLED --custom-field 7=yes
drata vendor trust-overview 123
```

#### Vendor security reviews

```
drata vendor security-review list 123
drata vendor security-review create 123 --example
drata vendor security-review get 123 <review_id>
drata vendor security-review update 123 <review_id> --example
drata vendor security-review actions 123 <review_id>
drata vendor security-review run-action 123 <review_id> --action <action>
drata vendor security-review create-with-file 123 --file ./soc2.pdf --title "SOC 2" --review-deadline-at 2027-01-01 --status IN_PROGRESS --type SOC_REPORT --document-type SOC_DOCUMENT
drata vendor security-review upload-questionnaire 123 --file ./answers.xlsx
drata vendor security-review questionnaires 123 <review_id>
drata vendor security-review note list 123 <review_id>              # also get | create | update | remove
drata vendor security-review observation list 123 <review_id>       # also get | create | update | remove
drata vendor security-review assessment list 123 <review_id>        # also get | stats
```

`--review-deadline-at` takes `YYYY-MM-DD` (sent as midnight UTC,
`YYYY-MM-DDT00:00:00.000Z`) or an RFC 3339 date-time; anything else exits 2.
`create-with-file` sends multipart; if the server answers 415 it re-sends once
as JSON with `file` base64-encoded (a 415 creates nothing). Without `--file`,
`--data` carries a base64 `file` and the body goes as JSON.

The agent workflow verbs start background jobs and print the 202 body; nothing
polls. Read progress with `workflow` and `summary`:

```
drata vendor security-review start-agent 123 <review_id>
drata vendor security-review confirm-criteria 123 <review_id> --example
drata vendor security-review start-assessment 123 <review_id>
drata vendor security-review stop-assessment 123 <review_id>
drata vendor security-review collect-public-documents 123 <review_id>
drata vendor security-review access-request-requirements 123 <review_id>
drata vendor security-review request-trust-center-access 123 <review_id> --example
drata vendor security-review provide-trust-center-access-link 123 <review_id> --data @link.json
drata vendor security-review skip-trust-center-access-request 123 <review_id>
drata vendor security-review add-documents 123 <review_id> --file ./a.pdf ./b.pdf
drata vendor security-review upload-questionnaire-to-review 123 <review_id> --file ./answers.xlsx
drata vendor security-review generate-follow-up-questionnaire 123 <review_id>
drata vendor security-review follow-up-questionnaire 123 <review_id>
drata vendor security-review send-follow-up-questionnaire 123 <review_id> --example
drata vendor security-review residual-risk 123 <review_id>
drata vendor security-review residual-risk set 123 <review_id> --residual-risk-level-id 4
drata vendor security-review observation-suggestion list 123 <review_id>
drata vendor security-review observation-suggestion create 123 <review_id>
drata vendor security-review finalize 123 <review_id> --example
drata vendor security-review summary 123 <review_id>
drata vendor security-review workflow 123 <review_id>
```

#### Vendor criteria, templates and risk levels

```
drata vendor-criteria list
drata vendor-criteria create --name "Data Security" --description "..." --vendor-risk-level-id 1 2 --severity high
drata vendor-criteria get <id>
drata vendor-criteria update <id> --clear-severity
drata vendor-criteria remove <id>
drata vendor-type list
drata vendor-type create --name SaaS
drata vendor-type update <id> --name "Cloud SaaS"
drata vendor-type remove <id>
drata vendor stats --expand status risk --include-archived
drata vendor inherent-risk set 123 --inherent-risk-level-id 2
drata vendor inherent-risk classify 123 --apply-to-vendor true
drata vendor inherent-risk classification 123
drata vendor-criteria-creation list <workspace_id>
drata vendor-questionnaire-template list
drata vendor-questionnaire-template questions <questionnaire_id>
drata vendor-risk-level list
drata vendor-security-review list      # security reviews across all vendors
```

### Risk Registers

Required to discover `riskRegisterId` before using `risk` commands.

```
drata register list
drata register get 1
drata register create --example
drata register create --name "Main Register" --description "Primary risk register"
drata register update 1 --name "Updated Name"
drata register remove 1
```

### Risks

```
drata risk list <register_id>
drata risk get <register_id> <risk_id>
drata risk create <register_id> --example
drata risk create <register_id> --title "Password Policies" --description "..." --treatment-plan MITIGATE --impact 4 --likelihood 3
drata risk update <register_id> <risk_id> --status CLOSED
drata risk update <register_id> <risk_id> --clear-vendor          # vendorId: null, the risk is internal again
drata risk list <register_id> --status ACTIVE --min-score 10 --expand owners
drata risk insights <register_id> --status ACTIVE --owner-id 7
drata risk upload <register_id> <risk_id> --file ./evidence.pdf            # one or more --file
drata risk upload <register_id> <risk_id> --file ./a.pdf ./b.pdf
drata risk remove <register_id> <risk_id>
drata risk search                                  # all pages as rows; --facet <name> for facet counts
drata risk search --risk-register-id 3 9           # only these registers (--register-id <id> searches one)
drata risk remove-many <register_id> --risk-id 2 RISK-003   # atomic, irreversible; 1 to 300
drata risk stats <register_id> --classification FINDINGS
drata risk posture <register_id> --months 6 --score-type RESIDUAL
drata risk report <register_id>                    # prints the signed CSV URL as JSON
drata risk note list <register_id> <risk_id>
drata risk note create <register_id> <risk_id> --comment "Reviewed"
drata risk note get <register_id> <risk_id> <note_id>      # also update | remove
drata risk library list <register_id> --expand controls
drata risk library get <register_id> <risk_library_id>
drata risk document list <register_id> <risk_id>            # also get | remove
drata risk library copy --bulk-action-type COPY_BY_IDS --register-id 1 --risk-id LIB-1   # irreversible; body types checked first (exit 2)
drata risk-category list --source CUSTOM
drata risk-category create --name "Vendor"
drata risk-category remove-many --id 4 5           # atomic, irreversible
drata risk-settings get
drata risk ticket list <register_id> <risk_id>
drata risk ticket link <register_id> <risk_id> https://example.atlassian.net/browse/SEC-1
drata risk ticket unlink <register_id> <risk_id> <ticket_id>
drata risk ticket create <register_id> <risk_id> --example
```

### Controls

```
drata control list <workspace_id>
drata control get <workspace_id> <control_id>                   # or code:DCF-37
drata control list <workspace_id> --has-evidence false --archived false --expand owners
drata control create <workspace_id> --example
drata control create <workspace_id> --name "Access Control" --description "..." --code "AC-1"
drata control update <workspace_id> <control_id> --name "Updated"
drata control requirements <workspace_id> <control_id> --framework-tag SOC_2
drata control compare <workspace_id> --control-ids 1 2 3
drata control note list <workspace_id> <control_id>        # also get | update | remove
drata control note create <workspace_id> <control_id> --comment "Reviewed"
drata control owner list <workspace_id> <control_id>
drata control owner add <workspace_id> <control_id> <user_id>
drata control owner set <workspace_id> <control_id> --owner-user-id 3 4   # replaces every owner
drata control owner remove <workspace_id> <control_id> <user_id>
drata control run-action <workspace_id> <control_id> --action markOutOfScope --rationale "Not applicable"
drata control reset-mappings <workspace_id> --control-id 2 3   # per-control results; exit 1 if any failed
drata control workspace-group <workspace_id> <control_id>      # beta
drata control ticket list <workspace_id> <control_id>
drata control ticket link <workspace_id> <control_id> https://example.atlassian.net/browse/SEC-1
drata control ticket unlink <workspace_id> <control_id> <ticket_id>
drata control ticket create <workspace_id> <control_id> --example
```

`ticket link` posts the URL to `<parent>/ticket-links`; Drata resolves the
ticketing provider from the URL. `ticket create` posts to `<parent>/tickets`
with `--connection-id` and repeatable `--field <FIELD> <TYPE> <VALUE>` (or
`--data`); the names and ids come from `drata ticketing-connection`:

```
drata ticketing-connection list
drata ticketing-connection projects <connection_id> [--search <text>]
drata ticketing-connection issue-types <connection_id> --project-id <id>
drata ticketing-connection issue-type-fields <connection_id> <issue_type_id> --project-id <id>
drata ticketing-connection lists <connection_id>
drata ticketing-connection teams <connection_id>
```

`projects`, `lists` and `teams` drain every `nextPage` page. A 503 (ticketing
system unavailable) or 422 prints the server's message.

### Devices

```
drata device list
drata device get <device_id>
drata device for-personnel <personnel_id>
drata device apps <device_id>
drata device upload <device_id> --file ./cert.pdf --type ANTIVIRUS_EVIDENCE
drata device document list <device_id> --type ANTIVIRUS_EVIDENCE
drata device document get <device_id> <document_id>
drata device document remove <device_id> <document_id>
```

### Personnel

```
drata personnel list
drata personnel get <personnel_id>
drata personnel update <personnel_id> --employment-status CURRENT_EMPLOYEE
drata personnel search                          # all pages as rows; --facet <name> for facet counts
drata personnel group list <workspace_id>       # scoped personnel groups
drata personnel group counts <workspace_id>
drata personnel group add <workspace_id> <group_id>
drata personnel group replace <workspace_id> --group-id 1 2
drata personnel group remove <workspace_id> <group_id>
drata personnel run-action --action reset-sync --personnel-id 4 5
drata personnel run-action --action reset-sync-all   # account-wide, irreversible; prints a preamble
drata group list
drata background-check create --user-id 7 --url https://bg.example/report/7 --filed-at 2026-12-01   # irreversible
```

`personnel run-action` resets IdP/HRIS sync status. `reset-sync` needs
`--personnel-id`; `reset-sync-all` takes none and resets every personnel record
in the account, so it prints a preamble on stderr (also under `--yes`) before
the confirm. `background-check create` marks the user compliant for the
Background Check requirement; the API has no op to delete or edit the record.

### Policies

```
drata policy list --status ACTIVE --reviewer-status READY_FOR_REVIEW --expand owner customFields
drata policy get <policy_id> --expand controls
drata policy create --example        # the EXTERNAL (JSON) shape; feed it back with --data @file
drata policy create --name "Security Policy" --owner-id 42 --source-type UPLOADED --description "..." --renewal-date 2027-01-01 --file ./policy.pdf
drata policy create --name "Security Policy" --owner-id 42 --source-type EXTERNAL --external-file-id 2055 --description "..." --renewal-date 2027-01-01
drata policy update <policy_id> --name "Updated Policy" --renewal-schedule ONE_YEAR --clear-disclaimer
drata policy actions <policy_id>
drata policy versions <policy_id> --current true
drata policy version <policy_id> <version_id> --expand downloadUrl
drata policy version create <policy_id> --example
drata policy version create <policy_id> --source-type UPLOADED --owner-id 42 --material-change false --renewal-date 2027-01-01 --file ./policy-v2.pdf
drata policy version replace-file <policy_id> <version_id> --file ./policy-v2.pdf --language fr-FR
drata policy run-action <policy_id> --action RequestChanges --reason "Update scope"   # Publish, Approve, OverrideApprove cannot be undone
drata policy approval-configuration get <policy_id>
drata policy approval-configuration add <policy_id> --name Legal --user-id 12 --consensus-rule ALL --timeline 7
drata policy approval-configuration update <policy_id> <tier_id> --name Legal --user-id 12 --consensus-rule ONE_OF --timeline 7
drata policy approval-configuration remove <policy_id> <tier_id>
drata policy owner set <policy_id> <user_id>
drata policy-language settings
drata policy-language list <policy_id> <version_id> --status published draft
drata policy-language versions --policy-id 7 --expand policy
drata policy-language get <id> --expand downloadPdfUrl
```

`policy update` has no `--owner-id`: `ownerId` is not a field of the modify
body, and the server ignored it. The owner changes through `policy owner set`. Custom fields go in `--data` as `customFields`.

### Evidence Library

The spec supersedes these with the Evidence Item operations (`drata evidence-item`
below); each verb's help names its replacement. An artifact source (`--file`,
`--file-key`, `--url`, `--ticket-url`, or `base64File` in `--data`) needs
`--filed-at` and `--renewal-schedule-type` (and `--owner-id` on create), and
`CUSTOM` needs `--renewal-date`.

```
drata evidence list <workspace_id> --status EXPIRED --expand controls
drata evidence get <workspace_id> <evidence_id>
drata evidence create <workspace_id> --example
drata evidence create <workspace_id> --name "SOC 2 Report" --renewal-schedule-type ONE_YEAR --filed-at 2026-11-01 --owner-id 42 --file ./report.pdf
drata evidence update <workspace_id> <evidence_id> --renewal-schedule-type SIX_MONTHS
drata evidence update <workspace_id> <evidence_id> --file ./report.pdf --filed-at 2026-11-01 --renewal-schedule-type CUSTOM --renewal-date 2027-06-01
drata evidence remove <workspace_id> <evidence_id>
drata evidence get-version <workspace_id> <evidence_id> <version_id>
```

### Evidence Items

The spec's Evidence tag manages Evidence Items, a different resource from the
Evidence Library above. `evidence-item remove` deletes the item and all its artifacts.

```
drata evidence-item list <workspace_id>
drata evidence-item get <workspace_id> <evidence_id>
drata evidence-item create <workspace_id> --example
drata evidence-item update <workspace_id> <evidence_id> --example
drata evidence-item remove <workspace_id> <evidence_id>
drata evidence-item upload <workspace_id> --file ./report.pdf      # prints the fileKey to pass to --file-key
drata evidence-item artifact list <workspace_id> <evidence_id>
drata evidence-item artifact update <workspace_id> <evidence_id> <artifact_id> --example
drata evidence-item artifact remove <workspace_id> <evidence_id> <artifact_id>
drata evidence-item artifact run-action <workspace_id> <evidence_id> <artifact_id> --example
```

### Upload URLs

```
drata upload-url create --purpose <purpose> [--workspace <id>]
drata upload-url create --purpose <purpose> --file ./report.pdf    # also PUTs the file; prints the objectKey
drata upload-url create --purpose evidence --workspace 1 --include-web-upload-url --add-to-evidence-id 8
```

### Access Reviews

Only one review period may be active on the account at a time. `app users set`
replaces the application's full user list: users omitted from it are removed.
`--user` takes three values and `--role` two, each repeatable, taken whole: an
identity id may contain `:` (an AWS ARN).

```
drata access-review app list
drata access-review app get <application_id>
drata access-review app create --name "Okta" --reviewer-id 42
drata access-review app update <application_id> --reviewer-id 42 43
drata access-review app remove <application_id>
drata access-review app users list <application_id>
drata access-review app users set <application_id> --user IDENTITY_ID USERNAME EMAIL --role IDENTITY_ID ROLE
drata access-review period list --status active
drata access-review period get <period_id>
drata access-review period create --starting-date 2026-11-01T00:00:00Z --ending-date 2026-12-01T00:00:00Z --application APP_ID:REVIEWER_ID
drata access-review period run-action <period_id> --action complete
drata access-review period app get <period_id> <review_app_id>
drata access-review period app update <period_id> <review_app_id> --reviewer-id 42
drata access-review period app run-action <period_id> <review_app_id> --action complete
drata access-review period app users <period_id> <review_app_id>
drata access-review period evidence-package <period_id>            # prints the signed URL, never downloads
```

### Standard Connections

`connection aws | azure | gcp | gitlab` share one verb set. Bodies carry cloud
credentials, so `create` and `update` take `--data @file` or `--data -` only and
reject inline JSON before any request. `--example` prints the provider's body skeleton.
`<connection_id>` is the numeric id, or the provider's natural key: `roleArn:<role ARN>`
(AWS), `subscriptionId:<subscription ID>` (Azure), `projectId:<project ID>` (GCP).
GitLab takes the numeric id only. Pass an ARN unencoded; the CLI encodes its `/`.

```
drata connection aws list
drata connection aws get <connection_id>
drata connection aws get roleArn:arn:aws:iam::123456789012:role/DrataAuditRole
drata connection aws create --example
drata connection aws create --data @aws-connection.json
drata connection aws update <connection_id> --data @aws-connection.json
drata connection aws remove <connection_id>
```

`connection vendor-mapping` reads and sets the vendor mapping of a procurement
connection (Ironclad, Tropic). The JSONata `vendorMapping` object goes through `--data`;
`--dry-run-mode false` makes Drata create and update vendors from the procurement records.

```
drata connection vendor-mapping get <connection_id>
drata connection vendor-mapping set <connection_id> --dry-run-mode true --vendor-type vendor supplier
drata connection vendor-mapping set <connection_id> --data @mapping.json
```

### Custom Connections

`hris-identity upsert` takes one record from its flags, or the whole array (1 to 1000
records) from `--data`, never both. Each record's result row carries its own
`statusCode`: every row prints, and the command exits 1 if any row is not 2xx, or if
fewer rows come back than records were sent.
`<user_identity_id>` is Drata's numeric id or `identity-id:<your id>`. `device list`
reads `/connections/<id>/devices`; `device upsert | remove` write the custom connection's
devices.

`record upsert` and `session upsert` take the whole body through `--data`:
`{"data": {...}}` for one record or `{"data": [{...}, ...]}` for many. The server answers
one row per record (one object for a single record): every row prints, and the command
exits 1 if any row has a non-2xx `statusCode` or an `error`, or carries none of `id`,
`statusCode` and `error`. It also exits 1, naming both counts, when the response holds
fewer rows than records sent (`[]` included): the missing records have no outcome, so a
script never reaches `session run-action --action complete` after an upsert it cannot
account for. Session records stay inactive until `session run-action
--action complete`, which permanently deletes every record of the resource that is not
in the session (irreversible; a stderr preamble says so before the confirm).

```
drata custom-connection list [--name <name>] [--workspace-id <id>] [--expand workspaces]
drata custom-connection get <connection_id>
drata custom-connection create --name HR --provider-type HRIS
drata custom-connection create --example
drata custom-connection update <connection_id> --description "HR feed"
drata custom-connection remove <connection_id>
drata custom-connection hris-identity list <connection_id>
drata custom-connection hris-identity get <connection_id> identity-id:emp-001
drata custom-connection hris-identity upsert <connection_id> --identity-id emp-001 --email jane@acme.com
drata custom-connection hris-identity upsert <connection_id> --data @identities.json
drata custom-connection hris-identity remove <connection_id> <user_identity_id>
drata custom-connection device list <connection_id> [--serial-number <sn>]
drata custom-connection device upsert <connection_id> --personnel-id email:jane@acme.com \
  --platform-name MACOS --platform-version 15.1 --serial-number <sn>
drata custom-connection device remove <connection_id> <device_id>
drata custom-connection record list <connection_id> <resource_id> [--session-id <id>]
drata custom-connection record upsert <connection_id> <resource_id> --data @records.json
drata custom-connection record update <connection_id> <resource_id> <record_id> --data '{"data": {...}}'
drata custom-connection record remove <connection_id> <resource_id> <record_id>
drata custom-connection session list <connection_id> <resource_id> [--status ACTIVE]
drata custom-connection session upsert <connection_id> <resource_id> <session_id> --data @records.json
drata custom-connection session run-action <connection_id> <resource_id> <session_id> --action complete
drata custom-connection resource-attribute <workspace_id> <connection_id> <resource_id>
drata custom-field list
drata custom-field get <custom_field_id>
drata custom-field create --example
```

### Identities

`infrastructure-identity` and `version-control-identity` share one verb set.

```
drata infrastructure-identity list <workspace_id>
drata infrastructure-identity get <workspace_id> <identity_id>
drata infrastructure-identity actions <workspace_id> <identity_id>
drata infrastructure-identity run-action <workspace_id> <identity_id> --example
drata version-control-identity list <workspace_id>      # same verbs: get | actions | run-action
```

### Compliance Check Exclusions

Per-item results print every row; the command exits 1 if any row failed.

```
drata compliance-check-exclusion list <workspace_id>
drata compliance-check-exclusion create <workspace_id> --example
drata compliance-check-exclusion remove <workspace_id> --target-id 1 2 --compliance-check <check>
```

### Frameworks

```
drata framework list <workspace_id>
drata framework create <workspace_id> --example
drata framework create <workspace_id> --name "SOC 2" --short-name "SOC2" --description "..."
drata framework update <workspace_id> <framework_id> --name "Updated" --short-name "UPD"
drata framework requirements <workspace_id> <framework_id>
drata framework requirement controls <workspace_id> <framework_id> <requirement_id>
drata framework requirement list <workspace_id> --framework-tag SOC_2   # workspace-wide
drata framework requirement create <workspace_id> <framework_id> --code CC1.1 --name "Control environment"
drata framework requirement update <workspace_id> <framework_id> <requirement_id> --name "Updated"
drata framework requirement update-legacy <workspace_id> <requirement_id> --data @custom-fields.json   # superseded by `update`
```

### Tasks

```
drata task list <workspace_id>
drata task get <workspace_id> <task_id>
drata task create <workspace_id> --title "Rotate keys" --due-date 2027-01-15
drata task update <workspace_id> <task_id> --clear-assignee-id
drata task run-action <workspace_id> <task_id> --action complete
drata task upcoming <workspace_id>
```

### Assets

```
drata asset list
drata asset list --limit 50     # stop after 50 assets
drata asset get <asset_id>
drata asset create --example
drata asset create --name "Server" --description "..." --asset-type PHYSICAL --asset-class-types HARDWARE COMPUTE --owner-id 42
drata asset update <asset_id> --asset-type VIRTUAL
drata asset remove <asset_id>
```

### Company

```
drata company get
```

### Workspaces

```
drata workspace list
drata workspace list --expand frameworks personnelScope
```

### Users and Roles

```
drata user list
drata user get <user_id>
drata user roles
drata user role <role_id>
drata user role-users <role_id>
drata user assigned-policy list <user_id|email:addr> --expand policy
drata user assigned-policy acknowledge <user_id|email:addr> <policy_id>... --accepted-at 2026-12-01T00:00:00.000Z   # irreversible
drata user document list <user_id>                  # also get | remove
drata user document upload <user_id> --file ./training.pdf --type SEC_TRAINING
drata user document upload <user_id> --file-key <key> --type SEC_TRAINING --completion-date 2026-12-01
```

`assigned-policy acknowledge` sends one POST per policy, prints a result per
policy, keeps going after a failure and exits 1 if any failed. It acts for any
user the key reaches, and Drata has no op to undo it; after a lost response,
read back with `list` before retrying.

### Monitoring Tests

```
drata monitor list <workspace_id>
drata monitor get <workspace_id> <test_id>
drata monitor update <workspace_id> <test_id> --enabled false
drata monitor update <workspace_id> <test_id> --clear-description
drata monitor list <workspace_id> --check-result-status FAILED --test-source CUSTOM
drata monitor exclusions <workspace_id> <test_id>
drata monitor failures <workspace_id> <test_id> --include-exclusions   # prints {data, lastCheck}; table mode prints lastCheck above the rows
drata monitor passes <workspace_id> <test_id>
drata monitor create <workspace_id> --example
drata monitor validate-recipe <workspace_id> --example     # exits 1 when the recipe is invalid
drata monitor recipe <workspace_id> <test_id> --example
drata monitor retest <workspace_id> <test_id>              # 409 and 429 print the server's message, never retried
drata monitor exclusion create <workspace_id> <test_id> --example
drata monitor exclusion remove <workspace_id> <test_id> --exclusion-id 10 11
drata monitor codebase-exclusion list <workspace_id> <test_id>
drata monitor codebase-exclusion create <workspace_id> <test_id> --example
drata monitor codebase-exclusion remove <workspace_id> <test_id> --exclusion-id 10
drata monitor ticket list <workspace_id> <test_id>
drata monitor ticket get <workspace_id> <test_id> <ticket_id>              # or externalTicketId:<KEY>
drata monitor ticket link <workspace_id> <test_id> https://example.atlassian.net/browse/SEC-1
drata monitor ticket unlink <workspace_id> <test_id> externalTicketId:SEC-1
drata monitor ticket create <workspace_id> <test_id> --example
```

Exclusion `create` and `remove` print every per-item result row and exit 1 if any row failed.

### Audits

```
drata audit list <workspace_id>
drata audit get <workspace_id> <audit_id>
drata audit get <workspace_id> <audit_id> --expand dcfSuggestionsSummary
drata audit create <workspace_id> --framework-type SOC_2_TYPE_2 --start-date 2026-01-01 --end-date 2026-12-31
drata audit personnel <workspace_id> <audit_id> --type CURRENT_WITHIN_DATE_RANGE --expand user
drata audit request-owners <workspace_id> <audit_id> --exclude-user-id 7
```

`audit create` cannot be undone: the API has no op that deletes an audit, and a
retry without `--connection-id` creates a second one.

#### Audit requests

`controls` pages at 50, its op's maximum. `map-controls`, `unmap-controls`,
`evaluate-evidence`, `evidence-analysis` and `decide-evidence-analysis` are beta.
`evaluate-evidence` answers 202 with one row per request and is not polled: every
row prints, a `FAILED` row exits 1, `SKIPPED` does not. Follow it with
`evidence-analysis` or `list --expand evidenceAnalysisSummary`.

```
drata audit request list <workspace_id> <audit_id> --status OUTSTANDING --expand evidenceAnalysisSummary
drata audit request get <workspace_id> <audit_id> <request_id> --expand controls evidenceAnalysisSummary
drata audit request controls <workspace_id> <audit_id> <request_id>
drata audit request map-controls <workspace_id> <audit_id> <request_id> --control-id 4 5
drata audit request unmap-controls <workspace_id> <audit_id> <request_id> --control-id 4
drata audit request evidence <workspace_id> <audit_id> <request_id> --type POLICIES --expand controls
drata audit request evaluate-evidence <workspace_id> <audit_id> --request-id 1 2 3
drata audit request evidence-analysis <workspace_id> <audit_id> <request_id>
drata audit request decide-evidence-analysis <workspace_id> <audit_id> <request_id> --action ACCEPT_AS_IS --reason "reviewed"
```

#### Audit request DCF suggestions (beta)

AI-suggested controls (DCFs) for audit requests. `generate` answers 202 and is not
polled: read progress with `audit get --expand dcfSuggestionsSummary`. `generate`
and `accept` print every per-request row and exit 1 if any row failed.

```
drata audit request dcf-suggestion generate <workspace_id> <audit_id> --request-id 1 2 3
drata audit request dcf-suggestion accept <workspace_id> <audit_id> --request-id 1 2 --confidence-level high
drata audit request dcf-suggestion accept <workspace_id> <audit_id> --all-requests
drata audit request dcf-suggestion list <workspace_id> <audit_id> <request_id> --status pending
drata audit request dcf-suggestion get <workspace_id> <audit_id> <request_id> <suggestion_id>
drata audit request dcf-suggestion run-action <workspace_id> <audit_id> <request_id> <suggestion_id> --action accept
```

### Events

```
drata event list --created-at-start 2026-12-01T00:00:00Z --created-at-end 2026-12-02T00:00:00Z
drata event list --type POLICY_DOWNLOADED --user-id 42 --expand user
drata event list --no-user --created-at-start 2026-12-01T00:00:00Z   # events with no user (userId sent blank)
drata event get <event_id> --expand metadata
drata event list --all       # stream all pages as NDJSON
drata event list --limit 100 # stop after 100 events
drata event download-job create <event_id> --allow-writes                    # start a PDF job, print it
drata event download-job create <event_id> --save ./event.pdf --allow-writes # wait, then download
drata event download-job create <event_id> --wait --timeout 600 --allow-writes
drata event download-job get <event_id> <job_id>
drata event download-job get <event_id> <job_id> --save ./event.pdf --force
```

`download-job create` is a POST, so it needs a write-enabled key. `--wait`
polls the job every 2 seconds until it is `Completed` or `Failed`, printing
each status on stderr; `--save` implies `--wait`. `--timeout` (default 300
seconds) is one deadline over every poll and rate-limit wait; on expiry the
command exits 1 naming the job id. `--save` downloads the job's signed `result`
URL without the Drata key into a partial file of its own (`<path>.<uuid>.partial`)
and publishes it when done. It refuses an existing file unless `--force`, both
before the download and when publishing (a file that appeared meanwhile is never
replaced), and prints a summary instead of the job. No `--save` output or error
carries the URL's query string (the signature): a malformed or `Failed` job
prints with its `result` redacted, and a storage error body has the query
values scrubbed. A `Failed` job exits 1, and `get --save` on a job that is not
`Completed` exits 1 naming its status.

## Request body skeletons (--example)

Every `create` command supports `--example` to print a spec-derived JSON skeleton
and exit without making any API call. Useful for understanding required fields:

```
drata vendor create --example
drata risk create 1 --example
drata register create --example
drata asset create --example
```

Example output for `vendor create --example`:

```json
{
  "name": "Example Vendor",
  "category": "SECURITY",
  "risk": "LOW",
  "status": "ACTIVE",
  "url": "https://vendor.example.com",
  "notes": "Free-form notes about this vendor"
}
```

## Request bodies (--data)

Every command that sends a JSON body takes `--data <json|@file|->`: inline
JSON, a file, or stdin. `--data` is the starting body and each flag given on the
command line overwrites its key; a flag's default never does, and an explicit
`null` in `--data` is sent as `null`. Required fields, the confirm prompt and
any destructive-action warning are checked against the merged body, so a
field can come from either. Bodies that carry credentials (`connection ...
create | update`, `provide-trust-center-access-link`) take `@file` or `-` only.

```
drata vendor update <id> --data @vendor.json --name "Acme Corp"
drata risk update <register_id> <risk_id> --data '{"vendorId": null}'
```

Nullable fields with a flag also take `--clear-<field>`, which sends `null`.

## Multipart uploads (--file)

Operations that upload documents accept `--file <path>`. Supported on vendor upload,
risk upload (one or more files), device upload (requires `--type`), policy create,
evidence create/update. Each endpoint sends the spec's required scalar fields
alongside the file (e.g. device documents send `type`, risk documents send the
files under the `files` part).

Via `raw`, multipart is available for both POST and PUT operations:

```bash
# device document upload: file part `file` plus a `type` scalar field
drata raw POST /devices/123/documents --file ./cert.pdf --field type=ANTIVIRUS_EVIDENCE --allow-writes --yes
# evidence update is PUT multipart; --file-field overrides the part name when needed
drata raw PUT /workspaces/1/evidence-library/9 --file ./report.pdf --allow-writes --yes
# array-valued file part (e.g. risk documents use `files`)
drata raw POST /risk-registers/1/risks/2/documents --file-field files --file ./a.pdf ./b.pdf --allow-writes --yes
```

## Expanding sub-collections (--expand)

Many list and get commands accept `--expand` to fetch sub-resources inline:

```
drata vendor list --expand questionnaires contacts
drata control get <workspace_id> <control_id> --expand requirements
```

## Sorting and counting (--sort, --sort-dir, --count)

Every list whose operation sorts takes `--sort <field>` (the operation's own
sort fields from the spec, e.g. `createdAt`) and `--sort-dir ASC|DESC`. Lists
whose operation can report a total also take `--count`, which makes one request
and prints `{"totalCount": N}` instead of the items:

```
drata vendor list --sort updatedAt --sort-dir DESC
drata event list --count
```

## Streaming all pages (--all)

Every cursor-paginated list takes `--all`, which streams pages as NDJSON (one JSON object
per line) instead of printing one `{"data": [...]}` document. Suitable for piping to `jq`
or further processing:

```
drata vendor list --all | jq '.name'
drata personnel list --all > personnel.ndjson
drata event list --all | grep '"type":"USER_LOGIN"'
```

`--all` conflicts with `--count`, and on the `search` commands with `--facet` (facets
come from one page's envelope). `monitor failures | passes --all` streams the rows only;
the envelope's `lastCheck` prints with the buffered output.

A list without `--all` or `--limit` still fetches every page, which on a large
tenant means thousands of requests. `asset list` and `event list` take
`--limit N` to stop once N items are in hand. Every request
draws from a request budget (`src/client/budget.rs`): every drata process run by the
same user on the host shares one token bucket per backend and region, stored in a
file under that user's XDG cache dir (`~/.cache` unless `XDG_CACHE_HOME` says
otherwise). It admits a burst, then refills at the configured rate. Set the rate with
`--requests-per-minute`, or with `DRATA_REQUESTS_PER_MINUTE` (the flag wins; a value
outside the accepted range is a usage error). The highest accepted rate leaves room
for the burst, so one budget alone stays under Drata's per-IP rate limit. The budget
covers one user on one host: other users on this host, and other hosts behind the
same egress IP, are not seen, so size the rate for the share this budget should use. A corrupt or
unwritable state file fails closed with an error rather than sending unbudgeted.

A 429 waits out the server's `Retry-After` (up to `MAX_RETRY_DELAY_SECS` in
`src/client.rs`) with a notice on stderr. The flag `--no-retry-429`, or the env var
`DRATA_NO_RETRY_429`, turns that off: a 429 becomes an immediate error naming the `Retry-After` value.

## The raw namespace

`raw` reaches any operation by method and path, for advanced use cases or an
operation a spec refresh added before its command lands:

```
drata raw GET /vendors
drata raw GET /vendors --query page=1 size=20
drata raw GET /workspaces/{workspaceId}/audits/{auditId}/requests
drata raw POST /vendors --data '{"name":"Acme"}' --allow-writes
drata raw POST /vendors --data @body.json --allow-writes --yes
drata raw POST /vendors --data - --allow-writes --yes  < body.json
drata raw --example POST /risk-registers  # print skeleton from spec
```

Non-GET `raw` calls are subject to the same write guardrail and confirmation prompt
as curated commands.

## SafeBase

Everything under `drata safebase` calls the SafeBase Trust Center REST API
(`app.safebase.io`, single region), with its own credential. The Drata commands
above are unchanged.

- Needs a SafeBase plan with API access and an API key
- A SafeBase-only user (no Drata key) can run every `drata safebase` command
- `drata auth` and `drata whoami` print the Drata lines first, then an indented `safebase:` block

### Credential

```
drata safebase login --api-key YOUR_SAFEBASE_KEY                  # read-only
drata safebase login --api-key YOUR_SAFEBASE_KEY --allow-writes   # write-enabled
drata safebase logout
```

- `login` replaces only the profile's `safebase` block; `drata login` replaces only the `drata` block
- `logout` removes only its own block; a profile left with no block is removed
- Key precedence: `--api-key`, then `SAFEBASE_API_KEY`, then the profile's `safebase` block, then an error naming the backend and profile
- A profile with no `safebase` block never falls back to the Drata key
- `DRATA_PROFILE` / `--profile` select the profile for both backends

### Write gate

- Per backend: a non-GET request needs `--allow-writes` or the profile block's `allow-writes: true`
- The profile flag counts only when the key came from that profile. A key from `--api-key` or `SAFEBASE_API_KEY` is read-only unless `--allow-writes` is passed
- Non-GET calls also prompt for confirmation unless `--yes` is set
- SafeBase can mint keys without write scopes; it enforces them server side (a 403 naming the missing scope)
- `--region` is Drata-only: passing it to a `safebase` command is an error, and `DRATA_REGION` is ignored
- On `auth` / `whoami`, `--api-key` and `--allow-writes` apply to the Drata lines only

### credentials.json shape

```json
{
  "profiles": {
    "default": {
      "drata":    { "api-key": "...", "region": "us", "allow-writes": false },
      "safebase": { "api-key": "...", "allow-writes": false }
    }
  }
}
```

- Both blocks are optional; a profile needs at least one
- An older flat profile (`api-key`, `region`, `allow-writes`) reads as a `drata` block, in memory. A profile mixing flat fields and a nested block is an error naming the profile
- A read never rewrites the file. The first `login` or `logout` that changes the file's shape copies the original to `credentials.json.pre-safebase` (mode 0600)
- Rollback to a binary that only knows the flat shape: `mv ~/.config/drata/credentials.json.pre-safebase ~/.config/drata/credentials.json`

### Raw

Any of the SafeBase operations is reachable with `raw`, same flags as `drata raw`
(including PATCH, through the same write guard and confirm prompt):

```
drata safebase raw GET /organizations
drata safebase raw PATCH /document/<id> --data '{"name":"SOC 2 report"}' --allow-writes
drata safebase raw --example POST /documents/upload     # skeleton from the SafeBase spec, no key needed
drata safebase raw POST /questionnaires --file ./qnr.xlsx --file-field qnr --field accountId=<uuid> --field productId=default --allow-writes --yes
```

### Curated reads

```
drata safebase account list [--all]
drata safebase account get <id>
drata safebase account url <id>
drata safebase member list --email <e> [--sfdc-account-id <id>]
drata safebase document list [--all] [--query <q>]
drata safebase document get <id> [--external]
drata safebase document types
drata safebase request list [--status pending|approved|declined]
drata safebase kb search [<query>] [--all]
```

- Lists fetch every page and print rows; `--all` streams NDJSON instead
- A page that is malformed, empty before the end, repeated, or past the count is an error, never a silent truncation
- A failure mid-stream under `--all` exits non-zero and names the page; lines already written stay written
- `account url` prints the bare URL, for `$(...)`

### Curated writes

```
drata safebase request approve <request-id> --account-id <uuid>
drata safebase request decline <request-id> [--message <text> | --notify]
drata safebase member add <account-id> --email <e> --first-name <f> --last-name <l> [--message <text> | --notify]
drata safebase member remove <account-id> --email <e>...
drata safebase kb add --data <json>
drata safebase kb update <id> --data <json>
drata safebase document upload <file> --name <n> [--type <t>] [--replace <document-id>] [--external-id <uuid>]
```

- Email is opt-in: `--message <text>` sends SafeBase's email with the text, `--notify` sends it with none, neither sends no email
- `member add` takes one member per call; bulk adds go through `raw`
- Approving a request that also creates an account in the same call is raw-only
- Everything without a curated verb (organization, products, tags, webpages, questionnaires, account writes) is reachable through `raw`

### Document upload

`document upload` runs three steps: request an upload, PUT the bytes to the returned signed URL, then create (or replace) the document.

- Checked locally before any request: file size within the spec's limit, and a MIME type in the spec's enum
- The signed-URL request carries no SafeBase key, no `Authorization`, and follows no redirects
- `--external-id` must be a UUID; default is a fresh v4. `document get <id> --external` looks a document up by it
- `--replace` keeps the document's id; name, external id, checksum and size take the new file's values. Type, expiry, `aiOptOut` and products survive; tags are untested
- Outcomes:
  - upload request or byte send fails: no document exists; non-zero exit, `fileId` printed (SafeBase has no op to delete an upload)
  - the create step returns an HTTP error: no document exists; non-zero exit
  - the create step times out or the connection drops: the CLI looks the document up once by external id. If found with the same size and checksum, it prints the document, warns, and exits 0
  - not found, or found with a different size or checksum: non-zero exit with `outcome unknown`, `fileId` and `externalId` printed
- The create step is never retried automatically

## Live verification

The `drata verify` subcommand implements a disposable create-verify-delete pass
against a live tenant using `zzz-clitest-<uuid>` object names. This is a manual
step intended to record wiremock fixtures; it requires a write-enabled credential
and must NOT be run in CI.

## Spec coverage

The committed specs, `spec/drata-openapi-v2.json` and `spec/safebase-openapi-v1.json`,
anchor `--example` skeletons, the conformance tests and the coverage test.
Curated coverage of the Drata spec is complete: `cargo test --test coverage -- --nocapture`
prints it, and the test fails unless it equals the spec.

### Refreshing the Drata spec

`spec/drata-openapi-v2.json` is fetched from Drata's developer docs by
`bin/refresh-spec` (stdlib Python), run through otto:

```
otto spec-refresh            # fetch the live spec and rewrite spec/drata-openapi-v2.json
otto spec-refresh --check    # compare only: print added/removed/changed ops (refs resolved), exit 1 on any difference
otto spec-refresh --index-only   # offline: regenerate docs/drata/endpoint-index.md from the embedded spec
```

A refresh also rewrites `docs/drata/endpoint-index.md` from the new spec.
`--check` additionally exits 1, naming the file, when the committed index
differs from what the embedded spec generates. `--index-only` never touches
the network.

`--check` resolves every operation's `$ref`s (params, request body, responses,
transitively) before comparing, so a change only inside a `components` schema
is reported against each op that uses it, naming what changed (params, body,
response, status codes, metadata). A changed, added or removed component no op
references is reported on its own line.

`--check` never writes, and `--check --index-only` is a usage error (exit 2).
The fetched spec must carry `openapi`, `info.version`, `servers[].url` and
`paths`; a page-data shape missing any of them exits 1 naming the key, and both
the committed spec and the index stay untouched (both are rendered before
either is written). Neither form runs in
`otto ci`, so CI never depends on Drata's docs site. A refresh that adds an
operation leaves `raw_only_is_empty` red until the operation's command and
command-table row land.

## Development

```
otto ci       # full CI: lint + bloat + clippy + fmt + test
otto test     # tests only
otto cov      # test with llvm-cov coverage
otto build    # release binary
```

CI requires a green `otto ci` before any commit. Coverage equals the spec: the
`tests/coverage.rs` integration test counts curated operations from the command
table in `tests/commands/table.rs` (one row per operation, each dispatched
against wiremock by `tests/commands.rs`). `curated_coverage_is_complete` fails
unless every spec operation has a row, and `raw_only_is_empty` fails printing
each `METHOD path` that has none. There is no exemption list. A new curated
command needs a row, or `tests/commands.rs` fails.

The conformance tests (`tests/conformance.rs`) check every row against the spec:
query params sent, `--data` on JSON bodies, body keys, content types, path-id
encoding, enum values, `--example` bodies, `--clear-*` flags, beta and superseded
labels, page sizes, and `--all` (NDJSON) on every cursor list. Each test fails when it
judges no row, so a harness that observes nothing never passes.

## Breaking changes

This release changes these command lines:

- `ticket link` and `ticket create` target the live endpoints (`<parent>/ticket-links`, `<parent>/tickets`)
- `ticket link --ticket-url` is removed; the ticket URL is a positional argument
- `policy update --owner-id` is removed (use `policy owner set`)
- `access-review app users set --user` / `--role` take separate argv values (repeat per user) instead of `:`-joined strings
- `vendor security-review create-with-file` no longer prints a `drata raw` hint on 415; it retries as JSON
- every path id the spec types as a number refuses a non-numeric or zero value with exit 2 before any request (e.g. `vendor get v1`, `monitor get ws1 2`, `connection gitlab get x`, which exited 1 before); this includes control and risk ticket ids
- `register create --owner-ids` / `--workspace-ids` with no values is a parse error (create has nothing to clear)
- commands that already took `--data` now merge it with flags instead of rejecting the combination
- flags that took free strings now take the spec's enum values (`--expand`, vendor `--category` / `--risk` / `--status`, and others); a value outside the spec exits 2
