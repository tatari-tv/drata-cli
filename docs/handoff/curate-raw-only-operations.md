# Curate the 81 raw-only Drata v2 operations

Branch: main

## Next action

Run `/plan:create` for a design doc at `docs/plan/<date>-curate-raw-only-operations.md`. It covers every one of the 81 operations below as a typed command. Phase 1 is `drata user assigned-policy list` and `drata user assigned-policy acknowledge`.

## Why this exists

- Scott wants drata-cli fully featured: every Drata v2 REST operation gets a typed command, and no operation stays reachable only through `drata raw`.
- On 2026-12-13 he found that acknowledging a policy needs `drata raw POST /users/{userId}/assigned-policies/{policyId}/action-acknowledge`. The CLI has no typed command for it.
- The cause is the Non-Goals entry in `docs/plan/2026-11-05-drata-v2-endpoint-coverage.md`: "Curating the 81 ops that existed in June and are still raw-only ... Not in the ask. Parked: curate on request". Its Resolved Decisions entry is "2026-11-05, author". The author made that call, not Scott. This handoff is the request.
- Why CI is green anyway: `tests/coverage.rs` passes any operation reachable through `raw`, and `CURATED_FLOOR` is 227. So 81 raw-only operations never fail a test.

## State at writing (2026-12-13)

- Repo: `main` at `8c41c00` ("SRE-4429: Print an anchored build version from drata --version (#23)"). Clean tree. Installed: `drata v0.3.3`.
- No branch, PR or commit exists for this work yet.
- Coverage: 308 operations in `spec/drata-openapi-v2.json`, of which 227 are curated and 81 are raw-only.

Probe that re-derives the 81 (run from the repo root):

```
python3 - <<'EOF'
import json,re
spec=json.load(open("spec/drata-openapi-v2.json"))
ops=[(m.upper(),p,v.get("summary","")) for p,d in spec["paths"].items() for m,v in d.items() if m in("get","post","put","patch","delete")]
t=open("tests/commands/table.rs").read()+open("tests/commands/vendor.rs").read()
cur=set(re.findall(r'row\(\s*"([A-Z]+)",\s*"([^"]+)"',t))
miss=sorted([o for o in ops if (o[0],o[1]) not in cur],key=lambda x:(x[1],x[0]))
print(len(ops),len(cur),len(miss))
for m,p,s in miss: print(f"{m:6} {p}  | {s}")
EOF
```

Expected first line: `308 227 81`.

## The 81 operations, by area

- **Users (6):**
  - `GET /users/{userId}/assigned-policies`
  - `POST /users/{userId}/assigned-policies/{policyId}/action-acknowledge`
  - User documents: list, get, upload, delete.
- **Policies (6):**
  - `POST /policies/{policyId}/actions`: perform a policy action.
  - Approval configuration: get, add, update, remove.
  - `PUT /policies/{policyId}/owner`
- **Custom connections (18):**
  - Connection get, list, create, update, delete.
  - Devices: upsert, delete.
  - HRIS user identities: list, get, upsert, delete.
  - Custom data records: list, upsert, update, delete.
  - Sessions: list, upsert, action.
- **Workspace (24):**
  - Control notes (5): list, get, create, update, delete.
  - Control owners (4): list, add, modify, delete.
  - Tasks (6): list, get, create, update, action, upcoming.
  - Framework requirements (4): list, update, create, update legacy.
  - Audit requests (2): list, get.
  - Control action and reset mappings (2).
- **Risk (10):**
  - Risk notes (5).
  - Risk documents (3): list, get, delete.
  - Risk library (2): list, get.
  - `POST /risk-library/action-copy`
- **Vendors (7):**
  - Vendor types (4).
  - Vendor documents: list, get.
  - `GET /vendors-stats`
- **Other (10):**
  - Device documents (3).
  - Connection devices and vendor mapping, get and put (3).
  - Event PDF download jobs, create and get (2).
  - `POST /background-checks`
  - `POST /personnel/actions`

The probe above prints the exact method, path and summary of each.

## Read first, in order

1. `docs/plan/2026-11-05-drata-v2-endpoint-coverage.md`: the pattern to copy. Read its phasing, Appendix A layout, Testing Strategy, and the Non-Goals entry this work reverses.
2. `tests/coverage.rs`: `CURATED_FLOOR` (227) and `EXPECTED_OPERATIONS` (308). The goal state is floor == 308, so raw-only drops to 0.
3. `tests/commands/table.rs` and `tests/commands/vendor.rs`: the command table. A row proves that a command parses, dispatches, and hits the method + path on the wire.
4. `src/resources/user.rs`: the module Phase 1 extends. Its doc comment says "read-only; no create/update/delete curated here".
5. `src/resources/policy.rs`: the model for a mutating verb (`ConfirmFn`, `--allow-writes`, `--yes`).
6. `README.md` "Tags deferred to raw-only": every entry there goes away as its area is curated.

## Constraints to carry into the design

- **Acknowledge acts for any user.** The endpoint takes any `userId`, so a write key can acknowledge policies for anyone. The design must decide how the command guards this: confirm prompt text, and possibly defaulting `userId` to the key's own user.
- **Body for acknowledge:** `UserPolicyAcceptRequestPublicV2Dto`. `acceptedAt` is required and must be within the last year. `details` is optional free text.
- **Permission:** "User Policies: Acknowledge User's Assigned Policy" (`x-drata-permissions: user-policies-acknowledge-policy-version`).
- **The key is read-only.** `drata whoami` shows `writes: disabled` for the `default` profile. Wire tests use wiremock. Live write verification needs a write-enabled key from Scott.
- **Downstream caller:** `bin/checks/acks.py` in `tatari-tv/soc2-policy-docs` calls `drata raw GET /users/{id}/assigned-policies` with cursor pagination. A typed `assigned-policy list` should keep the same JSON shape so that caller can switch to it.
- **No version in docs:** don't name the release this will ship in. Add "Shipped in" after the tag exists.

## Blockers

- None for the design and the wire-tested build.
- Live verification of mutating commands is blocked on a write-enabled credential. Probe: `drata whoami | rg writes`.

## Suggested skills

- `/plan:create`: the design doc.
- `/plan:review`: a panel round on the doc.
- `/plan:build`: phased implementation.
- `/plan:release`: ship it (`bump --gates` decides the path).
- `cli-shakedown`: after the release.
