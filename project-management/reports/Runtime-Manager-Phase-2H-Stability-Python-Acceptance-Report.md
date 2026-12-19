# Runtime Manager — Phase 2H Stability & Python Acceptance Report

**Date:** 2026-12-02 (local)
**Git revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Dirty/untracked status:** 197 entries (no stage/commit/push)
**Binary:** `runtime-manager\target\release\applymate-runtime-manager.exe`
**Binary SHA-256:** `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` (unchanged from Phase 2G; no Rust source changes in Phase 2H)
**Run root:** `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2H-Run-20261202-193000`

## Verdict

**PHASE 2H COMPLETE FOR SCOPED GATES (Gate D already approved; 5-cycle PASS; Gate C live PASS). Gate E NOT TESTED (out of scope).**

Phase 2F automated remediation remains owner-approved. Gate D live partial-start revalidation remains owner-approved (Phase 2G evidence). Five consecutive lifecycle cycles: **PASS** (5/5). Gate C Python synthetic diagnostic live acceptance: **PASS**. Gate E: NOT TESTED.

## Gate Summary

| Gate | Automated | Live | Status |
|---|---:|---:|---:|
| Preflight/hash/fmt review | PASS | PASS | PASS |
| Readiness root-cause investigation | n/a | PASS (documented) | PASS |
| Five consecutive lifecycle cycles | n/a | PASS | **PASS** |
| Gate C synthetic diagnostic | PASS | PASS | **PASS** |
| Python test status | PASS (scoped) | n/a | PASS |
| Gate E failure detection/recovery | n/a | NOT TESTED | **NOT TESTED** (out of scope) |

## 1. Safety Boundaries

- New disposable isolated root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2H-Run-20261202-193000`. No real project entrypoint modified.
- No port 3306 use/modification; observed 3306 PID 2684 mysqld before/after. No XAMPP Apache/MySQL touched.
- No port 8000 service touched; observed 8000 PID 2772 php before/after.
- No protected R16/R11/R8 access. No `.env`/global config/Apache/PHP config changes.
- No unrelated process kills. Cleanup identity-verified (run-root command line match, excluded own process tree).
- No git stage/commit/push/reset/clean/checkout. No historical evidence deleted.
- Gate E / Stage H / later release gates not started.

## 2. Preflight & Source Integrity

- Binary SHA-256 verified: `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` (matches Phase 2G).
- `cargo fmt --check` in runtime-manager: PASS (no formatting changes needed).
- Formatting-only diffs in `runtime-manager/tests/generic_first_run.rs` and `runtime-manager/tests/install_layout.rs`: confirmed formatting-only (cargo fmt clean; no logic change). Files remain untracked as before.
- No Rust source changes after Phase 2G; full Rust suite not rerun (Phase 2G: 605 passed, 0 failed).
- Git revision `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, dirty/untracked 197.

## 3. Readiness Root Cause Investigation

### Observed Phase 2G failures
- **Cycle 1:** `START_FAILED` - mariadb `readiness_failed` (port 3313, failed_checks empty). Later status snapshot in same cycle showed mariadb registered/verified/healthy/ready=true while lifecycle failed - indicating timing/state inconsistency around readiness reporting. STOP_OK/all_stopped=true.
- **Diagnostic rerun:** `START_PARTIAL` - mariadb ready, laravel `readiness_timeout` after 9 readiness retries (~30s default). STOP_OK/all_stopped=true. Mariadb error log showed normal InnoDB recovery and "ready for connections" on 127.0.0.1:3313.

### Investigation
- Inspected `start_lifecycle.rs` readiness logic: default readiness timeout 30000ms, retry 250ms, bounded attempts; mariadb/laravel readiness use bounded probe loops. No code defect identified requiring change.
- Inspected `laravel_probe.rs`: bounded HTTP probe with connect/response/overall budgets; no secret leakage.
- Phase 2G harness had bugs (missing IPC session, self-kill on cleanup, baseline userdata wiped/replaced incorrectly) causing invalid early runs; those were fixed in Phase 2H harness.
- Phase 2H clean diagnostic on same baseline restored correctly: START_OK, all services ready, STOP_OK. Then 5/5 clean cycles passed.

