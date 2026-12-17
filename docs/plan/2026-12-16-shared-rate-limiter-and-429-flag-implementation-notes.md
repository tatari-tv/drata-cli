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
