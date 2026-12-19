# ApplyMate Queue Worker / Scheduler — Final Lifecycle Acceptance

## 1. Verdict

**PASS** — for the **offline lifecycle acceptance** defined for this task.

This verdict covers the full five-process Runtime Manager lifecycle: Queue Worker and Scheduler are launched, identity-verified, monitored, reported over IPC, and safely stopped through the existing Runtime Manager helper using controlled disposable fixtures and child processes.

This verdict **does not claim live R34 runtime acceptance**. R34 remains unresolved and unauthorized. No protected installation, protected credential, live MariaDB, XAMPP/port 3306 listener, R11/R8 process, or R16 isolated tree was accessed, started, stopped, signalled, or modified.

This report supersedes the earlier offline implementation report:

- `project-management/reports/ApplyMate-Command-Process-Supervision-Implementation-Acceptance.md`

## 2. Authority and starting point

- Authoritative repository root: `C:/xampp/htdocs/Laravel/ApplyMate`.
- Required starting evidence:
  - `project-management/reports/ApplyMate-Command-Process-Architecture-Investigation.md`
  - `project-management/reports/ApplyMate-Command-Process-Supervision-Implementation-Acceptance.md`
- Current source was re-read and verified before final edits. The prior working five-role implementation was preserved, not rebuilt.
- `command_supervision.rs` remains a helper lane inside the existing Runtime Manager. It reuses the existing launcher, `ProcessRegistry`, Job Object assignment, quarantine seam, orchestrator, orchestration status, and IPC dispatch.
- `STARTUP_ROLE_ORDER` remains the three-role port-reservation order. `MANAGED_ROLE_ORDER` is the five-process lifecycle order.

## 3. Final behavior verified in source

### Start

`IPC start` → `server.rs::start_response()` → `run_start_lifecycle_with_state_dir()` → `service_specs_from_ports_with_context()` → `SystemProcessLauncher` → `ProcessRegistry` → `JobAssigner` → `SupervisedCommand` → `StartOutcome.take_commands()` → `config.managed_commands` → monitor loop.

- Managed order: `MariaDb → Laravel → PythonWorker → QueueWorker → Scheduler`.
- Only the first three roles reserve/own ports. Queue Worker and Scheduler use port `0` and `expected_port: None`; `Some(0)` is explicitly rejected.
- Queue Worker and Scheduler start only after the three port-bound services are Ready.
- Command process state is `ProcessRunning` / `CommandRuntimeState::Running` with `ready:false`. No command is ever reported application-ready.
- Command specs use local PHP, authoritative `app\backend` cwd, `-c <php_config_path()>`, `APPLYMATE_STATE_DIR`, no control hash, `artisan queue:work database --sleep=3 --tries=3`, and `artisan schedule:work`.
- Explicit preflight eligibility rejects unknown service names by default. Queue Worker and Scheduler require real PHP, Laravel, vendor, app-key, config-cache, and protected MariaDB credential components.
- Duplicate command identity, immediate child exit, liveness timeout, and quarantine conflicts fail closed without a false full start.

### Monitor and status

- `StartOutcome.commands` is retained by the helper and monitored by the existing server monitor loop.
- Bounded restart and unexpected-exit handling record restart count and generation truthfully.
- `status` emits an expanded but identifier-free `commands` array:
  - `state`, `restarts`, `generation`, `ready:false`
  - `identity_verification`
  - `startup_failure`
  - `unexpected_exits`
  - `shutdown_result`
  - `shutdown_reason`
- No PID, executable path, command line, start filetime, token, password, or hash is exposed.
- The serialized status response is bounded to the existing 4096-byte IPC frame limit.

### Stop

`IPC stop` → `server.rs::stop_response()` → `stop_command_monitor()` → authenticated activity observation → reverse command shutdown → core reverse shutdown → `StopOutcome`.

