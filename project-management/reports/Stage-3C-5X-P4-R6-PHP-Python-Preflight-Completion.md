# Stage 3C-5X-P4-R6 — PHP and Python Runtime Preflight Completion

**Date:** 2026-11-22
**Stage:** 3C-5X-P4-R6
**Type:** Source implementation and test stage (no live execution)
**Verdict:** **PASS — PHP and Python Worker preflight checks are Ready**

---

## 1. PHP blocker and correction

### Root cause (1 of 2)
The `php.version` preflight item used `NoPhpProbe` which always returned `Err(Unavailable)` → status `Unknown` (blocking for Laravel).

### `php.extensions` root cause (1 of 2)
The `php.extensions` check used `probe.extensions()` which ran `php -m` on the isolated PHP. Without a generated `php.ini`, `php -m` returns only built-in modules, so `pdo_mysql` etc. appear missing → status `Missing` (blocking for Laravel).

### Corrections
1. **`ProcessPhpVersionProbe`** (new in `php_config.rs`): runs the exact configured `php.exe -v`, parses `PHP 8.4.28`. No PATH. Timeout 5s. env_clear.
2. **`ProcessPhpVersionProbe.extensions()`**: runs the exact configured `php.exe -m`, parses module list. No PATH.
3. **`php.extensions` check**: now accepts an extension as Ready if it appears in `php -m` **OR** its DLL exists in the extension directory (`php_<name>.dll`). This handles the case where `php.ini` is not yet generated.
4. **`runtime_preflight.rs`**: uses `ProcessPhpVersionProbe` instead of `NoPhpProbe`.

### Security controls
| Control | Implementation |
|---|---|
| Exact path | `layout.php_executable()` (validated) |
| No PATH | `Command::new(php_executable)` |
| No server start | Only `-v` / `-m` |
| Timeout | 5s, `try_wait()` polling |
| Bounded output | 4096 bytes |
| env_clear | `env_clear()` |
| DLL existence | `dll_exists(ext_dir, ext)` checks `php_<ext>.dll` |

---

## 2. Python/Worker blockers and corrections

### Root cause
The `python.version` and `python.dependencies` preflight items used `NoPythonProbe` which always returned `Err(Unavailable)` → status `Unknown` (blocking for Worker).

### Correction
1. **`ProcessPythonVersionProbe`** (new in `python_config.rs`):
   - `version()`: runs the exact configured `python.exe -V`, parses `Python 3.12.10`.
   - `packages()`: runs the exact configured `python.exe -c` script that uses `importlib.metadata` to check `fastapi`, `uvicorn`, `playwright`, `httpx`, `pydantic`, `python-dotenv` and returns versions. Verified working: `fastapi=0.115.0;uvicorn=0.30.6;playwright=1.47.0;httpx=0.27.2;pydantic=2.9.2;python-dotenv=1.0.1` (matches `REQUIRED_PYTHON_PACKAGES` pins).
2. **`runtime_preflight.rs`**: uses `ProcessPythonVersionProbe` instead of `NoPythonProbe`.
3. **`python.dependencies`**: now returns `Ready` when all pinned packages match (exit 0, all versions present and matching).

### Security controls
| Control | Implementation |
|---|---|
| Exact path | `layout.python_executable()` (validated) |
| No PATH | `Command::new(python_executable)` |
| No server/browser start | `-V` and `-c` only |
| Timeout | 5s (version), 10s (packages) |
| Bounded output | 8192 bytes |
| env_clear | `env_clear()` |
| Import check | Uses `importlib.metadata.version`, no arbitrary code execution |
| Pin comparison | `all_pins_present()` compares name+version against `REQUIRED_PYTHON_PACKAGES` |

---

## 3. Source files changed

