# Implementation notes: drata-cli full conformance with the live Drata v2 API

Design doc: `docs/plan/2026-12-13-drata-api-full-conformance.md`

## Phase 0: Live spec and ticket repair

### Design decisions
- Spec refresh tool: `bin/refresh-spec` (stdlib Python), `extract_spec` walks `result.data.contentItem.data.redocStoreStr` then `definition.data`, naming the first missing key; the embedded spec is written only after a successful extract. `--check` compares parsed JSON (key order does not count) and prints `added|removed|changed METHOD path`. Exercised by hand: a page-data blob missing `redocStoreStr` exits 1 naming `result.data.contentItem.data.redocStoreStr` and leaves the target file byte-identical; a doctored embedded spec makes `--check` print one added and one removed op and exit 1
- Refreshed spec, written pretty-printed with sorted keys: 345 ops, 55 operation tags. The refresh printed 39 added, 2 removed (both `action-create` ticket ops), 76 changed. 76 is a whole-op JSON compare, so it counts the error-response schema changes Appendix C leaves out of its 65 on purpose
- otto task `spec-refresh` (`.otto.yml`) with a `--check` flag param; not in `ci`'s `before` list
- Ticket verbs key on the parent path (`src/resources/ticket.rs` `control_parent | risk_parent | monitor_parent`) and each verb builds its own suffix: `tickets_path` (list, create), `links_path` (link), `ticket_path` (get, unlink). The old code threaded one `<parent>/tickets` string through every verb, and the live API has no single collection every verb extends
- `ticket_path` encodes the ticket id as one segment (`encode_path_segment`, which keeps `:` literal): the live spec lets a monitoring-test ticket id be `externalTicketId:<KEY>`, a free string. Parent ids stay as they were; Phase 1's `path::build` owns them (B3-01)
- `control_target` now returns `Result` like the other two, since `ControlTicketAction` gained `Create`
- `ticket create` help: `after_help` (`FIELD_HELP` in `src/cli/ticket.rs`) points at `ticketing-connection issue-type-fields`; each id flag's help names the `ticketing-connection` verb that lists it
- `drain_next_page` + `get_all_next_page`: `src/client/next.rs`, a child module of `client` like `pages.rs`, so it shares `MAX_PAGES`, `page_interval` pacing and `encode_query`. The pure `read_page` holds the fail-closed rule (object, array `data`, `nextPage` a non-empty string or null/absent) and names path and page number. A repeated token is an error
- `ticketing-connection` resource: `src/resources/ticket/connection.rs`, a child of `ticket`. Its pure `request()` returns `Request::Get` (unpaged `list`, `issue-types`, `issue-type-fields`, printed as returned) or `Request::Drain` (`projects`, `lists`, `teams`, printed as `{"data": [...]}`). Page size `OPTIONS_PAGE_SIZE = 500`, the spec `size` maximum on all three
- Every query param on the six ops has a flag (`--project-id`, `--project-name`, `--external-workspace-id`, `--list-id`, `--team-id`, `--organization`, `--search`, `--directory-id`, `--directory-type`), so Phase 2's `every_query_param_is_sent` has nothing to add here. `--directory-type` is a `ValueEnum` (`TicketingListDirectoryType`, camelCase), pinned to the spec by `tests/enums.rs` `ticketing_list_directory_type_matches_the_spec`
- 503 and 422 need no new code: both are `ExceptionResponsePublicV2Dto` with a `message`, which `format_api_error` already prints. Pinned by `tests/ticket.rs` `ticket_create_503_prints_the_server_message` and `monitor_ticket_unlink_422_prints_the_server_message`
- Command-table ticket rows moved to `tests/commands/ticket.rs` (the doc's move-a-noun's-rows rule) and the ticket wire tests moved from `tests/commands.rs` to a new `tests/ticket.rs`; `tests/commands.rs` was at 1481 of 1500 lines
- `CURATED_FLOOR` 227 -> 235, the new count. It stays a floor until Phase 18
- Bite check: with `links_path` reverted to `<parent>/tickets`, `risk_ticket_link_posts_the_url_to_ticket_links` and `control_and_monitor_ticket_link_post_to_ticket_links` fail; restored, both pass

### Deviations
- `ticket link` takes the URL as a positional `<TICKET_URL>`; `--ticket-url` is gone (breaking). The API Design usage line (`ticket link <parent ids> <ticketUrl>`) and the success-criterion argv (`risk ticket link 1 2 https://t.example/1`) are positional, and the doc's keep-their-spelling flag list does not include `--ticket-url`. Pinned by `tests/ticket.rs` `ticket_link_no_longer_takes_a_ticket_url_flag`. The doc's Blast Radius says "same flags", so the breaking list there misses it
- "renderer parity list updated": no change needed. `src/output/table/parity.rs` is pinned to the v0.1.5 op set, which never had the removed `action-create` ops; both parity tests pass unchanged on the refreshed spec
- `src/spec/tests.rs` pins (308 -> 345 ops, 51 -> 55 tags) also updated. The doc names only `tests/coverage.rs`; these are the same tripwire in the lib crate
- README: the ticket command lines the change made false (`--ticket-url`, "Controls have no `ticket create`") are rewritten, plus a short `ticketing-connection` block. Documenting `spec-refresh` and deleting "Tags deferred to raw-only" stay with Phase 18 per the doc

### Tradeoffs
- Unpaged ticketing ops print the server body as returned vs re-wrapping as `{"data": [...]}`: `list` and `issue-types` already answer `{"data": [...]}`, and `issue-type-fields` carries `projectId`/`issueTypeId` beside `data`, which a re-wrap would drop
- `drain_next_page` as its own loop vs generalizing `drain_pages`: Phase 1 rewrites `drain_pages` fail-closed, and the two shapes differ in key, param name and validity rule. A shared loop now gets rewritten again in Phase 1
- `connection_id` typed `u64` (clap rejects non-digits) vs `String` like the older modules: the spec types it `number`, and these commands are new, so no existing argv breaks

### Open questions
- `ticket link --ticket-url` removal is breaking and missing from the doc's Blast Radius list. Add it to the release PR body and README breaking list (Phases 18-19)?
- `docs/drata/endpoint-index.md` still lists the June spec's ticket ops, `action-create` included. No phase regenerates it. Refresh it, or keep it as a historical snapshot?

## Orchestrator decisions after Phase 0

### Design decisions
- Phase 0 open question 1 (`ticket link --ticket-url` removed, now positional): treat it as a breaking change. Phase 18 lists it in the README breaking-changes section beside the four Blast Radius items; Phase 19's release PR body carries the same list.
- Phase 0 open question 2 (`docs/drata/endpoint-index.md` lists June-spec ops, including `action-create`): Phase 18 regenerates it from the live spec so no doc names a removed op. It stays markdown only.

### Deviations
- None.

### Tradeoffs
- Regenerate vs. freeze `endpoint-index.md` as a snapshot: regenerate, because a reader greps it for current ops and a stale `action-create` entry points them at a 404.

### Open questions
- None.

## Phase 1: Client core

### Design decisions
- `require_writes(method, path)`: `src/client.rs` `DrataClient::require_writes`, returns the existing `WriteGuardError` for any non-GET on a read-only credential. `send_inner` calls the same function at send time (the backstop); multipart calls `require_writes_always`, since a multipart body is a write whatever its method. Every mutating handler calls it before its confirm: the resources modules, `raw`, `verify`, the SafeBase writes, and the plan-then-run modules (`monitor::run`, `vendor::security::agent::handle`) call it once on the planned method and path. Pinned by `tests/guard.rs` `every_mutating_command_is_guarded_before_confirm`, which runs every non-GET command-table row plus `raw POST` on a read-only key: `WriteGuardError`, zero requests, zero confirm calls each
- Static-path creates (`policy`, `vendor`, `asset`, `register`, `upload-url`, `custom-field`, `access-review app | period`) call it first, before their required-flag checks, so `policy create --name n` on a read-only key answers `WriteGuardError`, not "requires --owner-id" (`read_only_key_never_prompts`). Handlers whose path needs an id call it right after building the path, before the confirm
- Fail-closed cursor drain: `src/client/cursor.rs`, a child of `client` like `next.rs`. The pure `read_page` holds the rule (object, array `data`, `pagination` object, `cursor` a non-empty string or null) and names path and page number. A page is checked whole before any item reaches the sink, so a buffered list prints nothing and an `--all` stream writes nothing from the bad page
- Per-op page size: `get_all | get_all_limited | stream_all | stream_all_limited (path, max_size, ...)`. Every caller passes `client::CURSOR_SIZE_MAX` (500), which is the spec `size` maximum on every curated cursor list today; `audit request controls` (50) arrives in Phase 13 with its own value. `--limit` still shrinks the page when smaller
- `get_all_envelope(path, max_size)`: the same drain, returning the first page's keys other than `data` and `pagination`. Built here, used by `monitor failures | passes` in Phase 4 (B3-06)
- Empty 2xx body -> `Null` whatever the status: `DrataClient::read_response`, shared by `send_inner` and `send_multipart`. A non-empty 2xx that is not JSON is still an error
- `path::build(template, &[ids])`: `src/path.rs`. The template must be a path in one of the embedded specs (no template is in both, pinned by `no_template_is_in_both_specs`); that is where each position's type comes from. A position is numeric only when every op on the template types it `number | integer`: `/custom-connections/{connectionId}/resources/{resourceId}/records` is `oneOf` on GET and `number` on POST, and the builder does not know the method, so it takes the wider type. Numeric positions take digits only, not zero (`PathIdError`). Every id is encoded with `encode_path_segment`. Every `format!("/...")` path in `src/resources` now goes through it; dynamic-segment builders (`monitor::test_path`, `agent::review_path`, `finding::collection_path`, SafeBase `decision_path`) build the template with `concat` and pass it to `path::build`
- Exit 2 for a `PathIdError`: `drata_cli::exit_code` (`src/lib.rs`), used by `main.rs`, the same code clap uses for a bad argument
- `format_api_error` moved to `src/client/error.rs` and takes the response content type. A non-JSON body prints `non-JSON body (<content type>): <first non-blank line, max 200 chars>`; `ApiError.body` still carries the whole body for callers (bulk rows). SafeBase shakedown item 4 is this change. Wire test: `tests/client.rs` `non_json_error_page_prints_one_line`
- Error-schema test: `src/client/error/tests.rs` `every_spec_error_schema_prints_the_server_message` walks the spec for every distinct 4xx/5xx JSON schema (6 today, `oneOf` members included), builds each one's example with `spec::example_for_schema`, puts a sentinel in `message`, and asserts it prints; the three per-item exclusion schemas have no `message` and must print whole. The live spec carries no response examples, so the example is the spec's own schema skeleton
- `bulk::Rule` gains `rows: Rows` (`Key(&str) | TopLevelArray | ArrayOrSingleObject`), replacing `rows_key`. `rows()` returns `Vec<&Value>` for every mode; `rows_of_error` reads a non-2xx body in the same shape
- `presigned::get_to_file(url, dest, force)`: credential-free client, no redirects, body streamed to `<dest>.partial` then renamed; a failed download removes the partial file; an existing `dest` without `force` errors before any request. Errors and logs carry `redact_url` only
- Appendix B: `tests/appendix_b.rs` `b1_13`, `b3_01`, `b4_35`. Bite check: with `path::build` reverted to raw interpolation (no encoding, no numeric check) all three fail; restored, all pass. `drain_rejects_malformed_page` fails with the old lenient page reader; `read_only_key_never_prompts` fails with the policy-create guard removed

### Deviations
- `get_to_file` takes a third argument, `force`: the doc's signature is `get_to_file(url, dest)` but its behavior needs the `--force` decision. Same effect, correct seam
- Single-object mode is `Rows::ArrayOrSingleObject`, not an object-only mode: the only op that needs it (record and session upsert, Phase 17) answers either a bulk array or one object, and a rule has to read both
- `path::build` takes `&[&dyn Display]`, so `u64` and string ids mix in one call
- SafeBase: an empty non-204 2xx is an `EnvelopeError`, not `Null`. SafeBase promises `{"ok": true}` on every success but 204, so an empty 200 there is not a success (`safebase_empty_200_is_an_envelope_error`). Drata gets `Null` as the doc says
- Exit 2 on a rejected path id lands here; the doc states the exit code only in Phase 2's `every_path_id_is_encoded`
- Tests that pinned encoding a non-number into a numeric position were inverted to assert the rejection, by name: `workspace_id_must_be_a_positive_integer` (was `workspace_id_stays_one_segment`), `a_non_numeric_identity_id_is_rejected` (was `path_segments_are_encoded`), `get_path_expands_and_rejects_a_non_numeric_id` (was `get_path_expands_and_encodes_the_id`), and the `a/b` case of `paths_name_the_policy_and_version`, `groups_path` and `review_path`. Vendor security tests that used vendor id `v1` now use `1`
- Builders still joining a suffix onto an already-built path, outside `path::build`: `ticket::tickets_path | links_path | ticket_path` (parent from `path::build`, ticket id via `encode_path_segment`), `finding::build_item_path` (a `u64` item id onto a built collection), and `src/verify.rs` (a server-issued vendor id). None takes a free string raw, and none matches the criterion's `format!("/` pattern

### Tradeoffs
- One `CURSOR_SIZE_MAX` constant at every current call site vs a per-call literal: 95 of the 96 GET ops with a `size` param in the live spec have maximum 500, so one named constant says that once; the one exception gets its own constant in Phase 13, and Phase 2's `list_page_size_within_spec` checks every row
- Spec lookup inside `path::build` vs a numeric flag at each call site: the spec is the source of the type, so a caller cannot get it wrong; the cost is a map lookup per request on an already-parsed `OnceLock` spec
- `tests/guard.rs` uses one `MockServer` for the whole sweep, reset per row. Measured: with a fresh server per row the sweep blocked on the 43rd row inside `MockServer`'s `Drop` (wiremock 0.6.5 `Drop` runs `futures::executor::block_on(self.verify())`); one shared server never drops mid-sweep
- `format_api_error` keeps printing a JSON body without a `message` whole: the per-item exclusion bodies and unknown shapes must survive, and JSON bodies are not the multi-KB pages item 4 is about

### Open questions
- Should Phase 2 fold the remaining suffix-joining builders (`ticket.rs`, `finding::build_item_path`, `verify.rs`) into `path::build` templates, so the "one path builder" statement holds literally? Each already encodes or types its ids

## Orchestrator decisions after Phase 1

### Design decisions
- Phase 1 open question (suffix-joining builders outside `path::build`: `src/resources/ticket.rs`, `finding::build_item_path`, `src/verify.rs`): Phase 2 moves them onto `path::build` templates. The doc's Architecture says `path::build` is "the one path builder", so leaving three exceptions would contradict it.

### Deviations
- None.

### Tradeoffs
- Move now vs. leave because they already encode: move, so the one-builder rule holds by construction and a later edit cannot reintroduce raw interpolation there.

### Open questions
- None.

## Phase 2: Shared CLI args and the conformance harness

