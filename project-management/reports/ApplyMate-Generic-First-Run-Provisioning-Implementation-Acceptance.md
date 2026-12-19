# ApplyMate — Generic First-Run Provisioning Implementation Acceptance

**Date:** 2026-11-26  
**Type:** Source implementation and offline validation acceptance  
**Fixed project root:** `C:\xampp\htdocs\Laravel\ApplyMate`  
**Approved design:** `project-management/reports/ApplyMate-Generic-First-Run-Provisioning-Architecture.md`  
**Final verdict:** **PASS**

This verdict means the approved source implementation is complete and offline-tested. It does **not** mean live provisioning, packaged installation, HTTP acceptance, or release acceptance has been performed. No live first-run provisioning was executed, and no protected production resource was accessed.

---

## 1. Scope and verdict rationale

- **PASS for source implementation:** the production first-run CLI is generic, requires an explicit absolute install root, resolves user state from `%APPDATA%\ApplyMate`, keeps preflight read-only, and mutates only with `--execute`.
- **PASS for reuse and regression safety:** the existing `FirstRunCoordinator`, state policy, MariaDB initializer, protected secret implementation, named-pipe clients, and Laravel runtime-config providers were reused. No second provisioning system was introduced.
- **PASS for offline validation:** all required suites were run and passed, including 822 Runtime Manager tests, 287 backend PHPUnit tests, 60 root Laravel PHPUnit tests, 1 Tauri test, TypeScript checking, and frontend build.
- **BLOCKED by scope, not by implementation defect:** live runtime provisioning, real user-state creation, MariaDB startup, database connection, production helper startup, and HTTP acceptance remain outside this milestone.

No product capability was removed or changed. Changes are confined to the Runtime Manager first-run path boundary, its focused tests, and this acceptance report.

---

## 2. Files changed

### Source files

| File | Change |
|---|---|
| `runtime-manager/src/first_run_cli.rs` | Replaced the R16-only validator with a generic, strict CLI parser; added stable argument/layout error codes; added `--state-dir`; removed `--mariadb-runtime` from the production first-run CLI; enforced that state/config/data overrides remain inside the user-data root; preserved preflight-by-default and `--execute` mutation opt-in. |
| `runtime-manager/src/install_layout.rs` | Made `InstallLayout` the single source of generic first-run path truth: added `STATE_DIR_ARG`, state override storage, `from_roots_with_all_overrides`, `runtime_state_dir()` override support, `has_path_overrides()`, `MARIADB_DATA_DIR_NAME`, and validated override containment/reparse handling. |
| `runtime-manager/src/first_run.rs` | Added `FirstRunRequest::path_overrides_used`; `for_install_layout` now derives request paths from `InstallLayout`; `validate_user_data_request` keeps strict default paths when no override is present and accepts only distinct, contained paths when overrides are explicit. |
| `runtime-manager/src/mariadb_init.rs` | Added `InitLayout::{Isolated, UserData}` and narrow UserData containment validation so the existing MariaDB initializer can accept the generic user-data layout without changing its approved port, config, artifact, or datadir checks. |
| `runtime-manager/src/recovery.rs` | Maps `FirstRunLayout::{Isolated, UserData}` to `InitLayout::{Isolated, UserData}` at the recovery/initialization seam. |
| `runtime-manager/src/state.rs` | Removed the hard-coded `C:\Users\Admin\AppData\Roaming` fallback from `default_state_dir()`; state resolution now delegates to the shared layout helper. |
| `runtime-manager/src/main.rs` | Corrected the first-run usage text to the generic contract and removed the duplicate first-run usage line. Production dispatch already routes `first-run` to `first_run_cli::run_packaged`. |

### Test files

| File | Change |
|---|---|
| `runtime-manager/tests/generic_first_run.rs` | New focused offline suite with 17 tests covering generic roots, user-state resolution, explicit overrides, containment, distinctness, R16 hard-coding absence, identity/token preservation, pipe-name contract, and fail-closed behavior. |
| `runtime-manager/tests/recovery.rs` | Updated the CLI fixture from the removed `--isolated-root` first-run form to `--install-root`. |
| `runtime-manager/tests/mariadb_init.rs` | Updated existing fixture construction for `InitLayout::Isolated`. |

