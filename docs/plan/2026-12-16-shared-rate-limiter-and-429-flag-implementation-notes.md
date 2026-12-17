# Implementation notes: shared rate limiter and 429 flag

## Phase 1: `--no-retry-429` and named 429 errors
### Design decisions
- `Config.no_retry_429: bool` resolved in `Config::load` (`resolve_no_retry_429`, `parse_bool_env` in `src/config.rs`): flag beats `DRATA_NO_RETRY_429`; `1`/`true` on, `0`/`false`/empty off, case-insensitive, anything else a `UsageError`. Resolved before credentials load so a bad value fails with nothing sent.
- `src/main.rs`: a `Config::load` error now goes through `drata_cli::exit_code` (UsageError exits 2), keeping the "Failed to load configuration" context.
- `src/client.rs`: `DrataClient.retry_429` field, `with_retry_429`, and `effective_retry` (`Never` if call or client says `Never`). `send_inner` and `send_multipart` both use it.
- `read_unretried` wraps a non-retried 429's `ApiError` with `rate limited (HTTP 429), Retry-After: <v>s, not retried` (`absent` when no header). `Retry-After` is read via `retry_after_display` before `read_response` consumes the response. `downcast_ref::<ApiError>()` still works through `wrap_err`.
- Exhausted-retry messages now report the real send count (`attempts`, which is `MAX_RETRY_ATTEMPTS + 1`) and the last `Retry-After`; the multipart variant keeps its `(multipart)` marker.
- `Cli.no_retry_429` is a plain `bool` flag; the `after_help` env list gains `DRATA_NO_RETRY_429`.
- Tests: client tests in `src/client/tests.rs`, config unit tests in `src/config/tests.rs`, binary tests in the new `tests/ratelimit.rs`.

### Bite checks (each new test broken once, seen to fail, restored)
- Drop the client-wide override in `effective_retry`: `no_retry_429_returns_429_without_sleeping` and `no_retry_429_multipart_sends_once` hung in the 120s `Retry-After` sleep (killed at the 100s timeout, never finished). Restored.
- Remove the `wrap_err` in `read_unretried`: FAILED `never_without_retry_after_header_says_absent`, `no_retry_429_multipart_sends_once`, `no_retry_429_returns_429_without_sleeping`, and binary `no_retry_429_env_fails_fast`, `no_retry_429_flag_fails_fast` (stderr lacked `Retry-After: 120s`). Restored.
- Make `parse_bool_env` treat unknown values as off: FAILED `bad_no_retry_429_env_exits_2`. Restored.
- Print `MAX_RETRY_ATTEMPTS` instead of the real count in the exhausted message: FAILED `exhausted_retries_report_real_send_count_and_retry_after`. Restored.

### Deviations
- Added `no_retry_429: false` to every `Config { .. }` and `Cli { .. }` literal in `tests/` and `src/**/tests.rs` (mechanical; the field is required on a plain struct).
- Added tests beyond the doc's list: `no_retry_429_flag_fails_fast`, `never_without_retry_after_header_says_absent`, `exhausted_retries_report_real_send_count_and_retry_after`, and three config unit tests.
- `tests/ratelimit.rs` already sets `XDG_CACHE_HOME` to its tempdir, ahead of Phase 2.

### Tradeoffs
- Field on `Config` vs reading the env again in `run()`: the field keeps resolution in one place (`Config::load`) as the doc says, at the cost of touching every test literal.
- `Retry-After` is shown as the header text (trimmed) plus `s`: an HTTP-date value would print as `<date>s`. HTTP-date parsing is parked in the doc.

### Open questions
- None.