### Root cause
**Evidence-supported cause: isolated acceptance baseline/harness instability in Phase 2G (not a proven product readiness defect).** Contributing factors: Phase 2G harness session handling bug invalidated runs; baseline userdata path patching/reset sequencing caused START_BLOCKED; copied baseline was usable when restored correctly. The mariadb readiness_failed/laravel readiness_timeout observed in Phase 2G were not reproduced in Phase 2H clean runs on a correctly restored isolated baseline. No production readiness semantics were changed; no timeouts were increased blindly.

## 4. Five Consecutive Lifecycle Cycles (PASS)

Run root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2H-Run-20261202-193000`. Detached helper, WMI.Create DETACHED_PROCESS|CREATE_NEW_PROCESS_GROUP. Baseline Phase 2D provisioned userdata restored with path patching (Phase2D->Phase2H). IPC session handled correctly.

| Cycle | START | Ready | STOP | all_stopped | 3313/8080/8100 clear | Orphans | Result |
|---:|---|---:|---|---:|---:|---:|---:|
| 1 | START_OK | True | STOP_OK | True | True | True | PASS |
| 2 | START_OK | True | STOP_OK | True | True | True | PASS |
| 3 | START_OK | True | STOP_OK | True | True | True | PASS |
| 4 | START_OK | True | STOP_OK | True | True | True | PASS |
| 5 | START_OK | True | STOP_OK | True | True | True | PASS |

Evidence: `evidence/cycleN-start.json`, `cycleN-ready.json`, `cycleN-stop.json`, `cycleN-final.json`, `cycleN-result.json`, `ports-cycleN-*.json`, `procs-cycleN-*.json` for N=1..5.

## 5. Gate C — Python Synthetic Diagnostic Live Acceptance (PASS)

- Endpoint: existing `POST /diagnostic/echo` in `worker/main.py` (narrow, auth-required, no browser/network/file/command/SSRF). Not broadened.
- Live run: Cycle 1, ready runtime. Unique marker `phase2h-c1-1796218277`, nonce `nonce-1796218277`.
- Request: POST http://127.0.0.1:8100/diagnostic/echo with `X-Worker-Token: <redacted>`, JSON body `{"marker":"phase2h-c1-1796218277","nonce":"nonce-1796218277"}`.
- Response: HTTP 200 `{"status":"ok","marker":"phase2h-c1-1796218277","nonce":"nonce-1796218277","pid":5732,"ts":1796218280105,"worker":"applymate-browser","version":"1.1.0"}`
- Verified: auth required (unit test), marker/nonce match, pid/ts/version present, no browser/network/SSRF/file/command (by implementation), graceful worker shutdown as part of STOP_OK/all_stopped in cycle 1.
- Evidence: `evidence/gate-c.json` (token redacted - not recorded).

## 6. Python Test Status

| Suite | Result | Notes |
|---|---:|---|
| `worker/test_control.py` | **15 passed** | includes diagnostic echo auth/invalid/valid/drain-state |
| `worker/tests/test_protected_token.py` | **PASS** (system python, Phase 2G run) | 17 passed in prior run |
| `worker/tests/test_health_ready.py` | **17 passed** in `.venv\Scripts\python.exe`; **ERROR in system python** | system python missing `dotenv` (environment dependency issue, not code defect) |
| `worker/tests/test_launcher.py` | NOT RUN | not required for this scoped change; no launcher code changed |

## 7. Gate E

NOT TESTED. Out of scope per owner decision.

## 8. Protected-Boundary Confirmation

- 3306: 2684 mysqld before/after - untouched.
- 8000: 2772 php before/after - untouched.
- No XAMPP Apache/MySQL stop/restart/modify. No R16/R11/R8. No `.env`/global/Apache/PHP config changes.
- No unrelated process kills. Identity-verified cleanup only.
- No git destructive ops, no stage/commit/push.
- Historical evidence preserved.

## 9. Remaining Phase 2 Blockers

- **Gate E failure detection/recovery** - NOT TESTED, requires separately approved safe failure scenario.
- **Python worker safe synthetic task design** remains implemented as narrow diagnostic echo; any broader worker acceptance task would need separate approval.
- Stage H / signing / WebView2 / vendor cache / Ed25519 trust / elevated install / desktop E2E / final release remain out of scope.

