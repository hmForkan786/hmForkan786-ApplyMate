# ApplyMate Command-Process Supervision — Implementation Acceptance

## 1. Scope and authority

- Authoritative root verified with `git rev-parse --show-toplevel`: `C:/xampp/htdocs/Laravel/ApplyMate`.
- Starting point: `project-management/reports/ApplyMate-Command-Process-Architecture-Investigation.md`.
- Acceptance evidence is **offline only**: unit/integration tests, controlled mocks, disposable loopback-only child processes, and read-only Laravel command inspection. No live R16 runtime acceptance was performed.
- No second process manager was created. The new command lane is a helper inside the existing Runtime Manager and reuses its launcher, identity registry, Job Object seam, quarantine seam, orchestrator, and IPC dispatch.

## 2. Source interfaces verified against current code

| Interface | Current source | Verified behavior |
|---|---|---|
| `STARTUP_SERVICES`, `STARTUP_ROLE_ORDER` | `runtime-manager/src/start_lifecycle.rs`, `startup_plan.rs` | Start lifecycle covers five managed processes; port reservation order remains the original three port-bound roles. |
| `MANAGED_ROLE_ORDER` | `startup_plan.rs` | `MariaDb → Laravel → PythonWorker → QueueWorker → Scheduler`; used by lifecycle and `startup_order_json()`. |
| `StartupProgress` / `ServiceProgress::Running` | `orchestration.rs` | Five service slots. `all_ready()` requires Ready for the three port-bound roles and Running for the two command roles. |
| `ServiceSpec` set | `service_spec.rs` | Five specs. Queue and Scheduler use local PHP, authoritative `app\backend` cwd, `-c <php_config_path()>`, `APPLYMATE_STATE_DIR`, port `0`. |
| `REGISTRY_ROLES`, `IdentityGate` | `process_registry.rs`, `start_lifecycle.rs` | Five roles registered/verified. Command roles require no port; `Some(0)` is rejected. `Arc<T>` blanket impls allow shared ownership. |
| Readiness | `readiness.rs`, `worker_probe.rs`, `orchestration.rs` | Readiness report remains the three port-bound services only. Command roles fail closed on port probes and report `ready:false`. |
| Shutdown | `server.rs`, `stop_lifecycle.rs`, `command_supervision.rs` | Commands stop first in reverse order, before core Worker → Laravel → MariaDB. `StopOutcome.commands` is serialized and participates in `all_stopped()`. |
| Status | `server.rs` | `status_response()` emits `commands` with `ready:false`; no PID/path/hash/start-time is exposed. |
| Tauri serialization | `src-tauri/src/lib.rs` | Helper JSON remains an opaque `RuntimeStatus.data` string and is covered by a serialization test. |

## 3. Implementation call paths

### Start

`IPC start` → `server.rs::start_response()` → `run_start_lifecycle_with_state_dir()` → `service_specs_from_ports_with_context()` → `spec_for()` → `SystemProcessLauncher` → `ProcessRegistry` → `JobAssigner` → `SupervisedCommand` → `StartOutcome.take_commands()` → `config.managed_commands` → monitor loop.

- The first three roles use bounded port readiness. Only after those three reach Ready are Queue Worker and Scheduler launched.
- Command roles do not reserve ports. Their startup check is bounded identity re-verification plus own-child liveness; they are recorded as `process_running` / `ready:false`, never application-ready.

### Stop

`IPC stop` → `server.rs::stop_response()` → `stop_command_monitor()` → reverse-drain `managed_commands` → `CommandSupervisor::stop_all()` → `run_stop_lifecycle()` → `StopOutcome` JSON.

- Command shutdown order is Scheduler → Queue Worker.
- A command whose identity cannot be reverified is not signalled or killed and is reported `degraded`, not `stopped`.
- A guessed/unverified command stop downgrades `STOP_OK` to `STOP_BLOCKED` with reason `command_process_stop_unverified`.

### Status

`IPC status` → `status_response()` → `canonical_status()` + `command_status_json()`. The command array contains coarse state, restart count, generation, and `ready:false` only.

## 4. Exact files changed for this work

Production/lifecycle:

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
- `src-tauri/Cargo.toml`
- `src-tauri/src/lib.rs`
- `tsconfig.json` (validation-compatibility only: `ignoreDeprecations: "6.0"` for `npx vue-tsc`)

Test stability only:

- `runtime-manager/src/mariadb_identity.rs` (added a fixture sequence so parallel temp dirs cannot collide)

No stage, commit, push, reset, stash, or Git history operation was performed. Many other modified/untracked paths visible in `git status --short` were pre-existing and were not touched by this work.

## 5. Required evidence matrix

