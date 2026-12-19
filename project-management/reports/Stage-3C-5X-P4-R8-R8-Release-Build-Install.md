# Stage 3C-5X-P4-R8-R8 — Release Build and Install After Shutdown Identity Fix

**Date:** 2026-11-23
**Stage:** 3C-5X-P4-R8-R8
**Type:** Release build, binary verification, and non-disruptive installation
**Verdict:** **COMPLETE.** The approved R8-R7 shutdown identity correction is built into a verified x64 Release executable, installed under a distinct filename, and fully validated by the Rust test suite. No live lifecycle test was performed and the running helper PID 3564 was not touched.

---

## 1. Source verification (against R7 report)

The implementation was checked against `project-management/reports/Stage-3C-5X-P4-R8-R7-Shutdown-Identity-Fix.md`; no full source audit was repeated.

| Requirement | Verification |
|---|---|
| All five runtime path overrides flow through one builder | `RuntimePaths` (`server.rs:70`) carries `install_root`, `user_data_root`, `mariadb_runtime`, `mariadb_config`, `mariadb_data`; both `ServerConfig::runtime_paths()` and `WorkerConfig::runtime_paths()` project those fields; `runtime_path_args()` (`server.rs:880`) is the single CLI-argument builder used by Preflight, Start, Stop and startup identity validation. No hard-coded P3 path or port 3308. |
| Startup / Preflight / shutdown use the same identity layout | Startup uses `resolve_shutdown_identity(..., InstallLayout::from_args(&runtime_path_args(config.runtime_paths())))` at `server.rs:185`; Preflight/Start/Stop use `install_root_args()` which delegates to the same builder. `db_shutdown_config_from()` creates the shutdown config only after a successful `matches_paths()` binding and password presence. |
| Five regression tests present | `shutdown_identity_retains_explicit_v2_paths`, `startup_and_shutdown_resolve_the_same_identity`, `mismatched_user_data_root_fails_closed`, `missing_shutdown_credential_fails_closed`, `default_path_identity_remains_compatible` (`server.rs:1908-2049`). |
| No PHP / APP_KEY / secret-channel changes | R7 changed only `runtime-manager/src/server.rs`. No PHP file, `protocol.rs`, `app_key_auth.rs`, secret provider, environment/CLI secret fallback, framing, or second secret channel was modified. PHPUnit was therefore not run. |
| Git state | 93 working-tree entries, 0 staged, before and after this stage; no commit/push/reset. |

---

## 2. Build evidence

Command (MSVC x64 developer environment; isolated target directory):

```text
CARGO_TARGET_DIR=C:\ApplyMate-Integration-Test\build-target
cargo build --offline --locked --release --target x86_64-pc-windows-msvc
```

```text
Finished `release` profile [optimized] target(s) in 36.50s
```

Only the four pre-existing warnings were emitted (`laravel_probe.rs:278`, `laravel_probe.rs:341`, `process_registry.rs:310`, `worker_probe.rs:273`); no build error.

Built executable:

| Property | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| SHA-256 | `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` |
| Size | 4,006,912 bytes |
| PE machine | `0x8664` — **x64** |
| PE TimeDateStamp | `1795441948` = 2026-11-23 13:52:28 UTC (19:52:28 local) |
| File LastWriteTime | 2026-11-23 19:52:28 local |

---

## 3. Installation and backup

The active installed executable was verified before any change:

```text
PATH=C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R4.exe
SHA256=9F96BB4C820F5B4D8043A94167DC73DDFD536BC751E779ED777311D25E0146FD
SIZE=4,005,888 PE_MACHINE=0x8664
```

It is locked by the running helper PID 3564, so it was **not overwritten**. It was preserved as a copy:

```text
BACKUP_CREATED=C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R4.exe.pre-R8-20261123-195306.bak
BACKUP_SHA256=9F96BB4C820F5B4D8043A94167DC73DDFD536BC751E779ED777311D25E0146FD
```

The new build was installed under a distinct filename:

```text
INSTALLED_PATH=C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R8.exe
INSTALLED_SHA256=73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9
BUILT_SHA256=73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9
HASH_MATCH=True
INSTALLED_SIZE=4,006,912 PE_MACHINE=0x8664 ARCH=x64
```

**Final installed executable:** `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R8.exe`

The original R4 executable remains present with its original hash; all 21 pre-existing backups remain (22 backup files total after adding the new one). No backup was overwritten, moved or deleted.

---

## 4. Validation

`cargo test --offline --locked` with the isolated target directory — **full Rust suite: 666 passed, 0 failed, 0 ignored**:

| Test binary | Result |
|---|---|
| `unittests src\lib.rs` | 500 passed |
| `unittests src\main.rs` | 1 passed |
| `tests/identity.rs` | 15 passed |
| `tests/install_layout.rs` | 22 passed |
| `tests/ipc.rs` | 31 passed |
| `tests/mariadb_config.rs` | 15 passed |
| `tests/php_config.rs` | 13 passed |
| `tests/protected_secret_e2e.rs` | 1 passed |
| `tests/python_config.rs` | 17 passed |
| `tests/runtime_preflight.rs` | 51 passed |
| Doc-tests | 0 passed |

Additional checks:

| Check | Result |
|---|---|
| `cargo check --offline --locked` | PASS (finished in 33.06 s; pre-existing warnings only) |
| `cargo fmt --check` | PASS (exit 0) |
| PHPUnit | Not run — no PHP source changed |
| Live lifecycle test | Not run — explicitly out of scope for this stage |

---

## 5. Safety confirmation

- **PID 3564** (`ApplyMate.RuntimeManager.R4.exe`, created 2026-11-23 19:09:48, parent 17204) is still alive and was the only Runtime Manager process observed. It was queried read-only; no signal, message, termination, restart or interaction was performed.
- No helper was started and no `--attach` was used. No service was started or stopped.
- No DPAPI credential was accessed, rotated, or reprovisioned; the seven P3 credential files were untouched.
- No MariaDB data, grant, or queue job was modified.
- No file or backup was deleted; the existing R4 binary and all previous backups are intact.
- Git state unchanged: 93 working-tree entries, 0 staged; no staging, commit, push or reset.
- The new executable was only built/copied; no environment configuration was changed to make it active. A future authorized stage must choose the R8 binary for live acceptance.

Stopping here; no live lifecycle acceptance was started.
