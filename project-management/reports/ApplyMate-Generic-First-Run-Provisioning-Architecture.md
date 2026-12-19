# ApplyMate — Generic Local First-Run Provisioning Architecture

**Date:** 2026-11-26  
**Type:** Read-only architecture report and implementation plan  
**Fixed project root:** `C:\xampp\htdocs\Laravel\ApplyMate`  
**Final verdict:** **PARTIAL**

No implementation was performed. The only file created is this report. No R16/R11/R8 resource, protected token, secret, certificate, private key, `.env`, database, database port, migration, seeder, Apache/PHP configuration, or runtime state was accessed or modified.

---

## 0. Verdict rationale

- **PASS for the requested architecture deliverable:** the current source was re-verified, the R16 coupling is identified precisely, and a bounded generic design and test/acceptance plan are defined below.
- **PARTIAL for implementation readiness:** the current production first-run CLI is still tied to an R16 root and install ID, so generic first-run does not exist yet.
- **BLOCKED for live local runtime acceptance:** the local XAMPP run still lacks the packaged Runtime Manager state, identity, protected secret records, and helper pipe required by Laravel. HTTP acceptance currently fails with `runtime_database_config_unavailable`.

`PARTIAL` is the overall verdict because declaring `PASS` would incorrectly imply a working generic implementation, while `BLOCKED` alone would obscure that the requested read-only architecture and smallest safe plan are complete.

---

## 1. Smallest safe implementation plan — owner review only

This plan is **not approved for execution**. It is the minimum sequence that removes R16-specific first-run behavior without weakening the Runtime Manager contract.

1. **Replace the R16-only first-run validator.**
   - Remove `EXPECTED_ISOLATED_ROOT` and `EXPECTED_INSTALL_ID` from `runtime-manager/src/first_run_cli.rs`.
   - Accept an explicit `--install-root <dir>` and resolve user data from `%APPDATA%\ApplyMate` by default.
   - Keep preflight read-only and require explicit `--execute` for mutation.

2. **Reuse the existing coordinator.**
   - Keep `FirstRunCoordinator`, R22 state provisioning, R23 MariaDB datadir initialization, state classification, and diagnostics.
   - Change only request construction/validation so paths are derived from the explicit install root and user-data root instead of an R16 isolated root.

3. **Enforce a generic path contract.**
   - Install root: explicit, absolute, canonicalized, non-reparse payload root.
   - User-data root: `%APPDATA%\ApplyMate` unless an explicit non-secret override is supplied.
   - State: `<user-data>\runtime-state`.
   - MariaDB config: `<user-data>\mariadb\my.ini`.
   - MariaDB data: `<user-data>\database`.
   - Reject relative paths, `..`, reparse points, XAMPP roots, and R8/R11/R8/R11 isolated paths.

4. **Preserve existing identity and protected state.**
   - Preserve a valid `install.id` byte-for-byte.
   - Refuse to overwrite `control.token`, `runtime.json`, `helper.log`, `mariadb-identity.json`, or any DPAPI secret record.
   - A malformed or conflicting existing record blocks first-run before any write.

5. **Complete the separate runtime provisioning phase through existing commands.**
   - First-run only creates/reuses state guard files and initializes an empty MariaDB datadir.
   - The existing approved provisioning commands must supply the non-secret MariaDB identity and fresh protected records required by the helper and Laravel.
   - No protected value is imported from R16/R11/R8 and no protected content is printed or logged.

6. **Align helper and Laravel state resolution.**
   - Helper and Laravel must read the same state directory: `APPLYMATE_STATE_DIR`, then non-secret path file, then `%APPDATA%\ApplyMate\runtime-state`.
   - Start the helper under the same Windows account as Apache so SID validation succeeds.
   - Keep `runtime.local_fallback` disabled and keep `bootstrap/cache/config.php` absent.

7. **Accept only after end-to-end evidence.**
   - Run offline unit tests first.
   - Then, only with separate owner authorization, provision runtime state, start the helper, and repeat HTTP acceptance for `applymate.local`.

**Stop condition:** if any step requires copying, reading, importing, or deriving identity from R16/R11/R8 or any existing protected secret, stop. The design below does not depend on those resources.

---

## 2. Current first-run findings — verified from current source

### 2.1 R16 hard-coding is still present

Re-verified on 2026-11-26 in `runtime-manager/src/first_run_cli.rs`:

