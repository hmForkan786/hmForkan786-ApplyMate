# Stage 3C-5X-P4-R7 — Release Build and Installation

**Date:** 2026-11-22
**Stage:** 3C-5X-P4-R7
**Type:** Release build and install (no live execution, no process terminated)
**Verdict:** **PASS — corrected helper built and installed successfully**

---

## 1. Source verification

Source changes from P4-R4, R5, R6 verified present:

| File | Change |
|---|---|
| `runtime-manager/src/install_layout.rs` | Path override args (`--user-data-root`, `--mariadb-runtime`, `--mariadb-config`, `--mariadb-data`), override fields on `InstallLayout`, `from_roots_with_overrides()`, override-aware `mariadb_executable()`/`mariadb_working_dir()`/`mariadb_defaults_file()` |
| `runtime-manager/src/main.rs` | `cmd_serve()` parses and passes overrides to `ServerConfig`; help text documents all serve options |
| `runtime-manager/src/server.rs` | `ServerConfig`/`WorkerConfig` carry override fields; `install_root_args()` forwards them |
| `runtime-manager/src/mariadb_config.rs` | `paths_from_layout()` uses overrides; `ProcessMariaDbVersionProbe` runs `mysqld --version` with timeout/bounded output; `expected_version` param in `mariadb_preflight()` |
| `runtime-manager/src/php_config.rs` | `ProcessPhpVersionProbe` runs `php -v`/`-m`; `dll_exists()` fallback; `parse_php_version()` |
| `runtime-manager/src/python_config.rs` | `ProcessPythonVersionProbe` runs `python -V`/`-c importlib.metadata` import check; `parse_python_version()` |
| `runtime-manager/src/runtime_preflight.rs` | Uses all three process probes; port resolved from identity record |

Verification:
- Full Rust suite: **665 passed, 0 failed** (`--test-threads=1`)
- `cargo check --offline --locked`: Finished, 0 errors
- `cargo fmt --check`: No diffs in `src/` files

---

## 2. Cargo.lock verification

SHA-256: `b429d8243d739326e273101f7941d8b8cf8de6a3bf10b480018a0eb1c5e47935` (unchanged). No dependency changes.

---

## 3. Build result

Command:
```
CARGO_TARGET_DIR=C:\ApplyMate-Integration-Test\build-target
cargo build --offline --locked --release --target x86_64-pc-windows-msvc
```

Result: **Finished `release` profile [optimized] target(s) in 22.92s**

---

## 4. Release executable verification

| Property | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\build-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| SHA-256 | `32cd03530432abb74ee6358095adeab8046f7018d5a24be3647e38b9c1854a28` |
| Size | 3,983,872 bytes |
| PE signature | `0x00004550` |
| PE machine | `0x8664` (Windows x64) |
| Build timestamp | 2026-11-22 11:05:29 |

---

## 5. No running Runtime Manager process

Verified: 0 applymate-runtime-manager / ApplyMate.RuntimeManager processes running. Safe to install.

---

## 6. Backup of existing installed executable

| Property | Value |
|---|---|
| Backup path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe.20261122-110552.bak` |
| Backup SHA-256 | `274fcda74edac3205f48a6b9e5b5d5008409c1cb80c7e52a7499d12f87373547` (previous installed) |
| Backup size | 3,966,464 bytes |

Backup retained. All 9 backups preserved; none deleted.

---

## 7. Install result

New executable copied to `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe`.

| Property | Value |
|---|---|
| Installed SHA-256 | `32cd03530432abb74ee6358095adeab8046f7018d5a24be3647e38b9c1854a28` |
| Build-target SHA-256 | `32cd03530432abb74ee6358095adeab8046f7018d5a24be3647e38b9c1854a28` |
| Match | **Yes** (byte-identical) |
| Size | 3,983,872 bytes |
| MTime | 2026-11-22 11:05:29 |

---

## 8. CLI verification

Help output confirms command registration:

| Command | Present |
|---|---|
| `serve --state-dir <dir> [options]` | Yes |
| `provision-status --state-dir <dir>` | Yes |
| `shutdown-mariadb --state-dir <dir>` | Yes |
| `start` | IPC command (handled by serve mode, not CLI subcommand) |
| `stop` | IPC command (handled by serve mode, not CLI subcommand) |
| `preflight` | IPC command (handled by serve mode, not CLI subcommand) |

This is the expected architecture: provisioning commands and `serve` are CLI subcommands; `start`/`stop`/`preflight`/`status` are IPC requests sent to a running `serve` instance.

Path override arguments documented:
- `--user-data-root <path>`
- `--mariadb-runtime <path>`
- `--mariadb-config <path>`
- `--mariadb-data <path>`

---

## 9. Safe read-only checks (no service Start)

`provision-status` (CLI, no service launch):
```
provision-status worker_token=present db_probe=present runtime_control=present db_shutdown=present app_key=present previous_app_key=missing app_key_rotation=stable
```
Exit code: 0. All credentials present. No services started.

---

## 10. Safety confirmation

- **No process was started, stopped, or terminated.** P2 (PID 13428) and P3 (PID 16532) MariaDB instances are not running (observed, not touched by this stage). No Runtime Manager serve process running.
- **No SQL was executed.** No connection was made to any MariaDB instance.
- **No DPAPI credentials were read or modified.**
- **No provisioning, Start, Stop, or shutdown command was run.**
- **P2, XAMPP (port 3306), Wondershare (PID 13028):** Untouched.
- **No `.env`, database files, queue jobs, or canonical project files were modified.**
- **No old backups were deleted.** All 9 backups preserved.
- **Git state unchanged:** Staged 0, modified 21, untracked 39,119, HEAD `a5c885ba…`.
- **Cargo.lock unchanged:** SHA-256 `b429d824…e47935`.

---

## 11. Verdict

**PASS.** The final corrected Runtime Manager (SHA-256 `32cd0353…1854a28`) has been built in Release mode and installed into the isolated test environment. It contains all P4-R4 (path overrides), R5 (MariaDB version detection), and R6 (PHP/Python version + dependency detection) changes. The installed executable hash matches the build-target hash. CLI help confirms all commands. All credentials present via read-only `provision-status`. No live execution, process termination, or database access occurred.

**The Runtime Manager is now ready for a controlled live Start → Smoke → Stop lifecycle test.** No next stage auto-started. Stopping for owner review.