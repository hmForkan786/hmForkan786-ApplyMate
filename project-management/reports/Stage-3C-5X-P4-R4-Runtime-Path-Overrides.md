# Stage 3C-5X-P4-R4 — Runtime Manager Explicit Path Configuration Support

**Date:** 2026-11-21
**Stage:** 3C-5X-P4-R4
**Type:** Source implementation and test stage (no live execution, no process touched)
**Verdict:** **PASS — path overrides implemented and tested**

---

## 1. Source files changed

| File | Change |
|---|---|
| `runtime-manager/src/install_layout.rs` | Added `USER_DATA_ROOT_ARG`, `MARIADB_RUNTIME_ARG`, `MARIADB_CONFIG_ARG`, `MARIADB_DATA_ARG` constants. Added override fields to `InstallLayout` struct. Added `user_data_root_from_args`, `mariadb_runtime_from_args`, `mariadb_config_from_args`, `mariadb_data_from_args` parsers. Added `from_roots_with_overrides()` method. Updated `from_args()` to parse all overrides. Updated `mariadb_executable()`, `mariadb_working_dir()`, `mariadb_defaults_file()` to use overrides. Updated `validate_payload()` to skip standard MariaDB checks when override is set. Override validation against approved root (install_root parent). |
| `runtime-manager/src/main.rs` | `cmd_serve` now parses and passes all 4 new overrides to `ServerConfig`. Help text updated. |
| `runtime-manager/src/server.rs` | Added override fields to `ServerConfig` and `WorkerConfig`. `install_root_args()` now includes all override args. Updated `test_worker()` construction. |
| `runtime-manager/src/mariadb_config.rs` | `paths_from_layout()` uses overrides for data_dir, config_path, error_log, pid_file, basedir. `build_config()` validates overridden paths against approved root instead of user_data_root. |
| `runtime-manager/src/runtime_preflight.rs` | `evaluate_preflight()` now accepts `InstallLayout` (instead of building from install_root). Port resolved from identity record (fallback 3307). |
| `runtime-manager/tests/install_layout.rs` | 3 new tests: valid v2 layout, runtime outside install root rejection, traversal rejection. |
| `runtime-manager/tests/runtime_preflight.rs` | Updated 5 call sites to new `evaluate_preflight` signature. |

No `Cargo.lock` change. No other source files modified.

---

## 2. Existing default behavior

When no overrides are supplied, all behavior is identical to before:
- Install root: derived from Helper executable parent (or `--install-root`)
- User-data root: `%APPDATA%\ApplyMate\`
- MariaDB runtime: `<install_root>\runtime\mariadb`
- MariaDB config: `<user_data_root>\mariadb\my.ini`
- MariaDB data: `<user_data_root>\database`
- MariaDB executable: `<install_root>\runtime\mariadb\bin\mysqld.exe`

All existing tests pass unchanged.

---

## 3. New CLI options and examples

Serve mode now accepts:

```
--user-data-root <path>     Override user-data root
--mariadb-runtime <path>    Override MariaDB runtime root (basedir)
--mariadb-config <path>     Override MariaDB config file path
--mariadb-data <path>       Override MariaDB data directory
```

Example (P3 v2 isolated layout):
```
ApplyMate.RuntimeManager.exe serve \
  --state-dir C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state \
  --install-root C:\ApplyMate-Integration-Test\install \
  --user-data-root C:\ApplyMate-Integration-Test\appdata\ApplyMate \
  --mariadb-runtime C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2 \
  --mariadb-config C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini \
  --mariadb-data C:\ApplyMate-Integration-Test\data\mariadb-v2
