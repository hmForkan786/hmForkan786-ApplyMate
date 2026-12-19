# ApplyMate Priority 4.2 — Installer Implementation Report

**Date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (before and after)
**Mode:** Current-source implementation. No historical report overwritten; no protected resource touched.
**Final verdict:** `IMPLEMENTATION PARTIAL — EXTERNAL BLOCKERS REMAIN`

---

## 1. One-time source baseline (implementation authority)

- Canonical trees confirmed from prior accepted evidence: `backend/`, `frontend/`, `src-tauri/`, `runtime-manager/`, `worker/`. Root legacy trees untouched.
- Reused existing Runtime Manager CLI: `first-run-complete --install-root … --user-data-root … --state-dir … [--execute]`, `serve`, `provision*`, `recover-app-key-rotation`, `shutdown-mariadb`, `verify-db-grants` (`runtime-manager/src/main.rs`, `src-tauri/src/lib.rs:319-351`).
- Install layout reused from `runtime-manager/src/install_layout.rs`: helper at install root; `app\backend`, `app\worker`, `runtime\php\php.exe`, `runtime\mariadb\bin\mysqld.exe`, `runtime\python\python.exe`.
- No new service manager was introduced; the installer only stages files and delegates lifecycle to the existing helper.
- Existing installer artifacts were inspected and left unchanged: `installer/ApplyMate.nsi`, `ApplyMate-UserTest.nsi`, `ApplyMate.iss` (corrupted tail), two historical setup EXEs. The corrupted `.iss` was not reused.

## 2. Source changes

### Created (all under `installer/`, new paths)
| File | Purpose | Status |
|---|---|---|
| `installer/src/ApplyMate-Installer.nsi` | Clean NSIS source; parameterized `PAYLOAD_DIR`, `OUTPUT`, `INSTALLDIR`, `APPVERSION`; per-user default; explicit generated file list; manifest gate; shortcuts; data-preserving uninstall | IMPLEMENTED |
| `installer/src/hooks.nsh` | Pre/post install/uninstall hooks; no auto-start; data-preservation messages | IMPLEMENTED |
| `installer/src/packaging/allowlist.py` | D-10 positive allowlist, exclusion regexes, fail-closed staging validator, blocked-payload report | IMPLEMENTED + TESTED |
| `installer/src/packaging/payload_manifest.py` | Deterministic SHA-256 manifest generator/verifier, aggregate hash, NSIS include renderer (no recursive wildcard) | IMPLEMENTED + TESTED |
| `installer/src/packaging/build_payload.py` | Isolated staging builder from canonical sources; refuses overwrite; reports missing/blocked payloads; emits manifest + payload file list | IMPLEMENTED + TESTED (synthetic blocked case) |
| `installer/src/packaging/verify_payload.ps1` | Install-time PowerShell SHA-256/size/unmanifested-file verifier | IMPLEMENTED + PARSE VERIFIED |
| `installer/src/lifecycle/{first_run,repair,upgrade,uninstall}.ps1` | First-run helper wrapper (preflight by default, `-Execute` opt-in), bounded repair, backup-aware upgrade, data-preserving uninstall wrappers | IMPLEMENTED + PARSE VERIFIED |
| `installer/src/tests/test_packaging.py` | 11 stdlib tests | IMPLEMENTED + PASSED |
| `installer/docs/BUILD.md`, `installer/docs/OPERATIONS.md` | Build and operation instructions | IMPLEMENTED |

Generated test caches (`installer/src/**/__pycache__/*.pyc`) were produced by Python tooling; they are excluded by the allowlist and are not source deliverables.

### Modified
None. No application source, existing installer script, `.env`, lockfile, `.gitignore` or historical report was changed.

## 3. Installer

- **NSIS source:** `installer/src/ApplyMate-Installer.nsi` — NSIS script (MUI2), `RequestExecutionLevel user`, default install `%LOCALAPPDATA%\Programs\ApplyMate`, no `File /r`, no `.iss` dependency.
- **Staging layout:** `ApplyMate.exe`, `ApplyMate.RuntimeManager.exe`, `app/backend/**`, `app/worker/{main,launcher,protected_token,requirements}`, `runtime/{php,mariadb,python}/**` when qualified, `installer/**` metadata, `payload-manifest.json`.
- **Allowlist:** explicit positive patterns and exclusion regexes; `.env`, keys, DB files, logs, node_modules, dev vendor, POC, historical reports, `runtime/chromium` and MariaDB `data/` are rejected. Unexpected files fail closed.
- **Manifest:** schema v1, per-file SHA-256/size, aggregate SHA-256, deterministic ordering; install-time verifier rejects missing, mismatched and unmanifested files.
- **NSIS compile:** **BLOCKED — `makensis` is not installed.** No installer EXE produced. Static source checks pass (no wildcard, no corrupted `.iss` reference, required parameters present).

