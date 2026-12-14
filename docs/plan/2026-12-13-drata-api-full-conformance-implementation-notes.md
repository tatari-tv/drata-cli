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
