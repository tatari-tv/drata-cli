# Design Document: drata-cli full conformance with the live Drata v2 API

**Author:** Scott Idler
**Date:** 2026-12-13
**Status:** Implemented
**Review Passes Completed:** 5/5

## Summary

drata-cli is behind Drata's live API and wrong against parts of the spec it embeds. This plan does six things:

- refreshes the spec (308 -> 345 ops) and repairs the ticket commands that live changes broke
- fixes every finding from a per-op audit of the 227 curated commands (4 high, 55 med, 22 low)
- curates all 120 raw-only ops
- closes the open SafeBase shakedown defects
- adds tests that fail when any of it regresses
- ships the result, proves it live, and moves the one downstream caller onto it

Nothing is parked.

## Problem Statement

### Background

- 2026-12-13, Scott: acknowledging a policy needed `drata raw`. The handoff `docs/handoff/curate-raw-only-operations.md` asked to curate the 81 raw-only ops
- Scott then asked whether anything had compared the REST API against the CLI. Nothing had: the command table checks only method + path on the wire (`tests/commands.rs`)
- Same day, five read-only audits ran (no repo edits, no Drata writes):
  - live spec vs embedded spec. The live spec is pulled from `https://developers.drata.com/page-data/openapi/reference/v2/overview/page-data.json`, `result.data.contentItem.data.redocStoreStr` -> `definition.data`
  - four per-op audits of every curated command against `spec/drata-openapi-v2.json`: query params, path params, bodies, enums, content types, responses, beta/deprecated labels, help and `--example`
- Results:
  - live spec: 345 ops, 39 added, 2 removed. Of the 306 ops in both, 65 changed in params, body, success response, status codes, summary, description, operationId or OAuth scope (Appendix C). Almost every op's error-response schemas changed too. Schemas 747 -> 820; tags 51 -> 55
  - per-op audit: 227 curated ops, 4 high, 55 med, 22 low: 81 rows in Appendix B. Seven rows are cross-cutting
