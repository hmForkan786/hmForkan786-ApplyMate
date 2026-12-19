# Desktop Release Completion Baseline (2026-12-01)

## Scope

Phase 0 baseline for the Runtime Manager, Windows Installer, Stage G and Stage H
completion workstream.

This report records existing implementation and evidence. No source code,
installer, runtime artifact, protected resource or Git state was modified.

## Project root

`C:\xampp\htdocs\Laravel\ApplyMate`

Repository revision inspected:

- HEAD: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`

## Existing implementation

### Runtime Manager

Source exists under `runtime-manager/src/` and includes:

- lifecycle state machine and transition validation
- startup planning and orchestration
- readiness probing
- stop lifecycle and shutdown handling
- process registry and identity verification
- PID/port tracking
- first-run provisioning
- MariaDB configuration, bootstrap, identity and init handling
- Python, PHP and worker configuration
- app-key delivery and protected-secret handling
- recovery, diagnostics, quarantine and adoption logic
- HTTP control server and IPC client

Rust unit tests exist under `runtime-manager/tests/`.

### Desktop shell

Source exists under `src-tauri/`:

- `src/lib.rs`
- `src/main.rs`
- `tauri.conf.json`
- capabilities and generated schemas
- built release artifacts under `src-tauri/target/release/`

### Installer

Installer artifacts and scripts exist under `installer/`:

- `ApplyMate-0.1.0-Setup.exe`
- `ApplyMate-0.1.0-Setup-UserTest.exe`
- `ApplyMate.nsi`
- `ApplyMate-UserTest.nsi`
- `ApplyMate.iss`

Current installer artifact inspected:

- `installer/ApplyMate-0.1.0-Setup.exe`
- Size: 206,111,016 bytes
- SHA-256: `7287A2A5FF36E3A68796A1363A280BF6ACFAA798CDA6F413752E28CA6C4FAB17`

This differs from the historical installer hash recorded in earlier reports. The
current artifact must be treated as the baseline for this workstream, and the
historical hash is retained only as historical evidence.

### Backend and frontend integration

The project contains Laravel backend, Vue frontend, Runtime Manager IPC client,
runtime control routes, first-run provisioning, backup/restore, update manager
and desktop integration code. Existing product milestones are documented under
`project-management/reports/`.

## Historical evidence

### Desktop build

Historical reports state:

- MSVC blocker was resolved.
- Fresh Tauri source build passed.
- Fresh launch/shutdown passed 2/2.
- NSIS installer build passed.
- Historical shell SHA-256:
  `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474`

This hash is historical evidence only and must be independently verified against
the current artifact.

### Stage G

Historical Stage G status: **BLOCKED**.

Recorded blockers:

- intermittent startup/readiness timeout
- `START_PARTIAL`
- `STOP_BLOCKED`
- graceful shutdown not fully verified
- queue worker and scheduler workloads not fully tested
- Python worker identity/runtime issues in some roots

Historical fixes recorded:

- lifecycle lock contention in protected config dispatch
- bounded PHP pipe reads
- empty CSS body acceptance
- Python worker absolute launcher path and `sys.path` handling
- queue/scheduler identity handling
- identity registration before settle sleep

Historical automated results:

- `cargo test --release --lib`: 586 passed, 0 failed
- `RuntimeDatabaseConfigTest`: 12 tests, 36 assertions, OK

Historical live results included:

- cold start 3/3 OK in qualified roots
- full start `START_OK`
- HTTP `/up`, `/api/v1/health` and `/` returned 200
- duplicate start correctly blocked
- restart reached `START_OK`
- graceful stop not fully verified
- queue job and scheduler task not tested

### Stage H

Historical Stage H status: **PASS**.

Recorded evidence:

- uninstall exit code 0
- install directory removed
- five synthetic files preserved with identical hashes
- 267 data-directory files preserved
- no orphan process on port 3313
- no unrelated process interference

Historical Stage H evidence must be preserved. It is not automatically
invalidated by Stage G failure, but it must be revalidated against the final
corrected installer before final release.

### Final historical workstream status

Previous Workstream 1 verdict: **BLOCKED**

Production Desktop readiness was not achieved because Stage G remained blocked.

## Current baseline inventory

### Git state

- HEAD: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
- Existing tracked modifications are present.
- Existing untracked files are present, including product milestone work,
  runtime-manager source, installer artifacts and historical evidence.
- Staged file count: 0
- No commit, push, reset, clean or checkout was performed.

### Runtime Manager source

Core lifecycle files inspected:

- `runtime-manager/src/lifecycle.rs`
- `runtime-manager/src/start_lifecycle.rs`
- `runtime-manager/src/stop_lifecycle.rs`
- `runtime-manager/src/server.rs`
- `runtime-manager/src/process_registry.rs`
- `runtime-manager/src/service_spec.rs`

Lifecycle states currently include:

- `stopped`
- `starting`
- `mariadb_starting`
- `database_ready`
- `laravel_starting`
- `laravel_healthy`
- `worker_starting`
- `ready`
- `degraded`
- `failed`
- `stopping`

State strings include `STOP_BLOCKED` and `STOP_PENDING` handling in historical
evidence. The current source must be inspected for exact shutdown behavior
before remediation.

### Protected environment

The following resources are protected and must not be modified or accessed:

- XAMPP Apache ports 80 and 443
- XAMPP MariaDB/MySQL port 3306
- Existing Laravel/PHP development server port 8000
- Protected R16 isolated acceptance resources
- Existing user application data
- Historical acceptance evidence

No process was stopped or modified during this baseline.

### Existing artifacts

- Installer directory contains two NSIS installer executables and source
  scripts.
- Runtime Manager release build artifacts exist under
  `src-tauri/target/release/build/`.
- Historical acceptance evidence exists under
  `%LOCALAPPDATA%\ApplyMate-Acceptance\`.

## What is already implemented

1. Runtime Manager lifecycle, readiness, shutdown, registry, identity and
   first-run architecture.
2. Rust unit tests for runtime-manager components.
3. Tauri Desktop shell build artifacts.
4. NSIS installer artifacts and scripts.
5. First-run provisioning implementation.
6. Runtime payload architecture and verification reports.
7. Stage G root-cause analysis and remediation records.
8. Stage H uninstall/data-preservation evidence.
9. Product application features and their acceptance reports.

## What historical evidence proves

1. Desktop source build and launch/shutdown passed in historical runs.
2. NSIS installer compilation passed.
3. Fresh installation, payload integrity and first-run provisioning passed for
   a disposable payload.
4. Stage H uninstall and data preservation passed.
5. Stage G core runtime reached `START_OK` and genuine HTTP health in a
   qualified run.
6. Duplicate-start protection worked.
7. Restart reached ready state.

## What remains unverified

1. Graceful shutdown across repeated cycles.
2. Queue worker lifecycle and synthetic queue workload.
3. Scheduler lifecycle and synthetic scheduler workload.
4. Python worker lifecycle where required.
5. Service failure detection and recovery.
6. Five consecutive start/stop cycles.
7. Stage G against the current Runtime Manager source and installer.
8. Stage H against the final corrected installer.
9. Update and rollback compatibility for the final build.
10. Installed Desktop runtime using actual installed resource paths.

## Current blockers

1. Historical Stage G verdict remains **BLOCKED**.
2. Graceful stop was not fully verified (`STOP_BLOCKED` / `STOP_PENDING`).
3. Queue and scheduler workloads were not tested against a ready runtime.
4. Intermittent cold-start readiness timeout was observed in some roots.
5. Final installer hash differs from the historical installer hash.
6. Additional release gates remain recorded as incomplete:
   - Chromium SHA provenance
   - WebView2 approval/version
   - vendor-cache archive
   - Ed25519 trust
   - NSIS code signing
   - elevated install qualification
   - full interactive desktop E2E
   - first-run migration wiring

## Files likely to require modification

Runtime Manager:

- `runtime-manager/src/start_lifecycle.rs`
- `runtime-manager/src/stop_lifecycle.rs`
- `runtime-manager/src/server.rs`
- `runtime-manager/src/process_registry.rs`
- `runtime-manager/src/readiness.rs`
- `runtime-manager/src/service_spec.rs`
- `runtime-manager/src/identity.rs`
- `runtime-manager/src/first_run*.rs`
- `runtime-manager/src/recovery.rs`

Backend:

- `backend/app/Services/RuntimeConfigClient.php`
- `backend/routes/api.php`
- Runtime-related controllers and providers

Desktop:

- `src-tauri/src/lib.rs`
- `src-tauri/tauri.conf.json`

Installer:

- `installer/ApplyMate.nsi`
- `installer/ApplyMate-UserTest.nsi`
- `installer/ApplyMate.iss`

Tests:

- `runtime-manager/tests/*`
- `backend/tests/Feature/Api/V1/*`
- `backend/tests/Unit/*`

Reports:

- New dated reports required by this workstream.

## Tests that can be reused

- Rust unit tests in `runtime-manager/tests/`
- `cargo test --release --lib`
- `RuntimeDatabaseConfigTest`
- Runtime control and lease tests under `backend/tests/Feature/Api/V1/`
- Existing first-run, provisioning, payload and uninstall acceptance reports
- Existing Stage G root-cause and remediation reports

## Acceptance tests that must be added or rerun

1. Five consecutive start/stop cycles.
2. Queue worker synthetic workload.
3. Scheduler synthetic workload.
4. Python worker lifecycle where required.
5. Service failure detection and recovery.
6. Fresh install with the final installer.
7. Installed Desktop runtime acceptance.
8. Update compatibility.
9. Rollback compatibility.
10. Final Stage H revalidation.
11. Final Stage G acceptance.
12. Final Desktop release decision.

## Baseline verdict

**BLOCKED (historical Stage G residual conditions remain open).**

This baseline does not change any verdict. Stage G is not PASS, and production
Desktop release is not accepted. The next phase must investigate the exact
remaining shutdown, queue and scheduler blockers before any code changes.

## Immediate next step

Phase 1 should inspect the current Runtime Manager shutdown path, process
registry, queue worker integration and scheduler integration. The first target is
to determine whether the remaining `STOP_BLOCKED` behavior is caused by activity
observation timing, stale PID ownership, or incomplete child-process tracking.

No changes should be made until that diagnosis is recorded.