| Location | Current value / behavior |
|---|---|
| `:18` | `EXPECTED_ISOLATED_ROOT = r"C:\ApplyMate-Integration-Test\R16-Isolated"` |
| `:19` | `EXPECTED_INSTALL_ID = "45f25f78443b8524"` |
| `:92-136` | Parser accepts only `--isolated-root <dir>` and optional `--execute`; every other token is rejected. |
| `:148-205` | Production validator canonicalizes the supplied root, requires it to equal the R16 root, derives the request from that root, and requires the R16 install ID. |
| `:276-282` | Packaged CLI entry uses the R16-bound `FilesystemRequestValidator`. |

Consequence: a generic local installation root cannot pass the current production first-run validator. This is a source-level finding only; no R16 path was opened or accessed.

### 2.2 The internal coordinator is mostly reusable

`runtime-manager/src/first_run.rs` already separates policy from execution:

- `:29-55` defines stable, secret-free failure stages.
- `:57-111` defines explicit first-run states and allowed transitions.
- `:262-284` derives all request paths from a single isolated root.
- `:316-352` provides state-provisioning and datadir-initialization seams.
- `:380-518` performs read-only preflight.
- `:522-590` performs explicit execution only after preflight.
- `:604-672` validates absolute paths, containment, and the `my.ini` filename.
- `:675-713` validates an existing MariaDB identity record or defers it when absent.
- `:717-735` classifies state without opening `control.token`.
- `:755-782` rejects XAMPP and R11/R8 path references.

The main change is therefore at the request-construction and CLI-validation boundary, not in the state machine or initializer.

### 2.3 Existing install-layout support already covers most generic paths

`runtime-manager/src/install_layout.rs` already defines the intended generic layout:

- `:20-33`: default install path and non-secret CLI overrides.
- `:35-51`: packaged runtime paths and `runtime-state`/`mariadb\my.ini` names.
- `:53-67`: required payload directories and executables.
- `:135-152`: install root derived from helper executable parent, never from CWD.
- `:154-163`: user-data root from `%APPDATA%\ApplyMate`.
- `:300-418`: root validation, overlap checks, reparse-point checks, and override containment.
- `:440-493`: runtime state, MariaDB defaults, PHP/Python/Laravel paths.

This module is the correct source of truth for the generic first-run path contract.

### 2.4 First-run does not create every Laravel prerequisite

The first-run coordinator provisions state guard files and initializes an empty MariaDB datadir. It does **not** create the MariaDB identity record or protected application secrets. The helper’s `runtime_config_dispatch` requires those separately:

- `server.rs:475-503`: requires `install.id`, `mariadb-identity.json`, an approved port, and a protected AppDb password.
- `server.rs:511-521`: emits DB settings and optional worker URL/token only after those checks pass.
- `main.rs:69-96`: lists the existing explicit provisioning and serving commands.

Therefore the generic flow must be two-stage: generic first-run, then explicit identity/secret provisioning. The second stage must use existing commands and owner-supplied or freshly generated values; it must never import protected material from an old installation.

---

## 3. R16 status

- Current source **still contains R16-specific hard-coded root and install ID** at `first_run_cli.rs:18-19`.
- The R16 validator is still the production first-run boundary at `first_run_cli.rs:148-205`.
- No R16 filesystem path was read, resolved, canonicalized, or executed during this report.
- No R16 identity value was used for provisioning; the value is reported only because it is present in source.
- The generic design explicitly removes both constants and all R16-derived path checks from the production path.
- R11/R8 exclusions remain as fail-closed policy (`first_run.rs:768-774`), but generic first-run must not require any R8/R11/R16 resource to operate.

---

## 4. Exact missing prerequisites for the current local XAMPP run

All paths below were checked previously by metadata-only inspection and remain the blocking prerequisites. No protected file content was opened.