- Open defects from `docs/shakedown-v0.3.0.md` (SafeBase): items 3-7. Items 1-2 shipped in [PR #21](https://github.com/tatari-tv/drata-cli/pull/21)
- Live read, 2026-12-13, read-only key, `GET /users/572/assigned-policies?size=2`: `{data: [...], pagination: {cursor}}`; rows carry `id`, `acceptedAt` (null), `createdAt`, `updatedAt`, `sourceType`, `details`, `policyId`, `policyVersionId`

### Problem

- **Broken against live Drata:**
  - `ticket link` POSTs `{ticketUrl}` to `<parent>/tickets`, which is now "Create Ticket". Linking moved to `<parent>/ticket-links`
  - `ticket create` calls `.../tickets/action-create` for risks and monitors; both ops are gone
  - `DELETE .../monitoring-tests/{testId}/tickets/{ticketId}` now takes `externalTicketId:<KEY>` too
- **Wrong against the embedded spec (high):**
  - B4-01: `policy update --owner-id` sends `ownerId`, not a field of `PolicyModifyRequestPublicV2Dto` (`src/resources/policy.rs`)
  - B4-02: `policy create --source-type EXTERNAL` cannot send the required `externalFileId`
  - B4-03: `evidence update --file` cannot send the `filedAt`, `ownerId`, `renewalDate` a file artifact requires
  - B4-04: `evidence create --renewal-schedule-type CUSTOM` cannot send the required `renewalDate`
- **Cross-cutting gaps:**
  - no `--sort` / `--sort-dir` on lists except the DCF suggestions list (B1-07, B2-01, B3-02, B4-28)
  - path ids unencoded in the older modules (B1-13, B3-01, B4-35). The spec accepts `email:`, `code:DCF-37`, `RISK-001`, `role:` forms
  - create/update on vendor, risk, control, policy, asset, evidence library, personnel have no `--data`; most optional body fields are unreachable, and several `--example` outputs print fields the command cannot send
  - many list filters have no flag; `event list` has none
  - `drain_pages` skips a page with no array `data` and treats a missing cursor as the end, so a malformed page truncates silently
  - an empty 200 body fails JSON parsing; only 204 maps to null
  - `get_all` keeps only `data[]`, so `monitor failures | passes` drop `lastCheck`
  - beta and superseded labels missing from help
- **Not curated:** 120 ops are raw-only against the live spec (81 June-era + 39 new)
- **Nothing stops recurrence:** `CURATED_FLOOR` is a `>=` floor, and no test compares flags, bodies, enums or examples against the spec

### Goals

Every goal traces to Scott, 2026-12-13: "make sure to wrap fixing everything into the plan. make it be phases. I want everything fixed and implemented. leave nothing undone, half-measure, deferred, whatever". "Done" follows his standing bar: merged, released, installed, proven live.

- The embedded spec equals the live spec at build time and at release, and a repo tool re-fetches it
- Every ticket command works against the live API
- Every Appendix B row is fixed and has a named test that fails with the fix reverted
- Every Appendix C change has a phase and a disposition
- Every op in the live spec has a typed command: 345/345, raw-only 0
- Spec-driven tests cover every finding class Appendix B contains
- SafeBase shakedown items 3-7 are fixed
- The release is installed and shaken down live, writes included
- `soc2-policy-docs` reads assigned policies through the typed command

### Non-Goals

Each is excluded because it is wrong or impossible, not postponed:

- Removing `drata raw`. It stays the escape hatch for ops a future spec adds
- Typed structs for payloads. `serde_json::Value` stays the currency (`docs/design/2026-06-27-architecture.md`)
- A "current user" default for `<USER>` on acknowledge. Impossible: the API has no identity op, and `drata whoami` makes no API call
- Client-side checks of server-owned rules (`acceptedAt` within a year). A copy of the rule drifts; the server answers 400
- A write-guard exemption for POSTs that only read (`event download-job create`). It widens the security chokepoint

## Proposed Solution

### Overview

- Order:
  1. spec refresh and ticket repair
  2. client core
  3. shared args and the conformance harness
  4. per-area conformance fixes, widening the harness area by area
  5. SafeBase leftovers
  6. curation by area; coverage closes at 345
  7. release and live shakedown
  8. downstream cutover
- One commit per phase, `otto ci` green each, on branch `drata-api-full-conformance`. Phase 20 is a separate repo
- Each new command follows the existing vertical:
  1. `src/cli.rs` or `src/cli/<noun>.rs`: `Commands` variant + `<Noun>Action`
  2. `src/resources/<noun>.rs` (children in `src/resources/<noun>/<child>.rs`): `handle` + `example_if_requested`
  3. `src/lib.rs`: dispatch and `--example` arms
  4. table output through `print_value_as` (`src/output.rs`) chosen by the handler. No new global `pick_renderer` sniff: ops on the frozen raw-renderer parity list (`src/output/table/parity.rs`) keep their `raw --output table` output
  5. tests: one command-table row per op; the spec-driven tests in Architecture apply from the first commit
- Naming (same as the 2026-11-05 plan):
  - sub-resources nest: `user assigned-policy`, `control note`, `risk library`
  - `/actions` -> `run-action`; DELETE -> `remove`; whole-set PUT -> `set`; upsert POST -> `upsert`; `action-delete` bulk POST -> `remove-many`
- Mutating verbs run `client.require_writes(method, path)?`, then the preamble (where named), then `confirm`, then send. Each takes `--yes`. The send-time guard in `send_inner` stays as the backstop
- Lists:
  - `get_all` only when the op takes `cursor`; each op's page size is its spec `size` maximum, not one global value
  - output is `{"data": [...]}` without `--all`, NDJSON with `--all`
  - `--count`: one request with `size=1&includeTotalCount=true`, prints `{"totalCount": N}`. On every list whose op declares `includeTotalCount`
- Help labels:
  - beta ops end in `(beta)`
  - spec-superseded ops end in `(superseded by <op>)`. Superseded means the description starts "Superseded by", or the description says "Use ... instead" for an op whose operationId ends `Legacy`
- Nullable body fields with a flag get `--clear-<field>`, which sends `null` and conflicts with the setter

### Architecture

- **Spec refresh tool** (Phase 0): `bin/refresh-spec`, a stdlib-only Python script:
  - fetches the page-data URL, extracts `definition.data`, writes `spec/drata-openapi-v2.json` pretty-printed with sorted keys
  - `--check` exits 1 when the fetched spec differs from the embedded one, printing ops added/removed/changed. It never writes
  - a missing key in the page-data JSON exits 1 naming the key; the embedded spec is untouched
  - otto task `spec-refresh`. Not part of `otto ci`: CI must not depend on Drata's docs site. Phase 19 runs `--check` before release
- **Client core** (Phase 1):
  - `DrataClient::require_writes(method, path) -> Result<()>`: the existing `WriteGuardError { method, path }` on a read-only credential. Every mutating handler, old and new, calls it before any preamble or prompt
  - `drain_pages` fails closed: each page must be an object with an array `data` and a `pagination` object whose `cursor` is a non-empty string or null. Otherwise exit non-zero, naming path and page number, with no buffered JSON printed
  - `drain_next_page`: the second pagination shape. Ticketing projects | lists | teams return `{data, nextPage}` and take `nextPage` as a query param (`TicketingOptionsResponsePublicV2Dto`). Same fail-closed rule: `data` array, `nextPage` a non-empty string or null/absent, no repeated token
  - per-op page size: `get_all(path, max_size)`; callers pass the op's spec `size` maximum (`audit request controls` is 50, most are 500)
  - `get_all_envelope`: drains like `get_all` and also returns the first page's top-level keys other than `data` and `pagination` (e.g. `lastCheck`)
  - empty 2xx body -> null, any status
  - `path::build(template, &[ids])` is the one path builder. It percent-encodes each id as one segment. A position the spec types as a number rejects a non-digit or zero value before HTTP (the live spec added `minimum: 1` on evidence ids)
  - non-JSON error bodies print status, content type and the first line (max 200 chars), not the whole page (SafeBase item 4, shared `format_api_error`)
  - error bodies: a test feeds the live spec's example for each distinct 4xx/5xx schema through `format_api_error` and asserts the server message prints
  - `bulk.rs` `Rule` gains a top-level-array mode and a single-object mode
  - presigned download: `src/client/presigned.rs` gains `get_to_file(url, dest)` on the credential-free client. It writes to `dest.partial`, then renames, and refuses an existing `dest` unless `--force`. It never prints the URL's query string
- **Shared CLI args** (Phase 2):
  - `ListArgs { --sort, --sort-dir, --count }`, flattened into every list whose op declares those params; values are the op's spec enum
  - `--data <json|@file|->` on every JSON-body command, through `src/data.rs` `read_data`:
    - credential-bearing bodies keep `DataSource::FileOrStdinOnly`
    - merge: start from `--data`; only flags given on the command line (clap `value_source` = command line) overwrite their keys; clap defaults never do; explicit `null` in `--data` survives
    - validation, the preamble and `confirm` all run on the merged body, so a destructive action chosen through `--data` gets its preamble
    - a top-level-array body (HRIS upsert) takes `--data` whole; item flags conflict with it
  - flag naming: a flag for spec param or field `fooBar` is `--foo-bar`. A rename (e.g. `createdAtStartDate` -> `--created-at-start`) goes in one table, `tests/conformance/renames.rs`, which the tests read
  - every spec enum on a flagged param or body field is a `ValueEnum` with the spec's values
- **Spec-driven tests** (Phase 2 harness; domain widened in Phases 3-6). `tests/conformance.rs`, each test driven from the spec plus the command table:
  1. `every_query_param_is_sent`: per op, an argv setting every query param flag; the decoded query carries each `key=value`, including indexed forms (`customFields[0][...]`). The only params without flags are `cursor`, `nextPage` and `size`, which the drain functions own
  2. `every_json_body_op_accepts_data`: every JSON-body op's command takes `--data`
  3. `sent_body_keys_are_in_schema`: every row's request body has only keys in the op's body schema (catches the B4-01 class)
  4. `content_type_matches_spec`: the request content type is one the op lists. One rule-based allowance: multipart for a JSON body that carries a `format: binary` property (the spec's self-contradiction, B1-01). Not an op exemption: it applies by schema shape
  5. `every_path_id_is_encoded`: per id-bearing op, distinct ids per position containing `/`, `?`, `#`, `%`; the request path carries them encoded. Numeric positions given `x` or `0` send nothing and exit 2
  6. `enum_flags_match_spec`: driven from the spec, not from clap. For every enum param or body field, the mapped flag's possible values equal the spec values. A free-string flag fails
  7. `examples_are_valid`: every `--example` output has only schema keys and every required key
  8. `nullable_fields_can_be_cleared`: every nullable body field that has a flag has `--clear-<field>`
  9. `help_labels_match_spec`: beta and superseded labels per the rules in Overview
  10. `list_page_size_within_spec`: every list row's requested `size` is at most the op's spec maximum
  - domain: `CONFORMANCE_DOMAIN`, a list of spec tags the tests cover. Phase 2 sets it to the tags with no Appendix B rows left after Phases 1-2. Phases 3-6 each add their area's tags. Phase 6 deletes the constant, so the tests run over every row from then on, and every curation phase passes from its first commit
  - what these cannot judge (help prose, conditional requirements, response extraction) is owned by the per-row tests: `tests/appendix_b.rs`, one test per Appendix B row, named by row ID (`b1_01` ... `b4_35`). Each fails with its fix reverted. Ownership in Appendix B's phase map
- **Coverage closes at equality** (Phase 18):
  - `CURATED_FLOOR` goes away. `curated_coverage_is_complete` asserts `curated == EXPECTED_OPERATIONS`
  - `raw_only_is_empty` lists every spec op with no command-table row and fails, printing each `METHOD path`
  - a refresh that adds an op stays red until the op's command lands. No exemption list
- **Per-item results**: these ops report per-item outcomes inside a 2xx. Each prints every row and exits 1 if any failed, using `bulk.rs`:
  - HRIS identity upsert: 207, top-level array; row failed when `statusCode` is not 2xx
  - record and session upsert: 200 bulk array or single object; failed when `statusCode` is present and not 2xx, or `error` is set. Any other shape (no `id`, no `statusCode`, no `error`) is unknown and exits 1. That way `upsert && session run-action --action complete` never runs after an unclear upsert
  - `control reset-mappings`: `results[]`; failed when `success` is false
  - `audit request evaluate-evidence`: 202; failed when a request's status is `FAILED`. `SKIPPED` prints, exit 0
  - batch acknowledge: one row per policy
  - `risk remove-many` and `risk-category remove-many` are atomic (204, no body) and are not on this list
- **File size:** `otto bloat` fails any `.rs` over 1500 lines (`tests/commands/table.rs` is 1245, `src/cli.rs` 1156). A phase that would cross it first moves its noun's rows to `tests/commands/<noun>.rs` and its enum to `src/cli/<noun>.rs`
- **custom-connection confirm wiring:** `Commands::CustomConnection` dispatches with no `ConfirmFn` (`src/lib.rs`). Phase 16 threads it; Phase 17 reuses it

### Data Model

No credential or config change. No new crates: `base64` is already a dependency (B1-01 fallback).

### API Design

#### Phase 0: tickets against the live API

Existing flags keep their spelling (`src/cli/ticket.rs`): `--connection-id`, `--project-id`, `--issue-type-id`, `--list-id`, `--team-id`, repeatable `--field <FIELD> <TYPE> <VALUE>`, `--data`; link takes the ticket URL.

```
drata <control|risk|monitor> ticket link   <parent ids> <ticketUrl>          # POST <parent>/ticket-links
drata <control|risk|monitor> ticket create <parent ids> --connection-id <id> --field ... | --data ...   # POST <parent>/tickets
drata monitor ticket get    <ws> <testId> <ticketId>
drata monitor ticket unlink <ws> <testId> <ticketId|externalTicketId:KEY>
drata ticketing-connection list | issue-types <id> | issue-type-fields <id> <issueTypeId> | lists <id> | projects <id> | teams <id>
```

- `control ticket create` is new (the live op exists for controls)
- `ticket create` help points at `ticketing-connection issue-type-fields` for field names and types
- 503 (ticketing system unavailable) and 422 print the server's message

#### Phase 8: user assigned policies

```
drata user assigned-policy list <USER> [--expand policy policyVersion] [--sort ...] [--sort-dir ...] [--count] [--all]
drata user assigned-policy acknowledge <USER> <POLICY_ID>... --accepted-at <RFC3339> [--details <TEXT>] [--yes] [--example]
```

- `<USER>`: digits or `email:<addr>`, else exit 2 before any request; encoded as one segment
- `list` prints `{"data": [...]}`, no `pagination` key; the fail-closed drain carries both page checks `acks.py` does by hand
- `acknowledge`:
  - one POST per `<POLICY_ID>`, in order; per-item rule: prints each result, keeps going after a failure, exits 1 if any failed
  - body exactly `{"acceptedAt": <value>}` plus `"details"` when given
  - guard: `require_writes` -> stderr preamble `acknowledging policies <ids> on behalf of user <USER>, acceptedAt <value>` (also under `--yes`) -> one `confirm` for the batch, naming the first path and the count
  - help: acts for any user the key reaches; no un-acknowledge op; on a lost response, read back with `list` before retrying
  - 409 prints the server's message
  - `--example` prints the spec example body

#### Phases 9-18

| Phase | Commands |
|---|---|
| 9 | `user document list \| get \| upload \| remove`; `device document list \| get \| remove`; `vendor document list \| get`; `risk document list \| get \| remove` |
| 10 | `policy run-action <id> --action <enum> [--reason] [--override-reason]`; `policy approval-configuration get \| add \| update \| remove`; `policy owner set <policyId> <userId>` |
| 11 | `control note list \| create \| get \| update \| remove`; `control owner list \| add \| set \| remove`; `control run-action <ws> <id> --action mark-in-scope\|mark-out-of-scope [--rationale]`; `control reset-mappings <ws> --control-id <id>...`; `control workspace-group <ws> <id>` (beta) |
| 12 | `task list \| create \| get \| update \| run-action \| upcoming`; `framework requirement list \| create \| update \| update-legacy` |
| 13 | `audit create`; `audit personnel`; `audit request-owners`; `audit request list \| get \| controls \| map-controls \| unmap-controls \| evidence \| evaluate-evidence \| evidence-analysis \| decide-evidence-analysis` |
| 14 | `risk note list \| create \| get \| update \| remove`; `risk library list \| get \| copy`; `risk remove-many`; `risk stats`; `risk posture`; `risk report`; `risk-category list \| create \| remove-many`; `risk-settings get` |
| 15 | `vendor-type list \| create \| update \| remove`; `vendor stats`; `vendor-criteria create \| get \| update \| remove`; `vendor inherent-risk set \| classify \| classification`; `vendor security-review observation-suggestion list \| create`; `vendor security-review residual-risk set` |
| 16 | `custom-connection list \| get \| create \| update \| remove`; `custom-connection hris-identity list \| get \| upsert \| remove`; `custom-connection device list \| upsert \| remove`; `connection vendor-mapping get \| set` |
| 17 | `custom-connection record list \| upsert \| update \| remove`; `custom-connection session list \| upsert \| run-action` |
| 18 | `event download-job create [--wait] [--save <path>] [--force] [--timeout <secs>] \| get [--save <path>] [--force]`; `background-check create`; `personnel run-action --action reset-sync\|reset-sync-all [--personnel-id <id>...]` |

Notes that fix a name or a behavior:

- `policy run-action` sits beside `policy actions` (GET); no rename. `--action` takes the 7 spec values
- `policy owner set` replaces B4-01: `policy update --owner-id` is removed in Phase 3. The server ignored it, so no working command line breaks
- `user document upload`: `--file <path>` (multipart) xor `--file-key <key>` (JSON); `--type` required
- `framework requirement list <ws>` is workspace-wide; `framework requirements <ws> <fwId>` is unchanged. `update-legacy` help ends "(superseded by `framework requirement update`)"
- `control run-action --action mark-out-of-scope` requires `--rationale` (spec: required for `markOutOfScope`)
- `risk library copy` validates `bulkActionType`, `riskIds`, `riskGroups`, `registerId` before confirm
- `custom-connection device list` hits `GET /connections/{id}/devices`; upsert and remove hit `/custom-connections/...`. `(beta)` on list and upsert only
- `custom-connection session run-action --action complete` permanently deletes every record not in the session; help and preamble say so
- `event download-job`:
  - `create` is a POST, so it needs `--allow-writes`
  - `--wait` polls `get` every 2 s until `status` is `Completed` or `Failed` (`EvidenceJobStatusEnum`: `Pending`, `Running`, `Completed`, `Failed`). Each poll prints the status on stderr. `--timeout <secs>` (default 300) is one deadline across polls and any `Retry-After` sleeps; on expiry, exit 1 with the job id
  - `create --save <path>` implies `--wait`
  - `get --save <path>` on a job not `Completed` exits 1 naming the status
  - `--save` downloads `result` (a signed URL, valid 10 minutes) through `get_to_file`; `Failed` exits 1 with the job body
- `personnel run-action --action reset-sync-all` is account-wide; preamble says so
- `risk report` prints the JSON the spec defines (`application/json`)

### Implementation Plan

Coverage numbers are `cargo test --test coverage -- --nocapture` against the live-spec total, counted from the command table. Phases land in order and each number is exact. Each phase's new rows cover its Appendix A ops exactly. A conformance phase is done when every Appendix B row it owns (Appendix B phase map) has its `tests/appendix_b.rs` test, failing with the fix reverted.

#### Phase 0: Live spec and ticket repair
**Model:** opus
- `bin/refresh-spec` + otto task `spec-refresh`; run it; commit the refreshed spec
- `tests/coverage.rs`: `EXPECTED_OPERATIONS` 345, tag count 55; renderer parity list and `tests/enums.rs` updated
- tickets per API Design; `action-create` code and rows removed; `ticketing-connection` noun (6 ops) with `drain_next_page` for projects | lists | teams (lands here, used by Phase 1's tests)
- Appendix C rows owned by Phase 0
- **Success criteria:**
  - `jq '[.paths[] | to_entries[] | select(.key|test("^(get|post|put|patch|delete)$"))] | length' spec/drata-openapi-v2.json` prints `345`
    - Observed on main (019b2ae): `308`
  - `rg -c "tickets/action-create" src tests` exits 1
    - Observed on main (019b2ae): exit 0; `tests/enums.rs:2`, `tests/commands/table.rs:2`, `tests/commands.rs:1`, `src/resources/ticket.rs:3`
  - coverage prints `curated coverage: 235/345`; wiremock: `risk ticket link 1 2 https://t.example/1 --yes` sends one POST to `/risk-registers/1/risks/2/ticket-links` with body `{"ticketUrl":"https://t.example/1"}`; `ticketing-connection projects 1` follows two `nextPage` pages

#### Phase 1: Client core
**Model:** opus
- everything in Architecture "Client core"
- closes B1-13, B3-01, B4-35 (path encoding): their `tests/appendix_b.rs` tests land here
- **Success criteria:**
  - test `drain_rejects_malformed_page`: each of `{}`, `[]`, `{"data":[]}`, `{"data":[],"pagination":{}}`, `{"data":[],"pagination":{"cursor":""}}`, `{"data":{},"pagination":{"cursor":null}}` (the page fixtures in `soc2-policy-docs` `bin/tests/test_acks.py`) as page two exits non-zero and prints no JSON
  - test `read_only_key_never_prompts`: `policy create --name n --yes`, and the same off a TTY without `--yes`, on a read-only credential: zero requests, zero confirm calls, `WriteGuardError` both times
  - `rg -U 'format!\(\s*"/' src/resources` exits 1 (every path goes through `path::build`)
    - Observed on main (019b2ae): exit 0; 98 matching lines in 29 files

#### Phase 2: Shared CLI args and the conformance harness
**Model:** opus
- everything in Architecture "Shared CLI args" and "Spec-driven tests"; `CONFORMANCE_DOMAIN` starts at the tags with no open Appendix B rows
- closes B1-07, B2-01, B3-02, B4-28 (sort): their tests land here
- **Success criteria:**
  - `cargo test --test conformance` reports `10 passed`
    - Observed on main (019b2ae): `error: no test target named \`conformance\``
  - removing `--sort` from any one in-domain list, or `--data` from any one in-domain body command, fails its test (run once each to prove it bites)

#### Phase 3: Conformance, evidence / personnel / policy / users / assets / devices / events
**Model:** opus
- every Appendix B4 row not closed in Phases 1-2 (B4-01..B4-27, B4-29..B4-34), including the four highs; adds the area's tags to `CONFORMANCE_DOMAIN`
- Appendix C rows owned by Phase 3
- **Success criteria:**
  - `cargo test --test appendix_b b4_` runs 35 tests, all passing (B4-28 and B4-35 were added in Phases 1-2)
  - tests `b4_01`..`b4_04` each fail with their fix reverted
  - `drata event list --help` lists `--type`, `--created-at-start`, `--created-at-end`, `--user-id`, `--workspace-id`

#### Phase 4: Conformance, controls / monitoring / frameworks / audits / risks
**Model:** opus
- every Appendix B3 row not closed earlier (B3-03..B3-28); adds the area's tags
- B3-19, B3-22: `risk update --clear-vendor`, `monitor update --clear-description`
- Appendix C rows owned by Phase 4
- **Success criteria:**
  - `cargo test --test appendix_b b3_` runs 28 tests, all passing
  - wiremock: `monitor failures 1 2 --include-exclusions` sends `includeExclusions=true` and prints `lastCheck`; `risk update 1 2 --clear-vendor --yes` sends `{"vendorId":null}`

#### Phase 5: Conformance, vendor
**Model:** opus
- every Appendix B1 row not closed earlier (B1-01..B1-06, B1-08..B1-12); adds the area's tags
- B1-01: `create-with-file` sends multipart. On a 415 it re-sends once as JSON with `file` base64-encoded (`base64` crate). A 415 means nothing was created, so the retry is safe. The `drata raw` hint goes away. Phase 19 records which transport the server accepts live
- B1-11: `--review-deadline-at` takes `YYYY-MM-DD` (expanded to `YYYY-MM-DDT00:00:00.000Z`) or an RFC 3339 date-time; anything else exits 2. Help says so
- Appendix C rows owned by Phase 5
- **Success criteria:**
  - `cargo test --test appendix_b b1_` runs 13 tests, all passing
  - wiremock: `create-with-file` answered 415 to multipart then 201 to JSON sends exactly two requests, the second `application/json` with a base64 `file`; exit 0

#### Phase 6: Conformance, connections / access reviews / identities / custom fields
**Model:** sonnet
- every Appendix B2 row not closed earlier (B2-02..B2-05); adds the last tags; deletes `CONFORMANCE_DOMAIN`
- B2-04: `access-review app users set --user <IDENTITY_ID> <USERNAME> <EMAIL>` (three argv values, repeatable) and `--role <IDENTITY_ID> <ROLE>`, the `--field` pattern from `ticket create`. Any value may contain `:`. Breaking (Blast Radius)
- Appendix C rows owned by Phase 6
- **Success criteria:**
  - `cargo test --test appendix_b b2_` runs 5 tests, all passing; `rg -n CONFORMANCE_DOMAIN tests` exits 1
  - wiremock: `access-review app users set 1 --user 'arn:aws:iam::1:user/a' a a@b.c --yes` sends `identityId` `arn:aws:iam::1:user/a` whole

#### Phase 7: SafeBase shakedown leftovers
**Model:** sonnet
- `docs/shakedown-v0.3.0.md` items 3, 5, 6, 7 (item 4 is Phase 1):
  - 3: `safebase account get` table shows only the fields `GET /accounts/{id}` returns
  - 5: tables never truncate an id column; other columns shrink first, and an id that still does not fit wraps whole
  - 6: `safebase raw --example` hint names a SafeBase path (`/document/{id}`)
  - 7: `safebase member list --email <unknown>` prints `{"data": []}`, exit 0, when SafeBase answers 404 for that lookup
- **Success criteria:**
  - renderer test: a 73-char KB id at width 80 prints in full
  - wiremock: member list answered 404 prints `{"data":[]}`, exit 0

#### Phase 8: User assigned policies
**Model:** opus
- 2 ops; `src/cli/user.rs`; `ConfirmFn` into `user::handle`; `user.rs` doc comment rewritten; `tests/commands/user.rs`
- **Success criteria:**
  - coverage `237/345`
  - wiremock `acknowledge_body_is_accepted_at_and_details`: with `--details d`, body exactly `{"acceptedAt":"2026-12-01T00:00:00.000Z","details":"d"}`; without it, exactly `{"acceptedAt":"2026-12-01T00:00:00.000Z"}`
  - wiremock `acknowledge_batch_continues_and_exits_1`: ids `9 10`, `9` answered 409: both POSTs sent, both results printed, exit 1
    - Observed on main (019b2ae): `drata user assigned-policy --help` exits 2

#### Phase 9: Document sub-resources
**Model:** sonnet
- 12 ops
- **Success criteria:**
  - coverage `249/345`
  - wiremock: `device document remove 1 2 --yes` answered 200 with an empty body exits 0; `user document upload 1 --file <fixture> --type <t> --file-key k` exits 2 naming both flags

#### Phase 10: Policies
**Model:** sonnet
- 6 ops; approval-configuration add/update print the 422 message (Appendix C)
- **Success criteria:**
  - coverage `255/345`
  - wiremock: `policy run-action 1 --action RequestChanges --reason r --yes` sends exactly `{"action":"RequestChanges","reason":"r"}`; `policy owner set 1 5 --yes` sends `PUT /policies/1/owner` `{"userId":5}`

#### Phase 11: Control sub-resources
**Model:** sonnet
- 12 ops
- **Success criteria:**
  - coverage `267/345`
  - wiremock: `control reset-mappings 1 --control-id 2 3 --yes` answered with one `success: false` prints both rows, exit 1; `control run-action 1 2 --action mark-out-of-scope --yes` without `--rationale` exits 2 naming `--rationale`

#### Phase 12: Tasks and framework requirements
**Model:** sonnet
- 10 ops; `framework requirement list --framework-tag ISO270172026` (Appendix C)
- **Success criteria:**
  - coverage `277/345`
  - rows prove `update-legacy` hits `/workspaces/{workspaceId}/framework-requirements/{frameworkRequirementId}` and `update` hits `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}`; `update-legacy --help` contains `(superseded by`

#### Phase 13: Audits and audit requests
**Model:** opus
- 12 ops, 5 beta; `audit request list | get --expand evidenceAnalysisSummary` (Appendix C); `controls` pages at size 50
- **Success criteria:**
  - coverage `289/345`
  - wiremock: `audit request controls 1 2 3` requests `size=50`; `evaluate-evidence` answered 202 with one `FAILED` and one `SKIPPED` request prints both, exit 1

#### Phase 14: Risk notes, library, categories, reports, settings
**Model:** sonnet
- 16 ops
- **Success criteria:**
  - coverage `305/345`
  - wiremock: `risk library copy` missing `--register-id` exits non-zero, names it, server records zero requests; `risk remove-many 1 --risk-id 2 3 --yes` answered 204 exits 0

#### Phase 15: Vendor types, stats, criteria, inherent risk, review suggestions
**Model:** sonnet
- 15 ops, 6 beta
- **Success criteria:**
  - coverage `320/345`
  - `drata vendor inherent-risk classify --help` contains `(beta)`

#### Phase 16: Custom connections, HRIS identities, devices, vendor mapping
**Model:** opus
- 14 ops; confirm wiring; 207 rule
- **Success criteria:**
  - coverage `334/345`
  - wiremock: HRIS upsert answered 207 with one `statusCode: 400` row prints every row, exit 1; all 2xx exits 0

#### Phase 17: Custom data records and sessions
**Model:** opus
- 7 ops; per-item rule on both upserts, every response shape
- **Success criteria:**
  - coverage `341/345`
  - wiremock: session upsert answered 200 with a bulk array holding one `statusCode: 400` row exits 1; answered with an object lacking `id`, `statusCode` and `error` exits 1; `drata custom-connection session run-action --help` contains `permanently deletes`

#### Phase 18: Singles and closing coverage
**Model:** opus
- 4 ops; `--wait` / `--save`; `tests/coverage.rs` equality and `raw_only_is_empty`; doc comment rewritten
- README: delete "Tags deferred to raw-only"; Development section says coverage equals the spec; command reference covers every noun added here; `spec-refresh` documented; breaking changes listed
- **Success criteria:**
  - coverage prints `curated coverage: 345/345`; `cargo test --test coverage raw_only_is_empty -- --exact` reports `1 passed`
  - deleting any one row makes `raw_only_is_empty` fail and print that op
  - wiremock: `event download-job create 1 --save <tmp> --yes` polls `Pending` -> `Completed`, writes the bytes served at `result`, the presigned server saw no `Authorization` header, and stderr shows each poll's status

#### Phase 19: Release and live shakedown
**Model:** opus
- on the author's yes: `otto spec-refresh` with `--check` (a diff stops the release and becomes a phase); `/plan:release` (`bump --gates` picks the path: PR, merge, tag, install)
- on the author's yes: shakedown on Tatari's tenant with the installed binary, results recorded in this doc as exercised | blocked (402/403 entitlement) | unverified (no data) per op:
  - every read verb, read-only key
  - writes with a write-enabled key Scott provides, only where the CLI can undo them or the write is Scott's own record:
    - control note, risk note, `vendor-type`, `risk-category` (create, then remove) on `zzz-clitest-` objects
    - `ticket link` + `unlink` on one control with the URL of an existing ticket in the connected ticketing system (Drata resolves the provider from the URL)
    - `create-with-file` on a `zzz-clitest-` vendor: the transport that succeeds is recorded (B1-01 closure)
    - acknowledge: Scott's own user, one policy he is assigned and has not acknowledged
  - every other irreversible write in Security is excluded from the live run; wiremock covers it
- Approved by author: release, install, live read shakedown, and the live writes listed above with a write-enabled key (2026-12-13)
- **Success criteria:**
  - `drata --version` prints the released version (amended: an exact-tag build prints only the tag, `drata v1.0.0`; the commit shows only on an off-tag build, and the tag `v1.0.0` points at `bf6c0e8`)
  - this doc carries a Shakedown Results section with a status for every curated op and the B1-01 transport

#### Phase 20: Downstream cutover in soc2-policy-docs
**Model:** sonnet
- separate repo, separate PR, on the author's yes:
  - `bin/checks/acks.py` `fetch_assigned` calls `drata user assigned-policy list <id> --output json` through `rows()` then `assigned_rows()`; the hand-rolled cursor loop goes
  - `bin/tests/test_acks.py` stubs updated; the malformed-page cases stay, now asserting the `drata` error propagates
  - `Dockerfile` `ARG DRATA_VERSION` bumped to the Phase 19 release
  - one live comparison: raw page drain vs the typed list for one user, identical rows
- Approved by author: open, push and merge the soc2-policy-docs PR (2026-12-13)
- **Success criteria:**
  - `rg -n "drata\", \"raw\"|\\[\"raw\"" bin/checks/acks.py` in soc2-policy-docs exits 1
  - `docker run <image> drata --version` prints the Phase 19 release

## Acceptance Criteria

- [x] `cargo test --test coverage -- --nocapture` prints `curated coverage: 345/345`
- [x] `cargo test --test coverage raw_only_is_empty -- --exact` reports `1 passed`
- [x] `cargo test --test conformance` reports `11 passed`
- [x] `cargo test --test appendix_b` reports `81 passed`
- [x] `jq '[.paths[] | to_entries[] | select(.key|test("^(get|post|put|patch|delete)$"))] | length' spec/drata-openapi-v2.json` prints `345`
- [x] `rg -c "tickets/action-create" src tests` exits 1
- [x] `drata user assigned-policy --help` exits 0
- [x] `otto ci` exits 0
- [x] `drata --version` prints the Phase 19 release, and this doc's Shakedown Results has a status for every op
- [x] soc2-policy-docs `bin/checks/acks.py` has no `drata raw` call

**Observed on main** (019b2ae, 2026-12-13, `cargo run` for `drata`):

- `cargo test --test coverage -- --nocapture`: `curated coverage: 227/308 operations (73.7%); raw covers all 308`
- `cargo test --test coverage raw_only_is_empty -- --exact`: `running 0 tests`, `0 passed; ... 8 filtered out` (Phase 18 adds it)
- `cargo test --test conformance`: `error: no test target named \`conformance\`` (Phase 2 adds it)
- `cargo test --test appendix_b`: `error: no test target named \`appendix_b\`` (Phases 1-6 add it)
- `jq '[.paths[] | to_entries[] | select(.key|test("^(get|post|put|patch|delete)$"))] | length' spec/drata-openapi-v2.json`: `308`
- `rg -c "tickets/action-create" src tests`: exit 0, 4 files
- `drata user assigned-policy --help`: exit 2, `unrecognized subcommand`
- `otto ci`: exit 0, `✅ All CI checks passed!`
- `drata --version`: `drata v0.3.3`; no Shakedown Results section yet (Phase 19 adds it)
- soc2-policy-docs `bin/checks/acks.py`: `fetch_assigned` calls `drata raw GET /users/{id}/assigned-policies` (Phase 20 removes it)

**Observed after release** (2026-12-14):

- `drata --version`: `drata v1.0.0`; Shakedown Results below has a status for all 345 ops
- soc2-policy-docs `bin/checks/acks.py`: `fetch_assigned` calls `drata user assigned-policy list`; `rg -n "drata\", \"raw\"|\\[\"raw\"" bin/checks/acks.py` exits 1 ([PR #17](https://github.com/tatari-tv/soc2-policy-docs/pull/17))

## Shakedown Results

Phase 19 live shakedown of the installed `drata v1.0.0` (tag `v1.0.0` at `bf6c0e8`) on Tatari's tenant, region us.

- Reads: 2026-12-13, default profile, read-only key (`drata whoami`: writes disabled).
- Writes: 2026-12-14, the write-enabled key passed as `DRATA_API_KEY` for that run only, every command with `--allow-writes --yes`. Each write target is a `zzz-clitest-` object, an existing control or risk that got a note or link removed again in the same run, or Scott's own policy acknowledgement.
- SafeBase: no SafeBase key is configured, so the `drata safebase` commands were not run. None of the 345 rows below are SafeBase ops; they come from the separate SafeBase spec.

### Status per op

| Status | Ops | Meaning |
|---|---|---|
| exercised | 109 | read ran live and returned rows or an object |
| exercised (write) | 9 | live write ran, was read back, and was undone where the CLI can undo it |
| blocked | 27 | the tenant lacks the entitlement: 20 × HTTP 402 plan (one is the `risk-category create` write), 3 × 403 AI agent, 3 × 403 new Drata Experience evidence, 1 × 400 policy languages not enabled |
| unverified: no data | 40 | the call needs an id the tenant has none of (for example no access-review periods), or its parent is blocked |
| failed (server) | 1 | `vendor trust-overview`: Drata answered 502, reproduced with `drata raw`; not a CLI defect |
| not run: write | 159 | irreversible, or outside the approved write list; wiremock tests cover them |
| total | 345 | |

### Live writes

| Op | Command | Result | Cleanup |
|---|---|---|---|
| control note create, remove | `drata control note create 1 200 --comment "zzz-clitest-control-note 2026-12-14"`, then `remove` | created, read back via `get` and `list` | removed; `list` `[]`, `get` 404 |
| risk note create, remove | `drata risk note create 1 231 --comment "zzz-clitest-risk-note 2026-12-14"`, then `remove 1 231 2` | note 2 created, read back | removed; `get` 404 `ENTITY_NOT_FOUND` |
| vendor-type create, remove | `drata vendor-type create --name zzz-clitest-vendor-type`, then `remove 6` | id 6 created, seen in `list` | removed (soft delete); gone from `list` |
| risk-category create | `drata risk-category create --name zzz-clitest-risk-category` | blocked: HTTP 402 plan; nothing created | none needed; `remove-many` left unverified |
| control ticket link, unlink | `drata control ticket link 1 200 https://tatari.atlassian.net/browse/SEC-1642`, then `unlink 1 200 58` | Drata resolved the URL to its existing ticket 58 and linked it to control 200 | unlinked; control 200 `[]`, ticket 58 still linked to control 112 as before |
| policy acknowledge | `drata user assigned-policy acknowledge 87 56 --accepted-at 2026-12-14T08:17:52.000Z` | Scott's own user, policy 56 (Vendor Management Policy, version 81); read back `acceptedAt 2026-12-14T08:17:52.000Z`, `sourceType PUBLIC_API` | permanent by design |

One transient read timeout (`control note list 1 200`, `operation timed out`) cleared on the immediate retry with 200.

### B1-01: `create-with-file` transport

Unverified. No `zzz-clitest-` vendor exists in the tenant (`vendor list zzz-clitest`, the full 33-vendor `vendor list`, and `vendor search --q zzz` / `--q clitest` all came back empty). Creating a vendor is outside the approved write list, so `vendor security-review create-with-file` did not run live. The multipart transport is covered by wiremock only. Closing B1-01 needs an approved `zzz-clitest-` vendor.

### Follow-ups the shakedown surfaced

- Some control ids returned by `control list` answer 404 on `control get` (server side; `drata raw` gives the same).
- `ticketing-connection issue-types` returns 404 on a Jira connection without `--project-id`, though the spec marks it optional. Candidate help note.
- `vendor trust-overview` 502 (above) is a Drata server error.

### Every op

#### Access Reviews

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/access-review-applications` | `drata access-review app list` | exercised | 102 rows |
| POST | `/access-review-applications` | `drata access-review app create --name AWS --reviewer-id 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/access-review-applications/{applicationId}` | `drata access-review app remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/access-review-applications/{applicationId}` | `drata access-review app get 139` | exercised | object |
| PUT | `/access-review-applications/{applicationId}` | `drata access-review app update 1 --name GCP` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/access-review-applications/{applicationId}/users` | `drata access-review app users list 139` | exercised | 2 rows |
| PUT | `/access-review-applications/{applicationId}/users` | `drata access-review app users set 1 --user a jane jane@acme.com` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/access-review-periods` | `drata access-review period list` | exercised | 0 rows |
| POST | `/access-review-periods` | `drata access-review period create --starting-date 2026-11-01T00:00:00Z --ending-date 2026-12-01T00:00:00Z --application 1:2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/access-review-periods/{periodId}` | `drata access-review period get 1` | unverified: no data | no access-review periods (list: 0 rows) |
| POST | `/access-review-periods/{periodId}/actions` | `drata access-review period run-action 1 --action complete` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/access-review-periods/{periodId}/applications/{reviewAppId}` | `drata access-review period app get 1 2` | unverified: no data | no access-review periods (list: 0 rows) |
| PUT | `/access-review-periods/{periodId}/applications/{reviewAppId}` | `drata access-review period app update 1 2 --reviewer-id 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/access-review-periods/{periodId}/applications/{reviewAppId}/actions` | `drata access-review period app run-action 1 2 --action complete` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/access-review-periods/{periodId}/applications/{reviewAppId}/users` | `drata access-review period app users 1 2` | unverified: no data | no access-review periods (list: 0 rows) |
| GET | `/access-review-periods/{periodId}/evidence-package` | `drata access-review period evidence-package 1` | unverified: no data | no access-review periods (list: 0 rows) |

#### Assets

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/assets` | `drata asset list --limit 5` | exercised | 5 rows |
| POST | `/assets` | `drata asset create --name n --description d --asset-type VIRTUAL --asset-class-types SOFTWARE --owner-id 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/assets/{assetId}` | `drata asset remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/assets/{assetId}` | `drata asset get 521332` | exercised | object |
| PUT | `/assets/{assetId}` | `drata asset update 1 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Audit Requests

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/audits/{auditId}/requests` | `drata audit request list 1 775273a5-abb8-4289-b7c7-d58d7d487547` | exercised | 0 rows |
| POST | `/workspaces/{workspaceId}/audits/{auditId}/requests/action-accept-dcf-suggestions` | `drata audit request dcf-suggestion accept 1 2 --all-requests` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/audits/{auditId}/requests/action-evaluate-evidence` | `drata audit request evaluate-evidence 1 2 --request-id 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/audits/{auditId}/requests/action-generate-dcf-suggestions` | `drata audit request dcf-suggestion generate 1 2 --request-id 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}` | `drata audit request get 1 2 3` | unverified: no data | audit 1 has 0 requests |
| DELETE | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | `drata audit request unmap-controls 1 2 3 --control-id 4` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | `drata audit request controls 1 2 3` | unverified: no data | audit 1 has 0 requests |
| PUT | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | `drata audit request map-controls 1 2 3 --control-id 4` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions` | `drata audit request dcf-suggestion list 1 2 3` | unverified: no data | audit 1 has 0 requests |
| GET | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}` | `drata audit request dcf-suggestion get 1 2 3 4` | unverified: no data | audit 1 has 0 requests |
| POST | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/dcf-suggestions/{suggestionId}/actions` | `drata audit request dcf-suggestion run-action 1 2 3 4 --action accept` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence` | `drata audit request evidence 1 2 3` | unverified: no data | audit 1 has 0 requests |
| GET | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis` | `drata audit request evidence-analysis 1 2 3` | unverified: no data | audit 1 has 0 requests |
| POST | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis/actions` | `drata audit request decide-evidence-analysis 1 2 3 --action ACCEPT_AS_IS` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Audits

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/audits` | `drata audit list 1` | exercised | 1 rows |
| POST | `/workspaces/{workspaceId}/audits` | `drata audit create 1 --framework-type SOC_2_TYPE_2 --start-date 2026-01-01 --end-date 2026-12-31` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/audits/{auditId}` | `drata audit get 1 775273a5-abb8-4289-b7c7-d58d7d487547` | exercised | object |
| GET | `/workspaces/{workspaceId}/audits/{auditId}/personnel` | `drata audit personnel 1 775273a5-abb8-4289-b7c7-d58d7d487547 --type CURRENT_WITHIN_DATE_RANGE` | exercised | 293 rows |
| GET | `/workspaces/{workspaceId}/audits/{auditId}/request-owners` | `drata audit request-owners 1 775273a5-abb8-4289-b7c7-d58d7d487547` | exercised | 11 rows |

#### Background Checks

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| POST | `/background-checks` | `drata background-check create --user-id 1 --url https://bg.example/1 --filed-at 2026-12-01` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Company

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/company` | `drata company get` | exercised | object |

#### Compliance Check Exclusions

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/compliance-check-exclusions` | `drata compliance-check-exclusion list 1` | exercised | 913 rows |
| POST | `/workspaces/{workspaceId}/compliance-check-exclusions` | `drata compliance-check-exclusion create 1 --target-id 5 --compliance-check offboarding --reason left --start-date 2026-07-01T00:00:00Z` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/compliance-check-exclusions/action-delete` | `drata compliance-check-exclusion remove 1 --target-id 5 --compliance-check offboarding` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Control Notes

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/controls/{controlId}/notes` | `drata control note list 1 200` | exercised | 0 rows |
| POST | `/workspaces/{workspaceId}/controls/{controlId}/notes` | `drata control note create 1 2 --comment c` | exercised (write) | `control note create 1 200`: note created, read back, then removed |
| DELETE | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` | `drata control note remove 1 2 n` | exercised (write) | removed the note above; `list` `[]`, `get` 404 |
| GET | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` | `drata control note get 1 2 n` | unverified: no data | no notes on sampled control |
| PUT | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` | `drata control note update 1 2 n --comment c` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Control Owners

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/controls/{controlId}/owners` | `drata control owner list 1 200` | exercised | 0 rows |
| POST | `/workspaces/{workspaceId}/controls/{controlId}/owners` | `drata control owner add 1 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/workspaces/{workspaceId}/controls/{controlId}/owners` | `drata control owner set 1 2 --owner-user-id 3 4` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/workspaces/{workspaceId}/controls/{controlId}/owners/{ownerId}` | `drata control owner remove 1 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Control Tickets

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| POST | `/workspaces/{workspaceId}/controls/{controlId}/ticket-links` | `drata control ticket link 1 2 https://x.test/T-1` | exercised (write) | linked existing Jira ticket SEC-1642 to control 200; Drata returned its existing ticket 58 |
| GET | `/workspaces/{workspaceId}/controls/{controlId}/tickets` | `drata control ticket list 1 200` | exercised | 0 rows |
| POST | `/workspaces/{workspaceId}/controls/{controlId}/tickets` | `drata control ticket create 1 2 --connection-id 3 --field summary string s` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/workspaces/{workspaceId}/controls/{controlId}/tickets/{ticketId}` | `drata control ticket unlink 1 2 3` | exercised (write) | `unlink 1 200 58`: control 200 list `[]`; ticket 58's link to control 112 intact |

#### Controls

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/controls` | `drata control list 1` | exercised | 259 rows |
| POST | `/workspaces/{workspaceId}/controls` | `drata control create 1 --name n --description d --code C-1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/controls-requirement-comparison` | `drata control compare 1 --control-ids 259 258` | exercised | 2 rows |
| POST | `/workspaces/{workspaceId}/controls/action-reset-mappings` | `drata control reset-mappings 1 --control-id 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/controls/{controlId}` | `drata control get 1 200` | exercised | object; ids 259, 258, 1 from `control list` (archivedAt null) 404 "Not Found" on get and every sub-resource; 200, 100, 10 work |
| PUT | `/workspaces/{workspaceId}/controls/{controlId}` | `drata control update 1 2 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/controls/{controlId}/actions` | `drata control run-action 1 2 --action markInScope` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/controls/{controlId}/requirements` | `drata control requirements 1 200` | exercised | 2 rows |
| GET | `/workspaces/{workspaceId}/controls/{controlId}/workspace-group` | `drata control workspace-group 1 200` | unverified: no data | HTTP 404: Control 200 is not linked to a Workspace Group (no workspace groups (scoped-personnel-groups: 0 rows)) |

#### Custom Connections

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/custom-connections` | `drata custom-connection list` | exercised | 0 rows |
| POST | `/custom-connections` | `drata custom-connection create --name HR --provider-type HRIS` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/custom-connections/{connectionId}` | `drata custom-connection remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/custom-connections/{connectionId}` | `drata custom-connection get 1` | unverified: no data | no custom connections (list: 0 rows) |
| PUT | `/custom-connections/{connectionId}` | `drata custom-connection update 1 --description d` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/custom-connections/{connectionId}/resources/{resourceId}/attributes` | `drata custom-connection resource-attribute 1 2 3` | unverified: no data | no custom connections |

#### Custom Data Records

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/custom-connections/{connectionId}/resources/{resourceId}/records` | `drata custom-connection record list 1 2` | unverified: no data | no custom connections |
| POST | `/custom-connections/{connectionId}/resources/{resourceId}/records` | `drata custom-connection record upsert 1 2 --data {"data": [{"id": "e1"}, {"id": "e2"}]}` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}` | `drata custom-connection record remove 1 2 e1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}` | `drata custom-connection record update 1 2 e1 --data {"data": {"name": "J"}}` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/custom-connections/{connectionId}/resources/{resourceId}/sessions` | `drata custom-connection session list 1 2` | unverified: no data | no custom connections |
| POST | `/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}` | `drata custom-connection session upsert 1 2 s1 --data {"data": [{"id": "e1"}, {"id": "e2"}]}` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}/actions` | `drata custom-connection session run-action 1 2 s1 --action cancel` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Custom Field Definitions

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/custom-field-definitions` | `drata custom-field list` | exercised | 0 rows |
| POST | `/custom-field-definitions` | `drata custom-field create --name n --field-type text` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/custom-field-definitions/{customFieldId}` | `drata custom-field get 1` | unverified: no data | no custom fields (list: 0 rows) |

#### Device Documents

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/devices/{deviceId}/documents` | `drata device document list 935` | exercised | object; non-paginated `{documents: []}` per spec DeviceDocumentsResponsePublicV2Dto; 0 docs |
| POST | `/devices/{deviceId}/documents` | `drata device upload 1 --file <repo>/LICENSE --type PASSWORD_MANAGER_EVIDENCE` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/devices/{deviceId}/documents/{documentId}` | `drata device document remove 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/devices/{deviceId}/documents/{documentId}` | `drata device document get 1 2` | unverified: no data | no device documents on 15 sampled devices |

#### Devices

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/connections/{connectionId}/devices` | `drata custom-connection device list 8` | exercised | 0 rows; called with infra connection 8 (no custom connection exists); server returned an empty page |
| POST | `/custom-connections/{connectionId}/devices` | `drata custom-connection device upsert 1 --personnel-id 5 --platform-name MACOS --platform-version 15.1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/custom-connections/{connectionId}/devices/{deviceId}` | `drata custom-connection device remove 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/devices` | `drata device list` | exercised | 541 rows |
| GET | `/devices/{deviceId}` | `drata device get 935` | exercised | object |
| GET | `/devices/{deviceId}/apps` | `drata device apps 935` | exercised | 0 rows |
| GET | `/personnel/{personnelId}/devices` | `drata device for-personnel 562` | exercised | 1 rows |

#### Events

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/events` | `drata event list --limit 5` | exercised | 5 rows |
| GET | `/events/{eventId}` | `drata event get fc2331aa-e847-4dc1-9480-57546f585424` | exercised | object |
| POST | `/events/{eventId}/download-jobs` | `drata event download-job create 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/events/{eventId}/download-jobs/{jobId}` | `drata event download-job get 1 j1` | unverified: no data | no download job: creating one is a POST (not run) |

#### Evidence

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/evidence` | `drata evidence-item list 1` | blocked | HTTP 403: In order to access evidence with multiple artifacts, tenants must opt into the new Drata Experience |
| POST | `/workspaces/{workspaceId}/evidence` | `drata evidence-item create 1 --name x --url https://example.com --filed-at 2026-11-01` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/evidence-files` | `drata evidence-item upload 1 --file <repo>/LICENSE` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/workspaces/{workspaceId}/evidence/{evidenceId}` | `drata evidence-item remove 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/evidence/{evidenceId}` | `drata evidence-item get 1 175` | blocked | HTTP 403: In order to access evidence with multiple artifacts, tenants must opt into the new Drata Experience |
| PUT | `/workspaces/{workspaceId}/evidence/{evidenceId}` | `drata evidence-item update 1 2 --name y` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts` | `drata evidence-item artifact list 1 175` | blocked | HTTP 403: In order to access evidence with multiple artifacts, tenants must opt into the new Drata Experience |
| DELETE | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}` | `drata evidence-item artifact remove 1 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}` | `drata evidence-item artifact update 1 2 3 --name z` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}/actions` | `drata evidence-item artifact run-action 1 2 3 --action archive` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Evidence Library

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/evidence-library` | `drata evidence list 1` | exercised | 149 rows |
| POST | `/workspaces/{workspaceId}/evidence-library` | `drata evidence create 1 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | `drata evidence remove 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | `drata evidence get 1 175` | exercised | object |
| PUT | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | `drata evidence update 1 2 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}/versions/{versionId}` | `drata evidence get-version 1 175 202` | exercised | object |

#### Frameworks

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/framework-requirements` | `drata framework requirement list 1` | exercised | 61 rows |
| PUT | `/workspaces/{workspaceId}/framework-requirements/{frameworkRequirementId}` | `drata framework requirement update-legacy 1 2 --data {"customFields":[{"id":1,"value":"v"}]}` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/frameworks` | `drata framework list 1` | exercised | 2 rows |
| POST | `/workspaces/{workspaceId}/frameworks` | `drata framework create 1 --name n --short-name N --description d` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/workspaces/{workspaceId}/frameworks/{frameworkId}` | `drata framework update 1 2 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements` | `drata framework requirements 1 1` | exercised | 61 rows |
| POST | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements` | `drata framework requirement create 1 2 --code c --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}` | `drata framework requirement update 1 2 3 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}/controls` | `drata framework requirement controls 1 1 61` | exercised | 2 rows |

#### Groups

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/groups` | `drata group list` | exercised | 661 rows |

#### HRIS User Identities

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/custom-connections/{connectionId}/hris-user-identities` | `drata custom-connection hris-identity list 1` | unverified: no data | no custom connections |
| POST | `/custom-connections/{connectionId}/hris-user-identities` | `drata custom-connection hris-identity upsert 1 --identity-id e1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}` | `drata custom-connection hris-identity remove 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}` | `drata custom-connection hris-identity get 1 2` | unverified: no data | no custom connections |

#### Infrastructure User Identities

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/infrastructure-user-identities` | `drata infrastructure-identity list 1` | exercised | 281 rows |
| GET | `/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}` | `drata infrastructure-identity get 1 281` | exercised | object |
| GET | `/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}/actions` | `drata infrastructure-identity actions 1 281` | exercised | 2 rows |
| POST | `/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}/actions` | `drata infrastructure-identity run-action 1 2 --action markServiceAccount --reason r` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Monitoring Test Tickets

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| POST | `/workspaces/{workspaceId}/monitoring-tests/{testId}/ticket-links` | `drata monitor ticket link 1 2 https://x.test/T-1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets` | `drata monitor ticket list 1 217` | exercised | 0 rows |
| POST | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets` | `drata monitor ticket create 1 2 --connection-id 3 --field summary string s` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets/{ticketId}` | `drata monitor ticket unlink 1 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets/{ticketId}` | `drata monitor ticket get 1 2 3` | unverified: no data | no tickets on 11 sampled monitors |