### Design decisions
- Shared list flags: `src/cli/list.rs`. `SortArgs<S>` carries `--sort` and `--sort-dir`; `ListArgs<S>` flattens it and adds `--count`, so `--count` exists only on lists whose op declares `includeTotalCount`. `S` is the op's own spec sort enum: `SortTypeLimited` (default), `CreatedAtSort` (events, compliance-check exclusions), `PersonnelSort`, `RiskSort`, `VendorSort`; `SortDirection` is `ASC|DESC`. Every curated cursor list takes one of them, the three search verbs included; `--all`, `--limit` and `--facet` conflict with `--count` in clap
- List running: `src/resources/list.rs`. `push_order | ordered | listed` append the sort params; `count_path` + `total_of` + `print_count` make `--count` one request (`size=1&includeTotalCount=true`) and fail closed when the page has no numeric `pagination.totalCount`; `print_list_as | print_sorted_as` (with `Output { all, limit }`) replace the per-handler buffered/streamed drains
- `--data` merge: `src/data.rs` `Flags` (only given flags: `set_opt` skips `None`, `set_if` skips `false`) and `merge | merge_value`: start from `--data` (object; none is `{}`), every given flag overwrites its key, an explicit `null` survives, a non-object `--data` is taken whole only when no flag was given (the top-level-array rule). `require` / `require_any` validate the merged body. Every handler builds its body this way and validates, prompts and confirms on the merged body (`personnel group replace` prompt, `dcf-suggestion accept` prompt, `access-review period app run-action` prompt all read it)
- Clap defaults that fed a body are gone so they cannot overwrite `--data`: `control create` `--external-evidence-metadata` / `--base64-files` default to `"[]"` after the merge (`control::build_create_body`), `custom-field create` `isHidden` / `isRequired` default to `false` after the merge (`custom::field::build_create_body`)
- `--data` added to every JSON-body command that lacked it (vendor create/update, `security-review run-action`, the six agent action verbs via `ReviewActionArgs`, `questionnaire send`, `ticket link`, risk/control/framework/asset/register/policy/evidence-library create and update, personnel update, `personnel group add | replace`, `monitor update`, both exclusion `remove`s, `compliance-check-exclusion remove`, `upload-url create`, `device upload`, `policy version replace-file`); every existing `--data` that excluded the flags now merges with them
- Dual-transport ops (`device upload`, `policy create`, `policy version create | replace-file`, `evidence create | update`): `--file` sends multipart and conflicts with `--data`; `--data` is the JSON transport
- New `--clear-*` flags for the in-domain nullable fields: `evidence-item create | update` `--clear-description | --clear-implementation-guidance | --clear-steps-to-reproduce | --clear-renewal-date | --clear-renewal-schedule-type`, `compliance-check-exclusion create --clear-end-date`
- One path builder (orchestrator decision after Phase 1): `ticket.rs` now holds a `Parent { kind, ids }` whose `path(suffix)` and `ticket_path(id)` fill full spec templates through `path::build`, so each id is typed by the ticket op itself; `finding::item_path` fills the note/observation item templates; `verify.rs` builds `/vendors/{vendorId}` once with `path::build`
- `path::PathIdFormError` (`src/path.rs`) plus `path::is_path_id_error`: a path id in none of its position's forms is a usage error, exit 2 (`connection::check_connection_id` uses it)
- Conformance harness: `tests/conformance.rs` (the ten tests and `CONFORMANCE_DOMAIN`), `tests/conformance/harness.rs` (domain rows, clap leaf lookup, flag mapping, one shared `MockServer` reset per run), `tests/conformance/spec.rs` (op lookup, `$ref`/`allOf`/`oneOf` resolution, enums, nullable, numeric positions, prefixes, beta/superseded rules), `tests/conformance/renames.rs` (the one rename table)
- `CONFORMANCE_DOMAIN`: every spec tag with no open Appendix B row after Phases 1-2: Audit Requests, Background Checks, Company, Compliance Check Exclusions, Control Notes, Control Owners, Control Tickets, Custom Connections, Custom Data Records, Evidence, Groups, HRIS User Identities, Monitoring Test Tickets, Policy Languages, Procurement Connection Mappings, Risk Documents, Risk Library, Risk Notes, Risk Tickets, Standard Connections, Tasks, Ticketing Connections, User Documents, User's Assigned Policies, Vendor Agent Reviews, Vendor Criteria, Vendor Questionnaires, Vendor Risk Levels, Vendor Security Review Assessments, Vendor Security Review Notes, Vendor Security Review Observations, Vendor Types. Tags with no curated row yet are inert (the tests iterate command-table rows)
- Appendix B: `tests/appendix_b.rs` `b1_07` (15 lists), `b2_01` (14), `b3_02` (19), `b4_28` (19) drive every command-table list of the area (a GET that declares `sort` and answers 200 with `pagination`) with `--sort createdAt --sort-dir DESC` and, where the op declares `includeTotalCount`, `--count`. Bite check: with `push_order` made a no-op all four fail; restored, all pass
- Wire tests for the merge rules: `tests/data.rs` (flags overwrite `--data`, `null` survives, defaults never overwrite, validation and the confirm prompt read the merged body, credential bodies still refuse inline JSON, `--count` is one request and a missing total errors, `--count` conflicts with `--all`/`--limit`/`--facet`, each list offers its op's sort enum)
- README: the stale "From-file input (--from-file)" section (no such flag exists) is replaced by "Request bodies (--data)" with the merge rules; new "Sorting and counting" section

### Deviations
- The doc's `ListArgs { --sort, --sort-dir, --count }` is two structs (`SortArgs<S>`, `ListArgs<S>`) generic over the op's sort enum: the spec has five sort enums and three lists with sort but no `includeTotalCount`; one fixed enum would fail `enum_flags_match_spec`. Same effect, correct seam
- The merge rule's "clap `value_source` = command line" is implemented as `data::Flags` holding only given values (plus removing the two body-feeding clap defaults), not `ArgMatches::value_source`: handlers receive the derived structs, and threading `ArgMatches` through `dispatch` would change every handler. Same effect, correct seam
- `vendor security-review create-with-file` has no `--data`: its op is JSON in the spec but the CLI sends multipart, and B1-01 (Phase 5) owns its transport and JSON retry. It is the one JSON-body command without `--data` (verified by running the harness over every tag)
- Behavior changes, tests inverted by name: `evidence_item_artifact_flags_need_filed_at_ids_are_numeric_and_flags_merge_with_data` (`--name` with `--data` now parses), agent `flags_overwrite_data_keys_and_data_fills_the_rest` (was `data_replaces_the_flag_body`), `tests/ticket.rs` `ticket_create_data_is_the_body_and_is_validated` (was `ticket_create_data_is_the_whole_body`: `--data` no longer bypasses validation, an empty `fields` is refused before HTTP), `control_create_evidence_defaults_never_overwrite_data` (was `control_create_evidence_flags_default_to_empty_arrays`), `tests/logging.rs` control case now expects the command span (the evidence check runs before `create`'s span), ticket unit tests rewritten for `Parent` (`control_and_risk_ticket_ids_are_numbers` new: `control ticket ... code:DCF-37` is refused, the ticket ops type `controlId` as a number)
- `ticket link <TICKET_URL>` and `personnel group add <GROUP_ID>` positionals are optional when `--data` carries `ticketUrl` / `groupId`
- `connection gitlab get x` exits 2 (was 1): the form check is a `PathIdFormError`
- `every_path_id_is_encoded` samples a string position with the spec's named prefix (`roleArn:`, `code:`) and accepts a `%`-bearing id being refused as a usage error (exit 2, no request) when the same id without `%` arrives encoded: the connection id check refuses `%` on purpose (a pre-encoded `/` would be encoded twice)
- Eight unit tests `set_opt_inserts_only_present_values` removed with the per-module `set_opt` helpers they tested; `data::tests::merge_skips_flags_not_given` covers the rule now
- DCF `DcfSuggestionSort` / `DcfSortDirection` replaced by the shared `SortArgs` (`tests/enums.rs` pin updated)
- Command-table rows changed so each path id is a distinct argv token (compliance `--target-id 5`, dcf `--request-id 3`, scope replace `--group-id 3 4`, policy version `--owner-id 9`, monitor exclusion `--failure sg-1 7`), and the AWS/GCP/GitLab connection rows use per-provider fixtures (`tests/fixtures/connection-{aws,gcp,gitlab}.json`): `sent_body_keys_are_in_schema` found the shared fixture sending Azure's `applicationSecret` to the other three
- Span fields: `evidence create | update` and `upload-url create` now skip `data` in `#[instrument]`, so a `--data` body never lands in the log

### Tradeoffs
- `Flags` builders vs `ArgMatches::value_source`: builders keep handlers on the typed structs and make "only given flags" visible at the call site; the cost is that a future clap default on a body flag would bypass the rule, so body flags carry no clap defaults
- One shared server reset per run in the harness vs a fresh server per run: same choice as `tests/guard.rs` (wiremock `Drop` blocking seen there)
- `--file` conflicting with `--data` vs merging `--data` into multipart fields: the two are different transports in the spec; merging JSON into form fields would invent a third
- `CONFORMANCE_DOMAIN` includes tags with no curated row (literal reading of the doc) vs only curated tags: identical behavior, and the list is the doc's definition verbatim

### Open questions
- Three single-object GETs declare `cursor`, `sort` and `sortDir` in the spec (`GET /events/{eventId}`, `/workspaces/{workspaceId}/controls/{controlId}`, `/workspaces/{workspaceId}/monitoring-tests/{testId}`). When Phases 3-4 add those tags, `every_query_param_is_sent` will require `--sort` / `--sort-dir` on `event get`, `control get` and `monitor get`. Add the flags as the rule says, or is this spec noise the doc should rule on (the doc forbids exemption lists)?
- B3-19 names the flag `risk update --clear-vendor`; `nullable_fields_can_be_cleared` requires `--clear-<field>`, i.e. `--clear-vendor-id`. Phase 4 must pick one; the test's rule gives `--clear-vendor-id` unless a rename row is added
- Running the harness over every tag (informational, not committed) leaves failures only in tags owned by Phases 3-6; none are path-encoding regressions

## Orchestrator decisions after Phase 2

### Design decisions
- Phase 2 open question 1 (`event get`, `control get`, `monitor get` declare `sort`, `sortDir`, `cursor` in the spec): add `--sort` / `--sort-dir` on those three, passed through as the spec declares. `cursor` stays drain-owned. The doc's rule is a flag for every spec query param and no exemption list, so the spec, not usefulness, decides.
- Phase 2 open question 2 (`risk update --clear-vendor` vs. the nullable test's `--clear-vendor-id`): keep `--clear-vendor`, the spelling in B3-19 and the Phase 4 success criterion, and add one row to `tests/conformance/renames.rs` mapping `vendorId`'s clear flag to it. The rename table is the doc's mechanism for exactly this.

### Deviations
- None.

### Tradeoffs
- Rename row vs. amending the Phase 4 criterion to `--clear-vendor-id`: the rename row, because the criterion is sound and a criterion is never amended to fit the code.

### Open questions
- None.

## Phase 3: Conformance, evidence / personnel / policy / users / assets / devices / events

### Design decisions
- `CONFORMANCE_DOMAIN` gains the area's eight tags: Assets, Device Documents, Devices, Events, Evidence Library, Personnel, Policies, Users and Roles. All ten conformance tests pass over them
- File size: the area's clap types left `src/cli.rs` (1251 -> 785 lines) per the doc's rule: `src/cli/device.rs`, `src/cli/asset.rs`, `src/cli/user.rs`, `src/cli/event.rs`, `src/cli/evidence/library.rs` (the Evidence Library beside `evidence-item`), and `PolicyAction` with its args into `src/cli/policy.rs`
- Every `--expand` in the area is a `ValueEnum` of its op's own spec enum (devices: `DeviceExpand`, `DeviceGetExpand` adds `deviceApps`; policies: list/get/version-list/version enums; assets, users, roles, events, personnel, evidence library and its versions). Filters use `QueryPath` + `wire_name`, so the wire value is the clap name
- `event list --type`: `src/cli/event.rs` `EventTypeParser`, a clap `TypedValueParser` whose values are the embedded spec's `EventTypeEnum` (915 values), read lazily (only when `--type` is parsed or listed), case-insensitive, normalized to the spec spelling, `hide_possible_values` so `--help` stays readable. The 17 values the live spec added (Appendix C) are accepted by construction; `event_type_takes_the_live_spec_additions` pins them
- `event get` takes `--sort` / `--sort-dir` (`SortArgs`), passed through, per the orchestrator decision after Phase 2
- Policy create: `src/resources/policy.rs` `build_create` returns `Payload::Json | Multipart` like `policy version create`. Rules on the merged body before the confirm: the five required fields; UPLOADED needs `--file` (B4-05), EXTERNAL needs `--external-file-id` (B4-02) and takes no file, UPLOADED takes no external id; `assignedTo: GROUP` needs `groupIds` (spec "Required when", both create and modify, `check_groups`)
- Policy update: `--owner-id` removed outright (B4-01), not redirected; `--clear-disclaimer` sends `null`; `--renewal-date` and `--renewal-schedule` conflict in clap and on the merged body (the spec calls them mutually exclusive)
- `policy create --example` is the spec's example with `sourceType: EXTERNAL` (`create_example`): the spec's own example pairs UPLOADED with `externalFileId`, which no request can send. `evidence create --example` keeps only `url` of the spec example's four JSON artifact sources, for the same reason. B4-32 / B4-33 and `create_example_is_a_sendable_body` feed each example back through `--data @file` and assert the body goes out unchanged
- Evidence library create/update: `src/resources/evidence.rs` `check_body(body, has_file, Mode)` runs on the merged body for both transports: at most one artifact source; a source requires `filedAt` and `renewalScheduleType` (and `ownerId` on create); `CUSTOM` requires `renewalDate` (B4-03, B4-04). `require_writes` runs right after the path is built, before this validation
- `Multipart::add_body_fields` (`src/client.rs`): a merged JSON body as form fields, an array as one field per element under the same name; a `null` or an object is an error naming the key ("drop --file to send JSON"). Used by policy create and evidence create/update with `--file`
- Nullable fields with a flag got `--clear-*` (enforced by `nullable_fields_can_be_cleared`): evidence create/update `description`, `implementationGuidance`, `renewalDate`, `ticketUrl`, `controlIds`; update also `renewalScheduleType`, `url`; policy update `disclaimer`
- Scalar body fields and id arrays get flags; `customFields` (an array of objects) rides `--data` on policy create/update, asset create/update and personnel update (B4-11, B4-20, B4-21, Appendix C). Help on those verbs says so
- Personnel update: `check_update_body` refuses `OUT_OF_SCOPE` without a non-empty `notHumanReason` on the merged body (B4-12); `--not-human-reason` help now explains OUT_OF_SCOPE (B4-30). `personnel list --compliance-status` is its own enum, `PersonnelComplianceStatus` (spec `ComplianceCheckStatusEnum`, 5 values), not search's 6-value enum
- Device: `device list | for-personnel` share `DeviceFilters` (`externalId`, `macAddress`, `serialNumber`, `sourceType`, `expand[]`), list adds `--personnel-id` (B4-14, B4-15); the `device` group help and module doc no longer say read-only (B4-29)
- Users: `UserFilters` (`--first-name`, `--last-name`, `--expand`) on `user list | role-users`; `--expand` on `user get | roles | role` (B4-22..B4-25)
- Evidence Library help: the five ops the spec supersedes end `(superseded by \`evidence-item <verb>\`)` (`get-version`: `evidence-item get --expand artifacts`); `remove` is not superseded in the spec and carries no label; the `evidence` group help points at `evidence-item` (B4-34)
- Conformance harness, test 1 (`every_query_param_is_sent`): flags clap refuses together (declared on either side, `harness::conflicts`) go in separate runs, so `personnel search --facet` and `--count` are each proven; indexed object filters (`customFields[0][...]`) take a sample from `harness::OBJECT_SAMPLES` and must arrive as some `name[...]` key. Bite check: with `personnel search` not sending `customFields`, the test fails naming `customFields[...]` on both search ops
- Rename rows added (`tests/conformance/renames.rs`): `facets[]` -> `facet`, `groupIds[]` / `groupIds` -> `group-id`, `idpConnectionIds[]` -> `idp-connection-id`, `hrisConnectionIds[]` -> `hris-connection-id`, `customFields` -> `custom-field`, `customRangeFields` -> `custom-range-field` (every op); `createdAtStartDate` -> `created-at-start`, `createdAtEndDate` -> `created-at-end` (`GET /events`); `controlIds` -> `control-id` on the two evidence library writes and `PUT /policies/{policyId}`
- Appendix B: `tests/appendix_b/b4.rs` (module of `tests/appendix_b.rs`) holds `b4_01`..`b4_27`, `b4_29`..`b4_34`; with `b4_28` and `b4_35`, `cargo test --test appendix_b b4_` runs 35. Bite checks, each run once with the fix reverted: `b4_01` fails with `--owner-id` restored on update (parses), `b4_02` with `--external-file-id` and its rule removed, `b4_03` with the update artifact rules skipped (the `--file` alone update is sent), `b4_04` with the CUSTOM rule skipped on create (sent)
- Appendix C rows owned by Phase 3: assets POST/GET/PUT and user GET responses grew: `src/output/table/tests.rs` `grown_asset_and_user_responses_keep_their_tables` feeds each op's spec response (every property, `null` where the spec has no example) to the table and checks the renderer and a cell. Evidence `minimum: 1`: `tests/evidence.rs` `evidence_ids_below_one_never_reach_the_wire` puts `0` in each of the 31 id positions of the 16 changed ops: exit 2, zero requests; `evidence_library_400_prints_the_server_message`. `GET /events` type: above. Policies `customFields`: `tests/policy.rs` `policy_custom_fields_ride_data_and_expand`
- README: policy, evidence library and event examples show the new flags; a note that `policy update` has no `--owner-id`

### Deviations
- `tests/logging.rs` `a_rejected_inline_credential_never_reaches_the_log`: the evidence create case now expects the `command=evidence create` span, not `create{workspace_id=...}`. The `create` function was folded into the handler (validation runs in `build_payload`); the test's point, the secret never logged, is unchanged
- Command table: the `POST /policies` row gains `--external-file-id 5`. Its old argv (EXTERNAL with no file id) is exactly the invalid request B4-02 names, and is now refused before HTTP
- Unit tests that built `PolicyAction`, `EvidenceAction`, `AssetAction`, `DeviceAction`, `UserAction`, `EventAction` as struct literals now parse argv through clap (the variants' fields changed); the device "variants are exhaustive" test became filter tests
- `--clear-*` exists on create too for the evidence library's nullable fields: the spec marks them nullable on the create body, and `nullable_fields_can_be_cleared` has no create/update distinction
- `base64File` has no flag (evidence library create/update): it is a whole file as a base64 string (the spec example even shows an object), `--file` already uploads a file, and `--data` carries it. Help names it
- Evidence library update does not require `--owner-id` with an artifact: the spec requires it only "if not already assigned", which the client cannot know; the server answers 400
- `event list --type` is a spec-backed value parser, not a derived `ValueEnum` (the doc's "every spec enum ... is a ValueEnum"): 915 hand-copied variants would drift at the next refresh. Same effect (possible values are exactly the spec's, `enum_flags_match_spec` reads them), correct seam
- `event list --connection-id` / `--user-id`: the spec says a null or blank value returns events with no connection / user; the flags take an id only. No flag sends blank
- Help text: "Owner personnel ID" on `asset create` and `policy create` now says user ID (the spec's `ownerId` is a user)

### Tradeoffs
- Multipart arrays as repeated same-name fields vs a JSON-array string in one field: repeated fields are the form encoding a multipart parser turns into an array; a JSON string needs a server-side transform the spec does not document. Unverified live (open question)
- The one-artifact-source rule client-side vs leaving it to the server: the spec states it as a rule of the request ("Only one artifact source"), and a refused request before the confirm costs nothing; it is the same class as the required-when checks B4-03/B4-04 ask for
- Splitting test 1 into runs by clap conflicts vs a per-op list of argvs: the split is computed from clap, so a new conflicting flag needs no table entry

### Open questions
- Multipart array encoding (`groupIds` on `policy create --file`, `controlIds` on `evidence create|update --file`) is unverified against the live server. Phase 19's shakedown should exercise one, or record it unverified
- `event list` filters for "events with no connection / no user" (the spec's null/blank `connectionId` / `userId`): add `--no-connection` / `--no-user`, or leave unexposed?

## Orchestrator decisions after Phase 3

### Design decisions
- Phase 3 open question 1 (multipart `groupIds` / `controlIds` as repeated form fields, unverified live): Phase 19's live writes are limited to the author-approved list, which has no `policy create` or `evidence create`. The Shakedown Results record both as unverified live, covered by wiremock. Widening the live write list needs the author's approval and is not assumed.
- Phase 3 open question 2 (`event list` blank `connectionId` / `userId` selects events with no connection or user): add `--no-connection` and `--no-user`, each sending the param blank and conflicting with its id flag. The spec documents the behavior, and the plan leaves nothing out. Phase 4 lands it, because Phase 3 is committed.

### Deviations
- `--no-connection` / `--no-user` land in Phase 4's commit, not Phase 3's.

### Tradeoffs
- None.

### Open questions
- None.

## Phase 4: Conformance, controls / monitoring / frameworks / audits / risks

### Design decisions
- `CONFORMANCE_DOMAIN` gains the area's six tags: Audits, Controls, Frameworks, Monitoring Tests, Risk Registers, Risks (the area's ticket and audit-request tags were already in). All ten conformance tests pass over them
- File size: the area's clap types left `src/cli.rs` (793 -> 397 lines): `src/cli/control.rs` (`ControlAction`, `ControlFilters`, `ControlBodyArgs`, `ControlExpand`, `ControlTicketStatus`, `RequiredApprovals`), `src/cli/framework.rs` (`FrameworkAction`, `FrameworkRequirementAction`, `FrameworkBodyArgs`, `FrameworkTag`, `FrameworkRequirementsExpand`), `src/cli/register.rs`, and `RiskAction` with `RiskBodyArgs`, `RiskStatus`, `RiskTreatmentPlan` into `src/cli/risk.rs`
- Every `--expand` in the area is a `ValueEnum` of its op's spec enum (B3-26): `ControlExpand` (controls list and get share the values), `RiskExpand` (`RiskSearchExpand` renamed: list, get and search share the values), `AuditListExpand`, `AuditExpand`, `MonitorExpand`, `MonitorResultExpand` (failures and passes, `tags`), `MonitorExclusionExpand`, `FrameworkRequirementsExpand`, `RegisterExpand`. Pinned in `tests/enums.rs` `control_monitor_framework_audit_register_and_risk_enums_match_the_spec`
- `FrameworkTag` (`src/cli/framework.rs`): the 51-value `FrameworkTagEnum` as a `ValueEnum` with an explicit `#[value(name)]` per variant (`SOC_2`, `ISO270172026`, `AIUC_1_26Q3` do not follow one case rule); `NONE` is the variant `NoTag`. Used by `control requirements --framework-tag`; Phase 12's `framework requirement list` reuses it
- Create and update share one body-args struct per noun (`ControlBodyArgs`, `FrameworkBodyArgs`, `RiskBodyArgs`), each flag documented (B3-25). Id arrays are one singular flag repeated or space-separated: control `--report-id | --policy-id | --requirement-id | --owner-id | --test-id`; risk `--category-id | --owner-id | --reviewer-id | --control-id`, which send the spec's `[{"id": N}]` objects. `customFields` rides `--data` on control and risk create/update (Phase 3 precedent); the verbs' help says so
- `risk update --clear-vendor` sends `vendorId: null` and conflicts with `--vendor-id` (B3-19); it is update-only because only the PUT body marks `vendorId` nullable. `--clear-identified-at` on create and update (both bodies mark `identifiedAt` nullable). `monitor update --clear-description` (B3-22), `register create | update --clear-description` (the spec marks `description` nullable on both)
- `monitor failures | passes` print `{data, lastCheck}` (B3-06): `resources::monitor::fetch_results` drains with `get_all_envelope` and `results_body` puts the first page's other keys beside `data`; `--count` still prints only the total
- `control get` and `monitor get` take `--sort` / `--sort-dir` (`SortArgs`), passed through, per the orchestrator decision after Phase 2
- `control create --example` (`resources::control::create_example`, B3-24): the spec example with `base64Files` and `externalEvidenceMetadata` re-encoded as JSON strings (the spec types them `string`; its example shows arrays) and `externalEvidence` (binary, multipart only) dropped. `b3_24` feeds it back through `--data @file` and asserts the body goes out unchanged
- Help: `<CONTROL_ID>` on `control get | update | requirements` documents `code:<CODE>` (B3-27); `control create` no longer mentions a `--file` (B3-23); `register create --owner-ids | --workspace-ids` no longer say "pass with no values to clear" and take at least one value (B3-28: the empty-list form is the update's clear); `risk insights` help re-synced to the live description (Appendix C)
- Shared custom-field query encoding: `resources::search::push_custom_fields` (moved out of `personnel/search.rs`), used by `personnel search` and `risk search --custom-field | --custom-range-field` (B3-20)
- Query arrays the spec names without `[]` (`excludeIds`, `frameworkTag`) go out under that exact key, one pair per value
- Boolean filters follow the existing drop-the-`is` rule: `--ready`, `--enabled`, `--in-scope`, `--monitored`, `--archived`; `has*` filters keep their names
- Conformance harness: `tests/conformance/renames.rs` rows have a `role` (`Role::Set | Role::Clear`); `clear_on("PUT", risk, "vendorId", "clear-vendor")` maps the clear flag per the orchestrator decision, and `nullable_fields_can_be_cleared` reads it through `harness::clear_flag_for`. Other rows added: `workspaceIds[]`, `excludeIds`, `isReady`, `isEnabled`, `isInScope`, `isMonitored`, risk search's `controls[] | ownerEmails[] | reviewerEmails[] | vendorNames[]` (every op), and the control and risk body id lists (per op)
- Carried from Phase 3 (orchestrator decision): `event list --no-connection` / `--no-user` send `connectionId=` / `userId=` blank and conflict with `--connection-id` / `--user-id` in clap. Wire tests: `tests/event.rs` `no_connection_sends_connection_id_blank`, `no_user_sends_user_id_blank`, `blank_flags_conflict_with_their_id_flags`
- Appendix B: `tests/appendix_b/b3.rs` holds `b3_03`..`b3_28`; with `b3_01` and `b3_02`, `cargo test --test appendix_b b3_` runs 28. The exchange helpers (`Sent`, `exchange`, `send_one`, `body`, `pairs`, `has_query`) moved from `b4.rs` to `tests/appendix_b.rs` so both row files share them. Bite check, each of the 26 run once with its fix reverted by a one-line mutation (filter dropped, clear no-op, envelope dropped, example left raw, help reverted, a `ControlExpand` value removed, create `num_args` back to `0..`): all 26 fail; restored, all pass
- Appendix C rows owned by Phase 4: `risk insights` help (b3_21 checks the description's topics), `--vendor-linked` on both risk-search ops (b3_20), `--framework-tag ISO270172026` (b3_11 sends it and pins the flag's values to the spec)
- README: risk, control, monitor, framework and event examples show the new flags

### Deviations
- `enum_flags_match_spec` (conformance test 6) is now async and allows a flag to offer a value beyond one op's enum only when that row's argv with the value is refused before HTTP. `risk search` serves two ops from one clap command, and the one-register op's `facets[]` lacks `riskRegisterId`, which the command already refuses with `--register-id` (the rule `tests/enums.rs` `risk_search_enums_match_the_spec` already stated). A rule by behavior, not an exemption: removing that refusal fails the test (run once)
- `RiskSearchExpand` renamed `RiskExpand`: risk list and get now use the same spec values, and the old name would lie on them (`tests/enums.rs` pin updated)
- `register create | update` keep `--owner-ids` / `--workspace-ids` (not renamed: existing argv), while the new `register list` filters are `--owner-id` / `--workspace-id`, the singular rule the other lists follow. The register's create and list flags for the same ids are spelled differently
- Unit tests that built `ControlAction`, `RiskAction`, `FrameworkAction`, `RegisterAction`, `MonitorAction` as struct literals now parse argv through clap; `monitor_actions_are_constructible` (literal construction only) was removed, its variants are covered by the parse-based tests; `treatment_plan_str_roundtrips` was removed with `treatment_plan_str` (the wire value is `wire_name`, pinned by the enum test); `control_list_path_encodes_required_approvals` became `control_list_path_encodes_every_filter`
- `register create --owner-ids` with no values is now a parse error (was `ownerIds: []`), part of B3-28

### Tradeoffs
- `[{"id": N}]` arrays as id flags vs `--data` only: the objects hold nothing but `id`, so an id flag sends the whole shape with no loss; `customFields` objects carry more and stay on `--data`
- One `RiskBodyArgs` with `--vendor-id` outside it vs inside: outside, so `--clear-vendor` can conflict with it on update without create carrying a clear flag the POST body does not allow
- Conditional rules the risk body states ("cannot be provided when treatmentPlan is UNTREATED" on reviewers, dates and details) are left to the server: no B3 row asks for them, and the rule depends on the stored treatment plan on update, which the client cannot see
- `fetch_results` returns the printed value so `b3_06` can assert it end to end against the very path dispatch sent; the binary has no stdout capture seam, and the facet-envelope tests use the same split

### Open questions
- None.

## Phase 5: Conformance, vendor

### Design decisions
- `CONFORMANCE_DOMAIN` gains the area's four tags: Uploads, Vendor Documents, Vendor Security Reviews, Vendors. All ten conformance tests pass over them. Left for Phase 6: Access Reviews, Custom Field Definitions, Infrastructure User Identities, Version Control User Identities, Workspaces
- B1-01: `src/resources/vendor/security.rs` `plan_with_file(body, file)` returns `WithFile::Upload { form, fallback } | Json(body)`. With `--file`: a `file` part plus every other merged-body key as form fields (`Multipart::add_body_fields`), and the 415 fallback is the same body with `file` base64-encoded (`base64` `STANDARD`). `create_with_file` reads the file before the confirm (an unreadable file fails before any request), sends multipart, and on `415` only (`is_unsupported_media_type`) re-sends once with `client.post`; any other error is returned as is. The `map_with_file_415` `drata raw` hint is gone. `create-with-file` takes `--data`; the required keys (`title`, `reviewDeadlineAt`, `securityReviewStatus`, `securityReviewType`, `documentType`) are checked on the merged body before the confirm, so the flags are `Option` in clap
- B1-11: `src/cli/vendor/deadline.rs` `review_deadline`, a clap `value_parser` on `--review-deadline-at` of `create` and `create-with-file`: a calendar-valid `YYYY-MM-DD` becomes `YYYY-MM-DDT00:00:00.000Z`, an RFC 3339 date-time (`T`/`t`, optional fraction, `Z`/`z` or `+HH:MM`) passes through unchanged, anything else is a clap `ValueValidation` error (exit 2). Help names both forms and the expansion. No date crate: the grammar is small and the repo has none
- B1-02, B1-05: `vendor list` filters moved into `VendorListFilters` (`src/cli/vendor.rs`), adding `--risk`, `--impact-level`, `--renewal-date`, `--renewal-schedule-type` and the scalar `--single-status | --single-category | --single-type` (below). `vendor search` adds `--renewal-schedule-type`, `--scheduled-questionnaire-status` (`ScheduledQuestionnaireStatus`), `--custom-field`, `--custom-range-field` through the shared `resources::search::push_custom_fields`; `build_search` now returns `Result` for the custom-field parse
- B1-03, B1-04: `src/cli/vendor/body.rs` `VendorBodyArgs`, flattened into create and update, has a flag for every scalar and id-list field of the 40-property body, typed by the spec (`VendorCategory`, `VendorRisk`, `VendorStatus`, `VendorType`, `ImpactLevel`, `RenewalScheduleType`, new `EnvironmentAccess`, `OperationalImpact`, `PasswordPolicy`, `DataAccessedOrProcessed`), and a `--clear-*` for each nullable one. `src/resources/vendor/body.rs` `flags(args, Op)` turns them into `data::Flags`; `Op` picks `contactEmail` (create) or `contactsEmail` (update) for `--contact-email`. `customFields` and `vendorRelationshipContact` ride `--data`; help says so. `vendor update` keeps `--vendor-type-id` and gains `--clear-vendor-type-id`
- B1-06: `upload-url create` gains `--include-web-upload-url`, `--existing-artifact-id`, `--add-to-evidence-id`, `--multi-artifact`; `--existing-artifact-id` conflicts with the other two in clap (the spec: REPLACE is single-file only, exclusive with add). `createEvidence` (an object) rides `--data`. `build_request_body` takes the browser flags as a `Flags`
- B1-08: `VendorExpand` (13 values) on `vendor list | get`, `SecurityReviewExpand` (`user`, `requesterUser`) on `vendor security-review list | get`, sent through `QueryPath::push_each("expand[]")`
- B1-09: create/update `--category | --risk | --status` are the spec enums; `vendor upload --type` is `VendorDocumentType`
- B1-10: `vendor create --example` is `spec::full_example_for_operation` (new, `src/spec.rs`): the shared skeleton plus every top-level property the generator leaves out (it emits only required or exemplified properties), so `customFields` and `vendorRelationshipContact` appear. The hand-written `VENDOR_CREATE_EXAMPLE` is gone
- B1-12: `(beta)` on `security-review get | update | actions | run-action | questionnaires`
- Nullable fields with a flag got `--clear-*` (conformance test 8): the vendor body (both verbs), `security-review create --clear-title | --clear-note | --clear-requester-user-id`, `update --clear-soc-form`
- `security-review create | update` take `<VENDOR_ID>` (and the review id) as optional with `--example`, like the note and observation verbs (conformance test 7)
- Truthful enum names: `VendorStatus` (old `VendorSearchStatus`, the 10-value `VendorStatusEnum`) now serves the body, search and the scalar list filter; `VendorListStatus` (old `VendorStatus`) is the 11-value `statuses[]` list with `CURRENT`; `SecurityReviewDocumentType` is `VendorDocumentType`, since `vendor upload` and the agent's documents use it too
- Rename rows (`tests/conformance/renames.rs`): every-op `types[]`, `vendorUserIds[]`, `vendorIds[]`, `nextReviewDeadlineStatus[]`, `isSubProcessor`, `isSubProcessorActive`, `createdAtFrom | createdAtTo | updatedAtFrom | updatedAtTo`; per-op the `GET /vendors` scalars, `/vendors-search` `renewalDateGte | Lte` -> `--renewal-from | --renewal-to`, `integrations` -> `--integration`, `PUT /vendors/{vendorId}` `contactsEmail` -> `--contact-email` (set and clear)
- Appendix B: `tests/appendix_b/b1.rs` holds `b1_01`..`b1_06`, `b1_08`..`b1_12`; with `b1_07` and `b1_13`, `cargo test --test appendix_b b1_` runs 13. `rejected`, `spec_enum` and `offered` moved from `b3.rs` to `tests/appendix_b.rs` so both row files share them. Bite check, each of the 11 run once with its fix reverted by a one-line mutation (415 test matched on another status, a filter or body key dropped or misnamed, `contactsEmail` back to `contactEmail`, an expand or risk value removed, `example_for_operation` restored, the deadline parser passing anything through, `(beta)` dropped): all 11 fail; restored, all pass
- Appendix C rows owned by Phase 5: `vendor update` help re-synced to the live description ("update the given fields; omitted fields keep their value; null clears, [] clears a list"), pinned by `b1.rs` `vendor_update_help_matches_the_live_description`; `GET .../workflow` grew `currentStep` and `availableActions`: `src/output/table/tests.rs` `grown_workflow_response_prints_whole` feeds the spec response (every key) and asserts no renderer claims it, so it prints whole as JSON
- README: vendor list/get/create/update/upload/search, `--review-deadline-at`, the create-with-file 415 retry, and `upload-url` browser flow

### Deviations
- `GET /vendors` declares `status`, `category` and `type` twice, as arrays and as scalars, and conformance test 1 wants a flag for every param with no exemption list. The arrays keep `--status | --category | --type` (existing argv); the scalars are `--single-status | --single-category | --single-type`, via per-op rename rows. B1-02 called the scalars covered by the arrays; the test does not allow that
- `create-with-file` without `--file` sends `--data` (carrying a base64 `file`) straight as JSON, the spec's declared transport. The doc names only the multipart-then-JSON path; without this, `--data` on the command could never stand in for the file
- `create-with-file` flags `--title | --review-deadline-at | --status | --type | --document-type` are optional in clap and required on the merged body, so `--data` can carry them. Test inverted by name: `create_with_file_requires_document_type` -> `create_with_file_requires_document_type_on_the_merged_body`. The 415 tests were inverted by name too: `map_with_file_415_rewrites_415_into_actionable_error` -> `a_415_is_retried_as_json_not_mapped_to_a_raw_hint`, `map_with_file_415_passes_through_non_415_errors` -> `a_non_415_error_is_not_retried`; the four `build_create_with_file_form` tests became `plan_with_file` tests
- B1-10's fix is a new `spec::full_example_for_operation`, not `example_for_operation` as the row suggests: the shared generator emits only required or exemplified properties and would still hide `customFields` and `vendorRelationshipContact`. The shared generator is unchanged so no other `--example` moves
- The live create body has 40 properties, not the audit's 38; tests count from the spec
- `--clear-*` exists on create too for the vendor body's nullable fields (the POST body marks them nullable; Phase 3 precedent)
- Unit tests that built `VendorAction::List | Create` and `VendorSecurityReviewAction::Create | Update | CreateWithFile` as struct literals now parse argv or use `Default` filters/body; `example_skeleton_is_valid_json` became `create_example_is_the_whole_spec_body`; `vendor_list_without_filters_is_bare` uses `VendorListFilters::default()`
- The orchestrator note about an unused `pairs` import in `tests/appendix_b/b4.rs`: at d83a9cd `b4.rs` imports no `pairs` and `cargo test --test appendix_b` printed no warning; the one unused import this phase created (`BTreeSet` in `b3.rs`, after the helper move) was removed

### Tradeoffs
- `--single-*` flags vs dropping the scalar params: dropping needs an exemption the doc forbids; renaming the array flags to `--statuses` etc. would break existing `vendor list --status` argv
- The 415 fallback reads the whole file into memory for base64: the multipart path already buffers it (`send_multipart` reads every part up front), and the read happens before the confirm so an unreadable file never reaches the wire
- Only the 415 is retried, and only once: any other status is the server's answer about the content, not the transport, and a resend could create a second review
- `upload-url` browser-flow requirements (`multiArtifact` needs `includeWebUploadUrl` and an add target or `createEvidence`) are left to the server except the one clap conflict: the other keys may arrive through `--data`, which clap cannot see
- Date filters and body fields typed `date` (`--renewal-date`) stay free strings, like the existing `--renewal-from | --created-from`; only `--review-deadline-at` gets a parser, the one B1-11 names

### Open questions
- The scalar `GET /vendors` flags are spelled `--single-status | --single-category | --single-type`. Is that the spelling you want, or something else (`--status-eq`, ...)?
- `tatari-tv/tatari-skills` `plugins/sec/skills/vendor-eval/SKILL.md` says vendor "data classes need `drata raw`". `vendor create --data-accessed-or-processed-list` now covers them. That is a cross-repo edit for the parent (or Phase 20's cutover), not this phase
- The spec describes `integrations` as "List of vendor IDs"; the flag is `--integration` with help "Integration IDs (spec `integrations`)". Phase 19's shakedown could confirm which ids the server means

## Orchestrator decisions after Phase 5

### Design decisions
- Phase 5 open question 1 (`--single-status | --single-category | --single-type` for the scalar `GET /vendors` filters): keep them. The array flags keep their existing spelling, so no working command line breaks, and the rename table records the mapping.
- Phase 5 open question 2 (`tatari-skills` vendor-eval SKILL.md says vendor data classes need `drata raw`): outside this plan's blast radius (Phase 20 covers soc2-policy-docs only). Reported to the author at handoff as a follow-up; no cross-repo edit here.
- Phase 5 open question 3 (body `integrations` id kind, create-with-file transport): Phase 19 records the transport (already planned). `integrations` is recorded unverified live unless the approved `create-with-file` run exercises it; `vendor create` is not on the approved live-write list.

### Deviations
- None.

### Tradeoffs
- None.

### Open questions
- None.

## Phase 6: Conformance, connections / access reviews / identities / custom fields

### Design decisions
- `CONFORMANCE_DOMAIN` is deleted. `tests/conformance/harness.rs` `all_rows()` replaces `domain_rows(domain)`, and `first_tag` (its only user) left `tests/conformance/spec.rs`. All ten conformance tests run over every command-table row, so the five last tags (Access Reviews, Custom Field Definitions, Infrastructure User Identities, Version Control User Identities, Workspaces) and any other tag are covered with no list to maintain
- B2-02: `src/cli.rs` `WorkspaceExpand` (`frameworks`, `personnelScope`, the spec's `WorkspaceExpandEnum` values) on `workspace list --expand`; `src/resources/workspace.rs` `list_path` sends each as `expand[]`
- B2-03: `src/resources/custom/field.rs` `build_create_body` refuses, on the merged body before the confirm, `fieldType: CURRENCY` without a non-null `currency` and `OPTIONS_NUMERIC` without a non-null `numericOptions`, naming the key and the spec rule. `--data` is the way to supply them (help already says non-text options go through `--data`)
- B2-04: `src/cli/access.rs` `--user` is `num_args = 3` (`IDENTITY_ID USERNAME EMAIL`) and `--role` is `num_args = 2` (`IDENTITY_ID ROLE`), both `ArgAction::Append`, so each argv word is one value and is never split. They are `Vec<String>` in clap; `review_users` / `role_grants` group the flat values into `ReviewUser` / `RoleGrant` at dispatch (`src/resources/access/app.rs`), then `build_users_body` is unchanged (duplicate identity, unknown-identity role and repeated role checks still run before the confirm). The colon-joined parsers `review_user` / `role_grant` are gone. Breaking, per the doc
- B2-05: `src/resources/identity.rs` `example` drops `reason` from the spec-merged skeleton, leaving a valid `linkUser` request. `check_merged` applies the flag rules (`userId` only with `linkUser` and required by it, `reason` only with `markServiceAccount` and required by it) to the merged body, so a body from `--data` meets the rules the flags do, before the confirm
- Appendix C rows owned by Phase 6: `--client-type` on both identity lists takes `THOROPASS`. The embedded spec already carries it; the parser is spec-backed, so `src/resources/identity/tests.rs` `client_type_takes_the_live_spec_addition` pins it. `--client-type`'s parser became `ClientTypeParser` (`src/cli/identity.rs`), a `TypedValueParser` like `EventTypeParser`, because conformance test 6 reads the flag's possible values and the old function parser offered none. `client_type(raw)` stays as its core
- Conformance fallout of widening to every row, closed by construction: `custom-field create --clear-description` (the spec marks `description` nullable; conformance test 8); rename row `GET /custom-field-definitions` `isHidden` -> `--hidden` (conformance test 1); the command-table row for `app users set` now passes `--user a jane jane@acme.com`
- Appendix B: `tests/appendix_b/b2.rs` holds `b2_02`..`b2_05`; with `b2_01` in the parent file, `cargo test --test appendix_b b2_` runs 5. Bite checks, each run once with the fix reverted by a one-line mutation, each failed and passed restored: `b2_02` (`expand[]` not pushed), `b2_03` (conditional rule disabled), `b2_04` (identity id cut at the first `:`), `b2_05` twice (`check_merged` not called; `reason` left in the example)
- Wire test for the criterion: `tests/access.rs` `an_identity_id_with_colons_is_sent_whole` sends `access-review app users set 1 --user arn:aws:iam::1:user/a a a@b.c --role <arn> org:admin` and asserts `identityId` is the whole ARN and the role is whole
- README: `app users set` shows the three-value `--user` and two-value `--role` form and says values are taken whole; `workspace list --expand` example

### Deviations
- B2-05's fix is two parts, not one: the example loses `reason`, and the `--data` path gets the flag rules. The row names only the example; but the `--data` path sent any combination unchecked, and the doc's rule that validation runs on the merged body asks for it
- B2-04 test changes: `tests/access.rs`, `tests/enums.rs`, `src/resources/access/app/tests.rs` argv moved to the new form; `user_flag_parses_exactly_three_parts` and `user_flag_rejects_a_missing_empty_or_fourth_part` became `user_values_are_taken_whole_and_grouped_by_three` and `user_values_reject_a_short_group_or_an_empty_value`, `role_flag_takes_everything_after_the_first_colon_literally` became `role_values_are_taken_whole_and_grouped_by_two`
- Multiple users in one `--user` occurrence (`--user a b c d e f`) no longer parses: `--user` is repeated per user, the `ticket create --field` pattern the doc names

### Tradeoffs
- `Vec<String>` flattened and grouped at dispatch vs a typed `Vec<ReviewUser>`: clap's value parser sees one word at a time, so it cannot build a three-part struct; the ticket `--field` precedent keeps strings and groups later
- Dropping `reason` from the example vs choosing `markServiceAccount` as the sample action: `linkUser` is the first action and the spec's `userId` example is the one already present, so dropping the single stray key is the smaller change
- `--client-type` as a parser type vs a spec-derived `ValueEnum`: the enum is hundreds of values that grow each release; same reasoning as `event list --type`

### Open questions
- None.

## Phase 7: SafeBase shakedown leftovers

### Design decisions
- Item 3: `src/output/table.rs` gains `Table::SafebaseAccount` (renderer `render_account` in `src/output/table/safebase.rs`: `ID NAME DOMAINS`); `account get` uses it, `account list` keeps `SafebaseAccounts`. A named table, not a sniff, per the module's rule for SafeBase rows
- Item 5: `render_table` (`src/output/table.rs`) never shrinks an id column, found by header: `ID` or a header ending `_ID` (`is_id_header`). The widest other column shrinks first. This applies to every table, Drata and SafeBase, as the shakedown says the mechanism is shared
- Item 6: `Backend::example_path` (`src/backend.rs`) gives the hint path per backend (`/vendors/{id}` for Drata, `/document/{id}` for SafeBase, present in the embedded SafeBase spec); `src/raw.rs` `example_skeleton` uses it
- Item 7: `src/resources/safebase/member.rs` `member list` reads with `client.try_get`; a 404 yields an empty row set, which prints `{"data":[]}` and exits 0. Any other status still fails, and a 2xx without a `result` array is still an error
- Inverted `tests/safebase_reads.rs` `account_get_reads_one_account`: it asserted `false` (the always-blank NDA column's value); it now asserts the table has no `MEMBERS`, `NDA` or `LAST SEEN` column
- Bite checks, each fix reverted by one-line mutation, each failed and passed restored: item 3 (`account get` back on `SafebaseAccounts`) fails `account_get_reads_one_account`; item 5 (protection disabled) fails `a_73_char_kb_id_at_width_80_prints_in_full` and `id_columns_never_shrink_and_other_columns_shrink_first`; item 6 (hint hardcoded to `/vendors/{id}`) fails `example_skeleton_unknown_op_hint_names_a_path_of_that_backend`; item 7 (`get` instead of `try_get`) fails `member_list_answered_404_is_an_empty_list`

### Deviations
- "An id that still does not fit wraps whole" is implemented as: the id column keeps its full width and the line runs past `width`, so the terminal wraps it with the id uncut; no custom multi-line row layout. At width 80 a 73-char KB id leaves the other columns at one char (`…`), the id printed whole
- Item 7 applies to any `member list` lookup answered 404 (email or `--sfdc-account-id`), not only `--email`, since the same 404 means the same thing

### Tradeoffs
- Id columns found by header name vs a per-renderer flag: one place, covers all tables, at the cost that a column whose header is not `ID`/`*_ID` (SafeBase members' `ACCOUNT`) is not protected
- Wrap-by-overflow vs a stacked row layout: the overflow is the smallest change that never cuts an id; a stacked layout is a new output format nobody asked for

### Open questions
- None.

## Phase 7 follow-up: id columns by what they hold, process-level exit code

### Design decisions
- Id columns are now protected by header name and every column that holds an id has such a header. I scanned each `render_table` call for extractors reading a `*Id` key under a non-`_ID` header and renamed those headers: `ACCOUNT` -> `ACCOUNT_ID` (SafeBase members), `CONNECTION` -> `CONNECTION_ID`, `TARGET` -> `TARGET_ID`, `ASSESSMENT` -> `ASSESSMENT_ID`, `WORKSPACE` -> `WORKSPACE_ID`, `REQUEST` -> `REQUEST_ID`. Rename chosen over per-table marking: no new parameter on about sixty renderers, and the header says what the column holds. No existing test pinned the old headers
- `tests/safebase_binary.rs` runs the built binary (`CARGO_BIN_EXE_drata`) against wiremock: `safebase member list --email nobody@example.com`, 404 answered, asserts exit code 0 and stdout parsing to `{"data": []}`. Observed stdout is the pretty form `{` / `"data": []` / `}`
- Bite checks: header back to `ACCOUNT` fails `the_member_account_id_column_is_never_truncated`; `get` instead of `try_get` fails the binary test

### Deviations
- The binary had no way to point at a mock server, so `DrataClient::new` (`src/client.rs`) reads `DRATA_TEST_BASE_URL` under `#[cfg(debug_assertions)]` only. A release build compiles it out, so no installed binary can be told to send a key elsewhere. This is a production-code seam added for the test

### Tradeoffs
- A debug-only env override vs a public `--base-url` flag/config key: the flag would let a release binary send a credential to any host; the debug gate keeps the release attack surface unchanged
- Pretty JSON compared as parsed values vs raw string: the output format is a TTY/pipe decision, not part of this criterion

### Open questions
- Should the debug-only `DRATA_TEST_BASE_URL` seam be documented anywhere (README), or stay test-internal?

## Orchestrator decisions after Phase 7

### Design decisions
- Phase 7 open question (`DRATA_TEST_BASE_URL`, debug-only base-URL override in `DrataClient::new`): stays out of the README, because it is a test seam, not a user feature. Its `#[cfg(debug_assertions)]` gate is the safety property: a release build cannot send the key to another host. The doc comment at the definition names that reason.
- Phase 7 landed as two commits (3890675 + 195aa10): the second closes two gaps the orchestrator found at report review (the `ACCOUNT` id column, exit 0 at the process level). Kept as two commits rather than rewriting history.

### Deviations
- Table headers renamed to `*_ID` (`ACCOUNT_ID`, `CONNECTION_ID`, `TARGET_ID`, `ASSESSMENT_ID`, `WORKSPACE_ID`, `REQUEST_ID`): a `--output table` change only. JSON output is unchanged, so it is not on the breaking-changes list.

### Tradeoffs
- None.

### Open questions
- None.

## Phase 8: User assigned policies

### Design decisions
- Child module per the vertical: `src/resources/user/policy.rs` (`list_path`, `acknowledge_paths`, `acknowledge_body`, `preamble`, `confirm_target`, `handle`), clap types `AssignedPolicyAction` and `UserPolicyExpand` (spec `UserPoliciesExpandEnum`) in `src/cli/user.rs`, reached as `UserAction::AssignedPolicy`. `user::handle` now takes the `ConfirmFn`; `src/lib.rs` passes it and gains the `Commands::User` `--example` arm. The `user.rs` doc comment and the `user` command's about no longer say read-only
- `<USER>`: `policy.rs` `check_user` accepts a positive integer or `email:` plus a non-empty address, else `PathIdFormError` (exit 2) before any request, on both `list` and `acknowledge`. A `%` in the address is refused like `connection.rs` `check_connection_id` does (a pre-encoded value would be encoded twice). `path::build` encodes it as one segment
- Acknowledge order: build every path first (one bad `<POLICY_ID>` or `<USER>` sends nothing, exit 2), `require_writes` on each path, merge and require `acceptedAt`, stderr preamble `acknowledging policies <ids> on behalf of user <USER>, acceptedAt <value>` (printed whatever `--yes` says, since the handler never sees it), one `confirm("POST", "<first path> (first of N policies)")`, then the POSTs
- Per-item results: `src/resources/bulk.rs` gains `post_each` (one POST per item, in order, never stops on a failure), `item_row` and rule `EACH` (rows under `data`, failed by the existing `error_failed`). A success row is `{"policyId", "result", "error": null}`; a failure row carries `status` (when the server answered) and `error`, the formatted message, which holds the server's `message` (the 409 case). Output is one `{"data": [...]}` document after the last POST; exit 1 with `N of M items failed` if any row failed
- `list` reuses `print_list_as` with `ListArgs` (`--sort createdAt|updatedAt`, `--sort-dir`, `--count`) and `--all`; the fail-closed drain covers the page checks `acks.py` hand-rolls
- `--example` prints `spec::example_for_operation` for the acknowledge op: `{"acceptedAt": "2023-01-01T00:00:00.000Z", "details": "Accepted in Confluence via plugin"}`
- Help: about "Acknowledge policies on behalf of a user (irreversible)"; `after_help` (shown on `-h` and `--help`) says it is irreversible with no un-acknowledge op, acts for any user the key reaches, describes preamble/confirm and per-item exit, and says to read back with `list` after a lost response
- Command-table rows: all user rows moved to `tests/commands/user.rs` (`USER_ROWS`, chained in `table.rs` `rows()`), plus the two new rows. `CURATED_FLOOR` raised to 237
- Conformance harness: `tests/conformance/spec.rs` `string_prefix` also reads the param's own description `of the form '<prefix>value'` (the spec's `userId` wording), so test 5 sends `email:s0/a?b#c` at `{userId}` and a strict `<USER>` check passes it. Spec-derived, not an exemption: every `/users/{userId}` row now gets the `email:` form
- Tests: `tests/user.rs` `acknowledge_body_is_accepted_at_and_details` (exact bytes with and without `--details`), `acknowledge_batch_continues_and_exits_1` (built binary through `DRATA_TEST_BASE_URL`: ids `9 10`, 9 answered 409, both POSTs in order, both rows printed, server message in row 9, preamble on stderr under `--yes`, exit code 1), plus one confirm per batch, refusal sends nothing, bad `<USER>` exits 2 with no request or confirm, list prints `{"data": [...]}` with no `pagination`, a page with no `pagination` fails. Unit tests in `src/resources/user/policy/tests.rs` and `src/resources/bulk/tests.rs`
- Bite checks: `post_each` stopping after the first failure fails `acknowledge_batch_continues_and_exits_1`; dropping `details` from the body fails `acknowledge_body_is_accepted_at_and_details`

### Deviations
- `acknowledge` also takes `--data` (not in the API Design synopsis): the Architecture rule puts `--data` on every JSON-body command and `every_json_body_op_accepts_data` enforces it. `--accepted-at` is therefore `Option` in clap and required on the merged body, the Phase 2 pattern. Flags-only, the body is exactly `{"acceptedAt"}` plus `"details"` when given
- `<USER>` and `<POLICY_ID>` are optional in clap (`required_unless_present = "example"`) so `acknowledge --example` parses alone, as `examples_are_valid` needs
- `--yes` is the existing global flag, not a new per-command flag: same spelling, same effect

### Tradeoffs
- One `{"data": [...]}` document after the batch vs one row printed per POST as it lands: one JSON document parses with `jq` and matches every other per-item op; the cost is that a killed process prints nothing, which the help's "read back with `list`" covers
- `email:` checked for non-empty and no `%` only, vs a full address check: whether the address is a valid email is the server's rule (the doc's non-goal on client copies of server rules)
- `require_writes` on every path vs the first: same method and backend, so one would do; checking each costs nothing and holds if the guard ever reads the path

### Open questions
- None.

## Phase 9: Document sub-resources

### Design decisions
- One shared handler module, `src/resources/document.rs` (`user`, `device`, `vendor`, `risk`, plus `check_source`, `user_list_path`, `user_example_if_requested`), and one clap file, `src/cli/document.rs` (`UserDocumentAction`, `DeviceDocumentAction`, `VendorDocumentAction`, `RiskDocumentAction`, `DocumentExpand`, `UserDocumentType`, `UserDocumentListType`). The four parents share one shape, so one module avoids four near-identical child files. Each parent's enum gains `Document { action }`, dispatched from its own `handle`; `user::example_if_requested` gains the upload arm
- `user document upload`: `--file` (multipart, fields `type` and `completionDate`) conflicts with `--file-key` and `--data` through clap, so `--file` with `--file-key` exits 2 naming both flags. The JSON path merges `--data` with `--type | --file-key | --completion-date`, requires `type`, and `check_source` requires exactly one of `base64File | fileKey` on the merged body before the confirm (the spec calls them mutually exclusive). `--type` is `required_unless_present_any = ["data", "example"]`, so it is required on the merged body
- Two user-document type enums, because the spec has two: the upload body's `type` has 5 values (`UserDocumentType`), the list's `type` filter has 10 (`UserDocumentListType`)
- `device document list` is one request, printed whole as `{"documents": [...]}`: the op has no `cursor`, `size` or sort params and no `pagination`, so `print_list_as` would fail closed on it. It takes `--type` and `--expand`. The three cursor lists (`user`, `vendor`, `risk`) use `ListArgs`, `--all` and the 500 page size from `CURSOR_SIZE_MAX`
- Removes: `require_writes` -> `confirm` -> DELETE, prints the result (`null` for an empty 2xx body, any status). Every path goes through `path::build`
- `upload --example` prints the spec example with `base64File` dropped, so fed back through `--data` it passes `check_source` (the evidence `create --example` precedent)
- Rows: user rows in `tests/commands/user.rs`, vendor in `tests/commands/vendor.rs`, device and risk at the head of `NON_VENDOR_ROWS` in `tests/commands/table.rs`. `CURATED_FLOOR` is 249; observed `curated coverage: 249/345 operations (72.2%); raw covers all 345`
- Tests: `tests/document.rs` runs the built binary through `DRATA_TEST_BASE_URL`: `device document remove 1 2 --yes` answered 200 with an empty body exits 0; `--file` with `--file-key` exits 2 and stderr names both flags, no request; `--file-key` upload sends exactly `{"type","fileKey","completionDate"}`; no source sends nothing; `--file` sends multipart with `type`; read-only key sends nothing; device list prints the unpaged response whole with `type=ANTIVIRUS_EVIDENCE`. Unit tests in `src/resources/document/tests.rs`

### Deviations
- Children live in `src/resources/document.rs`, not `src/resources/<noun>/document.rs` per parent: same effect, one file instead of four copies
- `user document upload` also takes `--completion-date` and `--data` (not in the API Design synopsis): the spec body has `completionDate`, and the Architecture rule puts `--data` on every JSON-body command (conformance test 2)
- `device document list` offers no sort flags: the op declares no `sort`, `sortDir` or `includeTotalCount`

### Tradeoffs
- `--file` conflicting with `--data` vs letting `--data` ride a multipart: a multipart body cannot carry `base64File`, so the combination could only be a mistake; the `device upload` precedent does the same
- One `DocumentExpand` enum for user, device and vendor vs one per parent: the three spec enums each hold only `downloadUrl`; split one if it grows

### Open questions
- None.

## Phase 10: Policies

### Design decisions
- One child module, `src/resources/policy/approval.rs`, holds all three groups (`run_action`, `approval_configuration`, `owner`, the pure body builders `build_run_action`, `build_tier`, `build_owner`, and `example_if_requested`). All three are small policy sub-ops; clap types are in `src/cli/policy.rs` (`PolicyActionKind` for spec `PolicyApprovalAction`, `ConsensusRule`, `ReviewGroupArgs`, `PolicyApprovalConfigurationAction`, `PolicyOwnerAction`), reached as `PolicyAction::RunAction | ApprovalConfiguration | Owner`
- `run-action` sits beside the GET `actions`; `--action` takes the 7 spec values, PascalCase, case-insensitive. The merged body requires `action`, `reason` with RequestChanges and `overrideReason` with OverrideApprove (the spec's "required when"). The body is exactly the flags given: `RequestChanges --reason r` sends `{"action":"RequestChanges","reason":"r"}`
- Irreversible labeling: the command about reads "Publish, Approve and OverrideApprove cannot be undone", and `after_help` (`RUN_ACTION_HELP`) repeats it
- `approval-configuration add | update` share `ReviewGroupArgs` (`--name`, `--user-id` space-separated, `--consensus-rule`, `--timeline`, `--data`, `--example`); all four spec-required fields are checked on the merged body, and `timeline` below 1 is refused (the spec's `minimum`). The 422 needs no special code: the client's `format_api_error` already prints the server's `message`, proven by wiremock tests for add and update
- `owner set <POLICY_ID> <USER_ID>` sends `PUT /policies/{id}/owner` `{"userId":N}`; `<USER_ID>` is optional in clap only so `--data` or `--example` can stand in
- Every write runs `require_writes` before its body is built, then the confirm, then sends (one `write` helper). `--example` exists on run-action, add, update and owner set; the run-action skeleton drops `reason` and `overrideReason`, each of which belongs to one action only
- Rows added to `tests/commands/table.rs` for all 6 ops; `CURATED_FLOOR` is 255
- Tests: `tests/policy.rs` (exact run-action body, owner PUT, tier body, 422 message on add and update, missing field sends nothing, remove DELETE), unit tests in `src/resources/policy/approval/tests.rs`

### Deviations
- `--data` and `--example` on `run-action`, `add`, `update` and `owner set` are not in the API Design synopsis: the Architecture rule puts `--data` on every JSON-body command, and `--example` follows the Phase 8 and 9 pattern
- The removal of `policy update --owner-id` was already done in Phase 3; nothing to remove here

### Tradeoffs
- `reason` with an action other than RequestChanges is sent, not refused: the spec says only "required when", so a client-side refusal would be an invented server rule. The cost is a reason the server may ignore
- One `approval.rs` for three groups vs three files: same effect, each is under 60 lines of logic

### Open questions
- None.

## Phase 12: Tasks and framework requirements

### Design decisions
- Tasks: clap types in `src/cli/task.rs` (`TaskAction`, `TaskSort`, `UpcomingTaskSort`, `TaskStatus`, `TaskType`, `TaskExpand`, `TaskActionKind`), handler `src/resources/task.rs`, reached as `Commands::Task` with a `--example` arm in `src/lib.rs`. Pure body builders `build_create`, `build_update`, `build_action`; one `write` helper does `require_writes` -> confirm -> send. Lists use `print_list_as` with `--all`; `list` and `upcoming` each take their own spec sort enum through `ListArgs<S>` (`dueDate` is task-only on `list`, the only value on `upcoming`)
- Framework requirements: the `Requirement` variant moved to a child module, `src/resources/framework/requirement.rs` (`controls`, `list`, `create`, `update`, `update-legacy`), with `RequirementBodyArgs` and four new `FrameworkRequirementAction` variants in `src/cli/framework.rs`. `framework requirements <ws> <fw>` is untouched
- `task create`: `dueDate` is required; `title` is required unless `configurationId` is given (the spec's "required unless"). Both are `UsageError` (exit 2, nothing sent). `task update` refuses an empty body. `--clear-description` and `--clear-assignee-id` send `null` and conflict with their setters; `--policy-id` and `--risk-id` take zero values on update to send `[]` (the spec: replaces every link, `[]` clears)
- `framework requirement create`: flags build one item, `{"data": [{code, name, ...}]}`; the item flags conflict with `--data`, which is taken whole (the doc's top-level-array rule applied to a wrapped array). Every item must carry `code` and `name` and `data` must be non-empty, else `UsageError`
- `framework requirement update-legacy` takes the body from `--data` only (its sole property is `customFields`) and requires `customFields`. `update` also takes `customFields` through `--data`, like `policy` and `control` custom fields
- `framework requirement list` carries `--framework-tag` over the existing `FrameworkTag` enum, so `ISO270172026` is accepted; sent as repeated `frameworkTag=`
- Rows for all ten ops in `tests/commands/task.rs` (`TASK_ROWS`, chained in `table.rs`); `CURATED_FLOOR` is 277, observed `curated coverage: 277/345 operations (80.3%); raw covers all 345`
- Flag renames in `tests/conformance/renames.rs`: `controlIds | policyIds | riskIds` -> `--control-id | --policy-id | --risk-id` on task create and update; `controlIds` -> `--control-id` on requirement update
- Tests: `tests/task.rs` (built binary: exact task create body, missing `--due-date` exits 2 with no request, clear flags send null, run-action body, read-only key sends nothing, upcoming filters, `frameworkTag=ISO270172026`, update and update-legacy each hit their own path with their own body, requirement create body and missing-name exit 2); unit tests in `src/resources/task/tests.rs` and `src/resources/framework/requirement/tests.rs`

### Deviations
- `framework requirement list` help also ends "(superseded by `framework requirements`)", not only `update-legacy`: the spec marks `GET /workspaces/{w}/framework-requirements` `...Legacy` with "Use ... instead", and `help_labels_match_spec` fails without the label
- `--data` and `--example` on every body verb are not in the API Design synopsis: the Architecture rule puts `--data` on every JSON-body command; `--example` follows Phases 8-11
- `tests/appendix_b.rs` `b3_02` expects 20 list rows in its tags, was 19: `framework requirement list` is a new `Frameworks` list. It passes the sort and `--count` checks; only the expected count moved
- `src/resources/framework/tests.rs` lost `requirement_controls_path_nests_framework_and_requirement`; the test moved to `requirement/tests.rs` as `controls_path_nests_framework_and_requirement`, since the helper moved with `controls`

### Tradeoffs
- One flag-built item vs repeated item flags for `create`: the common case is one requirement; several go through `--data`. Repeated groups of flags would need an ad hoc syntax
- Title-required-unless-configurationId checked client-side vs left to the server: it is spec-stated and cheap, and matches the Phase 11 `rationale` precedent
- `update-legacy` requires `customFields` vs sending any body: the body's only property is `customFields`, so a body without it is always a mistake

### Open questions
- None.

## Phase 13: Audits and audit requests

### Design decisions
- Audits: `create`, `personnel` and `request-owners` sit in `src/resources/audit.rs` (`build_create`, `personnel_path`, `request_owners_path`, shared `skeleton`). The other nine request ops are a child module, `src/resources/audit/request.rs` (`list_path`, `get_path`, `controls_path`, `evidence_path`, `ids_checked`, `build_controls_body`, `build_evaluate_body`, `build_decide_body`, `write`). `AuditAction::Request` dispatches every `AuditRequestAction` to `request::handle`, which hands `DcfSuggestion` to `dcf.rs` unchanged, so `audit request dcf-suggestion ...` keeps working (its rows and `tests/audit.rs` pass untouched)
- clap types in `src/cli/audit.rs`: `AuditFrameworkType` (the 50 values of spec `AuditorFrameworkTypeEnum`, each named by `#[value(name)]`, the `FrameworkTag` pattern), `AuditType`, `AuditPersonnelType`, `AuditPersonnelExpand`, `AuditRequestStatus` (spec `CustomerRequestStatus`), `AuditRequestListExpand` and `AuditRequestExpand` (both carry `evidenceAnalysisSummary`, Appendix C), `AuditRequestEvidenceType`, `AuditRequestEvidenceExpand`, `EvidenceAnalysisDecision`, and `ExampleAuditRequestRef` (ids optional so `--example` stands alone)
- Page size: `src/resources/list.rs` gains `print_sorted_paged(.., page_size)`; `drain` takes the size and `print_list_as` / `print_sorted_as` pass `CURSOR_SIZE_MAX`. `audit request controls` passes `request::CONTROLS_PAGE_SIZE` (50, its spec `size` maximum). The other four new lists page at 500. None of the five ops declares `includeTotalCount`, so they take `SortArgs` (no `--count`); `evidence` takes `SortArgs<CreatedAtSort>` (its sort enum is `createdAt` only)
- `evaluate-evidence`: `bulk::post` with a new rule `bulk::EVALUATE_STATUS` (rows under `data`, `FAILED` or a missing `status` fails, `SKIPPED` does not). `generate_failed` was renamed `start_status_failed`, since it now judges two ops' rows; `GENERATE_STATUS` uses it unchanged
- `audit create` irreversible: about "Create an audit in a workspace; it cannot be undone (no delete op)", `after_help` `AUDIT_CREATE_HELP` (no delete op, a retry without a connection creates another audit, the connection/engagement pairing, CUSTOM needs `--custom-framework-id`, `config` through `--data`), and the confirm prompt says "creates an audit; there is no delete"
- Spec rules checked on the merged body before the confirm, each a `UsageError` (exit 2, nothing sent): create requires `frameworkType | startDate | endDate`, `customFrameworkId` when `frameworkType` is `CUSTOM`, and `connectionId` / `externalEngagementId` each require the other; map/unmap take 1 to 100 unique `controlIds`; evaluate takes 1 to 5 unique `requestIds`; decide requires `action`
- Flags: `audit personnel --type` (required; spec `auditPersonnelType`), `request-owners --exclude-user-id`, `request list --user-id`, `--control-id` on map/unmap, `--request-id` on evaluate: rows in `tests/conformance/renames.rs`. Nullable body fields with flags have `--clear-*`: `--clear-audit-type | --clear-custom-framework-id | --clear-connection-id | --clear-external-engagement-id` on create, `--clear-reason` on decide
- Rows: every audit row (the old seven plus the twelve new) moved to `tests/commands/audit.rs` (`AUDIT_ROWS`, chained in `table.rs`), which leaves `table.rs` at 1278 lines. `CURATED_FLOOR` is 289; observed `curated coverage: 289/345 operations (83.8%); raw covers all 345`
- Tests: `tests/audit_request.rs` runs the built binary through `DRATA_TEST_BASE_URL`: `audit request controls 1 2 3` sends `size=50` on both pages of a two-page drain; evaluate-evidence answered 202 with a `FAILED` and a `SKIPPED` row prints both rows exactly and exits 1 (`1 of 2 items failed` on stderr); `SKIPPED` only exits 0; 6 request ids exit 2 with no request; unmap sends DELETE with `{"controlIds":[4,5]}`; map with a read-only key sends nothing; list and get send `expand[]=evidenceAnalysisSummary`; create sends the exact body and CUSTOM without an id exits 2 with nothing sent; `create --help` says it cannot be undone; `personnel` without `--type` exits 2. Unit tests in `src/resources/audit/tests.rs` and `src/resources/audit/request/tests.rs`
- Bite checks, each run once and restored: `CONTROLS_PAGE_SIZE` set to 500 fails `request_controls_pages_at_50` and conformance `list_page_size_within_spec` (`size=500, spec maximum 50`); evaluate-evidence printing the response without the bulk rule fails `evaluate_evidence_with_a_failed_and_a_skipped_row_prints_both_and_exits_1`
- README: the Audits section shows `create`, `personnel`, `request-owners` and an Audit requests block; the "Audit Requests" line left the raw-only list

### Deviations
- `--data` and `--example` on create, map-controls, unmap-controls, evaluate-evidence and decide-evidence-analysis are not in the API Design table: the Architecture rule puts `--data` on every JSON-body command; `--example` follows Phases 8-12
- `--clear-*` flags on `audit create` and `decide-evidence-analysis`: the Overview rule (nullable body field with a flag) applied to a create and an action, the Phase 6 `custom-field create --clear-description` precedent
- `tests/appendix_b.rs` `b3_02` expects 25 list rows in its tags, was 20: the five new lists (`personnel`, `request-owners`, `request list`, `controls`, `evidence`) are in the Audits and Audit Requests tags. They pass its sort checks; only the count moved
- `src/cli.rs` `Commands::Audit` about now names the new verbs; it said "list and inspect", which stopped being true

### Tradeoffs
- `print_sorted_paged` beside `print_sorted_as` vs a `page_size` field on `Output`: `Output` is built literally at many call sites; a separate function leaves them untouched and puts the size where the op is known
- `audit personnel --type` vs the kebab default `--audit-personnel-type`: the noun is already in the command; one rename row records it
- `decide-evidence-analysis --action` required although the spec enum has one value: the verb overrides a verdict, so the decision is spelled out rather than implied

### Open questions
- None.

## Phase 14: Risk notes, library, categories, reports, settings

### Design decisions
- `risk` children are modules of `src/resources/risk.rs`: `note.rs` (`build_body`, `list_path`, `get_path`, `handle`), `library.rs` (`build_copy`, `list_path`, `handle`) and `category.rs` (`build_create`, `build_remove_many`, `list_path`, `handle`, `settings`). `risk.rs` keeps the register-level ops (`stats`, `posture`, `report`, `remove-many`, `build_remove_many`) and a shared `write` (`require_writes` -> confirm -> send; empty 2xx prints `null`), the control-note pattern
- clap types in `src/cli/risk.rs`: `RiskNoteAction`, `RiskLibraryAction`, `RiskCategoryAction`, `RiskSettingsAction`, `RiskLibraryExpand`, `RiskLibraryCopyType`, `RiskLibraryGroup`, `RiskNoteExpand`, `RiskClassification`, `RiskScoreType`, `RiskPostureMonths`, `RiskCategorySource`. New top-level `Commands::RiskCategory` and `Commands::RiskSettings`, with the `--example` arm for `risk-category` in `src/lib.rs`
- `risk library copy`: `build_copy` checks the merged body before the confirm, every miss a `UsageError` (exit 2, nothing sent): `bulkActionType` (COPY_BY_IDS or COPY_BY_GROUPS), `registerId`, and the list the type selects (`riskIds` for IDS, `riskGroups` for GROUPS) non-empty. Missing `--register-id` exits 2 and the message names `--register-id` (clap names it when no `--data` is given, `build_copy` when `--data` lacks it)
- `risk remove-many` and `risk-category remove-many` are one atomic POST (204, empty body prints `null`, exit 0), 1 to 300 ids, over that is exit 2 before any request. `riskIds` digits are sent as numbers and anything else (`RISK-003`) as a string, since the spec's item type is `oneOf integer | string`. Both helps and the library copy help carry an "Irreversible" paragraph
- `risk posture --months` is a `ValueEnum` whose possible values are `2 3 6 9 12` (`#[value(name = "2")]` and so on), so conformance test 6 compares it with the spec's numeric enum
- `risk report` is a plain GET printed whole: the response is `application/json` (`signedUrl`, `fileBuffer`, `fileName`), so there is nothing to download
- Renames in `tests/conformance/renames.rs`: `riskIds -> --risk-id` (remove-many and copy), `riskGroups -> --risk-group`, `ids -> --id` (category remove-many), `classifications[] -> --classification`
- Rows: the 16 new rows are in `tests/commands/risk.rs` (`RISK_ROWS`, chained in `table.rs`); the older risk rows stay in `table.rs`, which is 1285 lines. `CURATED_FLOOR` is 305; observed `curated coverage: 305/345 operations (88.4%); raw covers all 345`
- Tests: `tests/risk.rs` runs the built binary through `DRATA_TEST_BASE_URL` (copy without `--register-id`, with and without `--data`, exits 2, names it, zero requests; copy by ids without ids; exact copy body for COPY_BY_GROUPS; remove-many 204 exit 0 with the exact body, over 300 exit 2, read-only key sends nothing; category remove-many; note create and update bodies; a `a/b` risk id encoded as one segment; posture query; report printed whole; stats and settings). Unit tests in `src/resources/risk/tests.rs`
- README Risks block lists the new commands

### Deviations
- `--data` and `--example` on `risk remove-many`, `risk library copy`, `risk note create | update`, `risk-category create | remove-many` are not in the API Design table: the Architecture rule puts `--data` on every JSON-body command, and `--example` follows Phases 8-13
- `risk library copy` defaults the list the type does not select to `[]`: the spec lists all four fields as required, and sending `riskGroups: []` with COPY_BY_IDS keeps the body spec-valid without making the user type an empty flag. A `--data` body that gives the other list keeps it
- `tests/appendix_b.rs` `b3_02` expects 26 list rows in its tags, was 25: `risk-category list` is a `Risks`-tag list. It passes the sort and `--count` checks; only the count moved
- The Risk Notes `list` takes no `riskId`-filter flags, and `risk library list --risk-id` is the spec's `riskId` string filter, not a path id (the path has only the register)

### Tradeoffs
- New rows in `tests/commands/risk.rs` only vs moving every risk row: `table.rs` is under the cap, so the old rows stay and the diff stays small
- `--risk-id` as `Vec<String>` on `remove-many` vs `Vec<u64>`: the spec accepts a risk code, and the existing `risk get | remove` take codes too
- `risk-category` and `risk-settings` as top-level commands (the doc's synopsis) vs `risk category`: follows the doc

### Open questions
- None. The criterion argv `risk remove-many 1 --risk-id 2 3 --yes` has no `--allow-writes`; the test passes it, since the key in the test environment is read-only and `require_writes` refuses without it.

## Phase 15: Vendor types, stats, criteria, inherent risk, review suggestions

### Design decisions
- New clap types in `src/cli/vendor/types.rs` (`VendorTypeAction`, `VendorStatsExpand`, the 10 values of spec `VendorStatsExpandEnum`) and `src/cli/vendor/inherent.rs` (`VendorInherentRiskAction, `ObservationSuggestionAction`, `ResidualRiskArgs`, `ResidualRiskAction`). `vendor-criteria` is the existing noun: `VendorCriteriaAction` in `src/cli/vendor/reference.rs` gained `Create | Get | Update | Remove` beside `List`, and `reference::criteria` now takes the `ConfirmFn` (`src/lib.rs` dispatch and a new `criteria_example_if_requested` arm). New top-level `Commands::VendorType`; `vendor stats` and `vendor inherent-risk` are `VendorAction` variants
- Resources: `src/resources/vendor/types.rs` (`build_body`, `stats_path`, `stats`, `handle`), `src/resources/vendor/inherent.rs` (`build_set`, `build_classify`, `handle`), criteria builders in `reference.rs` (`build_criterion_create`, `build_criterion_update`, shared `criterion_flags`), and `src/resources/vendor/write.rs` (`send`: `require_writes` -> `confirm` -> request -> print; empty 2xx prints `null`; plus `example_skeleton`), the same shape as the risk `write`
- The three review verbs go through the agent `plan`/`Call` machinery in `src/resources/vendor/security/agent.rs`: `observation-suggestion list` is `Call::Get`, `create` is `action_post` (body `{}` unless `--data`), `residual-risk set` is a new `Call::Put` (`handle` sends it with `client.put`). `build_residual_risk_body` requires `residualRiskLevelId` before the confirm
- `residual-risk` keeps its read form (`residual-risk <vendor> <review>`) and gains `set` as a subcommand. `ResidualRiskArgs` carries `subcommand_negates_reqs` and `subcommand_precedence_over_arg`, with the two ids as `Option` positionals marked `required = true`: a flattened `ReviewIds` (or an `Option` of it) fails clap's derive extraction when `set` is used, since the parent then holds no ids. `plan` bails when neither ids nor `set` was given
- Criteria `create` requires `name`, `description` and `vendorRiskLevelIds` (the spec's required set) before the confirm; `update` requires at least one field (`data::require_any`). `--clear-severity` sends `severity: null` and conflicts with `--severity` (`nullable_fields_can_be_cleared` passes). `--draft` is `isDraft` (the existing `every("isDraft", "draft")` rename). Renames added in `tests/conformance/renames.rs`: `vendorRiskLevelIds -> --vendor-risk-level-id` and `vendorTypeIds -> --vendor-type-id` on create and update
- `vendor stats --expand` is required (clap `required = true`; the spec marks `expand[]` required), `--include-archived` is a switch sent only when set (`includeArchived=true`)
- `vendor-type list` takes `ListArgs` (`includeTotalCount` is declared) and `--all`, page size the default 500 (spec maximum). The six beta ops (`inherent-risk set | classify | classification`, `observation-suggestion list | create`, `residual-risk set`) end `(beta)`; `help_labels_match_spec` passes
- Rows: the 15 new rows are appended to `VENDOR_ROWS` in `tests/commands/vendor.rs` (474 -> 560 lines). `CURATED_FLOOR` is 320; observed `curated coverage: 320/345 operations (92.8%); raw covers all 345`
- Tests: `tests/vendor_risk.rs` runs the built binary through `DRATA_TEST_BASE_URL` (type create body, type remove 204, an id with `/` exits 2 with nothing sent, a read-only key sends nothing, stats query with two scopes and `includeArchived`, stats without `--expand` exits 2, `--clear-severity` body, empty criterion update sends nothing, exact criterion create body, inherent-risk set 204, classify prints the 202 body, residual-risk set body and the old read form). Unit tests in `src/resources/vendor/types/tests.rs`, `inherent/tests.rs`, `reference/tests.rs` and `security/agent/tests.rs`
- README: vendor criteria, vendor-type, stats, inherent-risk, residual-risk set and observation-suggestion examples

### Deviations
- `--data` and `--example` on every body verb here are not in the doc's synopsis: the Architecture rule puts `--data` on every JSON-body command; `--example` follows Phases 8-14. `classify` and `observation-suggestion create` have `--data`; the suggestion create has no `--example` (its body schema has no properties), like the other agent action verbs
- `observation-suggestion list` is a single GET object, not a cursor list: the op has no `cursor`, `size` or sort params, so it prints the object whole and takes no `--all` or `--count`
- `vendor-criteria update` with no field is a usage error before any request, although the spec says an empty body returns 204 and changes nothing: it is always a mistake
- `tests/appendix_b.rs` counts: none changed. `vendor-type list` is a `Vendor Types`-tag list, and no `b1_07`/`b3_*` test enumerates that tag

### Tradeoffs
- `residual-risk` as one verb with an optional `set` subcommand vs renaming the read to `residual-risk get`: the rename would break the existing `residual-risk <vendor> <review>` form (README, the command table row, `tatari-skills` callers); the optional subcommand keeps it
- A shared `vendor/write.rs` vs a seventh private copy of `write`: the vendor noun now has four modules sending writes, so one copy serves them. The older private copies in `risk`, `task` and `policy` stay untouched
- Putting the three review verbs through `Call` vs ad hoc handlers: `Call` already owns `require_writes`, the confirm and the 202 body print for the sibling agent verbs

### Open questions
- None.

## Phase 16: Custom connections, HRIS identities, devices, vendor mapping

### Design decisions
- clap types: `src/cli/custom/connection.rs` (new child of `src/cli/custom.rs`) holds `CustomConnectionAction` (moved out of `custom.rs`, now `list | get | create | update | remove | hris-identity | device | resource-attribute`), `HrisIdentityAction`, `HrisIdentityItemArgs`, `CustomDeviceAction`, and the spec enums `CustomConnectionExpand` (`CustomConnectionExpandEnum`), `CustomConnectionProviderType` (`providerTypes` items) and `AgentPlatform` (`AgentPlatformEnum`). `device list --expand` reuses `DeviceExpand`. `connection vendor-mapping` is `ConnectionAction::VendorMapping` with `VendorMappingAction` in `src/cli/connection.rs`
- Resources: `src/resources/custom/connection.rs` (`item_path`, `list_path`, `get_path`, `CreateFlags`, `build_create`, `build_update`, `example_if_requested`, a private `send`: `require_writes` -> `confirm` -> request -> print, and `handle`), children `connection/hris.rs` (`check_identity_id`, `list_path`, `item_path`, `check_records`, `build_upsert`, `handle`) and `connection/device.rs` (`ListFilters`, `list_path`, `UpsertFlags`, `personnel_value`, `build_upsert`, `handle`). Vendor mapping: `src/resources/connection/mapping.rs` (`mapping_path`, `build_set`, `handle`); `connection::provider_verb` now returns `Option` and `handle` / `example_if_requested` route `VendorMapping` to it first
- Confirm wiring: `src/lib.rs` passes the `ConfirmFn` to `resources::custom::handle_connection`, which hands every verb to `custom::connection::handle`; the `Commands::CustomConnection` `--example` arm is new. Phase 17 adds its verbs to `CustomConnectionAction` and gets the confirm for free. Proven at the process level: `custom-connection remove 4 --allow-writes` without `--yes` off a TTY exits 1 with "requires confirmation" and sends nothing
- HRIS upsert: `--data` is the whole top-level array; every item flag (`--identity-id`, `--email`, `--first-name`, `--last-name`, `--job-title`, `--started-at`, `--separated-at` and their `--clear-*`) has `conflicts_with = "data"`, so clap exits 2 naming the flag. Without `--data` the flags build a one-record array. `check_records` requires an array of 1 to 1000 objects, each with a non-empty string `identityId` (spec `minItems`, `maxItems`, `required`), else `UsageError` (exit 2, nothing sent). One confirm per batch, target `<path> (N records)`. Sent through `bulk::post` with the new rule `bulk::HRIS` (`Rows::TopLevelArray`, `status_code_not_2xx`: a row fails when `statusCode` is missing or outside 200-299; `{"statusCode": 200, "data": null}`, the spec's "nothing changed", is a success)
- `<user_identity_id>`: `check_identity_id` accepts a positive integer or `identity-id:` plus a non-empty id without `%` (the spec's two forms), else `PathIdFormError` (exit 2); `path::build` encodes it as one segment, so `identity-id:emp/1` is sent as `identity-id:emp%2F1`
- `device list` hits `GET /connections/{connectionId}/devices` with `--external-id`, `--mac-address`, `--serial-number`, `--personnel-id`, `--expand`, `ListArgs` and `--all`; `upsert` and `remove` hit `/custom-connections/...`. `(beta)` ends the about of `list` and `upsert` only. `upsert --personnel-id` sends digits as a number and anything else (`email:<addr>`) as a string (the spec's `oneOf`); `personnelId`, `platformName` and `platformVersion` are required on the merged body
- `custom-connection create` requires `name` and `providerTypes` on the merged body; `update` requires at least one field. `vendor-mapping set` requires at least one of `dryRun`, `vendorMapping`, `vendorTypes` (`data::require_any`); `vendorMapping` (a JSONata object) rides `--data`
- Renames in `tests/conformance/renames.rs`: `providerTypes -> --provider-type`, `workspaceIds -> --workspace-id` (create), `dryRun -> --dry-run-mode`, `vendorTypes -> --vendor-type` (vendor-mapping PUT). `--clear-vendor-types`, `--clear-description`, `--clear-client-alias`, `--clear-mac-address` and the HRIS `--clear-*` follow the default rule
- Appendix C rows owned by Phase 16 (both vendor-mapping responses grew): `src/output/table/tests.rs` `grown_vendor_mapping_responses_print_whole` feeds every key of the GET and PUT 200 spec responses and asserts no renderer claims them, so both print whole as JSON; `tests/custom_connection.rs` `vendor_mapping_get_prints_the_grown_response_whole` checks the printed body at the process level
- Rows: the 14 new rows are `CUSTOM_ROWS` in `tests/commands/custom.rs`, chained in `table.rs` `rows()`; the `resource-attribute` row stays in `table.rs` (1287 lines). `CURATED_FLOOR` is 334; observed `curated coverage: 334/345 operations (96.8%); raw covers all 345`
- Tests: `tests/custom_connection.rs` runs the built binary through `DRATA_TEST_BASE_URL`: HRIS upsert answered 207 with one `statusCode: 400` row prints all three rows exactly and exits 1 (`1 of 3 items failed`); all rows 2xx exits 0; item flags send exactly `[{"identityId","email","separatedAt": null}]`; an item flag with `--data` exits 2 naming the flag; a non-array, empty or unidentified `--data` exits 2 with nothing sent; identity get encoding and the bare-id refusal; the confirm refusal above; create with a read-only key sends nothing; create merges flags into `--data`; device list path and filter, device upsert path and body, device remove 204 exits 0; `(beta)` on device list and upsert only; vendor-mapping get and set bodies, empty set sends nothing. Unit tests in `src/resources/custom/connection/tests.rs`, `hris/tests.rs`, `device/tests.rs`, `src/resources/connection/mapping/tests.rs`, `src/resources/bulk/tests.rs`
- Bite checks, each run once and restored: `status_code_not_2xx` weakened to `code >= 500` fails `hris_upsert_207_with_a_400_row_prints_every_row_and_exits_1`; dropping `(beta)` from `device list` fails conformance `help_labels_match_spec`; removing `--clear-mac-address` fails `nullable_fields_can_be_cleared`
- README: Custom Connections block lists the new verbs and the per-item rule; Standard Connections gains `vendor-mapping`; Procurement Connection Mappings, HRIS User Identities and Custom Connections left the raw-only list

### Deviations
- `--data` and `--example` on create, update, both upserts and `vendor-mapping set` are not in the API Design table: the Architecture rule puts `--data` on every JSON-body command; `--example` follows Phases 8-15
- `dryRun`'s flag is `--dry-run-mode <true|false>`, not the default `--dry-run`: on a write command `--dry-run` reads as "send nothing", which is a lie here. Recorded as a rename row
- `custom-connection create` requires only `name` and `providerTypes` before the confirm, not the spec's full `required` set (`name`, `providerTypes`, `schema`, `sampleData`): the op's own description says to send `schema` or `sampleData`, not both, and MDM/HRIS take neither, so the `required` list contradicts the description. The server owns that rule (the doc's non-goal on client copies of server rules). `--example` still prints both, because conformance test 7 requires every spec-required key; the `after_help` says to keep one
- The HRIS item flags cover `identityId`, `email`, `firstName`, `lastName`, `jobTitle`, `startedAt`, `separatedAt`; `managerId`, `managerName`, `secondaryEmail` and `isContractor` go through `--data` (help says so). Every nullable field with a flag has its `--clear-*`
- `tests/appendix_b.rs` `b4_28` expects 20 list rows in its tags, was 19: `custom-connection device list` is a `Devices`-tag list. It passes the sort and `--count` checks; only the count moved
- `Commands::CustomConnection` about changed from "Inspect Custom Connections" to "Manage Custom Connections, their HRIS identities and devices": it now writes

### Tradeoffs
- `custom-connection device` under `custom-connection` (the doc's naming) although `list` reads `/connections/{id}/devices`: follows the doc; the help and module doc name the path
- A private `send` in `custom/connection.rs` vs reusing `vendor/write.rs`: the vendor one logs "vendor write" and lives in the vendor module; a shared writer would mean moving Phase 15 code. Phase 17 reuses this one through the parent module
- `check_identity_id` refusing a bare non-numeric id vs letting the server answer 400: the spec names exactly two forms, and a bare `emp-001` is the likely slip (the `<USER>` check in Phase 8 is the precedent)
- Requiring at least one field on `vendor-mapping set` vs sending `{}`: the spec says `dryRun` defaults to true when not set, so an empty PUT could flip a live mapping back to dry-run; an empty set is always a mistake

### Open questions
- `custom-connection create --example` prints both `schema` and `sampleData` because the spec lists both as required, while the description says one, not both. If Drata fixes the spec, the example follows on the next refresh; until then, keep the spec-driven example (as committed) or special-case it?

## Orchestrator decisions after Phases 15-16

### Design decisions
- Phase 15 incident: the worker tried to run `target/debug/drata` with a write against the live Drata API while debugging argument parsing. The auto-mode classifier denied it, so nothing ran. From Phase 16 on, every dispatch carries a hard rule: never run `drata` against the live API; use `--help`, `--example`, or wiremock via the debug-only `DRATA_TEST_BASE_URL`.
- Phase 16 open question (`custom-connection create --example` prints both `schema` and `sampleData`): stays spec-driven. `examples_are_valid` requires every spec-required key, the doc forbids an exemption list, and the command help already says to send one of the two.

### Deviations
- None.

### Tradeoffs
- Special-casing the example vs. spec-driven: spec-driven, so the example changes when the spec does and no hand-kept carve-out can drift.

### Open questions
- None.

## Phase 17: Custom data records and sessions

### Design decisions
- clap types: `src/cli/custom/connection/record.rs` (new child of `src/cli/custom/connection.rs`) holds `CustomRecordAction` (`list | upsert | update | remove`), `CustomSessionAction` (`list | upsert | run-action`), `CustomSessionStatus` (`CustomDataSessionStatusEnum`) and `CustomSessionActionKind` (`SessionActionEnum`, `complete | cancel`). `CustomConnectionAction` gains `Record` and `Session`; the `Commands::CustomConnection` about now names records and sessions
- Resources: `src/resources/custom/connection/record.rs` (`records_path`, `record_path`, `list_path`, `check_upsert`, `build_upsert`, `build_update`, the shared `upsert`, `example`, `need`, `handle`) and `connection/session.rs` (`list_path`, `session_path`, `actions_path`, `build_action`, `preamble`, `handle`). Both route writes through Phase 16's private `send`, and the confirm arrives through the Phase 16 wiring with no change to `src/lib.rs`
- Per-item rule: `bulk::CUSTOM_DATA` (`Rows::ArrayOrSingleObject`, `custom_data_failed`). A row fails when `error` is set (not null) or `statusCode` is present and not a 2xx number. With no `statusCode` a row with an `id` is the saved record. With none of the three keys the outcome is unknown and counts as failed. A null or scalar body is the existing loud "expected per-item results" error. Both upserts share `record::upsert`: `require_writes` -> body check -> one confirm naming `<path> (N records)` -> `bulk::post`
- `bulk::rows_of_error` under `ArrayOrSingleObject` reads only an array as rows on a non-2xx. Otherwise a 400/422 `ExceptionResponse` object would print as a "row" and fail as `HTTP 422: 1 of 1 items failed`, losing the server's message. A single-object error body goes to `format_api_error` as before. Pinned by `a_single_object_error_body_is_not_read_as_rows` and `upsert_answered_422_with_an_error_object_reports_the_server_message`
- Upsert and update bodies: `--data` is the whole request body (`{"data": {...}}` or `{"data": [...]}`), required unless `--example`. The spec's only field is `data`, and its flag name would collide with `--data`. `check_upsert` takes the spec's two forms (an object, or an array of objects) and refuses anything else as `UsageError` (exit 2, nothing sent). It also refuses an empty array: that would upload nothing, and a following `session run-action --action complete` would then delete every record. `build_update` requires `data` to be an object
- `run-action`: `--action` merged over `--data`, `action` required on the merged body. When the merged `action` is `complete` (from the flag or from `--data`), a stderr preamble runs after `require_writes` and before the confirm, also under `--yes`. It names the session, connection and resource and says the action "permanently deletes every record of the resource that is not in the session (irreversible)". `cancel` prints no preamble. Help: the about ends "(irreversible)" and the `after_help` starts "Irreversible:", like the Phase 14 irreversible verbs
- Path ids: `path::build` treats `connectionId` and `resourceId` on the `.../records` template as strings, since the upsert op there also takes `name:<clientAlias>` / `name:<resource name>`. The builder does not know the method, so `record list` takes the wider type too (the builder's documented rule, and conformance test 5 reads it the same way). On every other Phase 17 template they are numeric. `recordId` and `sessionId` are free strings, encoded as one segment
- Rows: 7 new rows appended to `CUSTOM_ROWS` in `tests/commands/custom.rs`, with the upserts answered by `CUSTOM_DATA_RESULTS` (200, two 2xx rows). `CURATED_FLOOR` is 341 (doc comment updated to Phase 17); observed `curated coverage: 341/345 operations (98.8%); raw covers all 345`. All ten conformance tests pass with the new rows and no renames
- Tests: `tests/custom_data.rs` (19, built binary through `DRATA_TEST_BASE_URL`). It runs each per-item case against both upserts: a 200 bulk array with a `statusCode: 400` row exits 1, prints every row and reports `1 of 3 items failed`; an `error`-only row exits 1; a 200 object with no `id`, `statusCode` or `error` exits 1; every row 2xx exits 0; a single 201 object exits 0; a single `statusCode: 400` object exits 1; a 422 error object prints the server message, not "items failed"; the body is sent whole, and the confirm refusal names `(3 records)` and sends nothing; wrong-shape `--data` exits 2 and sends nothing; a read-only key sends nothing. It also checks `name:` ids on record upsert, the run-action help, the preamble (`--action complete` under `--yes`, through `--data`, absent on `cancel`, printed before the confirm refusal, absent on a read-only key), the list filters, and update/remove with an encoded record id. Unit tests are in `src/resources/custom/connection/record/tests.rs`, `session/tests.rs` and `src/resources/bulk/tests.rs`
- Bite checks, each run once and restored: `custom_data_failed`'s no-`statusCode` branch forced to `false` fails `upsert_200_object_without_id_status_code_or_error_is_unknown_and_exits_1`; removing the array-only guard in `rows_of_error` fails `upsert_answered_422_with_an_error_object_reports_the_server_message`; dropping the preamble `eprintln!` fails 3 preamble tests
- README: the Custom Connections block lists the record and session verbs, the per-item rule and the `complete` warning; Custom Data Records left the raw-only list

### Deviations
- The doc's API Design table does not list `--data`, `--example` or `--action` on these ops. `--data` is the Architecture rule for every JSON-body command, `--example` follows Phases 8-16, and `--action` is the `run-action` convention (`task run-action`)
- Upsert and update `--data` is the whole body, `{"data": ...}`, not the records alone, so each record keeps its `data` wrapper. Kept so `--data` means the request body on every command (conformance tests 2, 3 and 7 read it that way); the help and README show the wrapper
- `bulk::rows_of_error` changed (Phase 1 code): under `ArrayOrSingleObject` it reads only arrays from a non-2xx. Same effect, correct seam: Phase 1 had no op using that mode yet, so no caller depended on the old behavior

### Tradeoffs
- Refusing `{"data": []}` client-side vs letting the server answer: the spec sets no `minItems`, but an empty upload followed by `complete` deletes every record of the resource. A loud exit 2 beats an exit 0 that makes `upsert && session run-action --action complete` destructive
- The preamble on `complete` only vs on `cancel` too: the doc names the preamble for `complete`, and `cancel` drops only the session's own uploads. Help covers both
- New `tests/custom_data.rs` vs growing `tests/custom_connection.rs`: same helper duplication as the other per-noun binary test files, and each file stays focused on one phase's ops

### Open questions
- None.

## Phase 18: Singles and closing coverage

### Design decisions
- `event download-job create | get`: clap types `EventDownloadJobAction` in `src/cli/event.rs` (reached as `EventAction::DownloadJob`), handler `src/resources/event/job.rs` (`status_of`, `job_id_of`, `signed_url`, `check_dest`, `wait_for`, `finish`, `handle`). `event::handle` now takes the `ConfirmFn`; `src/lib.rs` passes it
- `create` is `require_writes` -> `check_dest` (an existing `--save` path without `--force` sends nothing, so no orphan job is created) -> confirm -> POST. The op has no request body, so the POST goes through a new `DrataClient::post_empty` (`src/client.rs`; no body, 429 retried like any call)
- `wait_for(client, job_path, job_id, job, interval, timeout)`: sleep, then poll, until the status is `Completed` or `Failed`; each polled status is printed `download job <id>: <status>` on stderr, and `create` prints the created job's status the same way first. One `Instant` deadline: every sleep is cut to the time left, and every poll runs under `tokio::time::timeout(remaining, client.get(..))`, so the client's own `Retry-After` sleep inside a poll cannot outlive `--timeout` (`the_deadline_cuts_a_poll_waiting_on_retry_after`: a 429 with `Retry-After: 30` and a 300 ms deadline returns in well under 5 s). Expiry: `download job <id> did not finish within <N>s (last status: <S>)`, exit 1. The handler uses `POLL_INTERVAL` (2 s); unit tests pass milliseconds
- `status_of` fails closed: a missing or unknown `status` is an error naming it, since polling on an unreadable value never ends. Matching is case-insensitive because the spec's field descriptions say `COMPLETED` / `FAILED` while its enum is PascalCase
- `finish`: `Failed` prints the job on stdout and exits 1 with `download job <id> Failed: <errorMessage>`. With `--save`, a `Completed` job's `result` goes to `presigned::get_to_file(url, dest, force)` and the command prints `{"jobId", "status", "saved", "bytes"}`, not the job, so the URL's signature never reaches stdout; any other status exits 1 naming it (`is Running, not Completed; nothing to save`)
- Flag guards in clap (exit 2, nothing sent): `--force` requires `--save`; `--timeout` requires `--wait` or `--save` (an `ArgGroup` "waiting"), range 1.., default `DOWNLOAD_JOB_TIMEOUT_SECS` = 300
- `personnel run-action`: `PersonnelAction::RunAction` and `PersonnelActionKind` (spec `PersonnelActionEnum`, kebab values `reset-sync | reset-sync-all`) in `src/cli/personnel.rs`; handler `src/resources/personnel/action.rs` (`build_body`, `preamble`, `example`, `run`). On the merged body, before the confirm, each a `UsageError` (exit 2): `action` required; `reset-sync` needs a non-empty `personnelIds`; `reset-sync-all` takes none (the spec's "Must not be provided"). `reset-sync-all` prints `reset-sync-all: resetting the IdP/HRIS sync status of every personnel record in the account (account-wide, irreversible)` on stderr after `require_writes` and before the confirm, also under `--yes` and when the action comes from `--data`
- `background-check create`: `Commands::BackgroundCheck` with `BackgroundCheckAction` in `src/cli/personnel.rs` (the op's permission is "Personnel & Users"); handler `src/resources/personnel/background.rs` (`build_create`, `example_if_requested`, `handle`). `userId`, `url`, `filedAt` required on the merged body (`UsageError`), confirm target names that there is no delete
- Irreversible labels: `background-check create` about ends "(irreversible)" and its `after_help` starts "Irreversible:" (no delete or edit op, a retry creates another record); `personnel run-action` about says "reset-sync-all is account-wide and irreversible" and its `after_help` carries an "Irreversible:" paragraph. `tests/personnel.rs` `irreversible_helps_say_so` pins both
- `--example` arms in `src/lib.rs` for `Commands::Personnel` (`personnel::example_if_requested`, run-action) and `Commands::BackgroundCheck`; both print the spec example
- Rows: the 4 new rows are in `NON_VENDOR_ROWS` of `tests/commands/table.rs` (1329 lines after fmt). All ten conformance tests pass with them and no rename rows
- Coverage closes at equality: `tests/coverage.rs` loses `CURATED_FLOOR`; `reports_curated_coverage_percentage` became `curated_coverage_is_complete` (same `curated coverage:` line, then `assert_eq!(curated, EXPECTED_OPERATIONS)`); new `raw_only_is_empty` prints `raw-only: METHOD path` per op with no row and fails listing them. No exemption list. Module doc comment rewritten. Observed `curated coverage: 345/345 operations (100.0%); raw covers all 345`
- Bite checks, each run once and restored: deleting the `POST /personnel/actions` row made `raw_only_is_empty` fail printing `raw-only: POST /personnel/actions`; dropping the per-poll `eprintln!` in `job.rs` failed `create_save_polls_pending_to_completed_and_downloads_without_the_key` and `create_wait_failed_prints_the_job_and_exits_1`; dropping the `reset-sync-all` preamble `eprintln!` failed both preamble tests in `tests/personnel.rs`
- Tests: `tests/download.rs` (11, built binary through `DRATA_TEST_BASE_URL`; the signed URL on a second `MockServer`): `create 1 --save <tmp> --allow-writes --yes` answered `Pending` then `Completed` writes the served bytes, the presigned server saw no `Authorization`, stderr is `download job j1: Pending` then `download job j1: Completed`, no `.partial` left, the signature never printed; `--wait` on `Failed` exits 1 with the job on stdout and the `errorMessage` on stderr; `--timeout 1` exits 1 naming the job; read-only key and an existing `--save` path send nothing; `get --save --force` overwrites; `get --save` on `Running` exits 1 with no download; `--force` / `--timeout` without their flags and `--timeout 0` exit 2. `tests/personnel.rs` (8): exact bodies, preamble present for `reset-sync-all` (flag and `--data`, before the confirm refusal) and absent for `reset-sync` and on a read-only key, the conditional rules exit 2 with no request, background-check exact body and a missing `--filed-at` exit 2. Unit tests in `src/resources/event/job/tests.rs`, `src/resources/personnel/action/tests.rs`, `src/resources/personnel/background/tests.rs`
- README: intro and `raw` section no longer describe uncurated operations; "Tags deferred to raw-only" deleted; command reference gains every noun added in Phases 8-18 that it lacked (control note/owner/run-action/reset-mappings/workspace-group, device/risk/user/vendor-side document verbs, user assigned-policy, policy run-action/approval-configuration/owner, Tasks, framework requirement list/create/update/update-legacy, risk note get, risk library get, event download-job, personnel run-action, background-check); "Spec coverage" says coverage equals the spec and documents `otto spec-refresh` / `--check` (`bin/refresh-spec`); Development describes `curated_coverage_is_complete` and `raw_only_is_empty`; new "Breaking changes" section with exactly the nine items the orchestrator listed
- `docs/drata/endpoint-index.md` regenerated from the embedded live spec (orchestrator decision after Phase 0): one table per operation tag, tags and paths sorted, methods in GET/POST/PUT/PATCH/DELETE order; the two ops with two tags appear under both. The generator was a throwaway script in the session scratchpad, not committed. `rg -n "action-create" docs/drata/endpoint-index.md` exits 1

### Deviations
- `--data` and `--example` on `background-check create` and `personnel run-action` are not in the API Design table: the Architecture rule puts `--data` on every JSON-body command (conformance test 2); `--example` follows Phases 8-17
- `Failed` exits 1 only on the paths that wait or save (`create --wait | --save`, `get --save`). Plain `create` and plain `get` print the job and exit 0 whatever its status: they are reads of state, and the doc's `Failed` bullet sits under `--save`
- `create --save` prints a summary `{"jobId","status","saved","bytes"}` instead of the job: the job's `result` is the signed URL, and printing it would put the signature on stdout, which `get_to_file`'s rule forbids for logs and errors
- The `--timeout` deadline starts when `create` returns (it covers the polls and their `Retry-After` waits, as the doc says), not before the POST
- `status` is matched case-insensitively (the spec contradicts itself on case); an unknown value is an error
- New `DrataClient::post_empty`: no existing method sent a bodiless POST with 429 retry (`post_once` never retries). Same effect, correct seam
- README keeps the two SafeBase raw-only bullets under "Curated writes": they describe SafeBase, which this plan does not curate; the Drata raw-only list is gone
- `background-check` clap and handler live beside personnel (`src/cli/personnel.rs`, `src/resources/personnel/background.rs`) rather than their own noun files: one verb, same permission family

### Tradeoffs
- Sleep-then-poll vs poll-then-sleep: the create response already carries the first status, so an immediate GET would repeat it; the first poll comes one interval after create
- One deadline via `tokio::time::timeout` around each poll vs threading a deadline into the client's retry loop: the wrapper bounds every wait without touching `send_inner`, at the cost that a poll cut mid-retry reports the last status read, not the 429
- Checking the `--save` path before the POST vs only in `get_to_file`: a refused path after the POST would leave a job created for nothing; both checks stay (the second guards the race)
- Throwaway index generator vs a durable `bin/` tool: the orchestrator ruling allows either; the throwaway keeps scope to this phase, at the cost that the index drifts at the next refresh (open question)

### Open questions
- `docs/drata/endpoint-index.md` will drift at the next `otto spec-refresh`, since no committed tool regenerates it. Fold an index writer into `bin/refresh-spec` (a later change), or keep regenerating by hand?
- The Acceptance Criteria line `cargo test --test appendix_b` reports `81 passed`; it reports `82 passed` (81 row tests plus Phase 5's `vendor_update_help_matches_the_live_description` in `tests/appendix_b/b1.rs`). Phase 19 should read it as 82, or the doc line be amended by the author

## Phase 18 follow-up: appendix_b count and the index generator

### Design decisions
- `vendor_update_help_matches_the_live_description` moved from `tests/appendix_b/b1.rs` to a new `tests/vendor_help.rs` (no existing vendor test file held clap help pins); body unchanged. It carries its own small `help_about` since the appendix_b helpers are private to that crate. `cargo test --test appendix_b` now reports `81 passed`, one per Appendix B row.
- `bin/refresh-spec` owns `docs/drata/endpoint-index.md` through `render_index(spec)`: header text, servers from `spec.servers`, one table per tag (tags sorted), rows sorted by path then method in `get, post, put, patch, delete` order, an op with two tags under both. Regenerating from the embedded spec is byte-identical to the committed file (`git diff --exit-code` clean).
- Default mode writes the index right after the spec, from the new spec. `--check` also exits 1 naming the index file when it differs from what the embedded spec generates. `--index-only` regenerates from the embedded spec with no network. `--index` overrides the path, mirroring `--spec`.
- Verified offline by pointing `--url` at a `file://` page-data built from the embedded spec: `--check` exits 0 clean, and exits 1 with `index differs: <file>` against a perturbed index copy.

### Deviations
- None.

### Tradeoffs
- New `tests/vendor_help.rs` with a duplicated 10-line `help_about` vs importing the appendix_b helper: a shared helper module would couple two unrelated test targets for one test.
- `--check` compares the index against the embedded spec (not the live spec): the index is a view of the committed spec, so it is stale exactly when it disagrees with that file.

### Open questions
- None.

## Phase 11: Control sub-resources (recorded after the fact by the orchestrator)

The Phase 11 worker committed ed0506d without appending its section; the implementation audit caught the gap. Recorded here from its report and the commit.

### Design decisions
- `UsageError` added in `src/lib.rs`, mapped to exit 2 by `exit_code`: clap's `required_if_eq` compares the raw argv word, so it misses aliases and case for a `--rationale` that is required only with `markOutOfScope`.
- `ControlActionKind` offers the spec's camelCase values as possible values (conformance test 6) with `mark-in-scope` / `mark-out-of-scope` as aliases.
- Control ids on the new Phase 11 paths take digits only, because the spec types them as numbers there; `code:<CODE>` exits 2.
- Rename rows for `includeUserIds[]`, `excludeUserIds`, `ownerUserIds` and the reset `controlIds`.

### Deviations
- `control run-action` validates its body before `require_writes`, so a missing `--rationale` exits 2 on any key. The doc's guard order (require_writes -> preamble -> confirm) is about prompts: no prompt and no request happen before either check, so no write can pass. Phase 14 resolved the same tension the other way in its tests (adding `--allow-writes`). Both orders are kept; neither lets a request out on a read-only key (`tests/guard.rs` passes).
- `--data`, `--example` and `--owner-user-id` beyond the synopsis, per the Architecture rule.

### Tradeoffs
- None.

### Open questions
- None.

## Orchestrator: implementation audit (round 2 by panel count, first Mode 2 round)

Synthesis: `~/.cache/review-panel/runs/cda79c45/synthesis.md`. Architect returned; Staff Engineer timed out (rc 124, no review); the panel agent ran the acceptance criteria and 10 old-vs-new probes itself.

### Design decisions
- Must-fix folded: README Breaking changes now says every numeric path id refuses a non-numeric or zero value with exit 2 (was "control and risk ticket ids must be numeric").
- Cheap wins folded:
  - Phase 11 notes section added above.
  - `src/resources/event/tests.rs` assertion rewritten without `format!("/...")`, so the Phase 1 criterion `rg -U 'format!\(\s*"/' src/resources` exits 1 again. The criterion is sound (it targets path builders); the test literal was the stray match, so the code changed, not the criterion.
  - Design doc Blast Radius breaking list brought up to the README's nine items.
  - Acceptance Criteria 1-8 ticked; 9-10 stay open for Phases 19-20.
- Deferred: missing-field refusals exit 1 on older commands and 2 on Phase 8-18 commands. The doc requires neither; recorded as a consistency note for a later change, not this build.
- Rejected Architect findings: "appendix_b reports 82" (it reports 81 after ea6ea4d); the debug-only base URL and the `ticket link` change as undisclosed (both are in these notes); a probe claiming v0.3.3 accepted `event list --connection-id ""` (v0.3.3 has no such flag).

### Deviations
- None.

### Tradeoffs
- None.

### Open questions
- None.

## Audit round 3 fold

Synthesis: `~/.cache/review-panel/runs/cda79c45/synthesis.md` (round 3), Staff Engineer review `staff-engineer-r3.md`, probes `probes.md` "Round 3". Every item below folds; nothing parked. Each fix has a test, and each test was run once with its fix reverted (results under Design decisions, "reverted:"). No run touched the live Drata API or SafeBase: wiremock through `DRATA_TEST_BASE_URL`, a raw-socket test server, and a `file://` page-data only.

### Design decisions
- Must-fix 1, cut-short 2xx body: `src/client.rs` `DrataClient::read_response` keeps the `text()` result. A non-2xx still reports its status if the body fails to read (logged, empty detail). A 2xx whose read failed is an error (`Failed to read the response body from METHOD url (status)`), never `null`. "Empty 2xx -> null" applies only to a body that was read. A 2xx that is not JSON is a typed `UnparsableBodyError`. Test: `tests/client.rs` `truncated_2xx_body_exits_non_zero` runs the binary (`raw GET /company` and `company get`) against `tests/support/raw.rs`, a raw-socket server that sends `Content-Length: 500` and 8 bytes (hyper refuses to send that, so wiremock cannot); `truncated_2xx_body_is_an_error_in_the_client`. Reverted (`unwrap_or_default()` restored): both fail, and so does the upload test below
- Must-fix 2, SafeBase upload recovery: `src/resources/safebase/document/upload.rs` `outcome_is_open` counts `UnparsableBodyError` as open next to a non-connect `reqwest::Error`; with must-fix 1 a cut-short body is a `reqwest::Error` again. Tests: `tests/safebase_writes.rs` `upload_step3_truncated_2xx_body_looks_up_by_external_id` and `upload_step3_malformed_json_2xx_body_looks_up_by_external_id` (API on the raw server: one PUT, then exactly one lookup, success with a warning); unit `outcome_is_open_for_a_2xx_body_that_is_not_json`. Reverted (`UnparsableBodyError` arm removed): the malformed test and the unit test fail
- Must-fix 3, upserts count rows: `src/resources/bulk.rs` `check_accounted(value, rule, http_status, sent)` and `post_upsert`, used by `custom-connection record upsert`, `session upsert` and `hris-identity upsert`. Fewer rows than records sent (`[]` included) exits 1 with `sent N items, the response accounts for M: K items have no outcome`, plus `; F of M items failed` when returned rows failed too. Every row still prints. Help text and README say so. Tests: `tests/custom_data.rs` `upsert_answered_with_fewer_rows_than_sent_exits_1_naming_both_counts` (3 sent; `[one row]` and `[]`, both upserts), `tests/custom_connection.rs` `hris_upsert_answered_with_fewer_rows_than_sent_exits_1`, unit `check_accounted_fails_when_fewer_rows_come_back_than_were_sent`. Reverted (`post_upsert` passing no count): both binary tests fail
- Cheap-win 4, numeric ids by method: `src/path.rs` `build_for(method, template, ids)` types each position by the op being built. `build(template, ids)` stays for every template whose ops agree and returns a caller-bug `Err` naming `build_for` for the one template whose ops disagree (`.../records`: GET numeric, POST `oneOf [number, name:]`), so no caller can silently get the wider type. `record::records_path(method, ...)`: list passes GET, upsert POST. The conformance oracle `spec::numeric_position(method, path, name)` is per op too. The README breaking line ("every path id the spec types as a number ...") is now true with no code position left contradicting it. Tests: `src/path/tests.rs` `build_for_types_each_position_by_the_method` (inverts `a_position_one_op_types_as_string_takes_strings`), `build_refuses_a_template_whose_ops_disagree_and_names_build_for`, `build_for_a_method_the_template_lacks_is_a_caller_bug`; `record/tests.rs` `records_path_for_get_wants_positive_integers`. Reverted (records_path always POST-typed): the unit test fails and conformance `every_path_id_is_encoded` fails naming `GET .../records` `connectionId`/`resourceId` = `x`/`0`, one request each
- Correction to the Phase 1 entry above (`path::build`, "`oneOf` on GET and `number` on POST"): the methods were reversed. The spec types both `.../records` ids `number` on GET and `oneOf [number, name:]` on POST. Superseded by the cheap-win 4 entry
- Cheap-win 5, `bin/refresh-spec`: `.otto.yml` `spec-refresh` declares `--index-only` and forwards it (args array, so the two flags reach the tool together and argparse refuses them); `--check` and `--index-only` are an argparse mutually exclusive group (exit 2); `validate_spec` requires `openapi` (string), `info.version`, `servers[].url` and `paths` before anything is written, and the default mode renders both files before writing either. Tests: `tests/refresh.rs` (offline: `file://` page-data in a temp dir, temp copies of spec and index) `check_and_index_only_conflict_exits_2_and_writes_nothing`, `a_partial_spec_exits_1_naming_the_key_and_leaves_both_files` (`{"paths":{}}`, and the full spec minus each of `openapi`, `info`, `servers`, `info.version`), `a_full_spec_writes_the_spec_and_a_byte_stable_index`, `index_only_regenerates_the_committed_index_offline`, `otto_spec_refresh_forwards_index_only`. Reverted (`bin/refresh-spec` and `.otto.yml` at d457ea1): the conflict, partial-spec and otto tests fail; the two happy paths pass on both. `otto spec-refresh --index-only` run by hand: rewrote the index byte-identical (`git status` clean)
- Cheap-win 6, no vacuous conformance pass: `tests/conformance.rs` `judged(count, what)` fails a test that judged no row, in all eleven tests. `judge_untyped_body`: a request with no `Content-Type` on an op with a body fails if it carried body bytes or the spec requires a body, and passes only as an empty request on an optional body (tests 3 and 4). Test 7 checks every element of an array `--example` and fails an empty array. Test 10 fails a list row (`spec::returns_list`: the 2xx body's `data` is an array) that sends no `size` where the op declares it. Reverted, each against the new and the old harness: a first page sent without `size` fails new test 10, old passes; JSON bytes sent with no `Content-Type` fail new tests 3 and 4 (`POST /vendors ... sent a 12-byte body with no Content-Type`), old pass; a second HRIS `--example` element `{"bogus":1}` fails new test 7, old passes. The tighter tests found no live gap in the code
- Fold 7, download publication: `src/client/presigned.rs` `get_to_file` writes `<dest>.<uuid>.partial` opened `create_new`, then `publish`: without `--force` a hard link that fails with `AlreadyExists` if `dest` appeared during the download (`<dest> appeared during the download; not replacing it (pass --force to overwrite it)`), then the partial name is removed; with `--force` a rename. Any failure removes this call's partial file. Tests: `get_to_file_refuses_a_dest_that_appeared_during_the_download`, `concurrent_downloads_to_one_dest_never_share_a_partial_file` (two at once: exactly one publishes a whole body, no partial left). Reverted (rename always, one shared truncating partial name): both fail
- Fold 8, `risk library copy` types: `src/resources/risk/library.rs` `check_copy_types` on the merged body before the confirm: `registerId` a positive integer, `riskIds` an array of strings, `riskGroups` an array of the spec's group values. A miss is a `UsageError`, exit 2, nothing sent. Test: `tests/risk.rs` `library_copy_with_mistyped_fields_exits_2_and_sends_nothing` (the audit's `"abc"`, `0`, `[false]`, `17`, an unknown group; run without `--yes`). Reverted (check not called): fails, `"abc"` reaches the confirm
- Fold 9, `--all` on every cursor list: `--all` moved from 37 per-command fields into `ListArgs` (with `--count` conflicting) and a new `UncountedListArgs` (sort plus `--all`, for lists without `includeTotalCount`). The three single-object GETs whose spec lists sort params (`event | control | monitor get`) keep bare `SortArgs`, so they get no `--all`. `src/resources/list.rs`: `print_list` / `print_list_limited` / `print_uncounted_list` / `print_uncounted_paged` read `.all`; `print_items(path, all)` for handlers that build their own path (`monitor` Call::Get, `audit request dcf-suggestion list`, `monitor failures | passes`). `search::run` takes the `ListArgs`; `--facet` conflicts with `--all` in clap (and `search::run` refuses the pair, exit 2, as a backstop). New conformance test 11 `every_cursor_list_streams_with_all`: every GET whose op is a cursor list (`spec::is_cursor_list`: list body, `pagination`, `cursor` param) must offer `--all`, and the binary run with it against a two-row page must print exactly the two rows as NDJSON; any other row offering `--all` fails. Against the pre-fix handlers it failed listing 53 cursor lists with no `--all` (the audit's count); after the flag moved it failed on the 5 search rows (buffered envelope printed) until `search::run` honored `--all`
- Fold 10(a), `lastCheck` in table mode: `src/output/table.rs` `render_with` prints a list envelope's scalar keys other than `data` and `pagination` as `key: value` lines above the rows, or above `(no results)`. Test: `list_envelope_scalars_print_above_the_rows`. Reverted (lines not prepended): fails with `(no results)` alone
- Fold 10(b), id columns: `ITEM` -> `ITEM_ID` (bulk results), `TARGET` -> `TARGET_ID` (connections: role ARN, subscription, project), `DCF` -> `DCF_CODE` (DCF suggestions), the Phase 7 rename approach. `is_id_header` also protects `*_IDS` (`EXCLUSION_IDS`), `*_CODE` (`TEMPLATE_CODE`, `DCF_CODE`) and the named `ID_HEADERS` (`ID`, `CODE`: control codes are a path id form; `SERIAL`: what `custom-connection device upsert` matches on). Tests: `id_headers_cover_every_column_that_holds_an_id`, `item_target_and_exclusion_id_columns_are_never_truncated` (40-column width). Reverted (`src/output/table.rs` at d9fdc4e): both fail
- Fold 10(c), signed URL on `--save` errors: `src/resources/event/job.rs` `redacted(job)` keeps a string `result` as `scheme://host/path?[redacted]`; `status_of` and `job_id_of` name the job through it, and a `Failed` job prints redacted when `--save` was given. `presigned::scrub_query_values` replaces every query value (raw and decoded, 4+ characters) of the signed URL in a storage error body, on download and upload (S3's `SignatureDoesNotMatch` echoes the canonical request). Tests: `tests/download.rs` `save_error_paths_never_print_the_signed_query` (no status, unknown status, no `jobId`, `Failed`; stdout and stderr), unit `redacted_keeps_the_url_path_and_drops_the_query`, `scrub_query_values_removes_raw_and_decoded_values`, `get_to_file_error_body_echoing_the_query_is_scrubbed`. Reverted (`redacted` returning the job whole): the binary test fails, `marker=review` on stderr; scrub removed: the body test fails
- Fold 10(d), Appendix C: recomputed by resolving every nested `$ref` in each success response of the embedded spec against `019b2ae:spec/drata-openapi-v2.json` (string `description` and `example` annotations ignored). 24 ops changed only inside a referenced schema and were missing; they are appended to the design doc as "Appendix C addendum" with the disposition "JSON printed as returned; table renderer test fed the live example". Test: `src/output/table/tests.rs` `nested_schema_changes_still_render_their_live_examples` feeds each op's live-spec example to the renderer; a claiming renderer must print a header and the row with its `id`. Bite check (no code fix to revert): with `render_users`' id column emptied it fails on `GET /roles/{roleId}/users`
- Item 11, evidence the audit found unrecorded, each run once:
  - Phase 2, `--sort` removed from an in-domain list (`workspace list`, flag renamed by clap `mut_arg`): `every_query_param_is_sent` fails, `GET /workspaces (workspace list): param sort has no flag --sort`
  - Phase 2, `--data` removed from an in-domain body command (`task create`): `every_json_body_op_accepts_data` fails, `POST /workspaces/{workspaceId}/tasks (...): no --data`
  - Phase 3, one row per category: query params B4-08 (`policy list` drops `name`): `b4_08` fails, `name=Backup` missing; request body B4-12 (OUT_OF_SCOPE rule skipped): `b4_12` fails; help text B4-29 (device help back to "Query devices (read-only)"): `b4_29` fails; `--example` B4-32 (`--disclaimer` renamed away): `b4_32` fails; deprecation B4-34 (`evidence list` label removed): `b4_34` fails

### Deviations
- `upsert_sends_data_whole_with_one_confirm_naming_the_count` keeps its name and its point (data sent whole, one confirm naming the count) but now answers three rows; the 3-in-1-out success it pinned is inverted in `upsert_answered_with_fewer_rows_than_sent_exits_1_naming_both_counts`
- The count rule fails only on fewer rows than sent, not more. More rows than records has no reading where a record lacks an outcome, and the instruction named "fewer"
- A 2xx body of only whitespace still reads as empty (`null`): it was read whole, so it is not the failed read must-fix 1 names, and v0.3.3's `resp.json()` was the only thing that rejected it. Changing it is outside this fold
- `--all` lives in `ListArgs` / `UncountedListArgs` rather than per command, and the conformance harness grew an eleventh test. The doc's acceptance criterion 3 says "ten passes"; it now reports eleven. Same requirement, structural form: a new cursor list cannot ship without `--all`
- `monitor failures | passes --all` streams the rows only; `lastCheck` is not a row, so it prints with the buffered output and in table mode, not in NDJSON (README says so)
- Header renames (`ITEM_ID`, `TARGET_ID`, `DCF_CODE`) change table output for commands v0.3.3 had (`connection ... list`, the exclusion bulk verbs). Table output is the human format; JSON is unchanged. Not listed under README Breaking changes, which lists command-line changes, the same call Phase 7 made for `ACCOUNT_ID`
- No new README Breaking changes or Blast Radius rows: every behavior changed here is either on a command v0.3.3 did not have (`record | session | hris-identity upsert`, `record list`, `risk library copy`, `event download-job`), additive (`--all`), the human table format, the dev-only `bin/refresh-spec`, or restores what v0.3.3 already did (a cut-short body fails)
- The Appendix C addendum rows carry Phase 3 (the phase that owned the other grown-response rows) though the work landed in this fold; the addendum's intro says so

### Tradeoffs
- `build` refusing a disagreeing template vs. `build` taking a method everywhere: one template disagrees, so every other caller keeps the short form and the mixed one cannot be built by accident
- Hard link vs. `renameat2(RENAME_NOREPLACE)` for no-replace publication: the hard link is std-only and portable; on a filesystem without hard links the download fails loudly rather than replacing anything
- Query-value scrubbing vs. dropping storage error bodies: the body carries the reason (`SignatureDoesNotMatch`, `AccessDenied`) the user needs; scrubbing keeps it and removes the credential
- A raw-socket test server (`tests/support/raw.rs`) vs. a fault-injecting reqwest middleware: the server tests the transport the binary uses, with no new dependency

### Open questions
- The caller listed "upserts now exit 1 on a short response" as a possible Breaking changes entry. The upsert commands are new in this release, so I left the Breaking list alone. Add it there anyway if the release PR should call it out?
- `bin/refresh-spec --check` still compares unresolved operation objects, so a change only inside `components` prints the generic "changed (outside paths ...)" line without naming the affected ops (Staff Engineer finding 4, not in the fold list). Resolve `$ref`s in `diff_report` before Phase 19?

## Audit round 3 fold, follow-up: refresh-spec ref resolution

### Design decisions
- `bin/refresh-spec` `resolve` / `resolved_operations` / `op_changes` / `diff_report`: `--check` compares each op with every local `$ref` resolved (transitively; a ref already on the resolution trail, or a dangling one, stays as `{"$ref": ...}`), and prints `changed <op>: <labels>` with labels from params / body / response / status codes / metadata. Path-level `parameters` are merged into each op so they count as params
- Component reporting: any `#/components/<kind>/<name>` reached by no op in either spec that was added, removed or changed prints `added|removed|changed <ref> (no op references it)`. A component an op reaches is reported through that op, not twice
- The generic "changed (outside paths ...)" line stays as the last resort, now worded "outside paths and components: tags, info or servers", printed only when nothing more specific was reported
- Tests (`tests/refresh.rs`, all offline `file://`): `check_reports_a_change_only_inside_a_referenced_component`, `check_on_an_identical_spec_exits_0`, `check_reports_unreferenced_component_changes` (added, removed, changed), `check_resolves_cyclic_refs_without_looping`. Reverted (`resolve` returning its node unresolved): the referenced-component test and the cyclic test fail; restored afterward

### Deviations
- The default (refresh) mode prints the same richer report before writing, since both modes share `diff_report`; the request named only `--check`

### Tradeoffs
- Resolving into a deep copy vs. diffing components by name and mapping to ops by a reverse index: the copy is a few lines and makes "what changed in this op" a plain comparison, at the cost of memory on a spec this size, which is not a concern for a dev tool
- Cycle cut marks the repeated ref rather than expanding it once more: a change inside the cycle still shows at its first occurrence

### Open questions
- None.

## Orchestrator: acceptance criterion 3 amended (10 -> 11 passed)

### Design decisions
- Acceptance criterion 3 read `cargo test --test conformance` reports `10 passed`. The round-3 audit fold (d9fdc4e) added an eleventh spec-driven test, `every_cursor_list_streams_with_all`, which enforces the doc's own Lists rule (`--all` streams NDJSON). The criterion pinned a count that later in-scope work had to change, so it is a doc defect: amended to `11 passed`, and Testing Strategy now says eleven. Observed at 22d7c14: `test result: ok. 11 passed; 0 failed`. Phase 2's own criterion (`10 passed` at that phase) stays as written; it was true when Phase 2 landed.
- Round-3 worker open question 1 (list "upserts exit 1 on a short response" as breaking?): no. The upsert commands are new in this release, so no existing caller changes.

### Deviations
- None.

### Tradeoffs
- None.

### Open questions
- None.

## Phase 19: release and live shakedown

### Design decisions
- Shakedown Results (design doc) merges the 345-row read run (2026-12-13, read-only key) with the approved live writes (2026-12-14, write-enabled key). A write row's status replaces that op's `not run: write`.

### Deviations
- Success criterion amended: `drata --version` on the exact-tag build prints `drata v1.0.0` only. The build stamps the commit only off-tag (SRE-4429 behavior, `build.rs`), so "and the commit the tag points at" was a doc defect. The tag `v1.0.0` points at `bf6c0e8`.
- `create-with-file` (B1-01) did not run live: no `zzz-clitest-` vendor exists, and creating one is outside the approved write list. Recorded as unverified.

### Tradeoffs
- None.

### Open questions
- Approve creating a `zzz-clitest-` vendor to close B1-01 live?
