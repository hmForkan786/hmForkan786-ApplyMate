# Stage 3C-5X-P4-R8-R3 — App Key Pipe Concurrency Fix and Live Lifecycle Validation

**Date:** 2026-11-23
**Stage:** 3C-5X-P4-R8-R3
**Type:** Source fix, focused tests, full regressions, controlled Release live lifecycle
**Verdict:** **PARTIAL / BLOCKED** — source fix, focused tests, full regressions and Release install PASS; live lifecycle did not reach PASS because Worker readiness failed. Remaining blocker: **Worker `readiness_failed` / graceful Stop `STOP_BLOCKED` after a partial start**.

---

## 1. Diagnosis

### 1.1 Primary failure — single-instance App Key pipe

Before the fix, the helper created exactly one App Key named-pipe server instance. Two simultaneous PHP bootstraps could not both connect; the second caller failed with `CreateFileW failed (231)` / `ERROR_PIPE_BUSY`. Laravel then logged `runtime_database_config_unavailable`, and the installed diagnostic showed `RUNTIME_CONFIG_DIAG code=OPEN_FAILED`.

This was proven with a focused failing test *before* the fix, not assumed.

### 1.2 Secondary live failures uncovered after the pipe fix

Once Laravel could bootstrap, the controlled live run exposed three further, independent blockers:

| Symptom | Evidence | Cause |
|---|---|---|
| Laravel readiness failed with `readiness_failed`; all HTTP endpoints were healthy when probed manually | Production probe returned `Unhealthy("laravel_asset_invalid")`; 64 KiB asset limit returned `BodyTooLarge` for `app-BzKAfN5L.js`, but 1 MiB returned `200`, 175,964 bytes, `application/javascript` | `ASSET_PREFIX_LIMIT` was 64 KiB while the real Vite bundle is ~176 KB |
| Graceful Stop could not authenticate to Laravel | Installed Laravel reported `config('runtime.control_hash')` empty; no `APPLYMATE_RUNTIME_CONTROL_HASH` in child environment | `SystemProcessLauncher` never applied the validated `ServiceSpec.environment` entries |
| Worker exited immediately with `No module named launcher` | Embedded Python runs isolated mode (`isolated=1`, `safe_path=True`); `python312._pth` had no worker path | Install-only packaging defect: the worker directory was not on the embedded interpreter's module search path |
| SPA CSS entry served 0 bytes | Installed and canonical `public/build/assets/app-tn0RQdqM.css` had length 0 | Build artifact defect; repaired in the install copy only for validation |

---

## 2. Source changes

| File | Change |
|---|---|
| `runtime-manager/src/server.rs` | Added `spawn_app_key_instances(pipe_name, dacl, instances, Arc<WorkerConfig>)`; `start_server` now creates one App Key pipe instance per configured control instance, each with its own challenge, authorization decision and request state. Auth, SID/process checks, replay cache, DPAPI access and fail-closed behavior are unchanged. Added focused `app_key_pipe_` tests. |
| `runtime-manager/tests/ipc.rs` | Added `two_simultaneous_php_clients_receive_independent_app_keys`. |
| `backend/tests/Unit/RuntimeAppKeyTest.php` | Added malformed/incomplete App Key response coverage. |
| `backend/tests/Unit/RuntimeDatabaseConfigTest.php` | Added malformed/incomplete response coverage and a two-process provider bootstrap test. |
| `backend/tests/Fixtures/RuntimeConcurrentBootstrap.php` | Concurrent Laravel provider initialization fixture. |
| `runtime-manager/src/laravel_probe.rs` | Raised `ASSET_PREFIX_LIMIT` from 64 KiB to a bounded 1 MiB with rationale; control responses remain capped at 8 KiB. Added `asset_requests_use_the_bounded_asset_limit` and `asset_bodies_above_the_legacy_prefix_limit_are_accepted`. |
| `runtime-manager/src/start_lifecycle.rs` | Extracted `build_command()` and applied only `EnvVar::new`-validated environment entries to the child command; no shell, no secrets in argv, no other environment mutation. Added `build_command_applies_only_validated_environment_entries` and `build_command_rejects_relative_executable_before_spawning`. |

No `Cargo.lock` change: SHA-256 `B429D8243D739326E273101F7941D8B8CF8DE6A3BF10B480018A0EB1C5E47935`.

---

## 3. Focused and regression evidence

### 3.1 Focused tests

| Scope | Result |
|---|---|
| `app_key_pipe_` (before fix) | Failed with `CreateFileW failed (231)` — reproduced the reported bug |
| `app_key_pipe_` (after fix) | 7 passed, 0 failed |
| `two_simultaneous_php_clients_receive_independent_app_keys` | 1 passed, 0 failed |
| `RuntimeAppKeyTest` | 8 tests, 15 assertions |
| `RuntimeDatabaseConfigTest` | 8 tests, 28 assertions |
| `build_command_` | 2 passed, 0 failed |
| `laravel_probe::tests` | 32 passed, 0 failed |

### 3.2 Full regressions

| Check | Result |
|---|---|
| Full Rust suite (`cargo test --offline --locked --no-fail-fast`) | **658 passed, 0 failed** (492 lib + 166 integration/other) |
| `cargo check --offline --locked` | Finished with pre-existing warnings only, 0 errors |
| `cargo fmt --check` | Clean |
| Full PHPUnit suite | `OK (285 tests, 1656 assertions)` |

The Rust count increased from 646 (pre-R3) to 654 after the eight App Key/provider tests, then to 658 after the four new probe/launcher tests.

---

## 4. Release binary and installation