#### Monitoring Tests

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/monitoring-tests` | `drata monitor list 1` | exercised | 192 rows |
| POST | `/workspaces/{workspaceId}/monitoring-tests` | `drata monitor create 1 --name n --recipe {"assertion": "nofail", "allConnections": true, "providers": []}` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/monitoring-tests/action-validate-recipe` | `drata monitor validate-recipe 1 --recipe {"assertion": "nofail", "allConnections": true, "providers": []}` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/monitoring-tests/{testId}` | `drata monitor get 1 217` | exercised | object |
| PUT | `/workspaces/{workspaceId}/monitoring-tests/{testId}` | `drata monitor update 1 2 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/monitoring-tests/{testId}/action-retest` | `drata monitor retest 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/monitoring-tests/{testId}/codebase-exclusions` | `drata monitor codebase-exclusion list 1 217` | unverified: no data | HTTP 400: Codebase Exclusions exist only for codebase Monitoring Tests. (no codebase monitors (testSource: 191 DRATA, 1 CUSTOM)) |
| POST | `/workspaces/{workspaceId}/monitoring-tests/{testId}/codebase-exclusions` | `drata monitor codebase-exclusion create 1 2 --reason r --finding-id f` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/monitoring-tests/{testId}/codebase-exclusions/action-delete` | `drata monitor codebase-exclusion remove 1 2 --exclusion-id 10` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/monitoring-tests/{testId}/exclusions` | `drata monitor exclusions 1 217` | exercised | 0 rows |
| POST | `/workspaces/{workspaceId}/monitoring-tests/{testId}/exclusions` | `drata monitor exclusion create 1 2 --reason r --failure sg-1 7` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/monitoring-tests/{testId}/exclusions/action-delete` | `drata monitor exclusion remove 1 2 --exclusion-id 10` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/monitoring-tests/{testId}/failures` | `drata monitor failures 1 217` | exercised | 67 rows |
| GET | `/workspaces/{workspaceId}/monitoring-tests/{testId}/passes` | `drata monitor passes 1 217` | exercised | 16 rows |
| PUT | `/workspaces/{workspaceId}/monitoring-tests/{testId}/recipe` | `drata monitor recipe 1 2 --recipe {"assertion": "nofail", "allConnections": true, "providers": []}` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Personnel

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/personnel` | `drata personnel list` | exercised | 560 rows |
| GET | `/personnel-search` | `drata personnel search` | exercised | 560 rows |
| POST | `/personnel/actions` | `drata personnel run-action --action reset-sync --personnel-id 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/personnel/{personnelId}` | `drata personnel get 562` | exercised | object |
| PUT | `/personnel/{personnelId}` | `drata personnel update 1 --started-at 2026-01-01` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/personnel-search` | `drata personnel search --workspace-id 1` | exercised | 560 rows |
| GET | `/workspaces/{workspaceId}/scoped-personnel-counts` | `drata personnel group counts 1` | exercised | object |
| GET | `/workspaces/{workspaceId}/scoped-personnel-groups` | `drata personnel group list 1` | exercised | 0 rows |
| POST | `/workspaces/{workspaceId}/scoped-personnel-groups` | `drata personnel group add 1 42` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/workspaces/{workspaceId}/scoped-personnel-groups` | `drata personnel group replace 1 --group-id 3 4` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/workspaces/{workspaceId}/scoped-personnel-groups/{groupId}` | `drata personnel group remove 1 42` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Policies

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/policies` | `drata policy list` | exercised | 29 rows |
| POST | `/policies` | `drata policy create --name n --owner-id 1 --source-type EXTERNAL --external-file-id 5 --description d --renewal-date 2027-01-01` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/policies/{policyId}` | `drata policy get 67` | exercised | object |
| PUT | `/policies/{policyId}` | `drata policy update 1 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/policies/{policyId}/actions` | `drata policy actions 67` | exercised | 0 rows |
| POST | `/policies/{policyId}/actions` | `drata policy run-action 1 --action Publish` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/policies/{policyId}/approval-configuration` | `drata policy approval-configuration get 67` | exercised | object |
| POST | `/policies/{policyId}/approval-configuration` | `drata policy approval-configuration add 1 --name Legal --user-id 12 --consensus-rule ALL --timeline 7` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/policies/{policyId}/approval-configuration/{approvalConfigurationTier}` | `drata policy approval-configuration remove 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/policies/{policyId}/approval-configuration/{approvalConfigurationTier}` | `drata policy approval-configuration update 1 2 --name Legal --user-id 12 --consensus-rule ONE_OF --timeline 7` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/policies/{policyId}/owner` | `drata policy owner set 1 5` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/policies/{policyId}/policy-versions` | `drata policy versions 67` | exercised | 1 rows |
| POST | `/policies/{policyId}/policy-versions` | `drata policy version create 1 --source-type EXTERNAL --external-file-id 5 --owner-id 9 --material-change false --renewal-date 2027-01-01` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/policies/{policyId}/policy-versions/{policyVersionId}` | `drata policy version 67 65` | exercised | object |
| PUT | `/policies/{policyId}/policy-versions/{policyVersionId}/file` | `drata policy version replace-file 1 2 --file <repo>/LICENSE` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Policy Languages

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/policies/{policyId}/policy-versions/{policyVersionId}/languages` | `drata policy-language list 67 65` | exercised | 0 rows |
| GET | `/policy-language-settings` | `drata policy-language settings` | blocked | HTTP 400: Policy languages are not enabled for this organization (feature not enabled for org) |
| GET | `/policy-language-versions` | `drata policy-language versions` | exercised | 0 rows |
| GET | `/policy-language-versions/{policyLanguageVersionId}` | `drata policy-language get 1` | unverified: no data | no policy-language versions (list: 0 rows) |

#### Procurement Connection Mappings

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/connections/{connectionId}/vendor-mapping` | `drata connection vendor-mapping get 1` | unverified: no data | no procurement connection; `connection vendor-mapping get 8` (an infra connection) -> 400 "Connection 8 is not a procurement connection" |
| PUT | `/connections/{connectionId}/vendor-mapping` | `drata connection vendor-mapping set 1 --dry-run-mode true` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Risk Documents

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents` | `drata risk document list 1 231` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| POST | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents` | `drata risk upload 1 2 --file <repo>/LICENSE` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents/{documentId}` | `drata risk document remove 1 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents/{documentId}` | `drata risk document get 1 2 3` | unverified: no data | risk documents list is 402 (blocked); no id |

#### Risk Library

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| POST | `/risk-library/action-copy` | `drata risk library copy --bulk-action-type COPY_BY_IDS --register-id 1 --risk-id LIB-1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/risk-registers/{riskRegisterId}/risk-library` | `drata risk library list 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/risk-registers/{riskRegisterId}/risk-library/{riskLibraryId}` | `drata risk library get 1 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |

#### Risk Notes

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes` | `drata risk note list 1 231` | exercised | 0 rows |
| POST | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes` | `drata risk note create 1 2 --comment c` | exercised (write) | `risk note create 1 231`: note 2 created, read back, then removed |
| DELETE | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` | `drata risk note remove 1 2 3` | exercised (write) | removed note 2; `list` `[]`, `get` 404 ENTITY_NOT_FOUND |
| GET | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` | `drata risk note get 1 2 3` | unverified: no data | no risk notes on sampled risk |
| PUT | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` | `drata risk note update 1 2 3 --comment c` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Risk Registers

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/risk-registers` | `drata register list` | exercised | 1 rows |
| POST | `/risk-registers` | `drata register create --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/risk-registers/{riskRegisterId}` | `drata register remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/risk-registers/{riskRegisterId}` | `drata register get 1` | exercised | object |
| PUT | `/risk-registers/{riskRegisterId}` | `drata register update 1 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Risk Tickets

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| POST | `/risk-registers/{riskRegisterId}/risks/{riskId}/ticket-links` | `drata risk ticket link 1 2 https://x.test/T-1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/risk-registers/{riskRegisterId}/risks/{riskId}/tickets` | `drata risk ticket list 1 231` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| POST | `/risk-registers/{riskRegisterId}/risks/{riskId}/tickets` | `drata risk ticket create 1 2 --connection-id 3 --field summary string s` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/risk-registers/{riskRegisterId}/risks/{riskId}/tickets/{ticketId}` | `drata risk ticket unlink 1 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Risks

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/risk-categories` | `drata risk-category list` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| POST | `/risk-categories` | `drata risk-category create --name n` | blocked | HTTP 402 on `create --name zzz-clitest-risk-category`: You must upgrade your plan to use this feature; nothing created |
| POST | `/risk-categories/action-delete` | `drata risk-category remove-many --id 1 2` | unverified: no data | create is 402, so no category id to remove |
| GET | `/risk-registers/{riskRegisterId}/insights` | `drata risk insights 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/risk-registers/{riskRegisterId}/risks` | `drata risk list 1` | exercised | 50 rows; exactly 50 risks: raw cursor walk confirms page 2 is empty |
| POST | `/risk-registers/{riskRegisterId}/risks` | `drata risk create 1 --title t --description d` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/risk-registers/{riskRegisterId}/risks-posture-over-time` | `drata risk posture 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/risk-registers/{riskRegisterId}/risks-report` | `drata risk report 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/risk-registers/{riskRegisterId}/risks-search` | `drata risk search --register-id 1` | exercised | 50 rows |
| GET | `/risk-registers/{riskRegisterId}/risks-stats` | `drata risk stats 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| POST | `/risk-registers/{riskRegisterId}/risks/action-delete` | `drata risk remove-many 1 --risk-id 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/risk-registers/{riskRegisterId}/risks/{riskId}` | `drata risk remove 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/risk-registers/{riskRegisterId}/risks/{riskId}` | `drata risk get 1 231` | exercised | object |
| PUT | `/risk-registers/{riskRegisterId}/risks/{riskId}` | `drata risk update 1 2 --title t` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/risk-settings` | `drata risk-settings get` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/risks-search` | `drata risk search` | exercised | 50 rows |

#### Standard Connections

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/aws-connections` | `drata connection aws list` | exercised | 0 rows |
| POST | `/aws-connections` | `drata connection aws create --data @<repo>/tests/fixtures/connection-aws.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/aws-connections/{connectionId}` | `drata connection aws remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/aws-connections/{connectionId}` | `drata connection aws get 1` | unverified: no data | no AWS connections (list: 0 rows) |
| PUT | `/aws-connections/{connectionId}` | `drata connection aws update 1 --data @<repo>/tests/fixtures/connection-aws.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/azure-connections` | `drata connection azure list` | exercised | 0 rows |
| POST | `/azure-connections` | `drata connection azure create --data @<repo>/tests/fixtures/connection.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/azure-connections/{connectionId}` | `drata connection azure remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/azure-connections/{connectionId}` | `drata connection azure get 1` | unverified: no data | no Azure connections (list: 0 rows) |
| PUT | `/azure-connections/{connectionId}` | `drata connection azure update 1 --data @<repo>/tests/fixtures/connection.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/gcp-connections` | `drata connection gcp list` | exercised | 0 rows |
| POST | `/gcp-connections` | `drata connection gcp create --data @<repo>/tests/fixtures/connection-gcp.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/gcp-connections/{connectionId}` | `drata connection gcp remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/gcp-connections/{connectionId}` | `drata connection gcp get 1` | unverified: no data | no GCP connections (list: 0 rows) |
| PUT | `/gcp-connections/{connectionId}` | `drata connection gcp update 1 --data @<repo>/tests/fixtures/connection-gcp.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/gitlab-connections` | `drata connection gitlab list` | exercised | 0 rows |
| POST | `/gitlab-connections` | `drata connection gitlab create --data @<repo>/tests/fixtures/connection-gitlab.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/gitlab-connections/{connectionId}` | `drata connection gitlab remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/gitlab-connections/{connectionId}` | `drata connection gitlab get 1` | unverified: no data | no GitLab connections (list: 0 rows) |
| PUT | `/gitlab-connections/{connectionId}` | `drata connection gitlab update 1 --data @<repo>/tests/fixtures/connection-gitlab.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Tasks

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/tasks` | `drata task list 1` | exercised | 2 rows |
| POST | `/workspaces/{workspaceId}/tasks` | `drata task create 1 --title t --due-date 2026-01-02` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/tasks/{taskId}` | `drata task get 1 2` | exercised | object |
| PUT | `/workspaces/{workspaceId}/tasks/{taskId}` | `drata task update 1 2 --title t` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/workspaces/{workspaceId}/tasks/{taskId}/actions` | `drata task run-action 1 2 --action complete` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/upcoming-tasks` | `drata task upcoming 1` | exercised | 77 rows |

#### Ticketing Connections

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/ticketing-connections` | `drata ticketing-connection list` | exercised | 1 rows |
| GET | `/ticketing-connections/{connectionId}/issue-types` | `drata ticketing-connection issue-types 10 --project-id 10858` | exercised | 2 rows |
| GET | `/ticketing-connections/{connectionId}/issue-types/{issueTypeId}/fields` | `drata ticketing-connection issue-type-fields 10 10928 --project-id 10858` | exercised | 8 rows |
| GET | `/ticketing-connections/{connectionId}/lists` | `drata ticketing-connection lists 10` | unverified: no data | HTTP 400: Lists are not available for JIRA Connections. (only connection is JIRA) |
| GET | `/ticketing-connections/{connectionId}/projects` | `drata ticketing-connection projects 10` | exercised | 56 rows |
| GET | `/ticketing-connections/{connectionId}/teams` | `drata ticketing-connection teams 10` | unverified: no data | HTTP 400: Teams are not available for JIRA Connections. (only connection is JIRA) |

#### Uploads

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| POST | `/upload-urls` | `drata upload-url create --purpose evidence --workspace 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### User Documents

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/users/{userId}/documents` | `drata user document list 572` | exercised | 0 rows |
| POST | `/users/{userId}/documents` | `drata user document upload 1 --file <repo>/LICENSE --type SEC_TRAINING` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/users/{userId}/documents/{documentId}` | `drata user document remove 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/users/{userId}/documents/{documentId}` | `drata user document get 1 2` | unverified: no data | no user documents on 12 sampled users |

#### User's Assigned Policies

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/users/{userId}/assigned-policies` | `drata user assigned-policy list 572` | exercised | 22 rows |
| POST | `/users/{userId}/assigned-policies/{policyId}/action-acknowledge` | `drata user assigned-policy acknowledge 1 2 --accepted-at 2026-12-01T00:00:00.000Z` | exercised (write) | Scott's own user, policy 56 (Vendor Management Policy, version 81); read back `sourceType PUBLIC_API`; permanent by design |

#### Users and Roles

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/roles` | `drata user roles` | exercised | 36 rows |
| GET | `/roles/{roleId}` | `drata user role 38` | exercised | object |
| GET | `/roles/{roleId}/users` | `drata user role-users 38` | exercised | 0 rows |
| GET | `/users` | `drata user list` | exercised | 571 rows |
| GET | `/users/{userId}` | `drata user get 572` | exercised | object |

#### Vendor Agent Reviews

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-links` | `drata vendor security-review provide-trust-center-access-link 1 2 --data @<repo>/tests/fixtures/access-link.json` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-request-requirements` | `drata vendor security-review access-request-requirements 1 20` | blocked | HTTP 403: The AI agent is not available for this account or Security Review. |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-request-skips` | `drata vendor security-review skip-trust-center-access-request 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-requests` | `drata vendor security-review request-trust-center-access 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/agent` | `drata vendor security-review start-agent 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessment-runs` | `drata vendor security-review start-assessment 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessment-runs/current` | `drata vendor security-review stop-assessment 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/criteria-confirmations` | `drata vendor security-review confirm-criteria 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/documents` | `drata vendor security-review add-documents 1 2 --file <repo>/LICENSE` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/finalizations` | `drata vendor security-review finalize 1 2 --decision approved` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaire` | `drata vendor security-review follow-up-questionnaire 1 20` | blocked | HTTP 403: The AI agent is not available for this account or Security Review. |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaire-sends` | `drata vendor security-review send-follow-up-questionnaire 1 2 --email sec@vendor.test` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaires` | `drata vendor security-review generate-follow-up-questionnaire 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observation-suggestions` | `drata vendor security-review observation-suggestion list 1 20` | blocked | HTTP 403: The AI agent is not available for this account or Security Review. |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observation-suggestions` | `drata vendor security-review observation-suggestion create 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/public-document-collections` | `drata vendor security-review collect-public-documents 1 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Vendor Criteria

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendor-criteria` | `drata vendor-criteria list` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| POST | `/vendor-criteria` | `drata vendor-criteria create --name Data Security --description Evaluate it --vendor-risk-level-id 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/vendor-criteria/{criterionId}` | `drata vendor-criteria remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendor-criteria/{criterionId}` | `drata vendor-criteria get 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| PUT | `/vendor-criteria/{criterionId}` | `drata vendor-criteria update 1 --name Data Security` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/workspaces/{workspaceId}/vendor-criteria-creations` | `drata vendor-criteria-creation list 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |

#### Vendor Documents

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendors/{vendorId}/documents` | `drata vendor document list 1` | exercised | 9 rows |
| POST | `/vendors/{vendorId}/documents` | `drata vendor upload 1 --file <repo>/LICENSE` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/documents/{documentId}` | `drata vendor document get 1 55` | exercised | object |

#### Vendor Questionnaires

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendor-questionnaire-templates` | `drata vendor-questionnaire-template list` | exercised | 3 rows |
| GET | `/vendor-questionnaire-templates/{questionnaireId}/questions` | `drata vendor-questionnaire-template questions 3` | exercised | 12 rows |
| GET | `/vendors/{vendorId}/questionnaires` | `drata vendor questionnaire list 1` | exercised | 0 rows |
| POST | `/vendors/{vendorId}/questionnaires` | `drata vendor questionnaire send 1 --email a@example.com --questionnaire-id 2 --security-review-id 3 --email-content hello` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/questionnaires/{questionnaireId}` | `drata vendor questionnaire get 1 2` | unverified: no data | no vendor questionnaires on all 33 vendors |
| GET | `/vendors/{vendorId}/questionnaires/{questionnaireId}/questions` | `drata vendor questionnaire questions 1 2` | unverified: no data | no vendor questionnaires on all 33 vendors |

#### Vendor Risk Levels

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendor-risk-levels` | `drata vendor-risk-level list` | exercised | 6 rows |

#### Vendor Security Review Assessments

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessments` | `drata vendor security-review assessment list 1 20` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessments-stats` | `drata vendor security-review assessment stats 1 20` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessments/{assessmentId}` | `drata vendor security-review assessment get 1 20 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/residual-risk` | `drata vendor security-review residual-risk 1 20` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| PUT | `/vendors/{vendorId}/security-reviews/{securityReviewId}/residual-risk` | `drata vendor security-review residual-risk set 1 2 --residual-risk-level-id 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Vendor Security Review Notes

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes` | `drata vendor security-review note list 1 20` | exercised | 0 rows |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes` | `drata vendor security-review note create 1 2 --note x` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes/{securityReviewNoteId}` | `drata vendor security-review note remove 1 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes/{securityReviewNoteId}` | `drata vendor security-review note get 1 2 3` | unverified: no data | no notes on any of 17 security reviews |
| PUT | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes/{securityReviewNoteId}` | `drata vendor security-review note update 1 2 3 --note x` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Vendor Security Review Observations

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations` | `drata vendor security-review observation list 1 20` | exercised | 0 rows |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations` | `drata vendor security-review observation create 1 2 --observation x` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| DELETE | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations/{observationId}` | `drata vendor security-review observation remove 1 2 3` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations/{observationId}` | `drata vendor security-review observation get 1 2 3` | unverified: no data | no observations on any of 17 security reviews |
| PUT | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations/{observationId}` | `drata vendor security-review observation update 1 2 3 --observation x` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Vendor Security Reviews

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendor-security-reviews` | `drata vendor-security-review list` | exercised | 17 rows |
| POST | `/vendors/{vendorId}/security-questionnaires` | `drata vendor security-review upload-questionnaire 1 --file <repo>/LICENSE` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews` | `drata vendor security-review list 1` | exercised | 2 rows |
| POST | `/vendors/{vendorId}/security-reviews` | `drata vendor security-review create 1 --review-deadline-at 2026-12-31 --status NOT_YET_STARTED --type SECURITY` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/security-reviews/with-file` | `drata vendor security-review create-with-file 1 --file <repo>/LICENSE --title t --review-deadline-at 2026-12-31 --status NOT_YET_STARTED --type SECURITY --document-type COMPLIANCE_REPORT` | unverified: no data | no `zzz-clitest-` vendor exists, and creating one is outside the approved write list; B1-01 transport not confirmed live |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}` | `drata vendor security-review get 1 20` | exercised | object |
| PUT | `/vendors/{vendorId}/security-reviews/{securityReviewId}` | `drata vendor security-review update 1 2 --title t` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/actions` | `drata vendor security-review actions 1 20` | exercised | 1 rows |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/actions` | `drata vendor security-review run-action 1 2 --action finalize` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/security-questionnaires` | `drata vendor security-review questionnaires 1 20` | exercised | 0 rows |
| POST | `/vendors/{vendorId}/security-reviews/{securityReviewId}/security-questionnaires` | `drata vendor security-review upload-questionnaire-to-review 1 2 --file <repo>/LICENSE` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/summary/status` | `drata vendor security-review summary 1 20` | exercised | object |
| GET | `/vendors/{vendorId}/security-reviews/{securityReviewId}/workflow` | `drata vendor security-review workflow 1 20` | blocked | HTTP 402: You must upgrade your plan to use this feature |