### Report

| File | Change |
|---|---|
| `project-management/reports/ApplyMate-Generic-First-Run-Provisioning-Implementation-Acceptance.md` | Created this acceptance report. |

No files were staged, committed, pushed, deleted, moved, or cleaned up. Unrelated pre-existing modified/untracked files were left untouched.

---

## 3. CLI contract

### 3.1 Command

```text
ApplyMate.RuntimeManager.exe first-run --install-root <absolute-path> [--user-data-root <dir>] [--state-dir <dir>] [--mariadb-config <file>] [--mariadb-data <dir>] [--execute]
```

### 3.2 Options

| Option | Required | Default | Meaning |
|---|---:|---|---|
| `--install-root <dir>` | Yes | None for first-run | Absolute packaged install root. Must contain the approved runtime/app payload. No development root or current-directory fallback. |
| `--user-data-root <dir>` | No | `%APPDATA%\ApplyMate` | Non-secret mutable user-data root; `USERPROFILE\AppData\Roaming` is a portable fallback only when `APPDATA` is absent. |
| `--state-dir <dir>` | No | `<user-data-root>\runtime-state` | Non-secret runtime-state override. Must be absolute and contained in the user-data root. |
| `--mariadb-config <file>` | No | `<user-data-root>\mariadb\my.ini` | Non-secret authoritative MariaDB config override. Must be named `my.ini` and contained in the user-data root. |
| `--mariadb-data <dir>` | No | `<user-data-root>\database` | Non-secret datadir override. Must be absolute, contained in the user-data root, and distinct from state/config. |
| `--execute` | No | Absent | Required for any mutation. Absence means read-only preflight. |

`--mariadb-runtime` is no longer part of the production first-run CLI. It remains only as an internal `InstallLayout` seam for existing staged/v2 layout tests.

### 3.3 Parser and exit behavior

The parser rejects missing values, duplicate options, unknown options, positional tokens, relative paths, `..` traversal, UNC/prefixed paths, empty values, and NUL-containing values. Stable argument codes include `missing_install_root`, `duplicate_install_root`, `duplicate_user_data_root`, `duplicate_state_dir`, `duplicate_mariadb_config`, `duplicate_mariadb_data`, `duplicate_execute`, `unknown_argument`, `unexpected_positional_argument`, and the matching `malformed_*` codes.

Stable layout/validation codes include `install_root_relative`, `unsupported_install_root`, `path_traversal`, `invalid_path_override`, `install_user_data_overlap`, `reparse_point_rejected`, `user_data_containment_failed`, `user_data_layout_conflict`, `config_filename_invalid`, `xampp_path_rejected`, and `foreign_installation_path`.

| Exit code | Category | Meaning |
|---:|---|---|
| `0` | `preflight_passed` / `execution_completed` | Read-only preflight eligible, or explicit execution completed. |
| `2` | `invalid_arguments` | CLI syntax or path form rejected before validation. |
| `3` | `invalid_installation_identity` | Existing identity/state conflict or invalid installation identity. |
| `4` | `unsafe_path` | Relative, traversal, reparse, overlap, XAMPP, or R8/R11 path rejected. |
| `5` | `state_conflict` | Already provisioned or partial state; no mutation performed. |
| `6` | `preflight_blocked` | Read-only preflight could not approve execution. |
| `7` | `execution_failed` | Failure during explicit execution. |

CLI output is secret-free: fixed categories, stages, codes, and bounded diagnostics only. No credential is accepted on argv or environment for first-run.

---

## 4. Path separation

