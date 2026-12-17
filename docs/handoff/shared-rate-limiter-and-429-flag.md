# Handoff: a shared, cross-process rate limiter and a no-retry-429 flag

Branch: main

## Next action

Write a planning doc (`/plan:create`) for two changes to `src/client.rs`, then build them:

1. **A request budget shared by every `drata` process on the host.** Drata allows 500 requests per minute per source IP, counted across all callers, not per key. Today `MIN_PAGE_INTERVAL` paces only the pages of one cursor drain inside one process, so N processes in parallel send N times the rate.
2. **A way for the caller to refuse the 429 retry.** `Retry429::Never` exists internally; there is no flag or env var for it. A batch caller such as `soc2-policy-docs`'s `bin/page-refresh` would rather fail the run at once and skip a cycle than sleep up to `MAX_RETRY_DELAY_SECS` (300s) inside a 150s limit.

Scott's call, 2026-12-16: the limiter belongs here, not in the callers, because only the CLI sees every request on the host. The run policy (what a skipped cycle means, how often to pull) stays in `soc2-policy-docs`.

## Read first

1. `src/client.rs`: the constants block (`MAX_RETRY_ATTEMPTS`, `DEFAULT_RETRY_DELAY_SECS`, `MAX_RETRY_DELAY_SECS`, `REQUEST_TIMEOUT_SECS`, `MIN_PAGE_INTERVAL`), `enum Retry429`, the 429 branch in `send_inner` and its multipart twin, and `announce_retry`.
2. `docs/shakedown-v0.2.0.md`: the `Retry-After: 162` finding that set the 300s cap.
3. The caller: `~/repos/tatari-tv/soc2-policy-docs/bin/checks/acks.py` (`PARALLEL = 4`, the `ThreadPoolExecutor` over `drata user assigned-policy list <id>`, one call per person) and `bin/page-refresh` (the pull, its `timeout 150`, the retry and the 3-in-a-row alert).
4. Drata's limit: [developers.drata.com/api-docs](https://developers.drata.com/api-docs/) and [help.drata.com 6695964](https://help.drata.com/en/articles/6695964-drata-public-api), "500 requests / minute per unique source IP". Neither documents the 429 body or `Retry-After` semantics.

## State at writing (2026-12-16, 9:25 PM PST)