## 4. Lifecycle

| Workflow | Status | Notes |
|---|---|---|
| Fresh installation | IMPLEMENTED (source) | Explicit file list, manifest gate, shortcuts; first-run provisioning delegated to existing helper on first launch (D-12 explicit start) |
| Upgrade | IMPLEMENTED (source) | `upgrade.ps1` verifies inputs, backs up `%APPDATA%\ApplyMate` and manifest to a unique backup dir, invokes installer, verifies result; no data deletion |
| Repair | IMPLEMENTED (source) | `repair.ps1` verifies manifest, reports damaged components, read-only by default; `-Reinstall` requires an explicit verified installer path |
| Uninstall | IMPLEMENTED (source) | NSIS section removes install tree, shortcuts, uninstaller; `uninstall.ps1` checks that user data still exists after uninstall; no unrelated process termination |

## 5. Runtime integration

| Component | Status |
|---|---|
| Runtime Manager | IMPLEMENTED integration — reuse of `first-run-complete`/`serve`/maintenance commands; no competing service manager |
| PHP (D-03) | BLOCKED BY MISSING ARTIFACT — qualified PHP 8.4.28 payload absent; allowlist ready |
| MariaDB (D-04) | BLOCKED BY MISSING ARTIFACT — qualified 10.11.20 payload absent; layout and data-preservation rules implemented |
| Python (D-05) | BLOCKED BY MISSING ARTIFACT — qualified 3.12.10 embeddable payload absent; four worker source files staged |
| Chromium (D-06) | BLOCKED BY OWNER DECISION — not downloaded/bundled; allowlist rejects `runtime/chromium` |
| WebView2 (D-07) | BLOCKED BY OWNER DECISION — no offline installer bundled; no fresh-machine compatibility claim |
| License notices (D-09) | BLOCKED BY OWNER DECISION — no notices shipped |
| Signing (D-11) | NOT IMPLEMENTED — no certificate, no signing performed |

## 6. Tests

- Command: `python -m unittest discover -s installer/src/tests -v`
- **Result: 11 tests, 0 failures, 0 errors, PASS.**
- Coverage: allowlist accept/exclude, fail-closed staging validation, manifest generate/verify/tamper, unmanifested file detection, NSIS include has no wildcard, NSIS source static checks, installer source files exist, all PowerShell scripts parse, blocked payload reporting (no fabricated payloads).
- `python -m py_compile` on all Python modules: PASS.
- PowerShell `Parser::ParseFile` on all five `.ps1` files: 0 parse errors.
- Synthetic `build_payload.py` run against an empty isolated source: exit code non-zero with explicit blocked-payload report; **no fake payload created**.

## 7. Build

- Installer executable produced: **NO** — `makensis` missing and all four runtime payload directories absent.
- No artifact path, size or SHA-256 to report for an installer EXE.
- Historical `installer/*.exe` files unchanged (timestamps 2026-11-27; sizes 206,111,016 B and 206,148,058 B).

## 8. Safety

- Protected runtimes `37c32b63fcab9f08`, `7a7879e878ad1934`, `f1a264d1ab7a2293` untouched; no XAMPP start/stop; no port 3306/8000 access; no protected folder used.
- No secret printed or embedded; no `.env`, registry, environment, service or scheduled-task change.
- No package installed, no payload downloaded, no build/run of installer, no cleanup or recursive deletion of project files.
- Git: HEAD unchanged; 249 dirty entries; **0 staged**; no commit/push/reset/clean/stash.
- Disk before/after: 43.04 GB free.

## 9. Remaining blockers

1. D-06 Chromium acquisition/bundling — owner blocked.
2. D-07 WebView2 offline installer — owner blocked.
3. D-09 redistribution/license notices — owner blocked.
4. D-03/D-04/D-05 qualified runtime payload artifacts absent.
5. `makensis` unavailable (tool installation not authorized).
6. D-11 signing certificate/custody unresolved.
7. Runtime Manager port-allocation stub and backup binary wiring remain separate code issues (out of installer scope).

## 10. Final verdict

`IMPLEMENTATION PARTIAL — EXTERNAL BLOCKERS REMAIN`

Installer source, allowlist, manifest tooling, lifecycle wrappers and tests are implemented and passing. A working installer executable cannot be produced without owner-blocked payload decisions, qualified artifacts and an NSIS compiler. Production readiness is not claimed.