## Phase 2: the bucket, its file store, and the seam
### Design decisions
- `take`, `State`, `Decision`, `burst`: `src/client/budget.rs`. Pure, clock as `now_ms`. Refill and wait multiply before dividing (`elapsed * per_minute / 60_000`, `(1 - tokens) * 60_000 / per_minute`), so a whole-token wait is exact (240ms at 250/min) and not 241ms from float error. A backward clock refills nothing and re-anchors `at_ms = now_ms`; the wait is floored at 1ms.
- `Budget::acquire` -> `draw` -> `lock` + `take_locked`: `create_dir_all` on every draw (lazy: nothing touches disk before the first send), sibling `<key>.lock` opened `create, truncate(false)`, std `File::try_lock` retried every 50ms on `WouldBlock` only, a named error after 10s, any other lock error immediate. Explicit `unlock()` before returning, so the `Wait` sleep (with a debug log of key, rate, wait) runs outside the lock.
- `Budget::write_state`: temp file `<key>.json.tmp` in the same dir, `write_all`, `sync_all`, `rename`. A fixed temp name is safe because only the lock holder writes. Nothing is written on `Wait`.
- `read_state`: missing file is a full bucket; a parse failure, or a negative or non-finite `tokens`, is `budget state <path> is corrupt: <why>; delete it to reset the budget`, and the file is left untouched. `State` is `deny_unknown_fields`, kebab-case (`at-ms`).
- `budget::key(backend, region)`: `drata-<region lowercased>` (default `us`) or `safebase`. `Budget::default_dir()`: `xdg_cache_dir()/drata/budget`, an error when neither `XDG_CACHE_HOME` nor `HOME` resolves (fail closed, never "no budget").
- `config::xdg_cache_dir`: twin of `xdg_config_dir`/`xdg_data_dir` (absolute `XDG_CACHE_HOME`, else `$HOME/.cache`).
- `DrataClient::transmit(req, failure)`: the one `.send()` site for both `send_inner` and `send_multipart`, called once per attempt so retries cost a token. A budget error returns as is; only a send error gets the `HTTP request failed` / `Multipart HTTP request failed` context. `with_budget` sets the `budget: Option<Budget>` field (None by default).
- `lib.rs::run` attaches `Budget::new(Budget::default_dir()?, key(config.backend, config.region), DEFAULT_REQUESTS_PER_MINUTE)` after `DrataClient::new`, so the region is already validated by `backend.base_url` before it becomes a file name.
- Every binary-test helper that sets `XDG_CONFIG_HOME` now also sets `XDG_CACHE_HOME` to its tempdir (14 files; `tests/ratelimit.rs` already did). `tests/ratelimit.rs` gained `run_binary_in` so a test can read what a run left in its home.
- `ls ~/.cache/drata` after `otto ci`: `No such file or directory`, as before the phase.

### Bite checks (each broken once, seen to fail, restored)
- Corrupt state read as a full bucket (`unwrap_or(State{..})` in `read_state`): FAILED `corrupt_state_is_an_error_not_unlimited`.
- State never persisted (`rename` replaced by removing the temp file): FAILED `two_budgets_on_one_dir_share_the_bucket` (left: 20, right: 10).
- Persona's `at_ms = max(at_ms, now_ms)` in place of the re-anchor: FAILED `a_clock_moved_back_refills_nothing_and_re_anchors`.
- Burst ignores the rate (always 10): FAILED `a_rate_of_5_per_minute_has_a_burst_of_5` (left: 10.0, right: 5.0).
- `WouldBlock` treated as an immediate error: FAILED `a_held_lock_is_waited_for_not_an_error`.
- `acquire` removed from `transmit`: FAILED `a_multipart_send_takes_a_budget_token`, `a_budget_error_sends_nothing`, and binary `run_attaches_the_budget` (no budget dir).
- `transmit` only on the first attempt, plain `send` on retries: FAILED `every_send_attempt_takes_a_budget_token_retries_included`.
- `xdg_cache_dir` falling back to `.cachex`: FAILED `test_xdg_cache_dir_honors_env_and_falls_back`.

