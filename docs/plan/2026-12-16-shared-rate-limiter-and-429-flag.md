# Planning Doc: a host-wide request budget and a no-retry-429 flag

**Author:** Scott Idler
**Date:** 2026-12-16
**Status:** Implemented
**Review Passes Completed:** 5/5

## Summary

Every `drata` process on a host draws from one token bucket, stored in a file under the XDG cache dir and guarded by a file lock, before every request it sends to Drata or SafeBase. Its default rate is 250/min. A new global flag, `--no-retry-429` (env `DRATA_NO_RETRY_429`), makes any 429 an immediate, named error that carries the server's `Retry-After`, in place of the up-to-300s sleep.

## Problem Statement

### Background

- Drata allows 500 requests per minute per source IP, across all callers ([developers.drata.com/api-docs](https://developers.drata.com/api-docs/), [help.drata.com 6695964](https://help.drata.com/en/articles/6695964-drata-public-api))
- The only pacing today is `MIN_PAGE_INTERVAL` (150ms, about 400/min) between pages of one cursor drain in one process: `src/client/cursor.rs`, `next.rs`, `pages.rs`. Single calls are never paced, and nothing is shared between processes
- `soc2-policy-docs` `bin/checks/acks.py` runs `drata user assigned-policy list <id>` 4 at a time (`PARALLEL = 4`) inside `bin/page-refresh` (`timeout 150`), every 5 minutes on ripr
- Measured load, 2026-12-16: about 376 requests per pull over 30 to 42s of wall clock, so roughly 550 to 750/min in a burst. That is over the limit before any other caller
- Failures on 2026-12-16 (full list and log commands in `docs/handoff/shared-rate-limiter-and-429-flag.md`):
  - 14 failed `soc2-page-refresh` runs, 6 ntfy alerts
  - 2:25 PM and 2:31 PM PST: `operation timed out` at `src/client.rs:447:41`, the 30s `REQUEST_TIMEOUT_SECS` on the send
  - 9:22 PM PST: `exit 124` while a second pull ran beside it: two pulls on one budget
  - an ad hoc parallel run printed `drata: rate limited, waiting 170s before retry 1/3`: a confirmed 429 with `Retry-After` near 170s
- `Retry429::Never` exists (`src/client.rs`, `enum Retry429`), chosen per call by `try_get_once`, `post_once`, `put_once`. No user can select it
- Under `Never`, a 429 falls through to `read_response` and becomes a generic `ApiError`; the `Retry-After` header is dropped. The exhausted-retry path (`bail!("Rate limited after {} attempts")`) drops it too, and undercounts: both loops check `attempts > MAX_RETRY_ATTEMPTS` after incrementing, so `Default` sends `MAX_RETRY_ATTEMPTS + 1` times
- `send_multipart` takes no `Retry429` and always retries

### Problem

- N `drata` processes on one host send N times the per-process rate, and only the CLI sees every request on the host
- A batch caller cannot refuse the 429 retry. A 170s `Retry-After` inside a 150s `timeout` turns into `exit 124`, and `timeout` kills the process before the `drata: rate limited, waiting ...` line reaches the caller's stderr file. A 429 looks like a silent hang

### Goals

- G1: every application-level send attempt to Drata or SafeBase, from any `drata` process on the host, takes one token from one shared bucket per backend and region (Scott, 2026-12-16: "the limiter belongs here, not in the callers"). reqwest's own redirect follows and protocol-level retries are below the seam and take no token
- G2: default rate 250/min, half the documented limit, leaving room for other callers on the IP (Scott, 2026-12-16)
- G3: the rate is set by flag or env var, flag first (`rules/general.md` precedence)
- G4: a corrupt or unreadable bucket never means "unlimited" (handoff design note)
- G5: `--no-retry-429` / `DRATA_NO_RETRY_429` maps onto `Retry429::Never` for every request, multipart included, and the error names the 429 and the server's `Retry-After` (handoff, change 2)
- G6: tests that bite for each of G1, G4, G5 (handoff design note)

### Non-Goals

- Excluded: a budget shared across hosts. Another host behind the same egress IP still shares Drata's budget unseen. Revisit only if a second host runs `drata` on a schedule
- Excluded: callers' run policy (what a skipped cycle means, pull frequency, `PARALLEL`, `timeout 150`, the 09:00 overlap). That stays in `soc2-policy-docs` (Scott, 2026-12-16). Blast Radius names what the follow-up must handle
- Excluded: an opt-out of the budget (`--requests-per-minute 0`, `off`). Nobody asked for one; it would be the "unlimited" G4 forbids
- Parked: parsing `Retry-After` as an HTTP-date. Today it falls back to 5s. Every observed value was integer seconds (`162`, `170`). Revisit if a log shows a date form
- Parked: draining the shared bucket when one process gets a 429, so its siblings back off too. Revisit if paced pulls still draw 429s
- Excluded: S3 presigned transfers (`src/client/presigned.rs`). They use their own `reqwest::Client` and do not reach Drata's API

## Proposed Solution

### Overview

- A new module, `src/client/budget.rs`, holds a pure token-bucket function and a file store
- One private seam, `DrataClient::transmit`, wraps both transport calls (`send_inner`'s `req.send()` and `send_multipart`'s `.send()`), the only two `.send()` sites that reach Drata or SafeBase. It takes a token, then sends. Every attempt costs a token, retries included: a retry is another request against Drata's per-IP counter
- `lib.rs::run` attaches the budget to the client it builds. Library and test code that builds a `DrataClient` directly gets no budget
- A client-level `Retry429` policy, set from the new flag, overrides each call's own policy when it is `Never`
- `MIN_PAGE_INTERVAL` and the `page_interval` pacing are removed: the budget replaces them, and two signals must not encode one limit (`rules/taste.md`)

### Architecture

```
drata process A --\                       ~/.cache/drata/budget/drata-us.lock  (flock)
drata process B ----> DrataClient::transmit -> budget::acquire -> drata-us.json (tokens, at-ms)
drata process C --/          |
                             v
                        reqwest send -> 429? -> retry (Default) | named error (Never)
```

- `acquire` loop:
  1. open the lock file and `try_lock` it. On `WouldBlock`, retry every 50ms; after 10s, return a named error. Any other lock error returns at once, with its path (clyde `lock.rs` pattern)
  2. read the state, refill, then take a token or compute the wait
  3. on `Admit`, write the state atomically: a temp file created in the same dir (so the rename never crosses filesystems), fsync, rename. On `Wait`, write only when the clock moved back and `at-ms` was re-anchored; otherwise write nothing (implementation audit, round 2: skipping that write left a future `at-ms` on disk and stalled every process)
  4. release the lock
  5. on `Wait`, log at debug (key, rate, wait), `tokio::time::sleep(wait)` outside the lock, then go to step 1
- The lock is a sibling `*.lock` file, never the state file: rename swaps the inode. Harvested from `slack-cli/src/slack/follow_ups.rs`; std `File::try_lock` as in `clyde/sessions/src/lock.rs` (stable since Rust 1.89; CI pins 1.99.1 in `rust-ci.yml@v2.4.2`)
- The lock is never held across a sleep or a request
- Waiters are not queued in order. With a handful of local processes and a microsecond critical section, starvation is theoretical; the caller's timeout is the backstop

### Data Model

- State path: `$XDG_CACHE_HOME/drata/budget/<key>.json`, falling back to `$HOME/.cache`. A new `config::xdg_cache_dir`, twin of `xdg_config_dir` and `xdg_data_dir`
- Cache, not state: losing the file costs one fresh burst, nothing else
- Key: `drata-<region>` (`drata-us`, `drata-eu`, `drata-apac`) or `safebase`. The region is the resolved one (`--region` > `DRATA_REGION` > profile > `us`), lowercased, so `EU` and `eu` share one file, as they share one endpoint in `backend.rs`
- SafeBase gets its own bucket at the same rate. This is deliberate: the handoff asks for per-backend keys, and SafeBase's limit is undocumented
- The dir and files are created on the first `acquire`, never in `run()`: a command that sends no request (`--help`, `--version`, a local `--example`) touches no disk
- File body:

```json
{"tokens": 7.25, "at-ms": 1797480000000}
```

- `tokens`: float, at most the burst
- `at-ms`: wall-clock epoch milliseconds of the last refill. `Instant` cannot be persisted
- Burst: `min(BURST, per_minute)` with `BURST = 10`, so a rate under 10/min cannot burst past itself. With a rate of 250/min, any 60s window admits at most 260 requests, under 500. The rate's maximum is `500 - BURST` (490), so no setting can admit more than 500 in a window
- A missing file is a full bucket. A file that fails to parse, or holds a negative or non-finite value, is an error

### API Design

- Pure function, clock as argument (math harvested from `persona/mcp/src/rate.rs`):

```rust
pub(crate) enum Decision { Admit, Wait(Duration) }
pub(crate) fn take(state: &mut State, per_minute: u32, now_ms: u64) -> Decision;
```

  - refill: `tokens = min(burst, tokens + elapsed_ms * per_minute / 60_000)`, where `burst = min(BURST, per_minute)`
  - if `now_ms < at_ms` (the clock moved back): no refill, and `at_ms = now_ms`. Not persona's `max`, which would freeze refill until the clock catches up
  - `tokens >= 1`: subtract 1, `Admit`
  - else `Wait` for the time `1 - tokens` takes to refill, at least 1ms
- Store:

```rust
pub struct Budget { dir: PathBuf, key: String, per_minute: u32 }
impl Budget { pub async fn acquire(&self) -> eyre::Result<()>; }
```

- Errors, each naming the path:
  - `budget state <path> is corrupt: <parse error>; delete it to reset the budget`
  - `budget lock <path> held for 10s by another drata process`
  - an I/O error on create, lock or write, wrapped with `budget dir <path>`
- Client:
  - `DrataClient::with_budget(self, Budget) -> Self`
  - `DrataClient::with_retry_429(self, Retry429) -> Self`
  - Effective policy per request: `Never` if the call or the client says `Never`, else `Default`. `send_multipart` uses the client policy
- Flags (`src/cli.rs`, `struct Cli`, `global = true`). clap has no `env` feature here, so `config.rs` reads the env vars by hand, as it does `DRATA_REGION`:
  - `--requests-per-minute <N>`: clap `value_parser` range 1 to `500 - BURST` (490), so clap itself rejects a bad value with exit 2. `DRATA_REQUESTS_PER_MINUTE`: the same range, checked in `Config::load`, a `UsageError` when outside it or unparseable. Default 250. The name says the unit (`rules/taste.md`, names tell the truth)
  - `--no-retry-429` / `DRATA_NO_RETRY_429`. Env values: `1` or `true` mean on; `0`, `false` or empty mean off, case-insensitive. Anything else, including a value that is not valid UTF-8, is a `UsageError` (both env vars)
  - Both added to `Cli`'s `after_help` env list
- Exit codes: `Config::load` errors today leave `main.rs` through `?` and exit 1. `main.rs` changes so a `Config::load` error goes through `exit_code` like a `run()` error: a `UsageError` exits 2, everything else 1. Nothing is sent in either case
- 429 error:
  - Under `Never`: read `Retry-After` before `read_response` consumes the response. Then wrap the `ApiError` with `rate limited (HTTP 429), Retry-After: <v>s, not retried`. If there is no header, the value is `absent`
  - `wrap_err` keeps `downcast_ref::<ApiError>()` working (eyre 0.6.14 delegates the downcast to the inner report). Consumers that rely on it: `client.rs` `not_found_as_none`, `bulk.rs`, `verify.rs`, `vendor/security.rs`, `monitor/custom.rs`. Phase 1 tests it
  - `to_string()` on the wrapped error shows only the outer message. The binary prints `{:?}`, which keeps the server body. The existing `retry_never_sends_once` test asserts `to_string()` contains the body, so Phase 1 switches it to `format!("{err:#}")`
  - Exhausted `Default` path: `rate limited (HTTP 429) after <n> attempts, last Retry-After: <v>s`, with `<n>` the real number of sends
- `--no-retry-429` does not skip the local budget wait. A local wait is pacing, not a 429. Its length depends on how many processes share the bucket, so it is logged at debug

### Implementation Plan

#### Phase 1: `--no-retry-429` and named 429 errors
**Model:** sonnet
- `Cli.no_retry_429`, resolved in `Config::load` (flag > `DRATA_NO_RETRY_429`), passed by `lib.rs::run` through `with_retry_429`
- `main.rs`: a `Config::load` error goes through `exit_code`
- Client field `retry_429`; effective-policy rule in `send_inner`'s 429 branch and in `send_multipart`'s
- `Retry-After` read before `read_response`; `wrap_err` message on the `Never` path; real send count and `Retry-After` on the exhausted path
- `retry_never_sends_once`: assert on `format!("{err:#}")`
- `after_help` gains `DRATA_NO_RETRY_429`
- **Success criteria:**
  - `client::tests::no_retry_429_returns_429_without_sleeping` (mock 429, `Retry-After: 120`): 1 request received, under 2s elapsed, `err.to_string()` contains `429` and `Retry-After: 120s`, and `downcast_ref::<ApiError>()` is `Some`
  - `client::tests::no_retry_429_multipart_sends_once`: 1 request received
  - `tests/ratelimit.rs::no_retry_429_env_fails_fast`: the binary with `DRATA_NO_RETRY_429=1` exits 1, stderr contains `Retry-After: 120s`, stderr lacks `drata: rate limited, waiting`. `tests/ratelimit.rs::bad_no_retry_429_env_exits_2`: `DRATA_NO_RETRY_429=maybe` exits 2 and wiremock gets 0 requests

#### Phase 2: the bucket, its file store, and the seam
**Model:** opus
- `src/client/budget.rs` (`take`, `State`, `Budget::acquire`), tests in `src/client/budget/tests.rs`
- `config::xdg_cache_dir`
- `DrataClient::transmit` and `with_budget`; both send loops call `transmit` once per attempt
- `lib.rs::run` builds a `Budget` at the default 250/min, keyed from backend and lowercased region, and attaches it. This keeps the module reachable under `#![deny(dead_code)]`
- Every binary-test helper that sets `XDG_CONFIG_HOME` also sets `XDG_CACHE_HOME` to its tempdir, so tests never touch the developer's bucket
- **Success criteria:**
  - `budget::tests` with fixed `now_ms`: a full bucket admits the burst then waits; refill after 60s at 250/min caps at the burst; a clock moved back gives no refill and a wait of at most one token interval; a rate of 5/min has a burst of 5
  - `budget::tests::corrupt_state_is_an_error_not_unlimited`: garbage in the state file makes `acquire` return an error naming the path, and the file is left as found. `budget::tests::two_budgets_on_one_dir_share_the_bucket`: two `Budget`s on one tempdir, polled together, admit exactly the burst immediately in total
  - `tests/ratelimit.rs::run_attaches_the_budget`: after one command with `--region EU`, `<XDG_CACHE_HOME>/drata/budget/drata-eu.json` exists

#### Phase 3: the rate flag, and the old pacing removed
**Model:** opus
- `Cli.requests_per_minute` (clap range 1 to `500 - BURST`), resolved in `Config::load` (flag > `DRATA_REQUESTS_PER_MINUTE` > 250), passed to the `Budget`
- Remove `MIN_PAGE_INTERVAL`, the `page_interval` field, `with_page_interval`, the pacing sleeps in the three drains, and `page_requests_are_paced_under_the_rate_limit`. Its role moves to the binary test below
- `after_help` gains `DRATA_REQUESTS_PER_MINUTE`
- **Success criteria:**
  - `tests/ratelimit.rs::two_processes_share_one_budget`: two `drata` processes, one shared `XDG_CACHE_HOME`, `--requests-per-minute 60`, each draining an 8-page cursor list against wiremock. Both exit 0; wiremock gets exactly 16 requests; elapsed is at least 5.5s (6 requests past the burst of 10, at 1s each), far above unbudgeted debug latency. Removing the `acquire` call in `transmit` is run once and recorded in the implementation notes, with the failing output
  - `tests/ratelimit.rs::unwritable_cache_fails_closed`: a regular file where `<XDG_CACHE_HOME>/drata` must go (it fails as root too) makes the binary exit 1, stderr names the path, and wiremock gets 0 requests
  - `tests/ratelimit.rs::bad_rate_exits_2`: `--requests-per-minute 501` and `DRATA_REQUESTS_PER_MINUTE=0` each exit 2, and wiremock gets 0 requests

#### Phase 4: docs
**Model:** sonnet
- README pacing paragraph (the one naming `MAX_RETRY_DELAY_SECS`): the shared budget, its flag and env var, the host-only scope, `--no-retry-429`. Names symbols, no numbers (`rules/general.md`)
- Module docs in `src/client/cursor.rs` that mention page pacing
- Fix comments that call the budget "spacing": the burst admits 10 at once, then refills at the rate
- **Success criteria:**
  - `rg -n 'MIN_PAGE_INTERVAL|page_interval|400/min' src README.md` returns no matches
  - `rg -o 'requests-per-minute|DRATA_REQUESTS_PER_MINUTE|no-retry-429|DRATA_NO_RETRY_429' README.md | sort -u | wc -l` prints 4 (each name documented; counts names, not lines)
  - `otto ci` exits 0

## Acceptance Criteria

- [ ] `drata --help | rg -c 'no-retry-429|requests-per-minute|DRATA_NO_RETRY_429|DRATA_REQUESTS_PER_MINUTE'` prints `4` or more
  - Observed on main: no output, exit 1 (0 matching lines)
- [ ] `drata --no-retry-429 user list` parses the flag (no `unexpected argument`)
  - Observed on main: `error: unexpected argument '--no-retry-429' found`, exit 2
- [ ] `cargo test --test ratelimit` passes, and it includes `two_processes_share_one_budget`, `unwritable_cache_fails_closed`, `no_retry_429_env_fails_fast`, `bad_rate_exits_2`
  - Observed on main: `tests/ratelimit.rs` does not exist. Cannot run until Phases 1 to 3
- [ ] `cargo test --lib client::budget` passes, and it includes `corrupt_state_is_an_error_not_unlimited`
  - Observed on main: `src/client/budget.rs` does not exist. Cannot run until Phase 2
- [ ] `rg -c 'MIN_PAGE_INTERVAL|page_interval' src` returns no matches
  - Observed on main: 14 matching lines across 8 files (`src/client.rs` 5, `cursor.rs` 2, `client/tests.rs` 2, and 1 each in `next.rs`, `pages.rs`, `cursor/tests.rs`, `next/tests.rs`, `pages/tests.rs`)

## Resolved Decisions

- 2026-12-16, author agent: **no config file layer.** drata has no config file; `--config` is reserved, and `credentials.json` holds secrets. A per-profile key there would mix tuning into the credentials file. A new `drata.yml` needs a YAML crate and was not asked for. Precedence is flag > env > default
- 2026-12-16, author agent: **budget attached in `run()`, not in `DrataClient::new`.** In `new`, all 60 in-process `DrataClient::new` test sites would share the developer's bucket. `run_attaches_the_budget` keeps "every binary request is budgeted" tested
- 2026-12-16, author agent: **corrupt state is a loud error, not a wait.** Writes are atomic, so corruption means a bug or a human edit; the error names the file and the fix
- 2026-12-16, author agent: **key per backend and region,** as the handoff's design note says. Whether Drata's regional hosts share one per-IP counter is undocumented; only `us` is in use
- 2026-12-16, author agent: **`MIN_PAGE_INTERVAL` retired.** Keeping it beside the budget encodes one limit twice. Library callers that build a `DrataClient` directly lose drain pacing; drata-cli has no library consumers outside its binary and tests
- 2026-12-16, author agent: **no budget opt-out.** See Non-Goals
- 2026-12-16, panel round 1 (both seats agree): **one token per attempt, retries included**
- 2026-12-16, panel round 1, Staff Engineer: **the two-process test asserts counts plus a 5.5s floor at 60/min,** not a 1.8s floor at 600/min (outside the valid range, and within reach of debug latency)
- 2026-12-16, panel round 1, deferred with reasons:
  - a 10-request burst tripping a sub-minute WAF (Architect): no evidence. Unpaced single calls and 4 processes at 150ms already burst harder; the observed 429s came from sustained 550 to 750/min. Watch the live shakedown
  - thundering herd on the lock (Architect): a few local processes, 50ms retry, microsecond critical section. Revisit if measured
  - state file version skew (Architect): two fields; the corrupt error names the fix
  - waiter fairness (Staff Engineer): noted in Architecture; the caller's timeout is the backstop
  - a stalled 429 body hitting the 30s request timeout in `read_response` (Staff Engineer): an edge the existing timeout already bounds

- 2026-12-16, implementation audit (round 2), folded in:
  - M1: a backward clock with an empty bucket stalled every process, because `take_locked` skipped the write on `Wait` and lost the re-anchor. The store now writes on a re-anchor, and a store-level test covers it
  - C1: a non-UTF-8 `DRATA_NO_RETRY_429` or `DRATA_REQUESTS_PER_MINUTE` is a `UsageError`, not "unset"
  - C2: every binary-test helper removes both new env vars, so a developer's shell cannot slow or break unrelated tests
  - C3: the rate's maximum drops to `500 - BURST`, so the burst cannot push a window past Drata's limit. The README says the bucket is per user
- 2026-12-16, implementation audit (round 2), deferred with reasons:
  - `verify` re-sends a cleanup DELETE after a failed DELETE, including a 429 under `--no-retry-429`: a pre-existing, best-effort cleanup in a manual harness, not a transport retry. Revisit if `verify` runs on a schedule
  - `bulk.rs` drops the `Retry-After` wrapper when a 429 body parses as per-item rows: the 429 is still named; no evidence Drata sends such a body. Revisit if a log shows one
  - extra tests beyond the three required mutations are not all mutation-recorded; the required three are
  - `DRATA_REQUESTS_PER_MINUTE=1` with a short `--timeout` times out: the expected interaction of a tiny rate with a caller timeout

## Alternatives Considered

### Limiter in each caller
- **Description:** `soc2-policy-docs` throttles its own `drata` calls
- **Pros:** no CLI change
- **Cons:** every caller re-solves it; callers cannot see each other
- **Why not chosen:** Scott, 2026-12-16: only the CLI sees every request on the host

### A daemon or Unix socket that owns the budget
- **Description:** a long-lived process hands out tokens
- **Pros:** exact fairness, no file I/O per request
- **Cons:** a service to run, start and supervise for a CLI
- **Why not chosen:** a locked file gives the same guarantee with no process to manage

### A per-process limit set to 500/N
- **Description:** each process paces itself to a fraction of the limit
- **Cons:** N is unknown to a process; idle siblings waste budget
- **Why not chosen:** does not meet G1

## Technical Considerations

### Dependencies
- None added. std `File::try_lock` (Rust 1.89+); tokio, serde_json, eyre already direct
- Dev: `tempfile`, `wiremock`, already present

### Blast Radius
- This repo: CLI flags, `src/client`, `src/config.rs`, `src/lib.rs`, `src/main.rs`, README. drata-cli has no MCP server and is outside `rules/fleet-plugins.md`
- Ship order: this release first, then `soc2-policy-docs`
- `soc2-policy-docs` follow-up (separate tracked work in that repo, its policy to set):
  - `bin/page-refresh` passes `--no-retry-429` and counts a 429 as a skipped cycle
  - `bin/page-refresh` retries any non-124 failure once after 2s. A named 429 exits 1, so that retry would start a whole second pull; it must skip the retry on a 429
  - One paced pull: about 376 requests at 250/min, about 90s, under `timeout 150`
  - Two pulls at once: `soc2-daily-reply.timer` fires at 09:00 PT on weekdays, and `bin/daily-reply` runs `timeout 240 bin/acks`, a full pull. `soc2-page-refresh.timer` also fires at 09:00. Two pulls need about 180s of admissions, past page-refresh's `timeout 150`. Today this overlap fails on 429s (the 9:22 PM class); after this change it fails on the timeout instead. The follow-up must stagger the timers or serialize the pulls
  - `PARALLEL` stops mattering for the rate

### Performance
- Per admitted request: one lock, one small read, one atomic write. A `Wait` writes nothing. Microseconds next to a network round trip
- Sequential requests inside a process (no concurrent sends in `src/`), so the lock sees only cross-process contention

### Security
- The state file holds a count and a timestamp, no secrets
- `~/.cache` is per user, so two users on one host keep separate budgets. Noted, not solved

### Testing Strategy
- Pure math with a fixed clock; store tests on tempdirs; binary tests with separate processes and wiremock
- Each new test is broken on purpose once and seen to fail, recorded in the implementation notes: remove `acquire`, map corrupt to a full bucket, drop the `Never` override

### Rollout Plan
- Gated repo (`bump --gates`: `classic_protection, workflows`): `/plan:release` -> `bump release` on the branch -> `/pr:create` -> merge -> `bump finish`
- Prove live with the installed binary on ripr: two parallel loops of 20 `drata user assigned-policy list <id>` calls each. 40 requests at 250/min with a burst of 10 take at least about 7s; then read `~/.cache/drata/budget/drata-us.json`

## Risks and Mitigations

| Risk | Likelihood | Impact | Mitigation |
|------|------------|--------|------------|
| A process dies holding the lock | Low | Low | flock releases on process exit |
| Clock jumps backward | Low | Low | no refill, re-anchor; wait at most one token interval |
| Paced pulls exceed the caller's timeout | Med | Med | one pull fits in 150s; the 09:00 overlap does not, handed to the `soc2-policy-docs` follow-up |
| Corrupt state blocks every run until deleted | Low | Med | atomic writes; error names the file and the fix |
| Other hosts on the same IP | Low | Med | out of scope; stated in README |
| Two processes share one file with different `--requests-per-minute` | Low | Low | each refills at its own rate; the bucket never holds more than the burst, so the combined rate stays at or under the faster setting |

## Open Questions

None.

## References

- `docs/handoff/shared-rate-limiter-and-429-flag.md`: evidence, log commands, design notes
- `docs/shakedown-v0.2.0.md`: the `Retry-After: 162` finding behind `MAX_RETRY_DELAY_SECS`
- Panel round 1 synthesis: `~/.cache/review-panel/runs/4be36355/synthesis.md`
- `~/repos/tatari-tv/persona/mcp/src/rate.rs`: token-bucket math
- `~/repos/tatari-tv/slack-cli/src/slack/follow_ups.rs`: sibling lock file, timed acquire, atomic write
- `~/repos/tatari-tv/clyde/sessions/src/lock.rs`: std `File::try_lock`
