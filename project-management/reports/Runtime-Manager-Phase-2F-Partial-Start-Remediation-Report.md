# Runtime Manager — Phase 2F Partial-Start Remediation Report

**Date:** 2026-12-02 (local)
**Git revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Dirty/untracked status:** 197 entries (no stage/commit/push)
**Previous binary SHA-256 (Phase 2E):** `ABDA09096F9CF7274D5B9F507D5FA45F7CA24C232E5D14B0A9C7703A48D6A6D8`
**New binary SHA-256:** `A7E33DEEE3667F379EB3F5BCCA48BB8DC29F1E2DC71192A82B8A1CF02C4899C8`
**Scope:** Phase 2F remediation only. No Stage H/signing/WebView2/vendor cache/Ed25519 trust/elevated install/desktop E2E/final release. No Gate E.

## Verdict

**PHASE 2F REMEDIATION COMPLETE — ROOT CAUSE CONFIRMED AND FIXED (AUTOMATED)**

Root cause proven from Phase 2E evidence and source trace. Smallest targeted fix applied with regression test. Full Rust lib suite passes 605/0. Rebuilt binary recorded. Live revalidation of Gate D on the new binary was **NOT TESTED** in this phase (no new isolated live run executed). Prior Phase 2D five-cycle evidence is **potentially impacted** by stop-lifecycle code change and should be re-assessed/re-run before Phase 2 acceptance.

## 1. Safety Boundaries

- No port 3306 access. No XAMPP Apache/MySQL touched. No port 8000 service touched.
- No protected R16/R11/R8 access. No `.env`/global config changes. No unrelated process kills.
- No destructive cleanup or Git reset/clean/checkout/history rewrite. No stage/commit/push.
- Historical Phase 2E evidence not modified/deleted.
- No new isolated live test root created/written in this phase (automated fix only).

## 2. Investigation (no source changes before root cause)

### Evidence inspected (read-only)