### Deviations
- `transmit` takes a `failure: &'static str` label besides the request: same effect, correct seam. Without it a budget error would be wrapped as `HTTP request failed`, which names a send that never happened.
- `Budget::new` returns `Result` (the doc shows a plain struct): it rejects a rate of 0 (would never admit, and there is no unlimited budget) and a key that is not a plain file name.
- Added `Budget::default_dir`, `budget::key`, and the public constants `BURST` and `DEFAULT_REQUESTS_PER_MINUTE` (the doc names the values, not the items). `DEFAULT_REQUESTS_PER_MINUTE` is the Phase 2 stand-in the Phase 3 flag replaces.
- `take` returns `Decision` and mutates `State` exactly as specified; `State`/`Decision`/`take` are `pub(crate)`.
- Tests beyond the doc's list: `a_partial_refill_admits_only_whole_tokens`, `a_wait_is_never_zero`, `key_lowercases_the_region_and_names_safebase`, `new_rejects_a_zero_rate_and_a_path_key`, `acquire_creates_the_dir_and_writes_the_state`, `negative_tokens_are_corrupt`, `a_held_lock_is_waited_for_not_an_error`, the three `client::tests` seam tests, and `test_xdg_cache_dir_honors_env_and_falls_back`.
- `MIN_PAGE_INTERVAL` and the page pacing are untouched (Phase 3), so in this phase a drain is paced by both.

### Tradeoffs
- Lock retry sleeps with `tokio::time::sleep` vs a blocking `std::thread::sleep`: async, so a waiting process does not block its runtime thread; same 50ms cadence.
- `create_dir_all` on every draw vs once per `Budget`: one cheap syscall per request, and a dir deleted mid-run is recreated rather than failing.
- `two_budgets_on_one_dir_share_the_bucket` counts admissions in a 500ms window at 60/min (next token 1s after the burst) rather than with a fake clock: it exercises the real lock and file, and the window leaves 500ms of slack either side.

### Open questions
- None.

