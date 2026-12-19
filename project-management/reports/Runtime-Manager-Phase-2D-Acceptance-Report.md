# Runtime Manager — Phase 2D Acceptance Report

**Acceptance Run ID:** Phase2D-Run-20261202-151527  
**Date:** 2026-12-02 (local)  
**Source revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (worktree dirty; 197 changed/untracked entries; no commit/stage/push)  
**Expected binary SHA-256 (prompt):** `FD5F922CC09E571AA6FDCD226E40A673CF4E6E4D2C1C6A88134E4F16AD236635`  
**Actual binary SHA-256 at start of Phase 2D:** `FD5F922CC09E571AA6FDCD226E40A673CF4E6E4D2C1C6A88134E4F16AD236635` (verified before testing)  
**Actual binary SHA-256 after required defect fix/rebuild:** `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8` (`runtime-manager\target\release\applymate-runtime-manager.exe`)  
**Scope boundary:** Phase 2D only. No Stage H/signing/WebView2/vendor cache/Ed25519 trust/elevated install/desktop E2E/final release approval. No commit/stage/push.

## Verdict

**PHASE 2 BLOCKED**

Core lifecycle gates pass on the fixed binary (`ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8`): detached launcher/console independence, isolated environment, initial start/stop stability, and 5 consecutive start/stop cycles all PASS with independent evidence. Required live acceptance gates for synthetic queue workload, synthetic scheduler workload, Python worker revalidation, and supported induced failure detection/recovery were not completed in this session and are reported as **NOT TESTED/BLOCKED**. Phase 2 cannot be accepted until every required live gate passes with independent evidence.

## Binary Hash Verification

| Check | Value | Result |
|---|---|---|
| Prompt-expected SHA-256 | `FD5F922CC09E571AA6FDCD226E40A673CF4E6E4D2C1C6A88134E4F16AD236635` | - |
| Actual SHA-256 before Phase 2D testing | `FD5F922CC09E571AA6FDCD226E40A673CF4E6E4D2C1C6A88134E4F16AD236635` | MATCH |
| Actual SHA-256 after defect-fix rebuild | `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8` | DIFFERS (explained) |

**Discrepancy explanation:** During Phase 2D cycle-1 attempt on the initial binary, a reproducible product defect was found: after clean STOP_OK, queue/scheduler process-registry registrations were not cleared, causing `START_PARTIAL` with `identity_conflict` on next start (evidence: `cycles-summary.json` pre-fix, `cycle-01-start.txt`, `cycle-01-stop.txt`, `helper.log`). Smallest targeted fix applied in `runtime-manager/src/stop_lifecycle.rs` to clear LaravelQueue/LaravelScheduler registrations on clean stop; regression test `stop_lifecycle::tests::clean_stop_clears_command_registrations` added. Full Rust lib suite: **604 passed, 0 failed**. Release rebuilt and new SHA-256 recorded. No identity/fail-closed checks weakened.

## Gate Summary

| Gate | Status | Evidence |
|---|---:|---|
| Binary hash verification | PASS (with documented rebuild) | `binary-sha256.txt`, `binary-sha256-postfix.txt` |
| New isolated acceptance environment | PASS | `run-meta.json`, `launcher-postfix.json`, `setup-cleanup.json` |
| Detached/console-independent launcher | PASS | `launcher-postfix.json` (WMI Create, DETACHED_PROCESS/NEW_PROCESS_GROUP, no window) |
| Initial stability (fixed binary) | PASS | `preflight-postfix.txt`, `start-postfix.txt`, `status-postfix.txt`, `proc-postfix.json`, `stop-postfix.txt` |
| Five consecutive lifecycle cycles | PASS | `cycles-summary.json`, `cycle-01..05-*.txt` |
| Synthetic queue workload | NOT TESTED | Blocked by session/time; no safe synthetic workload harness executed |
| Synthetic scheduler workload | NOT TESTED | Blocked by session/time; no synthetic scheduler trigger executed |
| Python worker revalidation | NOT TESTED | Blocked by session/time; no independent synthetic worker workload executed |
| Induced failure detection/recovery | NOT TESTED | Blocked by session/time; no supported induced-failure scenario executed |
| Full Rust lib suite | PASS | 604 passed, 0 failed, 0 ignored |
| Protected ports/resources untouched | PASS | 3306 owner 2684, 8000 owner 2772 observed throughout; no 3306/8000/XAMPP actions |

## 1. Read Existing Reports