| Concern | Contract after implementation |
|---|---|
| Development source tree | `C:\xampp\htdocs\Laravel\ApplyMate` is **not** a packaged install root. It is rejected as `xampp_path_rejected`. |
| Production install root | `C:\Program Files\ApplyMate` remains the policy default constant. The generic first-run CLI still requires explicit `--install-root` and does not silently select that path, the current directory, or the development repository. |
| User-data root | `%APPDATA%\ApplyMate` by default; portable `USERPROFILE\AppData\Roaming` fallback only when `APPDATA` is unavailable. No hard-coded user profile remains. |
| Runtime state | `%APPDATA%\ApplyMate\runtime-state` by default, or an explicit contained `--state-dir`. |
| MariaDB config | `%APPDATA%\ApplyMate\mariadb\my.ini` by default, or an explicit contained `--mariadb-config` with filename `my.ini`. |
| MariaDB data | `%APPDATA%\ApplyMate\database` by default, or an explicit contained `--mariadb-data`. |
| Install vs. user data | Overlap is rejected in both directions. State, config, and data must be distinct and must not lie inside the install root. |
| Payload validation | Required directories and executables under `runtime\mariadb`, `runtime\php`, `runtime\python`, `app\backend`, and `app\worker` must exist before coordinator execution. |
| Reparse safety | Install root, user-data root, and explicit overrides are checked for reparse points. Ancestor reparse chains are rejected by shared first-run validation. |
| Foreign installations | XAMPP paths and R8/R11/R16 isolated path/pipe references remain fail-closed rejections. |

The development tree and production install root remain separate; no Apache/PHP configuration, hosts entry, vhost, or launcher configuration was changed in this milestone.

---

## 5. Identity and state behavior

- The existing `FirstRunCoordinator` is the only first-run coordinator. No second system was added.
- State classification is metadata-only for protected files. `control.token` is never opened for content.
- A valid existing `install.id` is reused byte-for-byte. A malformed install ID fails before writes.
- `control.token` is never overwritten. Conflicting `runtime.json` or `helper.log` content fails before mutation.
- An existing `mariadb-identity.json` must bind to the resolved install root, user-data root, config path, data directory, loopback host, approved port `3313`, and expected server identity. A conflict blocks first-run before any write.
- An absent MariaDB identity record is deferred, not fabricated by first-run.
- Private ACL behavior is unchanged: state and protected secret directories remain current-user-only.
- Preflight is read-only. `--execute` invokes only the existing state-provisioning and datadir-initialization seams.
- Safe retry is preserved: already-provisioned state returns `state_conflict` with zero provision/init calls; a valid existing install ID is preserved; partial state blocks execution until repaired.
- Protected records (`control.token`, DPAPI secret envelopes, APP_KEY records, and MariaDB identity) are not read for content, exported, printed, derived from old installations, or rewritten by this flow.

Focused coverage includes `new_installation_provisions_state_and_datadir_once`, `existing_install_id_is_preserved`, `existing_control_token_is_never_overwritten`, and `partial_state_blocks_execution_until_it_is_repaired`.

---

## 6. MariaDB integration

- `InitLayout::{Isolated, UserData}` was added to the existing narrow initializer. `recovery.rs` maps the first-run layout into that enum.
- Generic first-run produces `InitRequest` values with `layout = UserData`, user-data-root containment, the validated config path, and the validated datadir.
- The authoritative `my.ini` must contain loopback host `127.0.0.1`, port `3313`, an exact `basedir` of `<install-root>\runtime\mariadb`, and a `datadir` equal to the resolved data directory.
- Port `3306` (XAMPP) and port `3307` are rejected by existing policy. ApplyMate uses approved ports only, with `3313` fixed for the narrow initializer.
- Artifact verification remains unchanged: exact packaged `mariadb-install-db.exe` SHA-256, x64 PE architecture, and approved package version.
- The production runner uses `Command::new` with a fixed argument list; it does not use a shell, caller-supplied port, caller-supplied executable path, or caller-supplied server identity.
- Datadir classification remains fail-closed: empty is eligible; partial, populated, or initialized datadirs block mutation.
- No MariaDB server start, database connection, schema creation, migration, seeder, or port `3306` access was performed. Datadir initialization is the only narrow process boundary and is reachable only with explicit `--execute` through injected seams in tests.

---

## 7. Named-pipe and Laravel integration