```

---

## 4. Path validation rules

Every supplied path is validated before Start:

1. **Canonicalization:** `normalize_absolute()` rejects `..` components, relative paths, UNC paths, and empty values.
2. **Runtime path:** Must be within the approved root (parent of install_root, i.e., the isolated root). Must not be a reparse point. Must contain `bin\mysqld.exe`.
3. **User-data path:** Validated as before (absolute, no traversal, no overlap with install root).
4. **Config path:** Must be within the approved root (install_root parent). Must not be a reparse point.
5. **Data path:** Must be within the approved root. Must not be a reparse point.
6. **Port:** Resolved from identity record (3308 for v2). Hardcoded 3307/3306 in preflight replaced with identity-derived port.
7. **Install-ID binding:** Unchanged. DPAPI credentials remain bound to install_id.
8. **Loopback-only:** Unchanged. MariaDB binds to 127.0.0.1.
9. **Port restrictions:** Unchanged. Approved ports 3307-3317, 3306 rejected.
10. **No XAMPP/P2 paths:** Rejected via approved-root containment check.

No existing isolation checks were weakened. All existing tests pass.

---

## 5. Preflight integration

Preflight now uses the resolved paths consistently:
- `mariadb.executable`: checks `layout.mariadb_executable()` (override-aware) → **ready** for v2
- `mariadb.config`: checks `layout.mariadb_defaults_file()` (override-aware) → **ready** for v2
- `mariadb.data_dir`: checks `paths_from_layout()` (override-aware) → **ready** for v2
- `mariadb.bind_address`: checks config file content → **ready** for v2
- `mariadb.protected_credential`: checks DPAPI probe secret → **ready**
- `mariadb.version`: **unknown** (pre-existing — version cannot be verified without running the binary; classified as required+blocking)

Preflight output identifies resolved paths without displaying credentials. No silent fallback to `runtime\mariadb`, `%APPDATA%\ApplyMate\mariadb\my.ini`, or `%APPDATA%\ApplyMate\database` when overrides are supplied.

---

## 6. Test results

### Focused tests
- `install_layout` tests: **24 passed, 0 failed** (3 new override tests)
- `runtime_preflight` tests: **15 passed, 0 failed** (5 call sites updated)
- `mariadb_config` tests: passed

### Full Rust suite
- **661 tests passed, 0 failed** (`--test-threads=1`)
- `cargo check --offline --locked`: Finished, 0 errors
- `cargo fmt --check`: No diffs in `src/` files

### Cargo.lock
Unchanged: SHA-256 `b429d8243d739326e273101f7941d8b8cf8de6a3bf10b480018a0eb1c5e47935`

---

## 7. Git-state comparison

- Staged: 0
- Modified (tracked): 21 (unchanged from before)
- Untracked: 39,119 (unchanged)
- HEAD: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged)

---

## 8. Confirmation that no live process or database was touched

- **No process was started, stopped, or terminated.** PID 13428 (port 3307) and PID 12828 (port 3306) remain running. PID 16532 (port 3308) already exited (R2-R4). No ApplyMate serve process running.
- **No SQL was executed.** No connection was made to any MariaDB instance.
- **No DPAPI credentials were read or modified.**
- **No database files were modified.**
- **No `.env`, queue jobs, or canonical project files were changed.**
- **No Release binary was built or installed.** (Debug build only, for testing.)

---

## 9. Known limitation

The `mariadb.version` preflight item remains `unknown` (classified as required+blocking) because version detection requires running the binary (a process launch), which preflight does not perform. This is a pre-existing design limitation, not introduced by R4. It means `Start` will still be blocked by preflight even with all path overrides working. Addressing this (e.g., classifying version as advisory, or detecting version from the file metadata) is out of scope for R4 and requires owner approval.

---

## 10. Verdict

**PASS.** Explicit path overrides (`--user-data-root`, `--mariadb-runtime`, `--mariadb-config`, `--mariadb-data`) are implemented, validated, and tested. All path-based preflight items are now `ready` for the v2 isolated layout. Existing production defaults are preserved. Security validation (containment, reparse-point rejection, traversal rejection) is enforced. 3 new tests added. Full suite: 661 passed, 0 failed. Cargo check and fmt clean. No live process or database touched.

**Do not automatically proceed to live testing. Stopping for owner review.** The remaining blocker for a full live Start → Stop cycle is the `mariadb.version` preflight item (unknown, blocking). This requires a separate decision on whether to classify version as advisory or detect it without process launch. No next stage auto-started.