#### Vendor Types

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendor-types` | `drata vendor-type list` | exercised | 5 rows |
| POST | `/vendor-types` | `drata vendor-type create --name n` | exercised (write) | `zzz-clitest-vendor-type` created as id 6, seen in `list` |
| DELETE | `/vendor-types/{vendorTypeId}` | `drata vendor-type remove 1` | exercised (write) | `vendor-type remove 6`: gone from `list` (soft delete) |
| PUT | `/vendor-types/{vendorTypeId}` | `drata vendor-type update 1 --name n` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Vendors

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/vendors` | `drata vendor list` | exercised | 33 rows |
| POST | `/vendors` | `drata vendor create --name x` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors-search` | `drata vendor search` | exercised | 32 rows |
| GET | `/vendors-stats` | `drata vendor stats --expand status` | exercised | object |
| DELETE | `/vendors/{vendorId}` | `drata vendor remove 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}` | `drata vendor get 1` | exercised | object |
| PUT | `/vendors/{vendorId}` | `drata vendor update 1 --name x` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| PUT | `/vendors/{vendorId}/inherent-risk` | `drata vendor inherent-risk set 1 --inherent-risk-level-id 2` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| POST | `/vendors/{vendorId}/inherent-risk/action-classify` | `drata vendor inherent-risk classify 1` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |
| GET | `/vendors/{vendorId}/inherent-risk/classification` | `drata vendor inherent-risk classification 1` | blocked | HTTP 402: You must upgrade your plan to use this feature |
| GET | `/vendors/{vendorId}/trust-overview` | `drata vendor trust-overview 1` | failed (server) | Drata 502 Bad Gateway on vendor 1, reproduced with `drata raw GET /vendors/1/trust-overview`; vendors 36 and 37 return 404 |

#### Version Control User Identities

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces/{workspaceId}/version-control-user-identities` | `drata version-control-identity list 1` | exercised | 237 rows |
| GET | `/workspaces/{workspaceId}/version-control-user-identities/{identityId}` | `drata version-control-identity get 1 237` | exercised | object |
| GET | `/workspaces/{workspaceId}/version-control-user-identities/{identityId}/actions` | `drata version-control-identity actions 1 237` | exercised | 4 rows |
| POST | `/workspaces/{workspaceId}/version-control-user-identities/{identityId}/actions` | `drata version-control-identity run-action 1 2 --action retractWriteAccess` | not run: write | excluded from the live run (irreversible or outside the approved list); wiremock covers it |

#### Workspaces

| Method | Path | Command | Status | Note |
|---|---|---|---|---|
| GET | `/workspaces` | `drata workspace list` | exercised | 1 rows |

## Resolved Decisions

- 2026-12-13, Scott: fix everything found, curate everything, in phases; nothing parked. Reverses the 2026-11-05 author decision to keep the 81 raw-only
- 2026-12-13, author: target the live spec (345), not the embedded one. Curating 308 would ship known-broken ticket commands
- 2026-12-13, author: `bin/refresh-spec` stays out of `otto ci`; Phase 19 runs `--check` before release. CI must not depend on a docs site
- 2026-12-13, author + staff (predecessor panel): acknowledge `<USER>` is required; guard is `require_writes` + preamble + confirm. No pre-flight `GET /users/{id}`: separate permission, cannot tell intent, extra request
- 2026-12-13, author: acknowledge takes many policy ids with one confirm and per-item results, so acknowledging a set of policies is one command. (`acks.py` only reads; it is not the reason)
- 2026-12-13, author: `--accepted-at` required and passed through; no date crate
- 2026-12-13, author + staff (predecessor panel): `drain_pages` fails closed for every cursor list
- 2026-12-13, author: `require_writes(method, path)` on every mutating handler, existing ones included
- 2026-12-13, author: `policy update --owner-id` is removed, not redirected. A flag that silently writes to another op hides a write; `policy owner set` is explicit
- 2026-12-13, author + panel round 1: B1-01 closes in code: multipart first, JSON-base64 retry on 415. The live transport is recorded in Phase 19; no outcome leaves the user on `raw`
- 2026-12-13, author + panel round 1: `includeTotalCount` becomes `--count` on every list that declares it. The earlier exemption reason was false when `--limit` or filters cut the rows
- 2026-12-13, author + panel round 1: nullable fields get `--clear-<field>` flags, enforced by `nullable_fields_can_be_cleared`; `--data` null also works
- 2026-12-13, author + panel round 1: conformance harness widens per area (`CONFORMANCE_DOMAIN`) so every phase lands green; deleted in Phase 6
- 2026-12-13, author + panel round 1: per-row tests are named in the doc by row ID (`tests/appendix_b.rs`)
- 2026-12-13, author + panel round 1: ticket flags keep their current spelling; only the endpoints change
- 2026-12-13, author: event PDF jobs get `--wait` and `--save`. Printing a 10-minute URL and stopping is the half-measure
- 2026-12-13, author: SafeBase item 7 resolves to empty list + exit 0 for a list verb
- 2026-12-13, author: assigned-policy (Phase 8) stays after the conformance phases. It needs `require_writes`, the fail-closed drain and `ListArgs` (Phases 1-2), and landing it before Phases 3-7 would put it outside `CONFORMANCE_DOMAIN`'s growth order
- 2026-12-13, panel round 1, demoted: "fail-closed drain breaks lists that return `{}`" (resolved above; Risks row); "rollback for risk library copy" (one POST, nothing to roll back)

## Alternatives Considered

### Alternative 1: curate the 81 against the embedded spec, fix drift later
- **Why not chosen:** ships broken ticket commands and a known-stale target; Scott ruled out deferral

### Alternative 2: codegen commands from the spec
- **Why not chosen:** rejected in June for the whole CLI (`docs/design/2026-06-27-architecture.md`). The spec-driven tests give codegen's guarantee without its cost

### Alternative 3: fix findings per command, no spec-driven tests
- **Why not chosen:** the same drift would regrow at the next refresh; the remedy has to be structural

### Alternative 4: run `refresh-spec --check` in CI
- **Cons:** CI goes red when Drata's docs site is down or changes layout, unrelated to the change under test
- **Why not chosen:** Phase 19 runs it at release, where drift matters

### Alternative 5: conformance tests with a per-op exemption table
- **Cons:** an exemption table outlives its reason and becomes a parking lot
- **Why not chosen:** per-area domain that ends deleted (Phase 6)

## Technical Considerations

### Dependencies
- No new crates (`base64` already present). `bin/refresh-spec` is stdlib-only Python

### Blast Radius
- Build (Phases 0-18): this repo only
- Phase 19: release of this repo; live writes on Tatari's Drata tenant limited to the list in Phase 19
- Phase 20: `tatari-tv/soc2-policy-docs` `bin/checks/acks.py`, its tests and `Dockerfile` (`ARG DRATA_VERSION` pins v0.3.3 today). Ship order: Phase 19 release first, then the Phase 20 PR
- `tatari-skills` `vendor-eval` uses `drata vendor list | create`, `whoami`, `raw`: flags only grow. Nothing breaks
- Breaking CLI changes, listed in the release PR body and README (the README's Breaking changes section is the canonical list):
  - `ticket link` and `ticket create` target the live endpoints
  - `ticket link --ticket-url` removed; the ticket URL is positional (found in Phase 0)
  - `policy update --owner-id` removed (use `policy owner set`)
  - `access-review app users set --user` and `--role` take separate argv values instead of `:`-joined strings
  - `create-with-file` no longer prints a `drata raw` hint on 415; it retries as JSON
  - every path id the spec types as a number refuses a non-numeric or zero value with exit 2 before any request, control and risk ticket ids included (Phases 1-2)
  - `register create --owner-ids` / `--workspace-ids` with no values is a parse error (Phase 4)
  - commands that already took `--data` merge it with flags instead of rejecting the combination (Phase 2)
  - free-string flags now take the spec's enum values; a value outside the spec exits 2 (Phases 3-6)

### Performance
- No change. Drains pace pages (150 ms) and stop at `MAX_PAGES`; `--wait` polls every 2 s within one deadline

### Security
- `require_writes` before any prompt on every mutating verb; send-time guard kept
- Acknowledge: required `<USER>`, preamble, confirm, help text
- `--save` uses the credential-free presigned client; the signed URL's query is never printed or logged
- Credential-bearing bodies keep file-or-stdin-only `--data`
- Irreversible writes, labeled in help: acknowledge, `policy run-action` Publish | Approve | OverrideApprove, `control reset-mappings`, `risk library copy`, `risk remove-many`, `risk-category remove-many`, `background-check create`, `personnel run-action reset-sync-all`, `custom-connection session run-action complete`, `audit create`

### Testing Strategy
- Command table: one row per op, one request with that method and path
- `tests/conformance.rs`: eleven spec-driven tests (the ten in Architecture, plus `every_cursor_list_streams_with_all` from the round-3 audit fold)
- `tests/appendix_b.rs`: 81 tests, one per Appendix B row, each run once against its reverted fix
- wiremock for multipart and the JSON retry, 207 and per-item rules, malformed pages, `nextPage` drains, empty 200, write-guard refusal, presigned download
- Phase 19 live shakedown, Phase 20 live comparison

### Rollout Plan
- Phases 0-18: one commit per phase on `drata-api-full-conformance`, `otto ci` green each
- Phase 19: spec check, release, install, live shakedown
- Phase 20: soc2-policy-docs PR

## Risks and Mitigations

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Drata changes the docs page layout and `refresh-spec` breaks | Med | Low | fails loudly naming the missing key; embedded spec untouched |
| Fail-closed drain breaks a list whose server omits `pagination` | Low | Med | error names path and page; Phase 19 runs every read verb; `raw` still reaches it |
| `require_writes` on old handlers changes when an error appears | Low | Low | same `WriteGuardError` text; only the order changes |
| Breaking CLI changes hit a caller | Low | Med | listed in PR body and README; no caller found in `tatari-skills` or `soc2-policy-docs` |
| Acknowledge for the wrong user | Low | High | required `<USER>`, preamble, confirm, `require_writes` |
| Server rejects both `create-with-file` transports | Low | Med | Phase 19 records it with both responses; that is a Drata defect report, and both transports stay implemented |
| Beta ops change shape | Med | Low | `(beta)` in help; spec-driven tests catch spec changes at refresh |
| A 💎 area returns 402 on Tatari's plan | Med | Low | wiremock covers the build; Phase 19 records blocked ops |

## Open Questions

None.

## Review Log

- Pass 1, draft: from the five audits plus the predecessor doc (curate the 81)
- Pass 2, correctness: target 345, not 308; coverage 225 -> 235 after Phase 0; audit-request control paths in Phase 13, vendor-mapping in Phase 16
- Pass 3, clarity: Appendix B rows carry IDs; Appendix C lists every live change with phase and disposition
- Pass 4, edge cases: `--owner-id` removal stated as breaking; `require_writes` on existing handlers; acknowledge batch failure semantics; `--wait` deadline
- Pass 5, excellence: every Non-Goal is an exclusion with a reason; voice pass
- Panel round 1 (`~/.cache/review-panel/runs/cda79c45/synthesis.md`), both seats, all folded:
  - must-fix 1: harness widens per area; cross-cutting rows owned by Phases 1-2
  - must-fix 2: B1-01 closes in code (JSON-base64 retry); Phase 19 records the transport
  - must-fix 3: five new spec-driven tests (body keys, content type, examples, nullable, page size); enum test driven from the spec; param test op-scoped; encoding covers `/ ? # %` and numeric rejection; superseded rule covers "Use ... instead"; multiline `rg -U`; per-row tests named
  - must-fix 4: per-op page size (`audit request controls` 50); `drain_next_page` for ticketing
  - must-fix 5: `remove-many` atomic, off the per-item list; `evaluate-evidence` added; upsert shapes all defined
  - must-fix 6: job enum `Pending/Running/Completed/Failed`; `get_to_file`; `--save` semantics; one deadline; stderr progress
  - must-fix 7: Dockerfile pin; Phase 20 owns the cutover
  - must-fix 8: Appendix C recomputed in full (65 ops), each with phase and disposition; `frameworkTag` on framework requirements -> Phase 12; ticket 503/422 -> Phase 0
  - must-fix 9: `--data` merge rules and credential mode
  - must-fix 19, 21: 55 med; B1-11 decided
  - cheap-wins: ticket flags kept; `require_writes(method, path)`; `--user`/`--role` as separate argv; `--count` replaces the false exemption; `--clear-<field>`; Phase 13 is 5 beta; Phases 19-20 make done mean live
  - defer 14: acknowledge rationale reworded (acks.py reads only)

## References

- `docs/handoff/curate-raw-only-operations.md`
- `docs/plan/2026-11-05-drata-v2-endpoint-coverage.md` (pattern copied)
- `docs/shakedown-v0.3.0.md` (Phase 7)
- `spec/drata-openapi-v2.json`; live source in Architecture

## Appendix A: The 120 raw-only ops (live spec) by phase

Generated from the live spec minus the command-table rows at 019b2ae. "New in live" marks ops absent from the embedded spec.

### Ops for Phase 0: Ticket repair and ticketing connections (10 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Risk Tickets | `POST` | `/risk-registers/{riskRegisterId}/risks/{riskId}/ticket-links` | yes |  | Link Risk Ticket |
| Ticketing Connections | `GET` | `/ticketing-connections` | yes |  | List Ticketing Connections |
| Ticketing Connections | `GET` | `/ticketing-connections/{connectionId}/issue-types` | yes |  | List Ticketing Connection Issue Types |
| Ticketing Connections | `GET` | `/ticketing-connections/{connectionId}/issue-types/{issueTypeId}/fields` | yes |  | List Ticketing Connection Issue Type Fields |
| Ticketing Connections | `GET` | `/ticketing-connections/{connectionId}/lists` | yes |  | List Ticketing Connection Lists |
| Ticketing Connections | `GET` | `/ticketing-connections/{connectionId}/projects` | yes |  | List Ticketing Connection Projects |
| Ticketing Connections | `GET` | `/ticketing-connections/{connectionId}/teams` | yes |  | List Ticketing Connection Teams |
| Control Tickets | `POST` | `/workspaces/{workspaceId}/controls/{controlId}/ticket-links` | yes |  | Link Control Ticket |
| Monitoring Test Tickets | `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/ticket-links` | yes |  | Link Monitoring Test Ticket |
| Monitoring Test Tickets | `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets/{ticketId}` | yes |  | Get Monitoring Test Ticket |

### Ops for Phase 8: User assigned policies (2 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| User's Assigned Policies | `GET` | `/users/{userId}/assigned-policies` |  |  | Get User's Assigned Policy details |
| User's Assigned Policies | `POST` | `/users/{userId}/assigned-policies/{policyId}/action-acknowledge` |  |  | Acknowledge User's Assigned Policy |

### Ops for Phase 9: Document sub-resources (12 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Device Documents | `GET` | `/devices/{deviceId}/documents` |  |  | List Device Documents |
| Device Documents | `DELETE` | `/devices/{deviceId}/documents/{documentId}` |  |  | Delete Device Document |
| Device Documents | `GET` | `/devices/{deviceId}/documents/{documentId}` |  |  | Get Device Document |
| Risk Documents | `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents` |  |  | List Risk Documents |
| Risk Documents | `DELETE` | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents/{documentId}` |  |  | Delete Risk Document |
| Risk Documents | `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/documents/{documentId}` |  |  | Get Risk Document |
| User Documents | `GET` | `/users/{userId}/documents` |  |  | List User Documents |
| User Documents | `POST` | `/users/{userId}/documents` |  |  | Upload User Document |
| User Documents | `DELETE` | `/users/{userId}/documents/{documentId}` |  |  | Delete User Document |
| User Documents | `GET` | `/users/{userId}/documents/{documentId}` |  |  | Get User Document |
| Vendor Documents | `GET` | `/vendors/{vendorId}/documents` |  |  | List Vendor Documents |
| Vendor Documents | `GET` | `/vendors/{vendorId}/documents/{documentId}` |  |  | Get Vendor Document |

### Ops for Phase 10: Policies (6 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Policies | `POST` | `/policies/{policyId}/actions` |  |  | Perform Policy Action |
| Policies | `GET` | `/policies/{policyId}/approval-configuration` |  |  | Get Policy Approval Configuration |
| Policies | `POST` | `/policies/{policyId}/approval-configuration` |  |  | Add Review Group Configuration |
| Policies | `DELETE` | `/policies/{policyId}/approval-configuration/{approvalConfigurationTier}` |  |  | Remove Review Group Configuration |
| Policies | `PUT` | `/policies/{policyId}/approval-configuration/{approvalConfigurationTier}` |  |  | Update Review Group Configuration |
| Policies | `PUT` | `/policies/{policyId}/owner` |  |  | Assign Policy Owner |

### Ops for Phase 11: Control sub-resources (12 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Controls | `POST` | `/workspaces/{workspaceId}/controls/action-reset-mappings` |  |  | Reset Control Requirement Mappings |
| Controls | `POST` | `/workspaces/{workspaceId}/controls/{controlId}/actions` |  |  | Perform Control Action |
| Control Notes | `GET` | `/workspaces/{workspaceId}/controls/{controlId}/notes` |  |  | List Control Notes |
| Control Notes | `POST` | `/workspaces/{workspaceId}/controls/{controlId}/notes` |  |  | Create Control Note |
| Control Notes | `DELETE` | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` |  |  | Delete Control Note |
| Control Notes | `GET` | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` |  |  | Get Control Note |
| Control Notes | `PUT` | `/workspaces/{workspaceId}/controls/{controlId}/notes/{noteId}` |  |  | Update Control Note |
| Control Owners | `GET` | `/workspaces/{workspaceId}/controls/{controlId}/owners` |  |  | List Control Owners |
| Control Owners | `POST` | `/workspaces/{workspaceId}/controls/{controlId}/owners` |  |  | Add Control Owner |
| Control Owners | `PUT` | `/workspaces/{workspaceId}/controls/{controlId}/owners` |  |  | Modify Control Owners |
| Control Owners | `DELETE` | `/workspaces/{workspaceId}/controls/{controlId}/owners/{ownerId}` |  |  | Delete Control Owner |
| Controls | `GET` | `/workspaces/{workspaceId}/controls/{controlId}/workspace-group` | yes | yes | Get Control Workspace Group |

### Ops for Phase 12: Tasks and framework requirements (10 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Frameworks | `GET` | `/workspaces/{workspaceId}/framework-requirements` |  |  | List Framework Requirements |
| Frameworks | `PUT` | `/workspaces/{workspaceId}/framework-requirements/{frameworkRequirementId}` |  |  | Update Framework Requirement |
| Frameworks | `POST` | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements` |  |  | Create Framework Requirements |
| Frameworks | `PUT` | `/workspaces/{workspaceId}/frameworks/{frameworkId}/requirements/{requirementId}` |  |  | Update Framework Requirement |
| Tasks | `GET` | `/workspaces/{workspaceId}/tasks` |  |  | List Tasks |
| Tasks | `POST` | `/workspaces/{workspaceId}/tasks` |  |  | Create Task |
| Tasks | `GET` | `/workspaces/{workspaceId}/tasks/{taskId}` |  |  | Get Task |
| Tasks | `PUT` | `/workspaces/{workspaceId}/tasks/{taskId}` |  |  | Update Task |
| Tasks | `POST` | `/workspaces/{workspaceId}/tasks/{taskId}/actions` |  |  | Perform Task Action |
| Tasks | `GET` | `/workspaces/{workspaceId}/upcoming-tasks` |  |  | List Upcoming Tasks |

### Ops for Phase 13: Audits and audit requests (12 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Audits | `POST` | `/workspaces/{workspaceId}/audits` | yes |  | Create Audit |
| Audits | `GET` | `/workspaces/{workspaceId}/audits/{auditId}/personnel` | yes |  | List Audit Personnel |
| Audits | `GET` | `/workspaces/{workspaceId}/audits/{auditId}/request-owners` | yes |  | List Audit Request Owners |
| Audit Requests | `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests` |  |  | List Audit Requests |
| Audit Requests | `POST` | `/workspaces/{workspaceId}/audits/{auditId}/requests/action-evaluate-evidence` | yes | yes | Evaluate Audit Request Evidence |
| Audit Requests | `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}` |  |  | Get Audit Request |
| Audit Requests | `DELETE` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | yes | yes | Unmap Audit Request Controls |
| Audit Requests | `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | yes |  | List Audit Request Controls |
| Audit Requests | `PUT` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/controls` | yes | yes | Map Audit Request Controls |
| Audit Requests | `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence` | yes |  | List Audit Request Evidence |
| Audit Requests | `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis` | yes | yes | Get Audit Request Evidence Analysis |
| Audit Requests | `POST` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}/evidence-analysis/actions` | yes | yes | Decide an Audit Request Evidence Analysis |

### Ops for Phase 14: Risk notes, library, categories, reports and settings (16 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Risks | `GET` | `/risk-categories` | yes |  | List Risk Categories |
| Risks | `POST` | `/risk-categories` | yes |  | Create Risk Category |
| Risks | `POST` | `/risk-categories/action-delete` | yes |  | Delete Risk Categories |
| Risk Library | `POST` | `/risk-library/action-copy` |  |  | Copies Risk Library Items to a Risk Register. |
| Risk Library | `GET` | `/risk-registers/{riskRegisterId}/risk-library` |  |  | List Risk Libraries |
| Risk Library | `GET` | `/risk-registers/{riskRegisterId}/risk-library/{riskLibraryId}` |  |  | Get Risk Library Item by ID. |
| Risks | `GET` | `/risk-registers/{riskRegisterId}/risks-posture-over-time` | yes |  | Get Risk posture over time |
| Risks | `GET` | `/risk-registers/{riskRegisterId}/risks-report` | yes |  | Download Risks report |
| Risks | `GET` | `/risk-registers/{riskRegisterId}/risks-stats` | yes |  | Get Risk statistics |
| Risks | `POST` | `/risk-registers/{riskRegisterId}/risks/action-delete` | yes |  | Delete Risks |
| Risk Notes | `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes` |  |  | List Risk Notes |
| Risk Notes | `POST` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes` |  |  | Create Risk Note |
| Risk Notes | `DELETE` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` |  |  | Delete Risk Note |
| Risk Notes | `GET` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` |  |  | Get Risk Note |
| Risk Notes | `PUT` | `/risk-registers/{riskRegisterId}/risks/{riskId}/notes/{noteId}` |  |  | Update Risk Note |
| Risks | `GET` | `/risk-settings` | yes |  | Get Risk settings |