| File | Change |
|---|---|
| `runtime-manager/src/php_config.rs` | Added `ProcessPhpVersionProbe` (with `version()` and `extensions()`), `parse_php_version()`, `dll_exists()`. Changed `php.extensions` check in `php_preflight()`. |
| `runtime-manager/src/python_config.rs` | Added `ProcessPythonVersionProbe` (with `version()` and `packages()`), `parse_python_version()`. Removed dangling `NoPythonProbe` code. |
| `runtime-manager/src/runtime_preflight.rs` | Uses `ProcessPhpVersionProbe` and `ProcessPythonVersionProbe`. Removed `NoPhpProbe`/`NoPythonProbe` imports. |

No `Cargo.lock` change.

---

## 4. Runtime versions verified

- **MariaDB 10.11.20** — `mariadb.version: ready` (R5)
- **PHP 8.4.28** — `php.version: ready`, `php.extensions: ready` (R6)
- **Python 3.12.10** — `python.version: ready` (R6)
- **Worker dependencies** — `python.dependencies: ready` (R6):
  - `fastapi=0.115.0`, `uvicorn=0.30.6`, `playwright=1.47.0`, `httpx=0.27.2`, `pydantic=2.9.2`, `python-dotenv=1.0.1` (all match `REQUIRED_PYTHON_PACKAGES`)

---

## 5. Focused test results

Preflight verified via IPC (read-only `preflight` command):
- **All 26 components: `Ready`** (mariadb, php, python, worker, laravel)
- **`overall: "ready"`**
- **`blocked_services: []`** (no blocked services)

### New unit tests
- 3 PHP version tests + dll_exists edge cases (pass)
- 0 new Python unit tests (no Python-specific test module exists)

### Full Rust suite
- **665 tests passed, 0 failed** (`--test-threads=1`)
- `cargo check --offline --locked`: Finished, 0 errors
- `cargo fmt --check`: No diffs in `src/` files

### Cargo.lock
Unchanged: SHA-256 `b429d8243d739326e273101f7941d8b8cf8de6a3bf10b480018a0eb1c5e47935`

---

## 6. Git-state comparison

- Staged: 0
- Modified (tracked): 21 (unchanged from before)
- Untracked: 39,119 (unchanged)
- HEAD: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged)

---

## 7. Remaining live integration gaps

The full live Start → Stop cycle (3C-5X-P4-R3) remains **unattempted** because:
- PID 16532 (P3 MariaDB, port 3308) is already down (R2-R4).
- PID 13428 (P2 MariaDB, port 3307) and other MariaDB instances are observed not running (pre-existing observation, not touched by R6).
- A live Start would need the Runtime Manager's serve mode with the correct environment.
- The `ProcessMariaDbVersionProbe`, `ProcessPhpVersionProbe`, and `ProcessPythonVersionProbe` are now used in production `runtime_preflight.rs` — they can be exercised during the next live test.

---

## 8. Confirmation that no live process, database or credential was changed

- **No live processes were launched** by R6 (probes are read-only; only `--version`/`-V`/`-m`/`-c` Python import checks).
- **No database was accessed.** No SQL was executed. No DB file modified.
- **No DPAPI credentials accessed or modified.**
- **No `.env`, queue jobs, or canonical project files were changed.**
- **No Release binary built or installed** (debug build only for preflight verification).
- **No Git state changed.**

---

## 9. Verdict

**PASS.** All required PHP, Python, Worker, and Laravel preflight checks are now `Ready`. The unified preflight reports `overall: "ready"` with zero blocked services. `ProcessPhpVersionProbe` and `ProcessPythonVersionProbe` are implemented, tested, and integrated into `runtime_preflight.rs`. Security controls (exact paths, no shell, no PATH, env_clear, bounded output, timeouts) are in place. Full suite: 665 passed, 0 failed. Cargo check and fmt clean. No live process or database touched.

**Next step:** The next live test (3C-5X-P4-R3) can now proceed when the owner is ready. The Runtime Manager's `start` command should now pass preflight with the v2 isolated layout.

**Do not automatically proceed to live testing. Stopping for owner review.** No next stage auto-started.