| Prerequisite | Expected location / form | Current status |
|---|---|---|
| Packaged install root | `C:\Program Files\ApplyMate` or approved explicit equivalent with full payload | Absent |
| Runtime Manager payload | `<install-root>\runtime\mariadb\bin\mysqld.exe`, `<install-root>\runtime\php\php.exe`, `<install-root>\runtime\python\python.exe`, `<install-root>\app\backend`, `<install-root>\app\worker` | Not present at default root |
| User-data root | `%APPDATA%\ApplyMate` → `C:\Users\Admin\AppData\Roaming\ApplyMate` | Absent |
| Runtime state dir | `%APPDATA%\ApplyMate\runtime-state` | Absent |
| Install identity | `<runtime-state>\install.id` | Absent; immediate Laravel client failure |
| MariaDB identity | `<runtime-state>\mariadb-identity.json` | Absent |
| Protected AppDb secret | `<runtime-state>\secrets\app_db.v1.bin` | Absent; name only, content not read |
| Companion protected records | APP_KEY, runtime-control, worker/probe/shutdown records as required by helper commands | Absent |
| Helper endpoint | `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` | No ApplyMate named pipe |
| Laravel state override file | `backend\app\bootstrap\runtime-state-path.php` | Absent; optional only |
| Laravel config cache | `backend\bootstrap\cache\config.php` | Absent — correct |
| Local DB fallback | `runtime.local_fallback` | Disabled — correct; must remain disabled |

Observed HTTP failures:

- `http://applymate.local/` → HTTP 500, `runtime_database_config_unavailable`
- `http://applymate.local/up` → HTTP 500, same provider error
- `http://applymate.local/api/v1/health` → HTTP 500 generic message

No MySQL connection, port 3306 connection, other database port connection, MariaDB start, migration, or seeder was attempted.

---

## 5. Generic provisioning design

### 5.1 Invariants

1. No R16/R11/R8 path or identity is required.
2. The immutable install payload and mutable user data are separate.
3. `%APPDATA%\ApplyMate` is the default user-data root.
4. Existing valid identity/state is preserved; invalid or conflicting state blocks before writes.
5. Protected tokens/secrets/identities are never overwritten, exported, printed, or logged.
6. Preflight is read-only; mutation requires explicit `--execute`.
7. Laravel never falls back to `.env`/XAMPP database settings when runtime config is unavailable.
8. No database process is started by first-run preflight; datadir initialization is the only narrow process operation, and only during explicit execution.

### 5.2 Proposed CLI surface

Replace the production first-run command:

```text
ApplyMate.RuntimeManager.exe first-run --install-root <dir> [options] [--execute]
```

Options:

| Option | Required | Meaning |
|---|---:|---|
| `--install-root <dir>` | Yes | Explicit packaged install root; absolute and canonicalized. |
| `--user-data-root <dir>` | No | Non-secret override; defaults to `%APPDATA%\ApplyMate`. |
| `--state-dir <dir>` | No | Non-secret override; defaults to `<user-data-root>\runtime-state`. |
| `--mariadb-config <file>` | No | Defaults to `<user-data-root>\mariadb\my.ini`. |
| `--mariadb-data <dir>` | No | Defaults to `<user-data-root>\database`. |
| `--execute` | No | Required for any mutation; absent means preflight only. |

The current `--isolated-root <dir>` form must not remain as the production generic route. If compatibility for isolated tests is necessary, it should be a test-only seam, not a production validator.

### 5.3 Path resolution and validation

Generic first-run should build a `FirstRunRequest` from an `InstallLayout`:

- Canonicalize the explicit install root.
- Require an absolute path; reject `..`, UNC/prefixed roots, reparse points, and overlap with user data.
- Require the payload directories and executables listed in `install_layout.rs:53-67`.
- Resolve user data from `%APPDATA%\ApplyMate` unless explicitly overridden.
- Derive state/config/data paths from that user-data root.
- Reject XAMPP paths and R8/R11/R8/R11 isolated references using the existing fail-closed checks.
- Do not treat `C:\xampp\htdocs\Laravel\ApplyMate` as a packaged install root.

### 5.4 State and identity lifecycle

- `state::provision_with_install_id_policy(..., PreserveExisting)` remains the only supported first-run state writer.
- It already refuses to overwrite `control.token` and refuses conflicting `runtime.json`/`helper.log` files (`state.rs:274-295`).
- It preserves a valid existing `install.id` and rejects a malformed one (`state.rs:297-311`).
- It writes `install.id` before the token guard so interruption leaves a recoverable state (`state.rs:328-346`).
- State classification must remain metadata-only for `control.token` (`state.rs:24-31`, `first_run.rs:715-735`).
- An absent `mariadb-identity.json` is valid during first-run (`first_run.rs:683-685`), but a present record must bind to the resolved install root, user-data root, config path, approved port, shutdown username, and expected server identity (`first_run.rs:687-713`).
- A conflicting identity record is a pre-write failure; first-run must never rewrite it.
- DPAPI secret commands already refuse existing records through `AlreadyProvisioned`/`IdentityConflict` behavior; that policy stays unchanged.