### Ops for Phase 15: Vendor types, stats, criteria, inherent risk, review suggestions (15 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Vendor Criteria | `POST` | `/vendor-criteria` | yes |  | Create Vendor Criterion |
| Vendor Criteria | `DELETE` | `/vendor-criteria/{criterionId}` | yes |  | Delete Vendor Criterion |
| Vendor Criteria | `GET` | `/vendor-criteria/{criterionId}` | yes |  | Get Vendor Criterion |
| Vendor Criteria | `PUT` | `/vendor-criteria/{criterionId}` | yes |  | Update Vendor Criterion |
| Vendor Types | `GET` | `/vendor-types` |  |  | List Vendor Types |
| Vendor Types | `POST` | `/vendor-types` |  |  | Create Vendor Type |
| Vendor Types | `DELETE` | `/vendor-types/{vendorTypeId}` |  |  | Delete Vendor Type |
| Vendor Types | `PUT` | `/vendor-types/{vendorTypeId}` |  |  | Update Vendor Type |
| Vendors | `GET` | `/vendors-stats` |  |  | Get Vendor Statistics |
| Vendors | `PUT` | `/vendors/{vendorId}/inherent-risk` | yes | yes | Update Vendor Inherent Risk |
| Vendors | `POST` | `/vendors/{vendorId}/inherent-risk/action-classify` | yes | yes | Classify Vendor Inherent Risk |
| Vendors | `GET` | `/vendors/{vendorId}/inherent-risk/classification` | yes | yes | Get Vendor Inherent Risk Classification |
| Vendor Agent Reviews | `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observation-suggestions` | yes | yes | Get Agent Review Observation Suggestions |
| Vendor Agent Reviews | `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observation-suggestions` | yes | yes | Suggest Agent Review Observations |
| Vendor Security Review Assessments | `PUT` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/residual-risk` | yes | yes | Update Security Review Residual Risk |

### Ops for Phase 16: Custom connections, HRIS identities, devices, vendor mapping (14 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Devices | `GET` | `/connections/{connectionId}/devices` |  | yes | List Devices for Connection |
| Procurement Connection Mappings | `GET` | `/connections/{connectionId}/vendor-mapping` |  |  | Get Vendor Mapping |
| Procurement Connection Mappings | `PUT` | `/connections/{connectionId}/vendor-mapping` |  |  | Update Vendor Mapping |
| Custom Connections | `GET` | `/custom-connections` |  |  | List Custom Connections |
| Custom Connections | `POST` | `/custom-connections` |  |  | Create Custom Connection |
| Custom Connections | `DELETE` | `/custom-connections/{connectionId}` |  |  | Delete Custom Connection |
| Custom Connections | `GET` | `/custom-connections/{connectionId}` |  |  | Get Custom Connection |
| Custom Connections | `PUT` | `/custom-connections/{connectionId}` |  |  | Update Custom Connection |
| Devices | `POST` | `/custom-connections/{connectionId}/devices` |  | yes | Create or update Device for Custom Connection |
| Devices | `DELETE` | `/custom-connections/{connectionId}/devices/{deviceId}` |  |  | Delete Device |
| HRIS User Identities | `GET` | `/custom-connections/{connectionId}/hris-user-identities` |  |  | List HRIS User Identities |
| HRIS User Identities | `POST` | `/custom-connections/{connectionId}/hris-user-identities` |  |  | Create or Update HRIS User Identities |
| HRIS User Identities | `DELETE` | `/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}` |  |  | Delete HRIS User Identity |
| HRIS User Identities | `GET` | `/custom-connections/{connectionId}/hris-user-identities/{userIdentityId}` |  |  | Get HRIS User Identity |

### Ops for Phase 17: Custom data records and sessions (7 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Custom Data Records | `GET` | `/custom-connections/{connectionId}/resources/{resourceId}/records` |  |  | List Custom Data Records |
| Custom Data Records | `POST` | `/custom-connections/{connectionId}/resources/{resourceId}/records` |  |  | Upsert Custom Data Records |
| Custom Data Records | `DELETE` | `/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}` |  |  | Delete Custom Connection Data Record |
| Custom Data Records | `PUT` | `/custom-connections/{connectionId}/resources/{resourceId}/records/{recordId}` |  |  | Update Custom Data Record |
| Custom Data Records | `GET` | `/custom-connections/{connectionId}/resources/{resourceId}/sessions` |  |  | List Custom Data Sessions |
| Custom Data Records | `POST` | `/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}` |  |  | Upsert Custom Data Records with Session Management |
| Custom Data Records | `POST` | `/custom-connections/{connectionId}/resources/{resourceId}/sessions/{sessionId}/actions` |  |  | Perform Session Action |

### Ops for Phase 18: Singles (4 ops)

| Tag | Method | Path | New in live | Beta | Summary |
|---|---|---|---|---|---|
| Background Checks | `POST` | `/background-checks` |  |  | Create Manual Background Check |
| Events | `POST` | `/events/{eventId}/download-jobs` |  |  | Create Event PDF Download Job |
| Events | `GET` | `/events/{eventId}/download-jobs/{jobId}` |  |  | Get Event PDF Export |
| Personnel | `POST` | `/personnel/actions` |  |  | Reset Personnel Sync |

## Appendix B: Conformance findings, verbatim from the 2026-12-13 audits

Audited against the embedded spec at 019b2ae. Severity: high = wrong on the wire; med = missing param/field or mishandled response; low = help, `--example`, cosmetic. Owning phase in each heading; each row's test is `tests/appendix_b.rs` `b<area>_<nn>` (e.g. `b4_01`), landing in the owning phase.

### B1: Vendor (Phase 5; B1-07 Phase 2, B1-13 Phase 1) (13 rows)

| ID | Severity | Op (METHOD path) | Command | Category | Finding | Evidence (file:line / spec) |
|---|---|---|---|---|---|---|
| B1-01 | med | POST /vendors/{vendorId}/security-reviews/with-file | `vendor security-review create-with-file` | Content type | The spec declares the body `application/json`, with `file` as a `string/binary` property among the required fields. The CLI sends `multipart/form-data` instead. This divergence is deliberate and documented: a 415 is mapped to a hint to use `drata raw`. The spec looks self-inconsistent (a binary property inside JSON), so the CLI's choice is plausible but unproven against the server. The code comment itself calls it "the one unverified unknown". | `src/resources/vendor/security.rs:36-40`, `:594-616` (multipart form), `:628-648` (415 mapper); spec `POST /vendors/{vendorId}/security-reviews/with-file` requestBody content `application/json`, schema `VendorSecurityReviewWithFileCreateRequestPublicV2Dto` (`file: string, format binary`, required) |
| B1-02 | med | GET /vendors | `vendor list` | Query params | Four spec filters have no flag and no array equivalent: `risk` (enum NONE/LOW/MODERATE/HIGH), `impactLevel` (enum), `renewalDate` (date) and `renewalScheduleType` (enum). The scalar `category`, `status` and `type` are also absent, but `categories[]`, `statuses[]` and `types[]` cover them. | `src/cli/vendor.rs:21-56`, `src/resources/vendor.rs:174-198`; spec `GET /vendors` params `risk`, `impactLevel`, `renewalDate`, `renewalScheduleType` |
| B1-03 | med | POST /vendors | `vendor create` | Request body | Only 6 of the 38 body properties have a flag: `name`, `category`, `risk`, `status`, `url` and `notes`. There is no `--data` escape hatch. Fields such as `type`, `impactLevel`, `isSubProcessor`, `hasPii`, `renewalDate`, `renewalScheduleType`, `userId`, `contactEmail`, `trustCenterUrl`, `dataAccessedOrProcessedList`, `customFields` and `vendorRelationshipContact` cannot be set through the curated command. | `src/cli/vendor.rs:65-87` (no `data` field), `src/resources/vendor.rs:294-299`; spec `POST /vendors` requestBody `application/json` (38 properties, required `[name]`) |
| B1-04 | med | PUT /vendors/{vendorId} | `vendor update` | Request body | Only 7 fields are settable: the 6 above plus `vendorTypeId`. There is no `--data`, so the remaining optional properties cannot be updated, the same list as for create. Note the spec's own `contactsEmail` key here, versus `contactEmail` on create. | `src/cli/vendor.rs:89-107`, `src/resources/vendor.rs:325-334`; spec `PUT /vendors/{vendorId}` requestBody (no required fields, 38 properties) |
| B1-05 | med | GET /vendors-search | `vendor search` | Query params | Four spec params have no flag: `renewalScheduleType` (enum), `scheduledQuestionnaireStatus[]` (ENABLED/DISABLED), `customFields` and `customRangeFields` (arrays of objects). `scheduledQuestionnaireStatus` is offered as a `--facet` value but cannot be filtered on. | `src/cli/vendor/search.rs:71-122`, `src/resources/vendor.rs:202-230`; spec `GET /vendors-search` params |
| B1-06 | med | POST /upload-urls | `upload-url create` | Request body | The command sends only `purpose`, `workspaceId`, `fileName` and `contentType`. Five optional properties have no flag, and there is no `--data`: `includeWebUploadUrl`, `existingArtifactId`, `addToEvidenceId`, `multiArtifact` and `createEvidence`. Without them, the browser-upload (`webUploadUrl`), replace-artifact and add-to-evidence modes are unreachable. | `src/cli/upload.rs:10-20`, `src/resources/upload.rs:107-120`; spec `POST /upload-urls` `UploadUrlRequestPublicV2Dto` |
| B1-07 | med | C1: all 15 curated paginated lists (GET /vendors, /vendors-search, /vendors/{vendorId}/questionnaires, .../questionnaires/{questionnaireId}/questions, /vendors/{vendorId}/security-reviews, .../security-questionnaires, .../notes, .../observations, .../assessments, /vendor-criteria, /workspaces/{workspaceId}/vendor-criteria-creations, /vendor-questionnaire-templates, .../{questionnaireId}/questions, /vendor-risk-levels, /vendor-security-reviews) | the matching `list` / `search` / `questions` / `questionnaires` verbs | Query params | No `--sort` or `--sort-dir` on any of them, though every one declares `sort` (enum createdAt/updatedAt; `/vendors-search` adds name/renewalDate) and `sortDir` (ASC/DESC). The CLI already implements the pattern elsewhere (`src/resources/audit/dcf.rs:80-81`). `includeTotalCount` is also absent, which matters little because `get_all` drains every page anyway. | the list builders: `src/resources/vendor.rs:174,202`, `src/resources/vendor/security.rs:564`, `src/resources/vendor/security/finding.rs:344`, `src/resources/vendor/security/assessment.rs:20`, `src/resources/vendor/reference.rs:32-107`; spec `sort`/`sortDir` params on each op |
| B1-08 | low | GET /vendors, GET /vendors/{vendorId}, GET /vendors/{vendorId}/security-reviews, GET /vendors/{vendorId}/security-reviews/{securityReviewId} | `vendor list`, `vendor get`, `vendor security-review list`, `vendor security-review get` | Enums | `--expand` is a free `Vec<String>`, not a `ValueEnum`. It is sent correctly as `expand[]`, but its values are not checked against the spec enum: 13 values on /vendors, `user`/`requesterUser` on security reviews. A typo reaches the server as a 400. The sibling `vendor search` and `vendor-security-review list` do validate theirs. | `src/cli/vendor.rs:28-30`, `:61-62`, `:331-333`, `:376-378`; spec `expand[]` enums on those ops |
| B1-09 | low | POST /vendors, PUT /vendors/{vendorId}, POST /vendors/{vendorId}/documents | `vendor create`, `vendor update`, `vendor upload` | Enums | These flags are `Option<String>` with no value check, though the spec defines enums for them: `--category`, `--risk` and `--status` on create and update, and `--type` on upload (the 8-value document-type enum). `SecurityReviewDocumentType` already exists and matches. Wrong casing or values are passed straight through to the server. | `src/cli/vendor.rs:69-77`, `:94-99`, `:117-119`; spec `POST /vendors` `category`/`risk`/`status`, `POST /vendors/{vendorId}/documents` multipart `type` |
| B1-10 | low | POST /vendors | `vendor create --example` | Help / --example | The doc comment says the skeleton is "Generated from the spec's create-vendor request schema". It is a hand-written 6-field subset, which hides the other 32 properties. Other verbs (note, observation, agent) generate theirs through `spec::example_for_operation`. | `src/resources/vendor.rs:36-46` |
| B1-11 | low | POST /vendors/{vendorId}/security-reviews, POST .../security-reviews/with-file | `vendor security-review create`, `create-with-file` | Help text | The `--review-deadline-at` help says "ISO 8601, e.g. 2026-12-31", which is a bare date. The spec types `reviewDeadlineAt` as `format: date-time`, and the CLI's own `--example` uses `2026-12-31T00:00:00.000Z`. Whether the server accepts a bare date is UNVERIFIED. | `src/cli/vendor.rs:342`, `:446`; `src/resources/vendor/security.rs:113`; spec `reviewDeadlineAt` `format: date-time` on both ops |
| B1-12 | low | GET and PUT /vendors/{vendorId}/security-reviews/{securityReviewId}, GET and POST .../actions, GET .../security-questionnaires | `vendor security-review get`, `update`, `actions`, `run-action`, `questionnaires` | Beta | The spec marks all five 🧪 beta, both in the summary and in the description. None of their help texts says so. The notes, observations, assessments and agent verbs in the same group all carry "(beta)". | `src/cli/vendor.rs:370`, `:380`, `:403`, `:410`, `:429`; spec summaries "Get Vendor Security Review 🧪", "Update Vendor Security Review 🧪", "List Security Review Actions 🧪", "Perform Security Review Action 🧪", "List Security Review Questionnaires 🧪" |
| B1-13 | low | C2: every op with `{vendorId}`, plus `{questionnaireId}` and `{workspaceId}` | all `vendor ...`, `vendor-questionnaire-template questions`, `vendor-criteria-creation list` | Path params | The spec types these ids as `number`. The CLI takes them as `String` and interpolates them raw with `format!`, with no `encode_path_segment` and no number check. For example, `vendor get '1?x=y'` or `'1/documents'` changes the request. `security_review_id` and the item ids are `u64`, so the typing is inconsistent within the same verbs. Other modules encode string ids (`src/resources/monitor.rs:91`, `identity.rs:61`). | `src/cli/vendor.rs:59,113,129,205,212,309`; `src/cli/vendor/agent.rs:18`; `src/cli/vendor/reference.rs:121,148`; `src/resources/vendor.rs:270,363`; spec path params `vendorId`/`questionnaireId`/`workspaceId` `type: number` |

### B2: Connections, access reviews, identities, custom fields (Phase 6; B2-01 Phase 2) (5 rows)

| ID | Severity | Op (METHOD path) | Command | Category | Finding | Evidence (file:line / spec) |
|---|---|---|---|---|---|---|
| B2-01 | med | All 14 curated list ops: `GET /groups`, `GET /workspaces`, `GET /custom-field-definitions`, `GET /workspaces/{workspaceId}/compliance-check-exclusions`, `GET /workspaces/{workspaceId}/infrastructure-user-identities`, `GET /workspaces/{workspaceId}/version-control-user-identities`, `GET /aws-connections`, `GET /azure-connections`, `GET /gcp-connections`, `GET /gitlab-connections`, `GET /access-review-applications`, `GET /access-review-applications/{applicationId}/users`, `GET /access-review-periods`, `GET /access-review-periods/{periodId}/applications/{reviewAppId}/users` | `group list`, `workspace list`, `custom-field list`, `compliance-check-exclusion list`, `infrastructure-identity list`, `version-control-identity list`, `connection {aws,azure,gcp,gitlab} list`, `access-review app list`, `access-review app users list`, `access-review period list`, `access-review period app users` | Query params | No flag for spec `sort` (`createdAt`/`updatedAt`; exclusions: `createdAt` only) or `sortDir` (`ASC`/`DESC`). Results always come back in server-default order. `includeTotalCount` (spec on 12 of the 14; not on custom-field or exclusions list) also has no flag. It would be lost anyway: `get_all` drains every page and the command prints only `{"data": [...]}`. Only `raw` reaches these params. | Builders: `src/resources/personnel/group.rs:17`, `src/resources/workspace.rs:27`, `src/resources/custom/field.rs:19`, `src/resources/compliance/exclusion.rs:73`, `src/resources/identity.rs:79`, `src/resources/connection.rs:120`, `src/resources/access/app.rs:163,237`, `src/resources/access/period.rs:57,269`. The only curated `sortDir` in the repo is `src/resources/audit/dcf.rs:81`. Spec: `paths[<each>].get.parameters` `sort` / `sortDir` / `includeTotalCount` |
| B2-02 | med | `GET /workspaces` | `workspace list` | Query params | No `--expand` flag. Spec `expand[]` takes `frameworks` and `personnelScope`. Without it, a workspace's frameworks and personnel scope cannot be read through the curated command. `WorkspaceAction::List` has no fields, and the handler calls `get_all("/workspaces")` with nothing appended. | `src/cli.rs:1027-1030`, `src/resources/workspace.rs:25-31`. Spec: `paths./workspaces.get.parameters[expand[]]` enum `['frameworks','personnelScope']` |
| B2-03 | med | `POST /custom-field-definitions` | `custom-field create` | Request body | The builder does not enforce two conditional requirements. Spec `currency` is "Required when fieldType is CURRENCY" and `numericOptions` is "Required when fieldType is OPTIONS_NUMERIC". `--field-type currency` or `--field-type options-numeric` with no `--data` passes the `(_, true) => {}` arm and sends a body without the required field. The user then gets a server 400 instead of a local error. The CLI already rejects the matching case for OPTIONS: OPTIONS without `--option` fails locally. Help says "non-text options go through --data", but nothing stops the flag path. | `src/resources/custom/field.rs:73-87` (the arm is at line 86), `src/cli/custom.rs:50`. Spec: `components.schemas.CustomFieldDefinitionCreateRequestPublicV2Dto.properties.currency` / `.numericOptions` descriptions |
| B2-04 | low | `PUT /access-review-applications/{applicationId}/users` | `access-review app users set` | Request body (flag parsing) | `--user` splits on every `:` and needs exactly 3 parts, and `--role` splits on the first `:`. Spec `identityId` and `username` are free strings (maxLength 191, no pattern). An identity id that contains `:` cannot be given through the flags: `--user` rejects it, and `--role` assigns it to the wrong identity. Example: an AWS IAM ARN such as `arn:aws:iam::1:user/x`. `--data` is the only way in. | `src/cli/access.rs:55-58` (`raw.split(':')`, `let [identity_id, username, email] = ...`), `src/cli/access.rs:77-79` (`split_once(':')`). Spec: `components.schemas.AccessReviewUserIdentityRequestPublicV2Dto` |
| B2-05 | low | `POST /workspaces/{workspaceId}/infrastructure-user-identities/{identityId}/actions`, `POST /workspaces/{workspaceId}/version-control-user-identities/{identityId}/actions` | `infrastructure-identity run-action --example`, `version-control-identity run-action --example` | `--example` | The skeleton is `{"action": "linkUser", "reason": "...", "userId": 1}`. The CLI's own flag path rejects that combination: `--reason is only valid with --action markServiceAccount`. A user who edits the skeleton into `--data` sends a `reason` with `linkUser`, which the flags call invalid. The spec documents `reason` only for `markServiceAccount`. The example is the spec's own per-property examples merged together, not a valid request for any single action. | `src/resources/identity.rs:99-121` (`build_run_action_body`), `src/resources/identity.rs:135-139` (`example`). Verified: `target/debug/drata infrastructure-identity run-action --example`. Spec: `components.schemas.InfrastructureUserIdentityActionRequestPublicV2Dto` / `VersionControlUserIdentityActionRequestPublicV2Dto` |

### B3: Controls, monitoring, frameworks, audits, risks (Phase 4; B3-01 Phase 1, B3-02 Phase 2) (28 rows)

| ID | Severity | Op (METHOD path) | Command | Category | Finding | Evidence (file:line / spec) |
|---|---|---|---|---|---|---|
| B3-01 | med | X1: 44 ops (every curated op except the 14 that already encode: 5 DCF ops + monitor create/validate-recipe/recipe/retest/exclusion create+remove/codebase-exclusion list+create+remove) | control/risk/register/framework/audit get+list, monitor list/get/update/exclusions/failures/passes, all `* ticket *` | Path params | Path ids go into the URL with `format!` and are not percent-encoded. An id holding `/`, `?`, `#` or `%` rewrites the path or query. This matters most where the spec takes string ids: `auditId` (type string), `riskId` (`RISK-001`), `controlId` (`code:DCF-37`). The newer modules already encode with `encode_path_segment`: monitor create/validate/recipe/retest/exclusion/codebase-exclusion (`src/resources/monitor.rs:90-101`) and all DCF ops (`src/resources/audit/dcf.rs:41-47`). So `audit get` leaves `auditId` raw while `audit request dcf-suggestion get` encodes the same id. | `src/resources/control.rs:124,152,194,217,235,253`; `src/resources/risk.rs:132,147,176,219,250,270,292,314`; `src/resources/register.rs:92,141,166`; `src/resources/framework.rs:103,130,151,168,179`; `src/resources/audit.rs:53,74`; `src/resources/ticket.rs:159-169,199`; `src/resources/monitor.rs:398,421,439,463,477,491`. Spec: `GET /workspaces/{workspaceId}/audits/{auditId}` has `auditId` type string; `riskId` and `controlId` are oneOf number/string. |
| B3-02 | med | X2: every list op except the DCF list and `risk search` | monitor list/exclusions/failures/passes/codebase-exclusion list/ticket list, control list/requirements/ticket list, framework list/requirements/requirement controls, audit list, register list, risk list/ticket list | Query params | The spec's `sort` (`createdAt`/`updatedAt`), `sortDir` (`ASC`/`DESC`) and `includeTotalCount` have no flag. `risk search` also lacks `sort` (its 10-value enum) and `sortDir`. Only the DCF suggestion list sends `sort`/`sortDir` (`src/resources/audit/dcf.rs:80-81`). | Spec params on, for example, `GET /workspaces/{workspaceId}/controls`, `GET /risks-search`. |
| B3-03 | med | GET /workspaces/{workspaceId}/monitoring-tests | `monitor list` | Query params | Only `draft` and `name` have flags. Missing: `checkResultStatus` (READY/PASSED/FAILED/ERROR/PREAUDIT), `checkStatus` (UNUSED/NEW/ENABLED/DISABLED/TESTING), `type` (10 values), `testSource` (5 values), `expand[]` (controls/monitorInstances/disablingUser). | `src/cli/monitor.rs:30-42`; `src/resources/monitor.rs:397-401`; spec GET `/workspaces/{workspaceId}/monitoring-tests` |
| B3-04 | med | GET /workspaces/{workspaceId}/monitoring-tests/{testId} | `monitor get` | Query params | No `--expand`. The spec takes `expand[]` (controls/monitorInstances/disablingUser). | `src/cli/monitor.rs:44-49`; `src/resources/monitor.rs:418-425` |
| B3-05 | med | GET .../monitoring-tests/{testId}/failures | `monitor failures` | Query params | No flag for `includeExclusions` (default false) or `expand[]=tags`. Without `includeExclusions` the command can never show EXCLUDED failures, even though the spec gives each item an `OPEN`/`EXCLUDED` `status`. | `src/cli/monitor.rs:74-79`; `src/resources/monitor.rs:473-484`; spec GET `.../failures` |
| B3-06 | med | GET .../monitoring-tests/{testId}/failures, GET .../passes | `monitor failures`, `monitor passes` | Responses | Both 200 bodies carry a top-level `lastCheck` next to `data`/`pagination`. `get_all` keeps only `data[]`, and the command prints `{"data": items}`, so `lastCheck` is always lost. | `src/resources/monitor.rs:475-482,489-496`; `src/client.rs:666-675`; spec 200 props `['data','pagination','lastCheck']` |
| B3-07 | med | GET .../monitoring-tests/{testId}/exclusions | `monitor exclusions` | Query params | No flag for `expand[]` (connection/exclusionDesignator) or `targetId`. | `src/cli/monitor.rs:67-72`; `src/resources/monitor.rs:459-470` |
| B3-08 | med | GET /workspaces/{workspaceId}/controls | `control list` | Query params | Only `requiredApprovals` and `expand[]` are sent. Missing: `isMonitored`, `isReady`, `hasEvidence`, `hasPolicy`, `hasPassingTest`, `ticketStatus` (IN_PROGRESS/ARCHIVED), `policyId`, `isEnabled`, `isArchived`. | `src/cli.rs:501-513`; `src/resources/control.rs:123-127` |
| B3-09 | med | POST /workspaces/{workspaceId}/controls | `control create` | Request body | Only name/description/code/question/activity/externalEvidenceMetadata/base64Files have flags. Optional `reportIds`, `policyIds`, `requirementIds`, `ownersIds`, `testIds`, `customFields` have no flag, and the command has no `--data`, so they cannot be sent at all. | `src/cli.rs:525-555`; `src/resources/control.rs:274-295`; spec `ControlCreateRequestPublicV2Dto` |
| B3-10 | med | PUT /workspaces/{workspaceId}/controls/{controlId} | `control update` | Request body | Only name/description/question/activity. Missing `code`, `reportIds`, `policyIds`, `requirementIds`, `ownersIds`, `testIds`, `customFields`, and there is no `--data`. | `src/cli.rs:557-570`; `src/resources/control.rs:221-225`; spec PUT body |
| B3-11 | med | GET .../controls/{controlId}/requirements | `control requirements` | Query params | No flag for `frameworkTag` (array, 50-value enum), `excludeIds` or `frameworkSlug`. | `src/cli.rs:572-577`; `src/resources/control.rs:232-243` |
| B3-12 | med | GET /workspaces/{workspaceId}/frameworks | `framework list` | Query params | No flags at all. Missing `name`, `excludeIds`, `isReady`, `isEnabled`. | `src/cli.rs:871-874`; `src/resources/framework.rs:100-108` |
| B3-13 | med | PUT /workspaces/{workspaceId}/frameworks/{frameworkId} | `framework update` | Request body | `shortName` (an optional spec field) has no flag. Only name/description are sent, and there is no `--data`. | `src/cli.rs:894-903`; `src/resources/framework.rs:155-157`; spec PUT body `name, shortName, description` |
| B3-14 | med | GET .../frameworks/{frameworkId}/requirements | `framework requirements` | Query params | No flag for `expand[]` (controls/customFields/framework), `isReady`, `isInScope` or `excludeIds`. | `src/cli.rs:905-910`; `src/resources/framework.rs:164-175` |
| B3-15 | med | GET /workspaces/{workspaceId}/audits | `audit list` | Query params | No `--expand`. The spec takes `expand[]` (auditors/internalAuditors). `audit get` has `--expand`, `audit list` does not. | `src/cli/audit.rs:113-119`; `src/resources/audit.rs:51-63` |
| B3-16 | med | GET /risk-registers | `register list` | Query params | `List` takes no flags. Missing `name`, `ownerIds[]`, `workspaceIds[]`, `expand[]=workspaces`. | `src/cli.rs:1039`; `src/resources/register.rs:81-87` |
| B3-17 | med | GET /risk-registers/{riskRegisterId}/risks | `risk list` | Query params | Only `expand[]`. Missing `title`, `status`, `treatmentPlan`, `minScore`/`maxScore` (1-25), `vendorId`. The enums for status and treatmentPlan already exist (`RiskStatus`, `RiskTreatmentPlan`). | `src/cli.rs:379-388`; `src/resources/risk.rs:130-142` |
| B3-18 | med | POST /risk-registers/{riskRegisterId}/risks | `risk create` | Request body | No flag and no `--data` for `identifiedAt`, `treatmentDetails`, `anticipatedCompletionDate`, `completionDate`, `residualImpact`, `residualLikelihood`, `categories`, `owners`, `reviewers`, `controls`, `customFields`. `risk create --example` prints several of these, but the command cannot send them. | `src/cli.rs:400-428`; `src/resources/risk.rs:179-194`; spec POST body |
| B3-19 | med | PUT /risk-registers/{riskRegisterId}/risks/{riskId} | `risk update` | Request body | The same 11 fields are missing, with no `--data`. Also, `vendorId` is nullable in the spec (that is how a risk goes back to internal), but `--vendor-id` takes only u64, so the vendor link cannot be cleared. | `src/cli.rs:430-450`; `src/resources/risk.rs:222-239`; spec PUT `vendorId: number nullable` |
| B3-20 | med | GET /risk-registers/{riskRegisterId}/risks-search, GET /risks-search | `risk search` | Query params | Missing `anticipatedCompletionDateGte/Lte`, `completedDateGte/Lte`, `customFields`, `customRangeFields`, plus `sort`/`sortDir` (see X2). | `src/cli/risk.rs:46-99`; `src/resources/risk.rs:317-332` |
| B3-21 | med | GET /risk-registers/{riskRegisterId}/insights | `risk insights` | Query params | No flag for `ownerIds[]` or `status[]` (ACTIVE/ARCHIVED/CLOSED). | `src/cli.rs:452-455`; `src/resources/risk.rs:248-253` |
| B3-22 | low | PUT .../monitoring-tests/{testId} | `monitor update` | Request body | `description` is nullable in the spec, but the flag is a String, so a description cannot be cleared with null. | `src/cli/monitor.rs:62-64`; spec PUT body `description: string nullable` |
| B3-23 | low | POST /workspaces/{workspaceId}/controls | `control create` | Help text | The subcommand help says "Create a control in a workspace (supports multipart --file)". There is no `--file` flag, and the command always sends JSON (`client.post`). | `src/cli.rs:524`; `src/resources/control.rs:198`; confirmed by `drata control --help` |
| B3-24 | low | POST /workspaces/{workspaceId}/controls | `control create --example` | --example | The skeleton prints `base64Files`/`externalEvidenceMetadata` as arrays of objects, and includes `externalEvidence` (binary, multipart only) and `reportIds`/`policyIds`/`ownersIds`. But the command sends those two string fields as JSON-array strings, and it has no `--data` to submit the skeleton. The example does not describe anything the command can send. | `src/resources/control.rs:25-37,283-290`; spec `base64Files: {type: string, example: [...]}`; confirmed by `drata control create --example` |
| B3-25 | low | PUT controls/{controlId}, PUT frameworks/{frameworkId}, PUT /risk-registers/{id}, PUT risks/{riskId} | `control update`, `framework update`, `register update`, `risk update` | Help text | The body flags have no doc comment, so `--help` shows them with no description (for example `--name <NAME>` with nothing after it). | `src/cli.rs:562-569,899-902,1069-1072,435-446`; confirmed by `drata control update --help` |
| B3-26 | low | GET controls, GET controls/{id}, GET risks, GET risks/{id}, GET audits/{auditId} | `control list/get`, `risk list/get`, `audit get` | Enums | `--expand` is a free `Vec<String>` with no check against the spec enums (controls: 8 values; risks: 9; audit get: auditors/internalAuditors/controls/dcfSuggestionsSummary). A typo goes to the server and comes back as a 400. `risk search --expand` and `codebase-exclusion list --expand` use ValueEnums for the same job. | `src/cli.rs:508-509,521-522,386-387,396-397`; `src/cli/audit.rs:127-128` |
| B3-27 | low | GET/PUT .../controls/{controlId} | `control get`, `control update` | Help text | `<CONTROL_ID>` is documented as plain "Control ID". The spec also accepts `code:DCF-37`, which is not mentioned. In contrast, `monitor recipe` does document its `name:` form. | `src/cli.rs:518-519,560-561`; spec `controlId` oneOf number / "Control code prefixed with 'code:'" |
| B3-28 | low | POST /risk-registers | `register create` | Help text | The `--owner-ids`/`--workspace-ids` help on create says "pass with no values to clear". Create has nothing to clear: that text was copied from update. | `src/cli.rs:1053-1060` |

