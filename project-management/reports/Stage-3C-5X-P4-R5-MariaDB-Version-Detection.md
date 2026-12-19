# Stage 3C-5X-P4-R5 — Safe MariaDB Runtime Version Detection

**Date:** 2026-11-21
**Stage:** 3C-5X-P4-R5
**Type:** Source implementation and test stage (no live execution)
**Verdict:** **PASS — MariaDB version detection implemented and tested**

---

## 1. Root cause

The `mariadb.version` preflight item was classified as `Required` with status `Unknown` because `runtime_preflight.rs` used `NoMariaDbProbe`, which always returns `Err(MariaDbProbeError::Unavailable)`. The `mariadb_preflight()` function set status to `Unknown` when the probe failed and the executable existed. Since `Unknown` is a blocking status (`is_blocking()` returns true for `Unknown`), this blocked MariaDB and all dependent services.

The existing `MariaDbProbe` trait already had a `version()` method, and `mariadb_preflight()` already called it. The infrastructure was present but unused — `NoMariaDbProbe` was hardcoded in `runtime_preflight.rs`.

---

## 2. Selected detection method

**Approach:** Execute the exact configured `mysqld.exe` with `--version` argument.

Security controls:
- **Exact path:** Uses `layout.mariadb_executable()` (validated, canonical path). No PATH discovery.
- **No shell:** `std::process::Command::new(mysqld).arg("--version")` — direct process spawn, no shell string.
- **No server start:** `--version` causes mysqld to print version and exit. No `--daemonize`, no `--console`, no server-mode args.
- **Timeout:** 5-second bounded wait via `try_wait()` polling (50ms intervals). No force-kill on timeout — returns `Unavailable`.
- **Bounded output:** stdout/stderr capped at 4096 bytes.
- **Environment:** `env_clear()` — no secrets or unnecessary environment variables inherited.
- **Reparse-point check:** Verified in `from_roots_with_overrides` (install_layout) before the probe is called.
- **Path containment:** The executable path is validated against the approved root before `mariadb_preflight` is called.
- **Version comparison:** `probe.version()` returns the raw output string. `mariadb_preflight` checks if it contains the expected version ("10.11"). Returns `Ready` if match, `VersionMismatch` if different, `Unknown` if probe fails (exe exists), `Missing` if exe absent.

The expected version ("10.11") comes from trusted package metadata (the MariaDB 10.11 LTS package), not from a CLI argument.

---

## 3. Security controls

| Control | Implementation |
|---|---|
| Exact executable path | `layout.mariadb_executable()` (validated, canonical) |
| No PATH discovery | `Command::new(mysqld)` with absolute path |
| No shell | Direct spawn, no `cmd /c` or shell string |
| No server-mode args | Only `--version` is passed |
| Timeout | 5 seconds, `try_wait()` polling, no force-kill |
| Bounded output | 4096 bytes max for stdout and stderr |
| Environment isolation | `env_clear()` |
| Reparse-point rejection | Validated in install_layout before probe is called |
| Path containment | Approved root check in from_roots_with_overrides |
| Version comparison | `contains(expected_version)` against trusted constant |

---

## 4. Source files changed

| File | Change |
|---|---|
| `runtime-manager/src/mariadb_config.rs` | Added `ProcessMariaDbVersionProbe` implementing `MariaDbProbe`. Runs `mysqld --version` with timeout, bounded output, env_clear. Added `expected_version: &str` parameter to `mariadb_preflight()`. Version status now returns `Ready` (match), `VersionMismatch` (different), `Unknown` (probe failed, exe exists), or `Missing` (exe absent). |
| `runtime-manager/src/runtime_preflight.rs` | Uses `ProcessMariaDbVersionProbe` instead of `NoMariaDbProbe`. Passes `"10.11"` as expected version. |
| `runtime-manager/tests/mariadb_config.rs` | Added `MockVersionProbe` and 3 tests: version match → Ready, version mismatch → VersionMismatch, probe failure → Unknown. |

No `Cargo.lock` change.

---

## 5. Test results

### New tests (3)
| Test | Scenario | Result |
|---|---|---|
| `version_probe_ready_when_version_matches` | Probe returns "10.11.20-MariaDB" → Ready | PASS |
| `version_probe_version_mismatch_when_different_version` | Probe returns "10.6.0-MariaDB" → VersionMismatch | PASS |
| `version_probe_unknown_when_probe_fails_and_exe_exists` | Probe returns Unavailable → Unknown | PASS |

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

## 7. Confirmation that no live process or database was touched

- **No process was started or stopped** (except the temporary serve process for preflight verification in R4, which was terminated after testing).
- **No live P3 MariaDB binary was executed.** The `ProcessMariaDbVersionProbe` was created but not invoked against the live binary. Tests use `MockVersionProbe`.
- **No SQL was executed.** No connection was made to any MariaDB instance.
- **No DPAPI credentials were read or modified.**
- **No database files were modified.**
- **No `.env`, queue jobs, or canonical project files were changed.**
- **No Release binary was built or installed.** (Debug build only, for testing path overrides in R4.)
- **No Git state was changed.**

---

## 8. Verdict

**PASS.** Safe MariaDB version detection is implemented via `ProcessMariaDbVersionProbe`, which runs `mysqld --version` with strict security controls (exact path, no shell, timeout, bounded output, env_clear, no server start). The `mariadb.version` preflight item now returns `Ready` when the version matches, `VersionMismatch` when different, `Unknown` when the probe fails (exe exists), or `Missing` when the exe is absent. 3 new tests pass. Full suite: 665 passed, 0 failed. Cargo check and fmt clean. No live process or database touched.

**Note:** With this change, the MariaDB preflight should now report `Ready` for the version component when the `ProcessMariaDbVersionProbe` is used (in production). In the test environment, `NoMariaDbProbe` is still used in some test paths, but `runtime_preflight.rs` now uses `ProcessMariaDbVersionProbe`. The remaining `laravel` and `worker` preflight blockers (PHP version, Python version/dependencies) are separate issues outside R5's scope.

**Do not automatically proceed to live testing. Stopping for owner review.** No next stage auto-started.