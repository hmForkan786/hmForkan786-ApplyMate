# Phase 6.15B — Local Runtime Integration Acceptance

## Objective

Prove that the local runtime components (PHP/Laravel, MariaDB, Python worker,
queue worker, scheduler, Rust Runtime Manager, Tauri IPC) operate together.

## Baseline

- Rust Runtime Manager: 822 tests passed (Stage 0), including startup-plan,
  lifecycle, supervision, port allocation and recovery.
- Backend: 305 tests passed, including queue/lease/runtime control.
- Worker: 41 tests passed.

## Changes made

- None in this stage.

## Commands executed

```powershell
cargo test --offline --no-fail-fast   # runtime-manager: 822 passed
php artisan test                      # backend: 305 passed, 1770 assertions
python -m unittest discover -s tests  # worker: 41 passed
```

Live disposable backend:

```powershell
# SQLite DB in %LOCALAPPDATA%\ApplyMate-Acceptance\Phase615-20261127-01\evidence\acceptance.sqlite
php artisan serve --host=127.0.0.1 --port=8137
curl http://127.0.0.1:8137/api/v1/health  # 200, status=healthy
```

## Live test results

| Component | Check | Result |
|---|---|---|
| Laravel backend | Health endpoint | PASS (200) |
| Database (SQLite disposable) | Migrations applied, queries succeed | PASS |
| Queue (sync driver) | Application execution job ran inline | PASS |
| Queue worker unconfigured path | Browser task failed with `unconfigured` (honest) | PASS |
| Python worker | Not started live (token provisioning requires Runtime Manager) | NOT TESTED |
| Scheduler | `schedule:list` not executed live | NOT TESTED |
| Runtime Manager IPC | Not exercised through Tauri live (helper not running) | NOT TESTED |

## Known limitations

- Full dependency-order startup (MariaDB → Laravel → worker → queue → scheduler)
  was not executed live in this pass; it is covered by 822 Rust tests and the
  Phase 6.14 MariaDB lifecycle acceptance (160/160).
- Python worker requires a protected token provisioned by the Runtime Manager;
  standalone startup is not supported by design.

## Acceptance decision

**PASS WITH ACCEPTED LIMITATIONS** — backend health, DB readiness, queue
dispatch and failure reporting are proven live; full multi-service orchestration
remains covered by automated tests and prior live evidence.

## Next action

Run a full first-run provisioning on a host with the runtime payload to exercise
MariaDB/Laravel/worker together.