Phase 2E root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Phase2E-Run-20261202-165555\evidence\phase2e-live\`
- `start-partial-d.txt` — START_PARTIAL; mariadb running/ok/ready; laravel blocked preflight `laravel.backend`.
- `status-partial-d.txt` — degraded; mariadb ready/verified/healthy; laravel/worker not_registered/unknown; queue-worker/scheduler pending; commands show prior generation stopped/graceful.
- `stop-partial-d.txt` — STOP_PENDING, `worker_identity_uncertain`, worker service pending.
- `cleanup-partial-d.json` — identity-verified cleanup of Phase2E PIDs 14972 (mysqld), 1660 (helper); ports 3313/8080/8100 free after cleanup; 3306/8000 protected.
- `start.txt`, `status-after-fail.txt`, `stop-after-fail.txt`, `cleanup-failed-start.json` — same symptom on initial failed start: mariadb verified/healthy/ready but lifecycle failed; stop returned worker_identity_uncertain leaving MariaDB 18108 running.
- `helper.log` — Gate D stop shows `activity_exclusion ... known_never_launched code=python-worker,laravel,queue-worker,scheduler` then `stop_pending ... worker_identity_uncertain` then STOP_PENDING.

### Source trace

- `runtime-manager/src/stop_lifecycle.rs`:
  - `never_launched_roles()` (L321-332 before fix) includes PythonWorker, Laravel, MariaDb, QueueWorker, Scheduler; `known_never_launched()` requires registration_state Unknown AND verify NotRegistered (positive evidence).
  - Initial activity gate and recheck_activity used `never_launched` correctly (L506+, L561-571, L806-816, before_stop_ok).
  - Worker stop section (old L572-709) recorded worker as pending then required `verified(gate, ServiceRole::PythonWorker)`; if not verified returned `worker_identity_uncertain` (old L580-589, L618-627). It did not check never_launched.
  - Laravel (old L710-804) and MariaDB (old L826-906) had the same pattern: require verified, else identity_uncertain.
- `runtime-manager/src/process_registry.rs` IdentityGate/VerificationResult/RegistrationState semantics used by known_never_launched.

### Questions answered

1. **Were Queue and Scheduler registered as never launched?** Yes. Status showed queue-worker/scheduler pending startup progress, not_registered in readiness for core; helper.log recorded `activity_exclusion ... known_never_launched code=python-worker,laravel,queue-worker,scheduler`. `never_launched_roles()` includes QueueWorker/Scheduler and returned them as never launched by positive evidence.
2. **Did `never_launched_roles()` classify them correctly?** Yes. It already included QueueWorker/Scheduler (Phase 2C fix) and also classified PythonWorker and Laravel as never launched in this scenario. Evidence: helper.log activity_exclusion line.
3. **Which exact role caused `worker_identity_uncertain`?** The Python worker core stop step. `stop-partial-d.txt` reports service `worker`, role `python-worker`, state `pending`, reason `worker_identity_uncertain`.
4. **What process identity was uncertain?** No process identity was ambiguous/mismatched; the worker was never launched. Status shows worker `registered:false, verification:not_registered, health:unknown, ready:false`. The stop code misclassified NotRegistered/never-launched as identity uncertain.
5. **Why did the stop lifecycle refuse to complete?** `stop_lifecycle.rs` worker stop (old L580-589) required `verified()`. For a never-launched worker, `verified()` is false (NotRegistered). It called `finish_incomplete(..., "worker_identity_uncertain")` and returned before reaching Laravel/MariaDB shutdown. MariaDB remained running/verified.
6. **Was MariaDB PID 14972 owned by this acceptance run, and what evidence established ownership?** Yes. `cleanup-partial-d.json` records identity-verified Phase2E-owned PIDs 14972, 1660; earlier inspection showed PID 14972 mysqld command line under `Phase2E-Run-20261202-165555\payload\staging\runtime\mariadb\bin\mysqld.exe --defaults-file=...Phase2E...\userdata\mariadb\my.ini`. Phase2E status showed mariadb ready/verified/healthy on 3313 during the failed stop.
7. **Is the defect in role classification, stale registration, worker identity verification, process ownership, or orchestration sequencing?** Defect is in **stop orchestration/role-handling logic**: stop did not consult positive never-launched evidence before treating not-verified core roles as identity uncertain. Classification (`never_launched_roles`/`known_never_launched`) was correct; process identity verification was correct; ownership was correct. The sequencing bug prevented MariaDB shutdown.

## 3. Smallest Safe Correction

### Code change

File: `runtime-manager/src/stop_lifecycle.rs`

- In worker, laravel, and mariadb stop sections, if `never_launched.contains(&ServiceRole::...)` is true (positive evidence already computed), mark service `Stopped` with code `"never_launched"`, push role into `verified_stopped`, log `service_stop_skipped`, and skip drain/shutdown. No unverified process is terminated.
- Preserved fail-closed behavior: if not never-launched and not verified, still returns `*_identity_uncertain`. `known_never_launched` still requires registration_state Unknown and verify NotRegistered.
- Restored missing `before_laravel_drain` recheck found during fix (regression prevented by existing tests).

No identity verification weakened. No unverified termination. No uncertainty converted to success.

### Regression test

`stop_lifecycle::tests::partial_start_never_launched_core_roles_stop_cleanly` — reproduces exact Gate D shape: MariaDB verified/running, Python worker/Laravel/Queue/Scheduler never launched (NotRegistered + registration_state Unknown). Asserts STOP_OK, all_stopped, no worker_identity_uncertain, worker/laravel stopped with code never_launched, mariadb stopped.

## 4. Verification

| Check | Result |
|---|---:|
| Focused regression test | PASS |
| Full Rust lib suite | **605 passed, 0 failed, 0 ignored** (`cargo test --release --lib -- --nocapture`) |
| Previously related tests | PASS: `never_launched_worker_is_excluded_from_initial_activity_gate` (updated assertion to correct behavior while preserving activity exclusion checks), `new_dashboard_lease_before_laravel_drain_blocks_progression`, `unknown_activity_before_stop_ok_prevents_full_success` |
| Cargo build --release | PASS |
| New binary SHA-256 | `A7E33DEEE3667F379EB3F5BCCA48BB8DC29F1E2DC71192A82B8A1CF02C4899C8` |
| Formatting/static checks | Not fully run (cargo fmt --check not executed repo-wide); build has pre-existing warnings only |
| Live Gate D revalidation on new binary | NOT TESTED (no new isolated live run executed in this phase) |

## 5. Before/After Evidence

| Case | Before (Phase 2E) | After (automated) |
|---|---|---|
| Partial-start: mariadb verified, worker/laravel/queue/scheduler never launched | STOP_PENDING, worker_identity_uncertain, MariaDB 14972 left running on 3313; identity-verified cleanup required | Regression test: STOP_OK, all_stopped, worker/laravel code never_launched, mariadb stopped, no worker_identity_uncertain |
| Never-launched worker activity exclusion | Excluded from initial activity gate, but stop failed as worker_identity_uncertain | Excluded from initial activity gate and not treated as identity uncertain; stop can complete when other conditions satisfied |

## 6. Protected-Boundary Confirmation

No 3306 access. No XAMPP Apache/MySQL. No port 8000 service. No R16/R11/R8. No `.env`/global config. No unrelated process kills. No destructive git ops. No historical Phase 2E evidence modified/deleted.

## 7. Python Synthetic-Task Proposal (proposal only, not implemented)

**Problem:** Gate C cannot be safely completed because worker POST /tasks only supports `extract_job`/`analyze_apply_form` against public URLs; SSRF protection blocks loopback; external network is forbidden.

**Proposal:** Add a narrow worker control-plane diagnostic endpoint, e.g. `POST /diagnostic/synthetic` or extend `/control/status` path not possible; preferred `POST /diagnostic/echo` with `X-Worker-Token` auth, loopback-bound worker only (already enforced), request body `{ "marker": "<unique>", "nonce": "<unique>" }`. Response returns `{ "status":"ok", "marker":..., "nonce":..., "pid":..., "ts":... }` and writes no files except normal process memory. No browser launch, no network access, no URL fetch, no SSRF bypass, no production extraction behavior change.

**Acceptance criteria:** unique marker echoed; timestamp/pid returned; auth required; no external network; graceful shutdown unchanged. Implement in separate phase with focused tests and security review.

## 8. Remaining Phase 2 Acceptance Gates

- Re-run Gate D (partial-start never-launched handling) live on rebuilt binary `A7E33DEEE3667F379EB3F5BCCA48BB8DC29F1E2DC71192A82B8A1CF02C4899C8` in a new isolated root.
- Gate C Python synthetic workload - blocked pending approved synthetic-task design/implementation.
- Gate E failure detection/recovery - NOT TESTED.
- Re-assess Phase 2D five-cycle/start-stop evidence because stop_lifecycle changed; rerun if required by owner/review.
- Do not begin Stage H or later release gates.