- Command shutdown order: Scheduler → Queue Worker.
- Core shutdown order remains Python Worker → Laravel → MariaDB.
- Queue and Scheduler activity is observed from the authenticated Laravel activity snapshot. A missing or stale command activity field is **unknown**, never proven idle.
- Active queue jobs (`queue_jobs_active`) or scheduler runs (`scheduler_active`) block the corresponding command signal.
- A command whose identity cannot be reverified is not signalled or killed and is reported `degraded`, not `stopped`.
- Forced termination is attempted only after the bounded graceful window and only while the exact recorded identity still verifies.
- Commands that cannot be verified stopped are retained for a later Stop attempt and `STOP_OK` is not reported.
- `logs` output is additionally bounded to the IPC frame size, fixing a latent oversized-response failure exposed by the expanded lifecycle logging.

## 4. Exact files changed for this work

### New or extended Runtime Manager lifecycle files

- `runtime-manager/src/startup_plan.rs`
- `runtime-manager/src/orchestration.rs`
- `runtime-manager/src/start_lifecycle.rs`
- `runtime-manager/src/command_supervision.rs` (new)
- `runtime-manager/src/lib.rs`
- `runtime-manager/src/server.rs`
- `runtime-manager/src/stop_lifecycle.rs`
- `runtime-manager/src/service_spec.rs`
- `runtime-manager/src/process_registry.rs`
- `runtime-manager/src/worker_probe.rs`
- `runtime-manager/src/job_object.rs`
- `runtime-manager/src/quarantine.rs`
- `runtime-manager/src/protocol.rs`
- `runtime-manager/src/runtime_preflight.rs`
- `runtime-manager/src/activity.rs`
- `runtime-manager/src/control_client.rs`
- `runtime-manager/src/mariadb_identity.rs` (parallel-fixture stability only)

### Tauri / frontend validation compatibility

- `src-tauri/Cargo.toml`
- `src-tauri/src/lib.rs`
- `tsconfig.json` (`ignoreDeprecations: "6.0"` for the current `vue-tsc` release)

### Backend activity evidence

- `backend/app/Support/RuntimeActivity.php`
- `backend/tests/Feature/Api/V1/RuntimeLeaseTest.php`

### Reports

- `project-management/reports/ApplyMate-Command-Process-Supervision-Implementation-Acceptance.md`
- `project-management/reports/ApplyMate-Queue-Scheduler-Final-Lifecycle-Acceptance.md` (this report)

No stage, commit, push, reset, stash, or Git history operation was performed. Many other modified/untracked paths visible in `git status --short` were pre-existing and were not touched by this work.

## 5. Required evidence matrix