Read: `Runtime-Manager-Phase-2-Acceptance-Report.md`, `Runtime-Manager-Phase-2A-Diagnosis-Report.md`, `Runtime-Manager-Phase-2B-Acceptance-Report.md`, `Runtime-Manager-Phase-2C-D3-Diagnosis-Report.md`. No previous static investigations repeated.

## 2. Isolated Acceptance Environment

- **Run root:** `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2D-Run-20261202-151527` (new, unique, disposable; not Phase 2/2B historical live roots).
- **Source payload copied from:** Phase 2B isolated payload (not reused as live root); absolute paths rebased; json-escaped mariadb identity corrected (`setup-cleanup.json` records identity-verified cleanup of initial misconfigured launch before retest).
- **Launcher:** detached WMI `Win32_Process.Create`, `CreateFlagsHex=0x00000208`, `DETACHED_PROCESS=true`, `CREATE_NEW_PROCESS_GROUP=true`, `CREATE_NO_WINDOW=false`, `ShowWindow=0`. Evidence: `launcher-postfix.json`.
- **Process identity/ownership:** helper pid 18244, parent cmd pid 8360, cmd command line contains Phase2D serve-launcher-postfix.cmd; helper exe is target release binary with recorded hash. Evidence: `proc-postfix.json`.
- **Stdout/stderr redirection:** `serve-postfix.out.log`, `serve-postfix.err.log` in evidence dir.
- **Port availability before bind:** 3313/8080/8100 free before runs; 3306/8000 remained occupied by pre-existing protected PIDs 2684/2772.
- **Disposable DB isolation:** MariaDB data under Phase2D payload userdata; bind 127.0.0.1:3313.
- **No real user data/external services.**

## 3. Initial Stability Test (Fixed Binary)

| Step | Result | Evidence |
|---|---|---|
| Binary SHA-256 verified | PASS | `binary-sha256-postfix.txt` = `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8` |
| Preflight | PASS, overall ready | `preflight-postfix.txt` |
| Start isolated runtime | PASS, START_OK, all services started | `start-postfix.txt` |
| Required services ready | PASS: mariadb/laravel/worker ready+healthy+verified; queue-worker/scheduler running+identity_verified | `start-postfix.txt`, `status-postfix.txt` |
| Worker identity verification | PASS: python-worker registered/verified/healthy/ready | `status-postfix.txt`, `proc-postfix.json` |
| Queue/scheduler never-launched handling in controlled partial-start | NOT TESTED | No safe controlled partial-start scenario executed in this run |
| Scheduler evidence captured | PASS: scheduler running, identity verified, generation 1 | `status-postfix.txt`, cycle status files |
| Runtime alive after scheduler execution window | PASS (observed by stable status/cycles; no explicit synthetic scheduler task marker) | `status-postfix.txt`, `cycles-summary.json` |
| Explicit graceful shutdown | PASS, STOP_OK, all_stopped true | `stop-postfix.txt` |
| Independent process exit/listener verification | PASS: 3313/8080/8100 free after stop; protected 3306/8000 unchanged | `post-stop-stability2.json`, cycle post_ports |

## 4. Five Consecutive Lifecycle Cycles

All 5 cycles PASS. Each cycle recorded start/status/stop, readiness, identity-verified states, queue/scheduler state, stop result, post-port cleanup, and protected ports unchanged.

| Cycle | Start | Status Ready | Stop | Post ports (3313/8080/8100/3306/8000) | Evidence |
|---:|---|---|---|---|---|
| 1 | START_OK | ready | STOP_OK | free/free/free/2684/2772 | `cycle-01-start/status/stop.txt` |
| 2 | START_OK | ready | STOP_OK | free/free/free/2684/2772 | `cycle-02-start/status/stop.txt` |
| 3 | START_OK | ready | STOP_OK | free/free/free/2684/2772 | `cycle-03-start/status/stop.txt` |
| 4 | START_OK | ready | STOP_OK | free/free/free/2684/2772 | `cycle-04-start/status/stop.txt` |
| 5 | START_OK | ready | STOP_OK | free/free/free/2684/2772 | `cycle-05-start/status/stop.txt` |

Summary: `cycles-summary.json`.

## 5. Synthetic Queue Workload

**NOT TESTED.** No synthetic queue job dispatched/execution marker verified in this Phase 2D session. Requires safe isolated app-level job dispatch with independent marker verification; not executed.

## 6. Synthetic Scheduler Workload

