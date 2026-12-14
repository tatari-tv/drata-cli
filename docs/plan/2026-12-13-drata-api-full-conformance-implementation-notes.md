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