| # | Evidence area | Test / check | Result |
|---:|---|---|---|
| 1 | Five-role lifecycle and three-core-service regression | `services_start_in_mariadb_laravel_worker_order`, `orchestration::tests::mocked_startup_progresses_in_approved_dependency_order`, `worker_laravel_mariadb_order_and_full_success`, `startup_order_is_read_only_and_identifier_free` | Pass |
| 2 | Command spec and protected config delivery | `command_specs_use_authoritative_state_dir_and_protected_php_config` | Pass; asserts local PHP, authoritative backend cwd, `-c <php_config_path()>`, `APPLYMATE_STATE_DIR`, no control hash, port `0`. |
| 3 | Identity registration and no-port identity rules | `command_roles_require_no_port_and_verify_without_one`, `command_roles_are_live_but_never_claim_application_readiness`, `duplicate_command_identity_blocks_only_the_command_role` | Pass; all five roles register/verify; command roles require `None`; `Some(0)` is rejected. |
| 4 | Truthful command readiness | `command_roles_are_live_but_never_claim_application_readiness`, `exited_command_process_is_not_retained_or_claimed_running`, `command_liveness_timeout_is_bounded_and_fails_closed` | Pass; command roles are process-running only and never claim port or application readiness. |
| 5 | `StartOutcome` truth and diagnostics | `outcome_json_is_bounded_and_identifier_free`, `failed_startup_is_reported_accurately`, `optional_preflight_failure_does_not_block_unrelated_services` | Pass; `StartOutcome` Debug now records per-command service/state/restarts/generation. |
| 6 | Explicit preflight eligibility | `startup_eligibility_rejects_unknown_service_names`, `queue_worker_and_scheduler_require_their_real_dependencies`, `command_dependency_rows_block_only_their_own_service`, `preflight_json_exposes_both_command_services` | Pass; unknown service names are ineligible; missing command dependencies fail closed. |
| 7 | Startup overlap / duplicate protection | `duplicate_command_identity_blocks_only_the_command_role`, `quarantined_live_child_blocks_a_duplicate_launch`, `exited_quarantined_child_no_longer_blocks_but_record_is_kept` | Pass; no duplicate launch and no destructive cleanup. |
| 8 | Startup timeout and dependency loss | `command_liveness_timeout_is_bounded_and_fails_closed`, `dependency_loss_during_startup_stops_the_sequence`, `readiness_timeout_is_bounded_and_does_not_start_dependents` | Pass. |
| 9 | Monitor, unexpected exit, bounded restart | `unexpected_exit_is_restarted_within_the_bound`, `restart_is_bounded_and_failure_is_degraded` | Pass; restart count and generation are truthful and bounded. |
| 10 | Identity-verified graceful shutdown | `graceful_stop_revalidates_identity_and_reports_stopped`, `unverified_command_is_not_signalled_during_stop`, `disposable_child_is_stopped_with_real_process_handle` | Pass; the last test uses a real disposable loopback-only child and real `Child` handle. |
| 11 | Queue/Scheduler activity and overlap protection | `active_queue_jobs_block_a_real_child_shutdown`, `active_scheduler_run_blocks_a_real_child_shutdown`, `missing_command_activity_source_never_proves_idle`, `command_activity_requires_an_explicit_fresh_source` | Pass; active or unknown activity blocks the signal; no absence-as-zero behavior. |
| 12 | Reverse shutdown and core Stop regression | `command_shutdown_runs_scheduler_before_queue_worker`, `worker_laravel_mariadb_order_and_full_success`, `active_activity_blocks_stop`, `unknown_activity_before_stop_ok_prevents_full_success` | Pass; commands stop before core services; core gates remain active. |
| 13 | Expanded IPC status under 4096 bytes, secret-free | `status_json_exposes_truthful_auxiliary_evidence`, `status_json_never_claims_application_readiness`, `status_json_exposes_no_private_identifiers`, `status_reports_command_processes_truthfully`, `status_health_and_logs_are_read_only` | Pass; identity verification, startup failure, unexpected exits, shutdown result/reason are exposed; no private identifiers; logs response is frame-bounded. |
| 14 | Tauri opaque status serialization | `runtime_status_serializes_helper_json_as_an_opaque_string` | Pass; helper JSON is passed through without reinterpretation. |
| 15 | Laravel activity snapshot and offline backend regression | `test_command_activity_counts_are_exposed_and_released`, `test_stale_command_activity_is_unknown_not_idle`, full backend PHPUnit suite | Pass; queue/scheduler counts are exposed; stale command evidence maps to `state=unknown` and closes admission. |

Focused controlled lifecycle evidence also includes:

- `active_queue_jobs_block_a_real_child_shutdown` — real disposable child remains alive while queue activity is non-zero, then stops after activity clears.
- `active_scheduler_run_blocks_a_real_child_shutdown` — real disposable child remains alive while scheduler activity is non-zero, then stops after activity clears.
- `missing_command_activity_source_never_proves_idle` — missing scheduler observation blocks shutdown.
- `status_json_exposes_truthful_auxiliary_evidence` — degraded status, stale identity, startup failure, unexpected exit count, and blocked shutdown reason are all present and identifier-free.

## 6. Exact validation command results

All commands below were run after the functional source edits. The final `runtime-manager/cargo test` rerun followed a test-name-only restoration; no behavior changed. The Rust link step required the installed MSVC `INCLUDE`/`LIB`/`PATH` values in the shell environment; no source change was needed for that dependency.