## Phase 3: the rate flag, and the old pacing removed
### Design decisions
- `Cli.requests_per_minute: Option<u32>` (`src/cli.rs`), `global = true`, `value_parser!(u32).range(1..=MAX_REQUESTS_PER_MINUTE)`: clap rejects 0 or 501 itself with exit 2 (`--requests-per-minute 501` prints `501 is not in 1..=500`). `after_help` gains `DRATA_REQUESTS_PER_MINUTE=<N> is --requests-per-minute <N>.`
- `Config.requests_per_minute: u32`, resolved in `Config::load` by `resolve_requests_per_minute` (flag > `DRATA_REQUESTS_PER_MINUTE` > `DEFAULT_REQUESTS_PER_MINUTE`), before credentials load so a bad value sends nothing. `parse_rate_env` accepts a trimmed whole number from 1 to 500; anything else, empty included, is a `UsageError` naming the env var (exit 2 via the Phase 1 `main.rs` routing).
- `src/client/budget.rs` gains `pub const MAX_REQUESTS_PER_MINUTE: u32 = 500` (Drata's documented per-IP limit), the one source for the clap range and the env check. `DEFAULT_REQUESTS_PER_MINUTE` is now the true default, no longer a stand-in.
- `lib.rs::run` passes `config.requests_per_minute` to `Budget::new`.
- Removed `MIN_PAGE_INTERVAL`, the `page_interval` field, `with_page_interval`, the pacing sleep and `last_page` tracking in `cursor.rs`, `next.rs`, `pages.rs` (plus their now-unused `sleep`/`Duration` imports), the three `.with_page_interval(Duration::ZERO)` test-helper calls, and `client::tests::page_requests_are_paced_under_the_rate_limit`. Its role moves to `tests/ratelimit.rs::two_processes_share_one_budget`.
- `tests/ratelimit.rs`: a `CursorPages` responder serves an 8-page cursor list (cursor `n` -> page `n + 1`, null at 8). `two_processes_share_one_budget` runs two binaries via `tokio::join!` on a multi-thread runtime, one shared home. `unwritable_cache_fails_closed` points `XDG_CACHE_HOME` at its own `cache/` dir and puts a regular file at `cache/drata`, so the config home (also the tempdir) stays usable and the only failure is the budget dir. The helper now also clears `DRATA_REQUESTS_PER_MINUTE` from the inherited env.
- Observed: `two_processes_share_one_budget` takes about 6s; `rg -c 'MIN_PAGE_INTERVAL|page_interval' src` returns no matches (exit 1); `drata --help | rg -c '...'` prints 6; `ls ~/.cache/drata` after `otto ci`: `No such file or directory`.

### Bite checks (each broken once, seen to fail, restored)
- `budget.acquire()` removed from `transmit` (REQUIRED): FAILED `two_processes_share_one_budget`:
  ```
  thread 'two_processes_share_one_budget' panicked at tests/ratelimit.rs:174:5:
  16 requests at 60/min with a burst of 10 took 20.859167ms, under 5.5s
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.02s
  ```
- `run` passing `DEFAULT_REQUESTS_PER_MINUTE` instead of `config.requests_per_minute` (flag not wired): FAILED `two_processes_share_one_budget` (`took 1.47338424s, under 5.5s`).
- `parse_rate_env` range check removed (`Ok(n) => Ok(n)`): FAILED `bad_rate_exits_2` (`left: Some(1)`, `right: Some(2)`; `Budget::new` still refused the 0, but as a plain error, not a usage error).

### Deviations
- The `cursor.rs` module doc's pacing sentence (it named `page_interval`) is reworded now, not in Phase 4: the phase criterion `rg -c 'MIN_PAGE_INTERVAL|page_interval' src` requires it. It now says every page request draws a token from the host-wide budget; Phase 4 still owns the full docs pass.
- Added `MAX_REQUESTS_PER_MINUTE` (the doc names the value 500, not an item).
- Added `requests_per_minute` to every `Config { .. }` literal in `tests/` (as `drata_cli::client::budget::DEFAULT_REQUESTS_PER_MINUTE`) and every `Cli { .. }` literal in `src/**/tests.rs` (as `None`): mechanical, required fields.
- Tests beyond the doc's list: `config::tests::parse_rate_env_accepts_1_through_500`, `parse_rate_env_rejects_out_of_range_and_garbage_as_a_usage_error`, `resolve_requests_per_minute_flag_beats_env_beats_default`, `requests_per_minute_flag_rejects_0_and_501_at_parse`. `bad_rate_exits_2` also asserts stderr names the flag or env var.

### Tradeoffs
- `Option<u32>` on `Cli` vs a clap `default_value = 250`: a clap default would hide whether the flag was given, and the env var must win over the default but lose to the flag.
- `Config.requests_per_minute` vs reading the env in `run()`: same reason as Phase 1's `no_retry_429`, one resolution point at the cost of touching every test literal.
- An empty `DRATA_REQUESTS_PER_MINUTE` is a usage error, unlike `DRATA_NO_RETRY_429` where empty means off: a boolean has a natural "off", a rate has no "unset" value short of the default, and a set-but-empty rate reads as a mistake.

### Open questions
- None.

## Phase 4: docs
### Design decisions
- README pacing paragraph split in two: the host-wide budget (shared bucket per backend and region, XDG cache file, `--requests-per-minute` / `DRATA_REQUESTS_PER_MINUTE`, one-host-only, fail closed) and the 429 behavior (`MAX_RETRY_DELAY_SECS`, `--no-retry-429` / `DRATA_NO_RETRY_429`). Names symbols and flags, no numbers, per the durable-doc rule.
- `src/client/next.rs` and `src/client/pages.rs` doc comments no longer say "paced"; they say every request draws from the host-wide budget.

### Deviations
- Also removed the tenant sizes and the 500/min figure from the `cursor.rs` module doc: numbers that drift, not required by the criteria.
- No comment in `src/` described the budget as fixed "spacing"; `budget.rs` already says burst-then-refill, so nothing to change there.

### Tradeoffs
- Stating the burst-then-refill behavior in the README without the burst size vs naming `BURST`: the constant is internal to `budget.rs`, and the README points at that file.

### Open questions
- None.

## Audit fixes (round 2)
### Design decisions
- M1, backward clock stall: `src/client/budget.rs:Budget::take_locked` now writes the state on `Admit` or when `take` re-anchored `at_ms` below what was read (`state.at_ms < read_at_ms`). Before, a `Wait` after a re-anchor wrote nothing, so a future `at-ms` stayed on disk and every draw refilled nothing until the wall clock caught up. The module doc and the method doc say so. Store-level test `client::budget::tests::a_future_clock_on_disk_re_anchors_and_admits_within_a_token_interval`: a state file `{"tokens":0,"at-ms":4102444800000}` admits within 1s at 250/min (one token is 240ms) under a 2s tokio timeout, and the file's `at-ms` is rewritten to at most now.
- C1, non-UTF-8 env: `src/config.rs:set_env_var` returns `None` only on `VarError::NotPresent`; `NotUnicode` is a `UsageError` naming the var (exit 2). `resolve_no_retry_429` and `resolve_requests_per_minute` both go through it. Test `config::tests::a_non_utf8_env_value_is_a_usage_error_not_unset` sets each var to the bytes `[b'1', 0xff]` via `OsStringExt::from_vec` under `ENV_LOCK`.
- C2, test env hygiene: every binary-test helper under `tests/` that sets `XDG_CACHE_HOME` now also `env_remove`s `DRATA_NO_RETRY_429` and `DRATA_REQUESTS_PER_MINUTE` (14 files; `tests/ratelimit.rs` already did).
- C3, rate maximum: `MAX_REQUESTS_PER_MINUTE = 500 - BURST` with the reason in its doc comment (a full bucket adds the burst on top of a minute's refill). The clap range in `src/cli.rs` and `parse_rate_env` already used the const. Tests: `requests_per_minute_flag_rejects_0_491_and_501_at_parse` (490 accepted), `parse_rate_env_accepts_1_through_490`, the reject list gains 491, `the_rate_maximum_leaves_room_for_the_burst_under_500`, and binary test `tests/ratelimit.rs:the_rate_maximum_is_490` (491 by flag and env exit 2 with nothing sent; 490 by flag and env exit 0). `bad_rate_exits_2` (501) is kept.
- README pacing paragraph: the bucket is shared by every drata process of the same user on the host, stored under that user's XDG cache dir; the highest accepted rate leaves room for the burst, so one budget alone stays under the per-IP limit; other users on the host and other hosts on the egress IP are not seen. No numbers.

### Bite checks
- M1: changed the write condition back to `Admit` only. `a_future_clock_on_disk_re_anchors_and_admits_within_a_token_interval` failed: `a future at-ms on disk stalled acquire: Elapsed(())` after 2.00s. Restored, passes.
- C1: changed `Err(VarError::NotPresent) => Ok(None)` to `Err(_) => Ok(None)`. `a_non_utf8_env_value_is_a_usage_error_not_unset` panicked at the `unwrap_err` (the var read as unset). Restored, passes.
- C3: `the_rate_maximum_is_490` and the 491 cases pin the cap directly; under the old cap of 500 the 491 flag and env cases would exit 0, not 2. Not mutation-run separately: the constant is the only input.

### Deviations
- C1 adds a small `set_env_var` helper rather than editing the two `match` arms in place: one place owns "set means set", and both env vars share it. Same effect.
- `DRATA_REGION` still reads `.ok()` (non-UTF-8 is treated as unset): out of this fix's scope, house precedent noted in the audit.

### Tradeoffs
- Write on re-anchor only vs write on every `Wait`: writing on every wait adds an fsync and rename to each sleeping draw for no gain; the re-anchor is the only `Wait` that changes persisted meaning.
- Cap at `500 - BURST` vs qualifying the README wording: the cap makes the README claim true for every accepted setting, and the default 250 is unchanged.

### Open questions
- None.
