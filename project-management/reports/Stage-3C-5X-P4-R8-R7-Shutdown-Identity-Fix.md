# Stage 3C-5X-P4-R8-R7 — Shutdown Identity Path Correction and Supported DB Verification

**Date:** 2026-11-23
**Stage:** 3C-5X-P4-R8-R7
**Type:** Source-level fix + focused regression validation + read-only protocol diagnosis
**Verdict:** **COMPLETE for this stage.** The R6 shutdown-identity defect is fixed and covered by focused tests. The PHP CLI database-configuration failure is confirmed as expected caller-authorization behavior, not a protocol defect. No live lifecycle test, service start/stop, credential access, or Release rebuild was performed.

---

## 1. Shutdown identity root cause

R6 proved that a fully ready three-service stack could not be stopped through Runtime Manager:

```text
STOP_OK=false CODE=STOP_BLOCKED
REASONS=["control_credential_or_plan_unavailable"]
```

The defect was in the helper's startup-time shutdown-plan construction (then `runtime-manager/src/server.rs:147-162`):

```rust
let args: Vec<String> = match &config.install_root {
    Some(root) => vec![INSTALL_ROOT_ARG.to_string(), root.to_string_lossy().into_owned()],
    None => Vec::new(),
};
InstallLayout::from_args(&args)
```

Only `--install-root` was forwarded. The explicit `--user-data-root`, `--mariadb-runtime`, `--mariadb-config` and `--mariadb-data` overrides — the same overrides Preflight, Start and Stop already use — were dropped. Because `MariaDbIdentity::matches_paths()` (`mariadb_identity.rs:169-176`) compares `config_path` with `layout.mariadb_defaults_file()`, a correctly provisioned v2 identity such as the one with explicit `...\config\mariadb-v2\my.ini` could not bind to the reduced default-path layout. `db_shutdown_config` was therefore never created and `stop_response()` failed closed before touching any service.

This was a path-propagation defect, not a credential or DPAPI failure.

---

## 2. Files changed

Only one source file was changed:

| File | Change |
|---|---|
| `runtime-manager/src/server.rs` | Shared runtime-path projection and argument builder; shutdown identity resolved from the same validated layout as Preflight/Start/Stop; shutdown config creation split into a fail-closed helper; five regression tests added. |

Specific locations after the change:

| Location | Content |
|---|---|
| `server.rs:70-76` | New `RuntimePaths<'a>` carrying all five non-secret path overrides |
| `server.rs:79-87`, `server.rs:136-144` | `runtime_paths()` on `ServerConfig` and `WorkerConfig` — one projection for both config types |
| `server.rs:185-187` | Startup identity check now uses `resolve_shutdown_identity(..., InstallLayout::from_args(&runtime_path_args(config.runtime_paths())))` |
| `server.rs:880-903` | Single `runtime_path_args()` CLI-argument builder used by every call site |
| `server.rs:905-907` | `install_root_args()` now delegates to the shared builder |
| `server.rs:912-924` | `resolve_shutdown_identity()` — only a matching, valid layout yields an identity |
| `server.rs:926-939` | `db_shutdown_config_from()` — fail closed without password or matching identity |
| `server.rs:1908-2049` | Five focused regression tests |

No P3 path, port, credential, PHP file, protocol definition, APP_KEY logic, database data/grant, queue job, or binary was changed. No file was deleted. Git was not staged, committed, pushed, reset or otherwise altered (93 working-tree entries, 0 staged before and after).

---

## 3. Identity consistency evidence

- **One authoritative path set:** `RuntimePaths` is derived from the same five `ServerConfig` fields that are copied into `WorkerConfig` at `server.rs:218-222`. There is no second, reduced layout and no silent default fallback.
- **One argument builder:** Preflight (`server.rs:814-815`), Start (`server.rs:898-899`), Stop (`server.rs:998-999`) and the new startup identity check all go through `runtime_path_args()` / `install_root_args()`.
- **Fail-closed binding:** `resolve_shutdown_identity()` requires `MariaDbIdentity::matches_paths()` against the validated `InstallLayout`. A missing, malformed or mismatched identity/layout yields `None`.
- **Credential gate:** `db_shutdown_config_from()` creates the protected shutdown config only when both a protected password and a bound identity exist. No value is logged, and no alternative path is attempted.
- **Tests prove:** explicit v2 config/data/user-data/runtime overrides survive into the shutdown layout; startup and Stop layouts compare equal and accept the same identity; a mismatched user-data root yields no identity; a missing password yields no shutdown config; default-path identities still validate.

---

## 4. Focused validation results

All commands used `--offline --locked`; no full unrelated suite was run.

| Set | Result |
|---|---|
| New + existing `server::tests` | **23 passed, 0 failed** (includes all five new regression tests) |
| `stop_lifecycle::` (shutdown lifecycle) | **8 passed, 0 failed** |
| `mariadb_identity::` | **4 passed, 0 failed** |
| `db_shutdown::` | **19 passed, 0 failed** |
| `app_key_auth::` | **4 passed, 0 failed** |
| `provisioning::tests::shutdown_identity_is_persisted_and_loaded_consistently` | **1 passed, 0 failed** |
| Integration `tests/install_layout.rs` | **22 passed, 0 failed** |
| Integration `tests/ipc.rs` (runtime-config delivery) | **31 passed, 0 failed** |
| `cargo check --offline --locked` | PASS (finished in 5.98 s; only pre-existing warnings) |
| `cargo fmt --check` | PASS (exit 0) |

Total focused Rust tests: **112 passed, 0 failed**.

New regression tests (all in `server.rs`):

1. `shutdown_identity_retains_explicit_v2_paths`
2. `startup_and_shutdown_resolve_the_same_identity`
3. `mismatched_user_data_root_fails_closed`
4. `missing_shutdown_credential_fails_closed`
5. `default_path_identity_remains_compatible`