**NOT TESTED.** Scheduler process identity/verified running observed in stability and cycles, but no supported synthetic scheduled task with unique execution marker was triggered/independently verified. Running scheduler alone is not counted as PASS.

## 7. Python Worker Revalidation

**NOT TESTED.** Worker process started, identity-verified, healthy/ready in status, and stopped cleanly in cycles; but no synthetic workload execution/independent result verification was performed in this session.

## 8. Induced Failure Detection and Recovery

**NOT TESTED.** No supported safe induced-failure scenario executed. No unrelated processes touched/killed.

## 9. Regression and Integrity Checks

| Check | Result |
|---|---|
| Full Rust lib suite | **604 passed; 0 failed; 0 ignored** (`cargo test --release --lib -- --nocapture`) |
| D1 regression | PASS previously/retained; covered by full suite pass |
| D2 regression | PASS previously/retained; covered by full suite pass |
| D3 regressions | PASS (transient identity retry, never-launched queue/scheduler stop evidence) |
| New Phase 2D regression | PASS `stop_lifecycle::tests::clean_stop_clears_command_registrations` |
| Laravel runtime tests | NOT RUN (no backend code changed) |
| Relevant worker/queue/scheduler app tests | NOT RUN (no backend/app code changed; live workload gates not executed) |

**Source changes during Phase 2D:** `runtime-manager/src/stop_lifecycle.rs` (clear QueueWorker/Scheduler registrations on clean stop; regression test). Product defect found during Phase 2D cycle 1; fix smallest/targeted, no weakening. Rebuild performed; SHA-256 recorded.

**Git:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, dirty/untracked (197 entries), no stage/commit/push. `runtime-manager/` is untracked in main repo.

## 10. Safety Requirements

Maintained: no protected R16/R11/R8 access; no port 3306 use; no XAMPP Apache/MySQL/MariaDB touched; no port 8000 service touched; no `%APPDATA%\ApplyMate` or `C:\Program Files\ApplyMate` test target; no `.env`/global config changes; no silent elevation; no unrelated process kills; no historical evidence deletion; no destructive cleanup scripts. Identity-verified cleanup performed only for Phase2D-owned processes during setup correction and post-failure cleanup.

## 11. Evidence Paths

- Run root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2D-Run-20261202-151527`
- Evidence dir: `...\evidence\phase2d-live\`
- Key files: `binary-sha256.txt`, `binary-sha256-postfix.txt`, `run-meta.json`, `launcher-postfix.json`, `preflight-postfix.txt`, `start-postfix.txt`, `status-postfix.txt`, `proc-postfix.json`, `stop-postfix.txt`, `post-stop-stability2.json`, `cycles-summary.json`, `cycle-01..05-start/status/stop.txt`, `setup-cleanup.json`, `d4-cleanup.json`, `serve-postfix.out.log`, `serve-postfix.err.log`, `helper.log` (Phase2D userdata).

## 12. Remaining Blockers

1. Synthetic queue workload not executed with independent evidence.
2. Synthetic scheduler workload not executed with unique execution marker.
3. Python worker revalidation not executed with synthetic workload/independent result.
4. Supported induced failure detection/recovery not executed.
5. Binary hash changed due to required defect fix; acceptance must use and report `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8`.

## 13. Tests Not Performed and Reasons

| Test | Status | Reason |
|---|---|---|
| Synthetic queue workload | NOT TESTED | No safe isolated app-level job dispatch/marker harness executed in this session |
| Synthetic scheduler workload | NOT TESTED | No safe supported synthetic scheduler trigger/marker executed |
| Python worker synthetic workload/revalidation | NOT TESTED | No independent synthetic worker workload executed |
| Induced failure detection/recovery | NOT TESTED | No safe supported failure-injection scenario executed |
| Controlled partial-start never-launched queue/scheduler observation | NOT TESTED | Not safely exercised during this run |
| Laravel runtime / app-level worker queue scheduler tests | NOT RUN | No backend/app code changed; live gates incomplete |
| Stage H/signing/WebView2/vendor cache/Ed25519/elevated install/desktop E2E/final release | NOT RUN | Out of scope / stop boundary |

## 14. Final Verdict

**PHASE 2 BLOCKED** — core lifecycle, identity, detached launch, 5-cycle start/stop, and Rust regression suite pass on fixed rebuilt binary `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8`, but required live workload and induced-failure/recovery acceptance gates are not completed with independent evidence.