### 5.5 Execution sequence

1. Parse explicit generic arguments.
2. Resolve and validate the layout.
3. Classify state and MariaDB identity.
4. Classify datadir.
5. Run MariaDB initialization preflight, including artifact hash, architecture, package version, config, and port checks.
6. If preflight reports `already_provisioned` or `partially_provisioned`, return a conflict without mutation.
7. On explicit `--execute`, provision state only if required.
8. Initialize the datadir through the verified `mariadb-install-db.exe` with fixed arguments only.
9. Post-verify state and datadir.
10. Report only secret-free status codes and stage/classification names.

---

## 6. Development / production path contract

| Concern | Production contract | Local development contract |
|---|---|---|
| Install root | Default `C:\Program Files\ApplyMate`; explicit root accepted by first-run | Source checkout `C:\xampp\htdocs\Laravel\ApplyMate` is **not** an install root; use a separate explicit staged payload outside XAMPP if a local packaged test is authorized |
| Laravel source | `<install-root>\app\backend` | `C:\xampp\htdocs\Laravel\ApplyMate\backend`, served by `applymate.local` vhost |
| User data | `%APPDATA%\ApplyMate` | Same by default; optional non-secret explicit override if Apache and helper must agree on a different path |
| Runtime state | `%APPDATA%\ApplyMate\runtime-state` | Same, unless one explicit non-secret override is used by both helper and Laravel |
| MariaDB config | `%APPDATA%\ApplyMate\mariadb\my.ini` | Same by default; no password in this file |
| MariaDB data | `%APPDATA%\ApplyMate\database` | Same by default; never the XAMPP MySQL data directory |
| Named pipe | `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` | Same; helper and Apache must run under the same Windows account unless an owner-approved explicit state contract is used |
| Config cache | Must be absent | Must be absent |
| DB fallback | Disabled | Must remain disabled; no XAMPP MySQL/3306 substitute |
| Upgrade/uninstall | Replace program files only; preserve user data | No installer action in this architecture report |

`applymate.local` remains mapped to `C:/xampp/htdocs/Laravel/ApplyMate/backend/public`. The unchanged `startup.local` vhost and `localhost` alias are outside this provisioning design.

---

## 7. Secure identity and state design

- Install ID is a 16-hex-character non-secret correlation value stored in `install.id`.
- Control token is a 32-byte secret stored only in `control.token` with a current-user-only DACL; it is never printed.
- State directory and secret directory must remain current-user-only.
- Protected records are DPAPI `CurrentUser`-scope files bound to the install ID; no machine scope, argv secret, environment secret, or plaintext config file.
- Existing valid `install.id` is preserved byte-for-byte. A new one is generated only when absent.
- Malformed identity, token, or protected record is a conflict/unknown state, never a reason to overwrite.
- First-run outputs only fixed categories such as `preflight_passed`, `state_conflict`, `unsafe_path`, and `execution_completed`.
- No protected content appears in CLI output, reports, diagnostics, or logs.
- The proposed design does not read, copy, or depend on any existing protected token, identity, or secret from another installation.

---

## 8. MariaDB integration

- First-run must not accept a caller-supplied port, executable, password, or server identity.
- Current narrow initializer uses port `3313` (`mariadb_init.rs:24`) and fixed arguments `--config=`, `--datadir=`, and `--port=` (`mariadb_init.rs:459-466`).
- Runtime clients and helper allow the approved range `3307..3317`; port `3306` is never used.
- `my.ini` is non-secret, binds `127.0.0.1`, and is generated/validated by `mariadb_config.rs` with paths constrained to user data and install roots.
- Packaged initialization utility is verified by SHA-256, PE architecture, and package version before execution (`mariadb_init.rs:250-279`).
- Datadir classification requires a config copy, system tables, and at least one storage/upgrade marker before claiming initialization (`mariadb_init.rs:283-410`).
- First-run does not start MariaDB as a service and does not connect to it.
- `mariadb-identity.json` must be provisioned separately and must bind the resolved paths, approved port, shutdown username, and expected server version.
- Migrations, seeders, and database writes remain outside this design and require separate authorization.

---

## 9. Laravel named-pipe integration