### B4: Evidence, personnel, policies, users, assets, devices, events (Phase 3; B4-35 Phase 1, B4-28 Phase 2) (35 rows)

| ID | Severity | Op (METHOD path) | Command | Category | Finding | Evidence (file:line / spec) |
|---|---|---|---|---|---|---|
| B4-01 | high | PUT /policies/{policyId} | `policy update --owner-id` | Request body | Sends `ownerId`, which is not in the body schema. Owner change is a separate op, `PUT /policies/{policyId}/owner` with `{userId}` (not curated). `--owner-id` is ignored or rejected. | `src/resources/policy.rs:204-206`, `src/cli.rs:713-714`; spec `PolicyModifyRequestPublicV2Dto` props: name, description, disclaimer, renewalDate, renewalSchedule, assignedTo, groupIds, notifyGroups, controlIds only |
| B4-02 | high | POST /policies | `policy create --source-type EXTERNAL` | Request body | `externalFileId` is required when sourceType is EXTERNAL; there is no flag for it and no `--data`. An EXTERNAL create can never be valid. The table row (`table.rs:318`) uses exactly this invalid argv. Sibling `policy version create` does have `--external-file-id`. | `src/cli.rs:684-706`, `src/resources/policy.rs:172-178`; spec `CreatePolicyRequestPublicV2Dto.externalFileId`: "Required when sourceType is EXTERNAL" |
| B4-03 | high | PUT /workspaces/{workspaceId}/evidence-library/{evidenceLibraryId} | `evidence update --file` | Request body | Adding a file artifact makes `filedAt`, `renewalScheduleType`, `renewalDate` (if CUSTOM) and `ownerId` (if unassigned) required. `update` has no `--filed-at`, `--renewal-date` or `--owner-id`, and does not require `--renewal-schedule-type` with `--file`. `update --file` cannot send a valid body. | `src/cli.rs:828-842`, `src/resources/evidence.rs:252-266`; spec update DTO `file`: "making `filedAt`, `renewalScheduleType`, `renewalDate` (if CUSTOM), and `ownerId` (if not already assigned) required" |
| B4-04 | high | POST /workspaces/{workspaceId}/evidence-library | `evidence create --renewal-schedule-type CUSTOM` | Request body | `CUSTOM` is accepted but the `renewalDate` it requires has no flag (and no `--data`). A CUSTOM create always fails. | `src/cli.rs:797-822`, `src/resources/evidence.rs:181-193`; spec `EvidenceLibraryCreateRequestPublicV2Dto.renewalDate`: "Required only when `renewalScheduleType` is CUSTOM" |
| B4-05 | med | POST /policies | `policy create --source-type UPLOADED` (no `--file`) | Request body | `file` is required for UPLOADED; without `--file` the CLI silently sends a JSON body with no file instead of rejecting. | `src/resources/policy.rs:154-181`; spec `file`: "Required when `sourceType` is `UPLOADED`" |
| B4-06 | med | POST /policies | `policy create` | Request body | No flag and no `--data` for `disclaimer`, `fileName`, `requiresAcknowledgement`, `assignedTo` (ALL/GROUP/NONE), `groupIds`. | `src/cli.rs:684-706`; spec `CreatePolicyRequestPublicV2Dto` |
| B4-07 | med | PUT /policies/{policyId} | `policy update` | Request body | No flag and no `--data` for `disclaimer` (nullable clear), `renewalSchedule`, `assignedTo`, `groupIds`, `notifyGroups`, `controlIds`. | `src/cli.rs:708-719`; spec `PolicyModifyRequestPublicV2Dto` |
| B4-08 | med | GET /policies | `policy list` | Query params | No flags for `name`, `statuses[]`, `reviewerUserId`, `reviewerStatus[]`. | `src/cli.rs:667-674`, `src/resources/policy.rs:98-110` |
| B4-09 | med | GET /policies/{policyId}/policy-versions | `policy versions` | Query params | No flags for `version`, `current`, `statuses[]`. | `src/cli.rs:726-732`, `src/resources/policy.rs:222-229` |
| B4-10 | med | GET /policies/{policyId}/policy-versions/{policyVersionId} | `policy version <p> <v>` | Query params | No `--expand`; spec has `expand[]` (owner, downloadUrl, downloadPdfUrl, languages, ...). Sibling `policy versions` has it. | `src/cli.rs:735-744`, `src/resources/policy.rs:232-239` |
| B4-11 | med | PUT /personnel/{personnelId} | `personnel update` | Request body | No flag and no `--data` for `customFields`. | `src/cli/personnel.rs:185-200`, `src/resources/personnel.rs:107-114` |
| B4-12 | med | PUT /personnel/{personnelId} | `personnel update --employment-status OUT_OF_SCOPE` | Request body | `notHumanReason` is required when employmentStatus is `OUT_OF_SCOPE`; not enforced, so the call goes out and the server rejects it. | `src/resources/personnel.rs:92-117`; spec `notHumanReason`: "required if the `employmentStatus` is set to `OUT_OF_SCOPE`" |
| B4-13 | med | GET /personnel | `personnel list` | Query params | No flags for `employmentStatus[]`, `complianceStatus[]` (they exist on `personnel search`). | `src/cli/personnel.rs:168-175`, `src/resources/personnel.rs:69-81` |
| B4-14 | med | GET /devices | `device list` | Query params | No flags for `externalId`, `macAddress`, `serialNumber`, `sourceType`, `personnelId`. | `src/cli.rs:611-618`, `src/resources/device.rs:54-66` |
| B4-15 | med | GET /personnel/{personnelId}/devices | `device for-personnel` | Query params | No flags for `externalId`, `macAddress`, `serialNumber`, `sourceType`. | `src/cli.rs:628-634`, `src/resources/device.rs:78-85` |
| B4-16 | med | GET /workspaces/{workspaceId}/evidence-library | `evidence list` | Query params | No flags for `name`, `statuses[]`. | `src/cli.rs:766-775`, `src/resources/evidence.rs:124-136` |
| B4-17 | med | POST /workspaces/{workspaceId}/evidence-library | `evidence create` | Request body | No flag and no `--data` for `controlIds`, `implementationGuidance`, `renewalDate`, `url`, `ticketUrl`, `base64File` (only `--file`/`--file-key` artifact sources). | `src/cli.rs:787-826` |
| B4-18 | med | PUT /workspaces/{workspaceId}/evidence-library/{evidenceLibraryId} | `evidence update` | Request body | No flag and no `--data` for `ownerId` ("Can be updated independently at any time"), `filedAt`, `renewalDate`, `controlIds`, `implementationGuidance`, `url`, `ticketUrl`. | `src/cli.rs:828-842` |
| B4-19 | med | GET /assets | `asset list` | Query params | No flags for `assetClassType`, `assetType`, `assetProvider`, `userId`, `employmentStatus`. | `src/cli.rs:948-958`, `src/resources/asset.rs:88-101` |
| B4-20 | med | POST /assets | `asset create` | Request body | No flag and no `--data` for `associatedId`, `removedAt`, `externalId`, `externalOwnerId`, `customFields`. | `src/cli.rs:968-991`, `src/resources/asset.rs:142-149` |
| B4-21 | med | PUT /assets/{assetId} | `asset update` | Request body | No flag and no `--data` for `ownerId`, `assetClassTypes`, `customFields` (settable on create, never changeable). | `src/cli.rs:993-1004`, `src/resources/asset.rs:171-178` |
| B4-22 | med | GET /users | `user list` | Query params | No flags for `firstName`, `lastName`, `expand[]`. | `src/cli.rs:1096-1100`, `src/resources/user.rs:31-42` |
| B4-23 | med | GET /users/{userId} | `user get` | Query params | No `--expand` (backgroundChecks, documents, personnel, identities, roles). | `src/cli.rs:1102-1105`, `src/resources/user.rs:45-50` |
| B4-24 | med | GET /roles; GET /roles/{roleId} | `user roles`, `user role` | Query params | No `--expand` (permissions). | `src/cli.rs:1107-1112`, `src/resources/user.rs:53-67` |
| B4-25 | med | GET /roles/{roleId}/users | `user role-users` | Query params | No flags for `firstName`, `lastName`, `expand[]`. | `src/cli.rs:1114-1120`, `src/resources/user.rs:70-83` |
| B4-26 | med | GET /events | `event list` | Query params | None of the op's filters exist: `type`, `source`, `category`, `connectionId`, `userId`, `workspaceId`, `createdAtStartDate`/`createdAtEndDate`, `expand[]`. Without a date range, any event lookup pages the whole tenant (~945k events, per `src/client.rs:186-187`) or is capped by `--limit`. | `src/cli.rs:1130-1137`, `src/resources/event.rs:116-128` |
| B4-27 | med | GET /events/{eventId} | `event get` | Query params | No `--expand` (connection, issues, metadata, testId, testName, user). | `src/cli.rs:1139-1142`, `src/resources/event.rs:131-136` |
| B4-28 | med | G1: every curated list op in these tags | `* list`, `search`, `versions`, `role-users`, `apps`, ... | Query params | No `sort`/`sortDir` flag on any list op here (also no `includeTotalCount`); all lists return server-default order. Exceptions: `policy actions` and `policy-language settings` take no params; `scoped-personnel-counts` is not a list. | e.g. spec `GET /personnel-search` `sort` enum `createdAt,updatedAt,name,startDate`; no `sort` flag in `src/cli.rs`, `src/cli/personnel.rs`, `src/cli/policy.rs`, `src/cli/evidence.rs` |
| B4-29 | low | POST /devices/{deviceId}/documents | `device upload` | Help text | Group help says "Query devices (read-only; ...)" and the module doc says "read-only curated surface", but `device upload` is a multipart POST. | `src/cli.rs:184`, `src/resources/device.rs:1` |
| B4-30 | low | PUT /personnel/{personnelId} | `personnel update --not-human-reason` | Help text | Help says "Reason if not a human (e.g. SERVICE_ACCOUNT)". The spec makes it free text explaining an `OUT_OF_SCOPE` status (required then); `SERVICE_ACCOUNT` is an employmentStatus value, not a reason. | `src/cli/personnel.rs:197`; spec `notHumanReason` description |
| B4-31 | low | POST /policies | `policy create --file ... --source-type external` | Help text | Error says EXTERNAL policies "reference an existing file via --source-type external", but no flag carries the file id (see high row). | `src/resources/policy.rs:155-160` |
| B4-32 | low | POST /policies | `policy create --example` | `--example` | Skeleton prints `externalFileId`, `fileName`, `disclaimer`, `groupIds`, `assignedTo`, `requiresAcknowledgement`; the command can send none of them and has no `--data` to consume the skeleton. | `src/resources/policy.rs:23-34`; ran `drata policy create --example` |
| B4-33 | low | POST /assets | `asset create --example` | `--example` | Same: skeleton prints `associatedId`, `externalId`, `externalOwnerId`, `removedAt`, none sendable, no `--data`. | `src/resources/asset.rs:22-32`; ran `drata asset create --example` |
| B4-34 | low | GET/POST/PUT evidence-library, GET evidence-library/{id}, GET .../versions/{versionId} (5 ops) | `evidence list/create/get/update/get-version` | Deprecation | The spec marks these 5 ops "Superseded by" the `/workspaces/{w}/evidence...` ops (`evidence-item`); help never says so (`drata evidence --help`: "Manage evidence library items", no pointer to `evidence-item`). Not `deprecated: true` in the spec. | `src/cli.rs:239-243`, `src/cli.rs:763-862`; spec descriptions begin "Superseded by `GET /workspaces/{workspaceId}/evidence`..." |
| B4-35 | low | G2: device, asset, policy (get/update/versions/version), personnel get/update, user/role, event, evidence-library ops | path-id commands | Path params | Path ids are interpolated raw with `format!`, never `encode_path_segment`, unlike the newer modules (`evidence/item.rs`, `personnel/scope.rs`, `policy/version.rs`, `policy/language.rs`). The spec accepts `email:<addr>` (personnel, users) and `role:<name>` (roles) forms; a value with `#`, `?` or `/` truncates or adds segments. | `src/resources/user.rs:47,64,75,78`, `src/resources/personnel.rs:86,104,114`, `src/resources/device.rs:71,80,90,106`, `src/resources/asset.rs:106,168,178,186,189`, `src/resources/policy.rs:115,197,207,216,224,235`, `src/resources/event.rs:133`, `src/resources/evidence.rs:126,148,218,248,287,314` |