| Evidence area | Test / check | Result |
|---|---|---|
| Existing three-service compatibility | `services_start_in_mariadb_laravel_worker_order`, `orchestration::tests::mocked_startup_progresses_in_approved_dependency_order`, `laravel_probe::tests::all_three_services_are_required_for_overall_ready` | Pass |
| Spec validation | `command_specs_use_authoritative_state_dir_and_protected_php_config` | Pass; asserts local PHP, authoritative backend cwd, `-c <php_config_path()>`, state dir, no control hash, port `0`. |
| Queue Worker / Scheduler launch | `command_roles_are_live_but_never_claim_application_readiness`, `services_start_in_mariadb_laravel_worker_order` | Pass; both roles launched, job-assigned, identity-verified, recorded `process_running`, `ready:false`. |
| Identity registration / verification | `command_roles_require_no_port_and_verify_without_one`, `command_roles_are_live_but_never_claim_application_readiness` | Pass. |
| Duplicate prevention | `duplicate_command_identity_blocks_only_the_command_role` | Pass; duplicate Queue identity degrades without a false full start. |
| Startup progress | `orchestration::tests::mocked_startup_progresses_in_approved_dependency_order`, `startup_order_is_read_only_and_identifier_free` | Pass; five managed roles, no identifiers exposed. |
| Startup timeout | `command_liveness_timeout_is_bounded_and_fails_closed`, `exited_command_process_is_not_retained_or_claimed_running` | Pass; bounded attempts and own-child liveness both fail closed. |
| Unexpected exit detection | `unexpected_exit_is_restarted_within_the_bound` | Pass. |
| Bounded restart | `restart_is_bounded_and_failure_is_degraded` | Pass; exactly two restarts with the configured bound. |
| Graceful shutdown | `graceful_stop_revalidates_identity_and_reports_stopped`, `unverified_command_is_not_signalled_during_stop`, `disposable_child_is_stopped_with_real_process_handle` | Pass; last test uses a real disposable loopback-only child and real `Child` handle. |
| Shutdown ordering | `command_shutdown_runs_scheduler_before_queue_worker` | Pass; statuses ordered Scheduler then Queue Worker. |
| Runtime status accuracy | `status_reports_command_processes_truthfully`, `command_statuses_are_part_of_full_stop_truth`, `status_json_never_claims_application_readiness` | Pass. |
| Tauri serialization | `runtime_status_serializes_helper_json_as_an_opaque_string` | Pass. |
| Protected config delivery | `command_specs_use_authoritative_state_dir_and_protected_php_config` | Pass; protected PHP ini path passed as an argument, control hash not passed to Laravel commands, authoritative state dir via `APPLYMATE_STATE_DIR`. |

Additional Laravel model verification (offline, authoritative `backend/`):

- `php artisan list --raw` shows `queue:work`, `schedule:list`, and `schedule:work`.
- `php artisan schedule:list` with `APP_ENV=testing` shows `job-sources:scheduled` (every minute), `notifications:generate` (daily), and `saved-searches:alerts` (every 15 minutes).
- Backend PHPUnit passes 285 tests / 1656 assertions, including queue dispatch and schedule-config behavior.

## 6. Exact command results

All commands were run after the final source edits unless noted.

| Command | Working directory | Exit | Result |
|---|---|---:|---|
| `cargo check --all-targets` | `runtime-manager` | 0 | No errors; three pre-existing unused-variable warnings. |
| `cargo test` | `runtime-manager` | 0 | `572 passed; 0 failed` (lib) plus all integration/doc suites: `1, 15, 15, 22, 31, 15, 22, 13, 1, 17, 12, 51, 9, 0` passed; 0 failed. |
| `cargo test` | `src-tauri` | 0 | `1 passed; 0 failed` for Tauri serialization test; two binary/doc suites `0 passed`. |
| `php artisan test` | repository root | 0 | `Tests: 60 passed (249 assertions)`, `Duration: 41.36s`. |
| `php vendor/bin/phpunit --no-coverage` | `backend` | 0 | `OK (285 tests, 1656 assertions)`, PHP `8.4.24`, `Time: 01:31.750`. |
| `npx vue-tsc -b --pretty false` | repository root | 0 | Clean, no output after the `tsconfig.json` deprecation-compatibility adjustment. The first attempt failed with `TS5101: Option 'baseUrl' is deprecated`; that failure is superseded by the final passing run. |
| `npm run build` | repository root | 0 | Vite `6.4.6`, `128 modules transformed`, `built in 31.68s`; one non-fatal dynamic/static import warning for `auth.ts`. |
| `php artisan schedule:list` | `backend`, `APP_ENV=testing` | 0 | Three scheduled tasks listed. |
| `php artisan list --raw` | `backend`, `APP_ENV=testing` | 0 | `queue:work`, `schedule:list`, `schedule:work` present. |

Notes:

- The first `src-tauri` `cargo test` attempt failed in dependency build script `vswhom-sys` with `windows.h: no include path set`. The final passing run used the installed MSVC include paths in `INCLUDE`; no source change was needed for that dependency.
- `php artisan test` in `backend` exits `1` with `runtime_database_config_unavailable` because authoritative runtime DB config is protected and intentionally unavailable offline. No protected config was supplied or read. The authoritative backend suite was instead verified with `php vendor/bin/phpunit --no-coverage`, which uses in-memory SQLite from `backend/phpunit.xml`.

## 7. Protected-resource compliance

- Did not access the R16 isolated integration-test location, `control.token`, protected runtime files, XAMPP MySQL or port 3306, R11/R8 processes, or Git history.
- No live service start/stop was performed against any protected installation.
- Disposable test child used only `cmd.exe` with a loopback `ping` and a real process group handle; it was stopped by `CommandSupervisor` in the test.
- All lifecycle fixtures use temporary directories and mocks; no secret value is serialized in status, start, or stop JSON.

## 8. Limitations

- Actual Queue Worker job execution and Scheduler job execution against the protected MariaDB runtime were not performed; live runtime acceptance remains outside this offline scope and is blocked by R34.
- The schedule definitions and Laravel command availability were verified from authoritative `backend/` source and read-only Artisan inspection, not by running a live scheduler worker.
- Installer artifact generation remains a separate out-of-scope blocker; `iscc` was not available and no installer rebuild was attempted.

## 9. Final verdict

**PASS** for the offline implementation acceptance defined in this task.

Rationale: the five-process lifecycle, command ownership, identity verification, bounded restart, duplicate prevention, startup timeout, reverse shutdown, truthful status, protected config delivery, Tauri serialization, and three-service compatibility all have passing automated evidence. Live runtime acceptance is explicitly out of scope and remains unavailable under R34; this report does not claim it.