- Laravel resolves state in this order (`RuntimeConfigClient.php:120-143`, `PipeRuntimeAppKeyClient.php:91-115`):
  1. `APPLYMATE_STATE_DIR`
  2. `backend\app\bootstrap\runtime-state-path.php`
  3. `%APPDATA%\ApplyMate\runtime-state`
- Laravel reads `install.id` before opening the pipe (`RuntimeConfigClient.php:145-157`).
- Pipe: `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>`.
- Helper authorizes the caller by SID and process identity, issues a 16-byte challenge, validates the challenge response and zero-token marker, and applies replay protection.
- Helper returns MySQL settings plus protected AppDb password in memory only (`server.rs:472-521`).
- `RuntimeDatabaseConfigServiceProvider` overwrites the MySQL connection from that payload and fails closed if unavailable (`RuntimeDatabaseConfigServiceProvider.php:34-65`).
- The APP_KEY provider uses the same protected state/pipe contract.
- `runtime.local_fallback` stays disabled. Enabling it would bypass the packaged Runtime Manager contract and is explicitly rejected as the fix.

---

## 10. Retry and partial-failure behavior

| Situation | First-run behavior | Safe retry |
|---|---|---|
| No state, empty datadir | Preflight `initialization_eligible`; execute provisions state then initializes datadir | Yes |
| Valid `install.id` only | State class `preservable_install_id`; ID preserved; remaining guard files created | Yes |
| Complete state, initialized datadir | `already_provisioned`; execute returns state conflict without writes | Yes, no-op conflict |
| Complete state, empty datadir | State provisioning skipped; datadir initialization proceeds | Yes |
| `control.token` already present | Provisioning refuses overwrite; preflight classifies preserved bundle | Yes, no secret read |
| Partial state bundle | `partially_provisioned`; execute returns conflict before mutation | No automatic repair; owner decision required |
| Malformed identity/token/config | Fail before writes | No; owner-approved correction required |
| Datadir partial/populated | `partially_provisioned` conflict; initializer not invoked | No automatic deletion or cleanup |
| Artifact hash/version mismatch | `artifact_identity` failure before process spawn | Yes after correct payload is supplied |
| Initializer process failure | Failure with bounded redacted diagnostic; datadir state reclassified next run | Only if still empty; otherwise blocked |
| Protected secret already exists | Existing provisioning commands return `AlreadyProvisioned`; never overwritten | Treat as complete unless owner explicitly rotates |
| Helper pipe absent | Laravel fails closed; first-run does not mask this | Retry after helper is running under correct state/user |
| Config cache present | Laravel fails with `app_config_cache_present` before fetch | Only after owner-approved cache maintenance |

No automatic deletion, cleanup, force termination, or destructive recovery is part of the proposed design.

---

## 11. Implementation files — smallest set

No file in this list was changed.

| File | Intended change |
|---|---|
| `runtime-manager/src/first_run_cli.rs` | Remove R16 constants and R16 validator; add explicit install/user-data/config/data argument contract; delegate to `InstallLayout` and generic request validation. |
| `runtime-manager/src/first_run.rs` | Replace `FirstRunRequest::for_isolated_root` with a layout-based constructor; validate explicit roots without changing the state machine or secrets policy. |
| `runtime-manager/src/install_layout.rs` | Reuse existing resolution/validation as the single source of truth; add only any narrow helper needed by first-run request construction. |
| `runtime-manager/src/main.rs` | Update usage text and dispatch for the generic first-run command; preserve preflight default and explicit `--execute`. |
| `runtime-manager/tests/first_run.rs` | Replace R16 expectations with temporary generic roots and preserved-ID cases. |
| `runtime-manager/tests/install_layout.rs` | Add explicit-root, `%APPDATA%`, overlap, traversal, and reparse coverage. |
| `runtime-manager/tests/state_provisioning.rs` | Confirm preserve-existing ID, token no-overwrite, and partial-state refusal. |
| `backend/app/Services/RuntimeConfigClient.php` | No functional change planned; verify it resolves the same state directory contract. |
| `backend/app/Services/PipeRuntimeAppKeyClient.php` | No functional change planned; verify identical state resolution. |

`server.rs`, `mariadb_init.rs`, `mariadb_identity.rs`, and protected-secret modules should not be weakened or rewritten for this smallest change.

---

## 12. Tests and acceptance

### 12.1 Offline tests to run after approval