| Item | Value |
|---|---|
| Source | `runtime-manager/target/release/appmate-runtime-manager.exe` |
| Installed | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe` |
| SHA-256 (source = installed) | `0A2DFAB74AC59BA887512A3E53B84767893D70FA8A456649C26B3F518B84A3C8` |
| Previous binary backup | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe.pre-R3b` |
| Backup SHA-256 | `6516A32C9E1C60A7C9719C2D9E79BBE7F9E0E535A727E9DCA676A4E205532942` |
| Earlier backup | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe.pre-R3` |
| Build command | `cargo build --offline --locked --release` |

Install-only repairs for the isolated test copy (not committed to canonical): empty CSS entry asset replaced with the valid built CSS; `runtime/python/python312._pth` given `..\..\app\worker` so the embedded isolated interpreter can import `launcher`; temporary cleanup routes removed and `routes/api.php` re-synced byte-identical from canonical. Install-only files `bootstrap/runtime-state-path.php` and `app/bootstrap/runtime-state-path.php` were preserved; `vendor/`, `storage/` and `.env` were not altered.

---

## 5. Controlled live lifecycle — actual result: BLOCKED (PARTIAL)

Harness output (`live-r3c.out`, installed Release binary, authenticated helper pipe, loopback HTTP only):

```text
HELPER_PID=8684
PIPE_READY=true
HELLO_OK=true
PREFLIGHT_OK=true
START_OK=false CODE=START_PARTIAL
START_DATA={"status":"partially_started","lifecycle":"failed","running":2,"services":[{"service":"mariadb","role":"mariadb","port":3308,"state":"running","code":"ok","failed_checks":[]},{"service":"laravel","role":"laravel","port":8080,"state":"running","code":"ok","failed_checks":[]},{"service":"worker","role":"python-worker","port":8100,"state":"readiness_failed","code":"readiness_failed","failed_checks":[]}],"quarantine":[]}
CLEANUP_STOP_OK=false CODE=STOP_BLOCKED
CLEANUP_STOP_DATA={"status":"stop_blocked","lifecycle":"failed","all_stopped":false,"services":[],"reasons":["control_credential_or_plan_unavailable"]}
PORTS_CLOSED_AFTER_CLEANUP=false
LIVE VERDICT=PARTIAL
DONE
```

- **PASS criteria not met:** Laravel was healthy (`readiness_succeeded ... service=laravel ... attempts=1` in `helper.log`) and MariaDB was healthy, but Worker health and graceful Stop did not succeed in the same lifecycle. Repeated/concurrent Laravel health, Worker `/health/ready`, and post-Stop port verification were therefore not reached.
- **Remaining blocker:** Worker process starts at port 8100 but its readiness probe fails (`readiness_failed`); after the partial Start, the helper's `stop` command returns `STOP_BLOCKED` with `control_credential_or_plan_unavailable`.
- **Prior attempts retained:** first attempt failed at Laravel readiness with `laravel_asset_invalid` (fixed); second failed with `No module named launcher` (install-only `_pth` repair applied).

### Safe shutdown of test-owned processes

After the harness exited, only the three partial-start services were stopped, through their approved authenticated channels:

- Laravel PID 1636: `enter_drain=Ok(Draining)`, `status_after_drain=Ok(Drained)`, `request_exit=Ok(())`, port 8080 closed.
- Worker PID 1172: `worker_drain=Ok(Drained)`, `worker_request_exit=Ok(())`, port 8100 closed.
- MariaDB PID 12016: admin `mariadb_shutdown=Ok(())`, port 3308 closed (a later repeat correctly returned `ConnectFailed` because it was already stopped).

No managed service was force-terminated. XAMPP PIDs 15184/5756/15444 and all unrelated processes were untouched.

---

## 6. Security invariants preserved

- APPLYRM2 named-pipe authentication, hello/session flow and command allowlist unchanged.
- DPAPI-protected secrets remain outside argv, environment, config, logs and diagnostics; only the explicit non-secret SHA-256 control hash is passed to Laravel, via a validated environment entry.
- Every App Key pipe instance applies the same current-user DACL, SID/process identity checks, challenge handling and replay protection.
- Services stay loopback-only; MariaDB remains `--defaults-file`-only.
- Fail-closed behavior is unchanged: no timeout blind increases, no auth weakening, no protocol changes, no retries that bypass validation.
- Diagnostic output prints fixed tokens only — no key, token, password or secret payload.

---

## 7. Cleanup and isolation

- Never touched P2 MariaDB (PID 15184), XAMPP PHP PIDs 5756/15444, Wondershare, unrelated Python processes, or the six pending Laravel queue jobs.
- No managed service was force-terminated. Partial instances were exited through their approved self-exit/admin-shutdown channels; only diagnostic helper/client processes were stopped directly.
- Final verified port state: 3308, 8080 and 8100 closed; the three partial-start service PIDs are gone. Temporary serve-only diagnostic helper PID 2988 remains idle (no managed ports, no service children); no force-termination was used because it has no graceful exit command.
- All working-tree changes remain uncommitted: staged 0, modified tracked 21, untracked 72; HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`. No staging, commit, push, reset, stash or destructive cleanup was performed.

---

## 8. Out of scope / follow-ups

- Tauri integration was not started; the Runtime Manager remains a separate helper executable with a thin-client contract.
- Canonical build should regenerate `public/build/assets/app-tn0RQdqM.css` (currently 0 bytes) so a fresh install does not need the install-only repair.
- Packaging should add the worker directory to the embedded Python `_pth` (or otherwise make `launcher` importable) so a fresh install starts the Worker without the install-only repair.
- **PENDING/BLOCKED:** diagnose Worker `readiness_failed` (worker starts on 8100 but does not pass the helper probe) and Stop `STOP_BLOCKED` (`control_credential_or_plan_unavailable`) after a partial start. A fully successful Start is required before live PASS can be claimed.