**Transient test note:** the first filtered batch reported one failure in `stop_lifecycle::` and one in `mariadb_identity::`. Neither reproduced afterwards: `stop_lifecycle::` passed 3/3 subsequent runs and `mariadb_identity::` passed 15/15 subsequent runs. Neither module was modified in this stage. The captured summary did not retain the failing test names; they are treated as pre-existing flakiness, not as evidence against this change.

No PHPUnit test was run because no PHP source was changed and no reproducible PHP defect was found.

---

## 5. PHP CLI database-configuration diagnosis

### 5.1 Two different pipes

| Endpoint | Name | Authentication | First frame |
|---|---|---|---|
| Control pipe | `\\.\pipe\ApplyMate.RuntimeManager.<install_id>` | bearer token + per-helper session | request expected from client |
| AppKey pipe | `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` | caller SID + registered-process identity | **server sends 32-hex challenge** |

Both installed `RuntimeConfigClient.php` and `PipeRuntimeAppKeyClient.php` correctly use the AppKey pipe.

### 5.2 Why the standalone CLI was rejected

- Installed `RuntimeConfigClient::fetch()` reads the first frame and requires `D:` to be 32 lowercase hex; otherwise it throws its own local `CHALLENGE_INVALID` (`RuntimeConfigClient.php:40-44`).
- Rust `handle_app_key_connection()` (`server.rs:428-447`) **authorizes the caller before sending a challenge**. `SystemCallerAuthorizer` (`app_key_auth.rs:55-106`) validates the pipe client's PID/SID and then, when a Laravel listener identity is registered, requires a live match on PID, executable path, start FILETIME and command-line hash.
- The helper registers the Laravel listener identity during Start (`start_lifecycle.rs:1080-1104`). A standalone PHP CLI is a different PID and command line, so it receives an error response with an empty `D:` field; the PHP first-frame check then surfaces the misleading local `CHALLENGE_INVALID`.
- The provider wraps any such `RuntimeException` into the fixed token `runtime_database_config_unavailable` (`RuntimeDatabaseConfigServiceProvider.php:45-51`). That message is a generic fail-closed wrapper, not a MariaDB diagnosis.
- The Rust-side `CHALLENGE_INVALID` branch (`server.rs:468-470`) would be surfaced by PHP as `RUNTIME_CONFIG_UNAVAILABLE`, not as the observed string. Therefore the observed error was the PHP-local check.

**Conclusion:** the standalone PHP CLI is outside the supported authenticated delivery context. The rejection is the designed caller-identity gate (`server.rs:428-437` + `app_key_auth.rs:75-106`), not a challenge-generation/consumption bug, not a wrong pipe name, and not a defect in the installed or canonical backend PHP classes. The stale root-tree `app/Services/RuntimeConfigClient.php:31` names the control pipe, but it is not part of the installed payload and did not cause this observation; it is unused-code housekeeping only.

No APP_KEY protocol, PHP security, framing, SID/registration check, environment/CLI secret fallback, or second secret channel was introduced. No PHP change is justified.

---

## 6. Supported Laravel-to-MariaDB verification method

The supported context is the **helper-launched, registered Laravel HTTP process** on its loopback port. That process boots `RuntimeDatabaseConfigServiceProvider::register()` on every request and obtains the protected config over the authorized AppKey pipe; a failure is fatal by design.

Correct evidence, in increasing strength:

1. **Successful authenticated DB-backed API response** using an existing application session/credentials and an existing route, e.g. `GET /api/v1/user` (`backend/routes/api.php:9-11`, `auth:sanctum`), `POST /api/v1/auth/login`, or existing authenticated CRUD routes. This proves both protected config delivery and a real SQL round trip inside the registered process, without creating accounts or changing records.
2. **`GET /api/v1/health` 200** from that process proves the protected config was delivered and the app booted, because provider failure would prevent a healthy response. It does **not** independently prove a `SELECT 1` round trip.
3. **Runtime Manager authenticated `health` / `status`** confirm lifecycle and probe health for all three roles.

No live verification was performed in this stage because services are stopped and the task forbids starting them or interacting with PID 3564. If a strict standalone `SELECT 1` gate is required as a permanent acceptance criterion, it would be a new read-only probe feature (for example inside the helper-authenticated `RuntimeControlController`) requiring explicit owner approval; it was **not** added here.

---

## 7. Remaining limitations

- R6's lifecycle remains a **PARTIAL** acceptance result. A later, separately authorized stage must use a rebuilt helper containing this fix and repeat the live Start → health → Stop lifecycle before marking full PASS.
- A strict SQL round-trip (`SELECT 1`) has not yet been independently demonstrated; only the supported method above is documented. This is an evidence-gap, not a proven product defect.
- The two transient focused-test failures described in Section 4 were not reproduced; no source change was made in those modules.

---

## 8. Safety confirmation

- **PID 3564** (`ApplyMate.RuntimeManager.R4.exe`, created 2026-11-23 19:09:48, parent 17204) is still alive and was the only Runtime Manager process observed. It was queried read-only once; it was **not** terminated, restarted, messaged, signaled or otherwise interacted with.
- No helper was started and no `--attach` was used.
- No service was started or stopped; MariaDB data, grants and the six pending queue jobs were untouched.
- No DPAPI credential was accessed, read for value, rotated, or exported; the seven P3 credential files were untouched.
- No backup, runtime-state file, MariaDB data file, or unrelated metadata was deleted or modified.
- Git state unchanged: 93 working-tree entries, 0 staged; no commit/push/reset.
- No Release binary was rebuilt or installed; the installed R4 executable is unchanged.
- No Tauri work was started.