- The helper control pipe remains `\\.\pipe\ApplyMate.RuntimeManager.<install_id>` from `state::pipe_name`.
- The protected AppKey/config pipe remains `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` in both the Runtime Manager server and Laravel clients.
- Laravel state resolution remains, in order: `APPLYMATE_STATE_DIR`, `backend\app\bootstrap\runtime-state-path.php`, then `%APPDATA%\ApplyMate\runtime-state`.
- `RuntimeDatabaseConfigServiceProvider` continues to reject a compiled config cache with `app_config_cache_present` and reject unavailable runtime config with `runtime_database_config_unavailable`.
- `runtime.local_fallback` remains disabled by configuration default, and tests prove that a local environment plus a disabled flag still fails closed.
- No `.env` database credential fallback was introduced. Laravel consumes database settings only through the protected named-pipe runtime-config channel.
- The focused test `helper_pipe_name_matches_laravel_client_contract` verifies the Rust/Laravel naming contract offline. Backend unit tests verify protected delivery, malformed/incomplete frame rejection, config-cache fail-closed, and disabled fallback.
- No production named pipe was created and no HTTP acceptance was run in this milestone. The required offline `runtime-manager\tests\ipc.rs` suite exercised test-owned helper processes and temporary named pipes only.

---

## 8. Security and fail-closed behavior

- Explicit install root only; no silent or development-repo root.
- Absolute-path, traversal, UNC/prefix, duplicate-option, unknown-option, and positional-argument rejection at the CLI boundary.
- Canonicalization, install/user-data non-overlap, reparse-point rejection, and state/config/data containment and distinctness checks.
- XAMPP and R8/R11/R16 path or pipe references are rejected by existing foreign-installation policy.
- Conflicting or malformed state and identity records stop the flow before mutation.
- Partial state and already-provisioned state return conflicts instead of retrying destructive work.
- Protected values never appear in argv, status output, logs, or diagnostics.
- Existing current-user-only ACL and DPAPI envelope behavior is reused without change.
- MariaDB artifact, config, port, and datadir checks remain strict; no weak fallback was added.
- Laravel runtime config fails closed when the helper/pipe is unavailable, the config cache is present, or local fallback is disabled.

---

## 9. Validation and exact test counts

All commands were run from the fixed project root or the stated subdirectory. Rust commands used the VS Build Tools environment because `link.exe` is not on the default `PATH`:

```text
"C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
```

### Runtime Manager

Command: `cargo test` in `runtime-manager`

**Result: 822 passed, 0 failed, 0 ignored, 0 measured, 0 filtered out.**

| Target | Result |
|---|---:|
| `src\lib.rs` unit tests | 581 passed |
| `src\main.rs` unit tests | 1 passed |
| `tests\first_run.rs` | 15 passed |
| `tests\generic_first_run.rs` | 17 passed |
| `tests\identity.rs` | 15 passed |
| `tests\install_layout.rs` | 22 passed |
| `tests\ipc.rs` | 31 passed |
| `tests\mariadb_config.rs` | 15 passed |
| `tests\mariadb_init.rs` | 22 passed |
| `tests\php_config.rs` | 13 passed |
| `tests\protected_secret_e2e.rs` | 1 passed |
| `tests\python_config.rs` | 17 passed |
| `tests\recovery.rs` | 12 passed |
| `tests\runtime_preflight.rs` | 51 passed |
| `tests\state_provisioning.rs` | 9 passed |
| Doc-tests | 0 passed |

Focused rerun command: `cargo test --test generic_first_run` in `runtime-manager`

**Result: 17 passed, 0 failed, 0 ignored, 0 measured, 0 filtered out.**

The focused suite includes all final override tests: contained `--state-dir`, `--mariadb-config`, and `--mariadb-data`; outside-user-data config/data rejection; outside-user-data state rejection; and equal state/data path rejection.

### Tauri shell

Command: `cargo test` in `src-tauri`

**Result: 1 passed, 0 failed, 0 ignored, 0 measured, 0 filtered out** across lib tests, plus 0 main tests and 0 doc-tests.