| Command | Working directory | Exit | Actual result |
|---|---|---:|---|
| `cargo check --all-targets` | `runtime-manager` | 0 | Finished dev profile. No errors; pre-existing unused-variable/dead-code warnings remain. |
| `cargo test` | `runtime-manager` | 0 | **805 passed, 0 failed** total. Lib: `581 passed; 0 failed`. Integration suites in order: `1, 15, 15, 22, 31, 15, 22, 13, 1, 17, 12, 51, 9, 0` passed, 0 failed. |
| `cargo test` | `src-tauri` | 0 | `1 passed; 0 failed` for the Tauri serialization test; two binary/doc suites report `0 passed`. |
| `php artisan test` | repository root | 0 | `Tests: 60 passed (249 assertions)`, `Duration: 45.91s`. |
| `php vendor/bin/phpunit --no-coverage` | `backend` | 0 | `OK (287 tests, 1669 assertions)`, PHP `8.4.24`, `Time: 01:54.288`. |
| `npx vue-tsc -b --pretty false` | repository root | 0 | Clean; no output. |
| `npm run build` | repository root | 0 | Vite `6.4.6`, `128 modules transformed`, `built in 35.27s`; one non-fatal dynamic/static `auth.ts` import warning. |

Notes:

- An intermediate run of `runtime-manager/cargo test` exposed an oversized read-only `logs` IPC response after the expanded lifecycle logging. `logs_response()` was corrected to cap total data bytes to the 4096-byte IPC frame, and the final `status_health_and_logs_are_read_only` integration test passes.
- An earlier `src-tauri` `cargo test` attempt failed in dependency build script `vswhom-sys` with `windows.h: no include path set`. The final passing run used the installed MSVC include paths; no source change was needed for that dependency.
- The authoritative backend suite was verified with `php vendor/bin/phpunit --no-coverage`, which uses the in-memory SQLite configuration in `backend/phpunit.xml`.
- `php artisan test` from `backend` remains unavailable offline because it exits `1` with `runtime_database_config_unavailable`. No protected runtime database config was supplied or read.

## 7. Protected-resource compliance

Confirmed during this work:

- Did not access `C:\ApplyMate-Integration-Test\R16-Isolated\`.
- Did not read or write `control.token` or protected runtime secret files.
- Did not access protected runtime database configuration.
- Did not connect to XAMPP MySQL or port `3306`.
- Did not start, stop, signal, terminate, inspect for control purposes, or replace R11/R8 processes.
- Did not perform broad cleanup or deletion.
- No live service start/stop was performed against any protected installation.
- Controlled child processes were disposable `cmd.exe` loopback `ping` children with `CREATE_NEW_PROCESS_GROUP`, launched in tests and stopped by `CommandSupervisor`.
- All lifecycle fixtures use temporary directories and mocks; no secret value is serialized in status, start, stop, or log JSON.

## 8. Limitations and blockers

- Live R34 runtime acceptance remains unresolved and unauthorized. This report does not claim it.
- Actual Queue Worker job execution and Scheduler execution against a protected MariaDB runtime were not performed.
- Backend `php artisan test` remains blocked without protected runtime database configuration; offline PHPUnit is the authoritative backend regression evidence here.
- Installer artifact generation remains out of scope; `iscc` was unavailable and no installer rebuild was attempted.

## 9. Final acceptance statement

The Queue Worker and Scheduler are complete within the existing Runtime Manager process architecture. Offline evidence demonstrates the full lifecycle contract:

- launched in the approved five-process order,
- registered and reverified by exact process identity,
- monitored with truthful restart/generation state,
- reported through expanded, secret-free, frame-bounded IPC status,
- gated by explicit preflight eligibility and activity/overlap evidence,
- stopped in reverse order with graceful-first, identity-verified behavior,
- and covered by passing runtime-manager, Tauri, root Laravel, and backend PHPUnit suites.

Final verdict: **PASS** (offline lifecycle acceptance only; live R34 runtime acceptance remains blocked and unclaimed).