- `cargo test --test first_run`
- `cargo test --test install_layout`
- `cargo test --test state_provisioning`
- `cargo test --test mariadb_init`
- `cargo test --test mariadb_config`
- `cargo test --test runtime_preflight`
- PHP unit tests:
  - `backend/tests/Unit/RuntimeDatabaseConfigTest.php`
  - `backend/tests/Unit/RuntimeAppKeyTest.php`

Do not run binary-spawning or protected-secret end-to-end suites unless separately authorized:

- `runtime-manager/tests/ipc.rs`
- `runtime-manager/tests/protected_secret_e2e.rs`

### 12.2 Source acceptance

- No `EXPECTED_ISOLATED_ROOT`, `EXPECTED_INSTALL_ID`, or `R16-Isolated` remains in production first-run CLI code.
- No production CLI validator requires a fixed install ID.
- Generic preflight writes nothing; only `--execute` can mutate.
- Reject tests cover relative paths, `..`, reparse points, XAMPP roots, R8/R11 references, root/user-data overlap, missing payload, malformed ID, and conflicting identity.

### 12.3 Runtime acceptance, only after separate authorization

1. Provision runtime state with an explicit generic root.
2. Confirm metadata-only presence of `install.id`, `mariadb-identity.json`, and expected protected secret files; print no secret content.
3. Start Runtime Manager under the same user context as Apache.
4. Confirm the expected ApplyMate named pipe exists while the helper runs.
5. Confirm `runtime.local_fallback` remains disabled and `bootstrap/cache/config.php` remains absent.
6. `httpd.exe -t` → `Syntax OK`.
7. `httpd.exe -S` still shows `applymate.local`, unchanged `startup.local`, and `localhost` alias.
8. `http://applymate.local/` → HTTP 200 with expected shell.
9. `http://applymate.local/up` → HTTP 200.
10. `http://applymate.local/api/v1/health` → success payload.
11. No new `runtime_database_config_unavailable` in Laravel logs.
12. No database connection to port 3306, no migration, and no seeder.

---

## 13. Risks and unresolved decisions

| ID | Risk / decision | Recommended position |
|---|---|---|
| R1 | Whether to keep a compatibility R16 CLI route | Remove from production surface; retain only test-only seams using temporary directories. |
| R2 | Local install root policy | Do not accept the XAMPP source tree as a packaged root; use an explicit staged payload if local packaged testing is authorized. |
| R3 | Secret provisioning source for local development | Use approved commands with fresh/generated values or owner-supplied hidden input; never import from R16/R11/R8. |
| R4 | Apache and helper running under different users | Prefer same-user execution; otherwise require an explicit non-secret state override and owner approval. |
| R5 | Fixed port `3313` vs allocator range | Keep fixed narrow first-run port for the smallest change; general allocation is a separate decision. Never use `3306`. |
| R6 | Partial datadir repair | Block and require owner-approved correction; automatic deletion is not safe. |
| R7 | NSIS installer remains incomplete | Generic first-run does not solve packaging; installer readiness remains independently `BLOCKED`. |
| R8 | HTTP acceptance cannot be proven from source review | Do not promote the milestone until HTTP acceptance passes. |
| R9 | Developer may enable `local_fallback` | Treat as contract violation; only Runtime Manager may supply DB config in this architecture. |
| R10 | Packaged artifact hash/version drift | Preserve current verification; update hashes/version only through an approved release process. |

---

## 14. Safety confirmation

For this report:

- Read-only source and report inspection only.
- Only this report was created.
- No source, configuration, installer, dependency, process, runtime state, `.env`, credential, private key, certificate, Apache/PHP setting, DLL, database, migration, seeder, or Git state was changed.
- No R16, R11, or R8 filesystem resource was accessed.
- No protected token/secret/identity content was opened or printed.
- No database port, MySQL, MariaDB, or other service was contacted or started.
- No cleanup, deletion, move, staging, commit, push, or forced operation was performed.
- Existing backups remain preserved.

---

## 15. Final verdict

**PARTIAL.**

The generic architecture and smallest safe implementation plan are defined, and the current R16 coupling is verified. However, no generic implementation exists yet, the current first-run CLI still rejects non-R16 roots, and the local Laravel runtime remains blocked until the Runtime Manager state, identity, protected records, and named pipe are provisioned through the approved path and HTTP acceptance passes.