- `drata-cli` `main` at `1745163`, clean; installed binary `drata v1.0.0`. No branch, no PR for this work.
- Caller: `soc2-policy-docs` `main` at `c419365` (merged as https://github.com/tatari-tv/soc2-policy-docs/pull/21; the page-refresh retry landed in https://github.com/tatari-tv/soc2-policy-docs/pull/20). Its live checkout is what the `soc2-page-refresh` (every 5 min) and `soc2-daily-reply` (9:00 AM PT weekdays) systemd user timers on ripr run.

## Evidence

Load from one pull, measured: about 371 `user assigned-policy list` calls plus 5 list calls, 4 at a time. A whole `page-refresh` run takes 30 to 42s of wall clock (`Consumed ... over 30.002s wall clock` in the unit's journal), so roughly 550 to 750 requests a minute in a burst every 5 minutes. That is over the 500/min limit on its own, before any other caller on the same IP.

Failures on 2026-12-16 (14 failed `soc2-page-refresh` runs, 6 ntfy alerts sent, 8 suppressed by the 1-hour window):

- 1:23 PM PST: `bin/acks (exit 124, 124 is the 180s limit):` with no cause line.
- 2:25 PM and 2:31 PM PST: `drata user assigned-policy list 32` (and `77`): `HTTP request failed ... error sending request for url (https://public-api.drata.com/public/v2/users/32/assigned-policies?size=500) ... operation timed out Location: src/client.rs:447:41`. That is `REQUEST_TIMEOUT_SECS` (30s) on the send, not a 429.
- 3:57 PM to 8:42 PM PST: 10 failures with no reason logged. A `soc2-policy-docs` bug (a `grep` under `pipefail`) discarded the cause; fixed in `006c718`, live since about 9:13 PM. Their causes are not recoverable.
- 9:22:34 PM PST: `page-refresh: pull failed (1 in a row; alert at 3), page keeps its last data: bin/acks (exit 124, 124 is the 150s limit):`, while a second pull (a `bin/daily-reply --print` dry run) ran beside it. Two pulls on one budget.
- 9:27 PM and 9:32 PM PST: two more exit 124 pulls; the third in a row fired the ntfy alert. A dry run of `bin/daily-reply --print` started 9:23 PM timed out on all of its tries too.
- 9:33 PM PST, one single call with nothing else running: `timeout 45 drata company get` printed `drata: rate limited, waiting 207s before retry 1/3`. Drata was answering every request from this IP with a 429 and a `Retry-After` of about 200s. The timer was stopped at 9:35 PM PST; its last pull ended by 9:37:34 PM. At 9:50 PM PST, a single `drata company get` succeeded with no 429. The block cleared after about 13 minutes of silence, which fits each new request extending it, but does not prove it. The timer was then moved to weekdays 6 AM to 5 PM PT (https://github.com/tatari-tv/soc2-policy-docs/pull/22).
- An ad hoc parallel run of `drata user document list <uid> --type SEC_TRAINING` (4 at a time, alongside the timer) printed `drata: rate limited, waiting 170s before retry 1/3`: a confirmed 429 with a `Retry-After` near 170s.

A diagnosability gap to close while here: an exit 124 from `timeout` kills `bin/acks` before the CLI's `drata: rate limited, waiting ...` line reaches the caller's stderr file, so a 429 wait looks like a silent hang. A caller that can opt out of the retry (change 2) turns that into a named, immediate error.

## Where the logs are

These are on ripr and age out; re-run the commands rather than trusting the excerpts above.

- Every run's one-line result: `journalctl --user -u soc2-page-refresh.service --since 2026-12-16 -o short-iso | grep 'page-refresh\['`
- Failed runs: `journalctl --user -u soc2-page-refresh.service --since 2026-12-16 -o short-iso | grep 'status=1/FAILURE'`
- ntfy alerts sent and suppressed: `journalctl --user -u 'notify-failure@*' --since 2026-12-16 -o short-iso | grep notify-failure:`
- Last failed pull's stderr (overwritten every run): `~/.local/state/soc2-policy-docs/page-refresh/acks.err`, and for the daily reply `~/.local/state/soc2-policy-docs/daily-reply.acks.err`
- Failed pulls keep their partial data: `ls -d ~/.cache/soc2-policy-docs/acks/*.partial` (27 on 2026-12-16 evening). A `.partial` holding only an empty `assigned/` died on its first call (`drata personnel list --expand complianceChecks`).

## Design notes to settle in the planning doc

- **Where the budget lives:** a token bucket in a state file under `~/.cache/drata/` (XDG cache), keyed by region, guarded by an advisory file lock, consumed before every request (single calls and every page of a drain). It covers one host; another host behind the same egress IP still shares Drata's budget unseen. Say so in the doc, do not solve it.
- **Rate:** a default well under 500/min (Scott discussed 250/min, leaving half for other callers), configurable through the CLI's normal config and an env var, per `rules/general.md` precedence.
- **Fail closed:** an unreadable or corrupt state file must not mean "unlimited". Decide between waiting and a loud error.
- **The flag:** name it in the house CLI style (`rules/cli.md`), for example `--no-retry-429` plus an env var, mapping onto `Retry429::Never`. The error it returns names the 429 and the server's `Retry-After`.
- **Tests that bite:** two processes (or two clients on one state file) together stay under the budget; a corrupt state file does not unlock the limit; the flag returns the 429 without sleeping. Break each and watch it fail.
- Siblings: other tatari-tv CLIs share auth and flag semantics (`rules/fleet-plugins.md` if this repo is in scope there); check whether a shared limiter already exists in one of them before inventing one.

## After the release (in soc2-policy-docs, not here)

- `bin/page-refresh` passes the new flag (or env var) and counts a 429 as a failed pull that skips this cycle.
- `PARALLEL` in `bin/checks/acks.py` stops mattering for the rate; leave it, or drop it to 1.
- The pull's `timeout 150` may need to grow once a pull is paced (about 376 requests at 250/min is about 90s).
- Later, and only if paced pulls are still heavy: re-pull fully-done people hourly rather than every 5 minutes.

## Blockers

None known. Probe before starting: `drata --version` (expect `v1.0.0` or later) and `git -C ~/repos/tatari-tv/drata-cli log --oneline -1` (expect `1745163` or a descendant).

## Suggested skills

- `plan:create` for the planning doc, then `plan:review` and `plan:build`
- `plan:release` to ship it (this repo has a version line: `Cargo.toml` at `1.0.0`)
- `cli-shakedown` against the installed binary after release
- `pr:create` and `pr:watch` for the PR