## Appendix C: Live-spec changes to existing ops, phase and disposition

Recomputed 2026-12-13 from the embedded spec and the live spec: params, body (referenced schemas resolved), success responses, status codes, summary, description, operationId, OAuth scope. 65 ops. Error-response schema changes on nearly every op are covered once, by Phase 1's `format_api_error` test over each distinct live error schema.

| Method | Path | Change | Phase | Disposition |
|---|---|---|---|---|
| `POST` | `/assets` | resp~ 201 | 3 | response schema grew; JSON printed as returned; table renderer test fed the live example |
| `GET` | `/assets/{assetId}` | resp~ 200 | 3 | response schema grew; JSON printed as returned; table renderer test fed the live example |
| `PUT` | `/assets/{assetId}` | resp~ 200 | 3 | response schema grew; JSON printed as returned; table renderer test fed the live example |
| `GET` | `/connections/{connectionId}/vendor-mapping` | resp~ 200 | 16 | response schema grew; covered by the new command's renderer test |
| `PUT` | `/connections/{connectionId}/vendor-mapping` | resp~ 200 | 16 | response schema grew; covered by the new command's renderer test |
| `GET` | `/events` | param~ type | 3 | `event list --type` takes the 17 added values |
| `GET` | `/policies` | param~ expand[] | 3 | `customFields` body field and `--expand customFields`; response grew, printed as returned |
| `POST` | `/policies` | body~; resp~ 201 | 3 | `customFields` body field and `--expand customFields`; response grew, printed as returned |
| `GET` | `/policies/{policyId}` | param~ expand[]; resp~ 200 | 3 | `customFields` body field and `--expand customFields`; response grew, printed as returned |
| `PUT` | `/policies/{policyId}` | body~; resp~ 200 | 3 | `customFields` body field and `--expand customFields`; response grew, printed as returned |
| `POST` | `/policies/{policyId}/approval-configuration` | codes +['422'] -[] | 10 | 422 prints the server message |
| `PUT` | `/policies/{policyId}/approval-configuration/{approvalConfigurationTier}` | codes +['422'] -[] | 10 | 422 prints the server message |
| `GET` | `/risk-registers/{riskRegisterId}/insights` | description~ | 4 | description changed: help text re-synced to it |
| `GET` | `/risk-registers/{riskRegisterId}/risks-search` | param+ vendorLinked | 4 | `--vendor-linked` |
| `POST` | `/risk-registers/{riskRegisterId}/risks/{riskId}/tickets` | body~; codes +['503'] -['409']; summary~; operationId~; security~; description~ | 0 | ticket repair (API Design, Phase 0); 503 and 422 print the server message |
| `GET` | `/risks-search` | param+ vendorLinked | 4 | `--vendor-linked` |
| `GET` | `/users/{userId}` | resp~ 200 | 3 | response schema grew; JSON printed as returned; table renderer test fed the live example |
| `PUT` | `/vendors/{vendorId}` | description~ | 5 | description changed: help text re-synced to it |
| `GET` | `/vendors/{vendorId}/questionnaires` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/questionnaires` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `GET` | `/vendors/{vendorId}/questionnaires/{questionnaireId}` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `GET` | `/vendors/{vendorId}/questionnaires/{questionnaireId}/questions` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-links` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-request-requirements` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-request-skips` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/access-requests` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/agent` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessment-runs` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `DELETE` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/assessment-runs/current` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/criteria-confirmations` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/documents` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/finalizations` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaire` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaire-sends` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/follow-up-questionnaires` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `DELETE` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/notes/{securityReviewNoteId}` | security~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `DELETE` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/observations/{observationId}` | security~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `POST` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/public-document-collections` | operationId~ | 0 | metadata only (operationId or OAuth scope); no wire change; carried by the refreshed spec |
| `GET` | `/vendors/{vendorId}/security-reviews/{securityReviewId}/workflow` | resp~ 200 | 5 | response schema grew; JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests` | param~ expand[] | 13 | `--expand evidenceAnalysisSummary`; response grew, printed as returned |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}/requests/{requestId}` | param~ expand[]; resp~ 200 | 13 | `--expand evidenceAnalysisSummary`; response grew, printed as returned |
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}/requirements` | param~ frameworkTag | 4 | `--framework-tag` takes `ISO270172026` |
| `POST` | `/workspaces/{workspaceId}/controls/{controlId}/tickets` | body~; codes +['503'] -['409']; summary~; operationId~; security~; description~ | 0 | ticket repair (API Design, Phase 0); 503 and 422 print the server message |
| `GET` | `/workspaces/{workspaceId}/evidence` | param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `POST` | `/workspaces/{workspaceId}/evidence` | param~ workspaceId | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `POST` | `/workspaces/{workspaceId}/evidence-files` | param~ workspaceId | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `GET` | `/workspaces/{workspaceId}/evidence-library` | param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `POST` | `/workspaces/{workspaceId}/evidence-library` | param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `DELETE` | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | param~ evidenceLibraryId; param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `GET` | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | param~ evidenceLibraryId; param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `PUT` | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}` | param~ evidenceLibraryId; param~ workspaceId; codes +['400'] -[]; description~ | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `GET` | `/workspaces/{workspaceId}/evidence-library/{evidenceLibraryId}/versions/{versionId}` | param~ evidenceLibraryId; param~ versionId; param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `DELETE` | `/workspaces/{workspaceId}/evidence/{evidenceId}` | param~ evidenceId; param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `GET` | `/workspaces/{workspaceId}/evidence/{evidenceId}` | param~ evidenceId; param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `PUT` | `/workspaces/{workspaceId}/evidence/{evidenceId}` | param~ evidenceId; param~ workspaceId | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `GET` | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts` | param~ evidenceId; param~ workspaceId; codes +['400'] -[] | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `DELETE` | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}` | param~ artifactId; param~ evidenceId; param~ workspaceId | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `PUT` | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}` | param~ artifactId; param~ evidenceId; param~ workspaceId | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `POST` | `/workspaces/{workspaceId}/evidence/{evidenceId}/artifacts/{artifactId}/actions` | param~ artifactId; param~ evidenceId; param~ workspaceId | 3 | path ids gained `minimum: 1`: `path::build` rejects a non-positive numeric id before HTTP (Phase 1), wire test in Phase 3; added 400 prints the server message |
| `GET` | `/workspaces/{workspaceId}/framework-requirements` | param~ frameworkTag | 12 | `framework requirement list --framework-tag` takes `ISO270172026` |
| `GET` | `/workspaces/{workspaceId}/infrastructure-user-identities` | param~ clientType | 6 | `--client-type` takes `THOROPASS` |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets` | description~ | 0 | ticket repair (API Design, Phase 0); 503 and 422 print the server message |
| `POST` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets` | body~; codes +['503'] -['409']; summary~; operationId~; security~; description~ | 0 | ticket repair (API Design, Phase 0); 503 and 422 print the server message |
| `DELETE` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/tickets/{ticketId}` | param~ ticketId; codes +['422'] -[] | 0 | ticket repair (API Design, Phase 0); 503 and 422 print the server message |
| `GET` | `/workspaces/{workspaceId}/version-control-user-identities` | param~ clientType | 6 | `--client-type` takes `THOROPASS` |

### Appendix C addendum: nested response-schema changes (audit round 3)

The 65 rows above resolved each success response's top-level schema. Resolving every nested `$ref` too (the embedded spec against `019b2ae:spec/drata-openapi-v2.json`, annotations `description` / `example` ignored) finds 24 more ops whose success response changed only inside a referenced schema. All print their JSON as returned; `src/output/table/tests.rs` `nested_schema_changes_still_render_their_live_examples` feeds each op's live-spec example to the table renderer. Phase is 3, where the other grown-response rows sit; the work landed in the audit round 3 fold.

| Method | Path | Change | Phase | Disposition |
|---|---|---|---|---|
| `GET` | `/assets` | resp~ (nested): `data.owner` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/company` | resp~ (nested): `hipaaTraining` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/custom-field-definitions` | resp~ (nested): `data.frameworkScope` changed, `data.type` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `POST` | `/custom-field-definitions` | resp~ (nested): `frameworkScope` changed, `type` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/custom-field-definitions/{customFieldId}` | resp~ (nested): `frameworkScope` changed, `type` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/events/{eventId}` | resp~ (nested): `connection` changed, `type` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/personnel-search` | resp~ (nested): `data.hrisConnection` changed, `data.idpConnection` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/roles` | resp~ (nested): `data.permissions.subject` changed, `data.role` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/roles/{roleId}` | resp~ (nested): `permissions.subject` changed, `role` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/roles/{roleId}/users` | resp~ (nested): `data.flags` added, `data.identities.connection` changed, `data.required` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/users` | resp~ (nested): `data.flags` added, `data.identities.connection` changed, `data.required` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/audits` | resp~ (nested): `data.frameworkType` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/audits/{auditId}` | resp~ (nested): `frameworkType` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/controls` | resp~ (nested): `data.frameworkTags.enum` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `POST` | `/workspaces/{workspaceId}/controls` | resp~ (nested): `frameworkTags.enum` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/controls/{controlId}` | resp~ (nested): `frameworkTags.enum` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `PUT` | `/workspaces/{workspaceId}/controls/{controlId}` | resp~ (nested): `frameworkTags.enum` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `POST` | `/workspaces/{workspaceId}/controls/{controlId}/actions` | resp~ (nested): `frameworkTags.enum` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}` | resp~ (nested): `connection` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `POST` | `/workspaces/{workspaceId}/infrastructure-user-identities/{identityId}/actions` | resp~ (nested): `connection` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/monitoring-tests/{testId}/exclusions` | resp~ (nested): `data.connection` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/personnel-search` | resp~ (nested): `data.hrisConnection` changed, `data.idpConnection` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `GET` | `/workspaces/{workspaceId}/version-control-user-identities/{identityId}` | resp~ (nested): `connection` changed | 3 | JSON printed as returned; table renderer test fed the live example |
| `POST` | `/workspaces/{workspaceId}/version-control-user-identities/{identityId}/actions` | resp~ (nested): `connection` changed | 3 | JSON printed as returned; table renderer test fed the live example |