### Backend PHPUnit

Command: `php vendor/bin/phpunit` in `backend`

**Result: OK (287 tests, 1669 assertions).**

### Root Laravel PHPUnit

Command: `php vendor/bin/phpunit` in the project root

**Result: OK (60 tests, 249 assertions).**

### Focused Laravel runtime tests

Command: `php vendor/bin/phpunit tests/Unit/RuntimeDatabaseConfigTest.php tests/Unit/RuntimeAppKeyTest.php` in `backend`

**Result: OK (16 tests, 43 assertions).**

### Frontend type check and build

Commands: `npx vue-tsc -b --pretty false` and `npm run build` in `frontend`

- `vue-tsc`: exit code `0`, no diagnostics.
- `npm run build`: exit code `0`, `✓ built in 5.24s`.

The build emitted the pre-existing Vite notice that `frontend/src/stores/auth.ts` is both statically and dynamically imported. No type error or build error was produced.

### Validation notes

- Five pre-existing Rust compiler warnings remain in unrelated modules (`laravel_probe.rs`, `process_registry.rs`, `start_lifecycle.rs`, and `worker_probe.rs`). No new warning was introduced by the changed files.
- One earlier full Runtime Manager run encountered an intermittent IPC log-test failure; the isolated rerun and the final full run both passed with zero failures. The final counts above are from the final full run.
- No required suite was skipped.

---

## 10. Regressions

- No product capability was removed or narrowed.
- No second provisioning path, installer, Apache/PHP setting, hosts mapping, vhost, database schema, migration, seeder, or secret generation path was added.
- Existing state, identity, protected-secret, MariaDB, named-pipe, and Laravel fail-closed behavior remains intact.
- All required regression suites passed.
- The only build warning observed is pre-existing and unrelated to this milestone.
- Unrelated pre-existing working-tree changes were not staged, reverted, moved, or deleted.

---

## 11. Limitations

- This is source implementation and offline validation only.
- Live first-run provisioning was not executed.
- No packaged install root was created at `C:\Program Files\ApplyMate`.
- No real `%APPDATA%\ApplyMate` user state, runtime state, MariaDB config, or datadir was created.
- No MariaDB server process was started, no database was connected, and no port `3306` access was attempted. The narrow initialization process boundary was exercised with mocks.
- No production/protected helper process was started and no production named pipe was opened. The required offline IPC suite used test-owned temporary helper processes and pipes only.
- No APP_KEY, AppDb password, control token, MariaDB identity, or other real secret was generated or provisioned.
- The separate existing identity/secret provisioning commands remain required before Laravel can receive runtime database configuration.
- Generic state/config/data overrides must be supplied consistently by the helper and Laravel in any future live test; this milestone verifies the contract offline only.
- `applymate.local` HTTP acceptance remains outside this milestone and is not claimed.
- Installer implementation remains outside this milestone; the previously approved NSIS direction is unchanged.

---

## 12. Explicit scope and protected-resource confirmation

No action in this milestone:

- read, copied, derived from, canonicalized for use, or executed any R16, R11, or R8 root, ID, config, token, record, or process;
- read the content of `control.token`, DPAPI secret envelopes, APP_KEY records, `.env` database credentials, or any other protected production secret;
- overwrote a protected token, identity record, or state guard file;
- created a real user-state directory or generated a real secret;
- opened a database connection, accessed port `3306`, started MariaDB, ran migrations, or ran seeders;
- started a production/protected ApplyMate process or opened a production named pipe; the required offline IPC suite used isolated test-owned helper processes and temporary pipes only;
- changed Apache, PHP, hosts, vhost, installer, or launcher configuration;
- performed live provisioning, deletion, move, cleanup, staging, commit, or push.

All tests used unique temporary directories, synthetic non-secret fixtures, and mocked process/state boundaries.

---

## 13. Final verdict

**PASS**

The generic first-run provisioning source implementation is complete and offline-tested under the approved scope. This verdict is not live provisioning acceptance, packaged-install acceptance, or release acceptance.
