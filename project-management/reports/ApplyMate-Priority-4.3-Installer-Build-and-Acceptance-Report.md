# ApplyMate Priority 4.3 — Installer Build and Acceptance Report

**Date:** 2026-12-06 (session continued from 2026-12-05)
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (before and after)
**Mode:** Build, integration and acceptance testing. No research-only phase created.
**Final verdict:** `PARTIAL — DEVELOPMENT INSTALLER BUILT, PRODUCTION BLOCKERS REMAIN`

---

## 1. Build readiness

| Check | Result |
|---|---|
| `makensis` on PATH | Missing |
| Existing NSIS compiler | `C:\Program Files (x86)\NSIS\makensis.exe`, version **v3.13**, SHA-256 `4ec390d0…` |
| NSIS includes | `MUI2.nsh` and `MUI.nsh` present — source compatible |
| Disk before staging/build | 43.02 GB free |
| Disk after acceptance | ~33.7 GB free |
| Staging directory | New unique isolated directory under `%TEMP%`, confirmed not protected and not pre-existing |
| Payload manifest | Generated, deterministic, verified |
| Build configuration | Complete for a development harness; production incomplete (payloads blocked) |
| Git | 249 dirty entries, 0 staged, HEAD unchanged |

## 2. Payload qualification

| Payload | Status |
|---|---|
| PHP 8.4.28 | BLOCKED BY MISSING ARTIFACT — no qualified payload directory |
| MariaDB 10.11.20 | BLOCKED BY MISSING ARTIFACT |
| Python 3.12.10 | BLOCKED BY MISSING ARTIFACT |
| Chromium r1134 | BLOCKED BY OWNER DECISION (D-06) — not downloaded or bundled |
| WebView2 offline installer | BLOCKED BY OWNER DECISION (D-07) — not downloaded or bundled |
| Redistribution notices | BLOCKED BY OWNER DECISION (D-09) — no `legal/` payload |
| Code signing | D-11 conditional — no certificate, nothing signed |

No fake PHP/MariaDB/Python/Chromium/WebView2 binaries were created. The development harness uses three clearly labeled **text** fixture files:
`DEV-FIXTURE-NOT-A-PHP-RUNTIME.txt`, `DEV-FIXTURE-NOT-MARIADB.txt`, `DEV-FIXTURE-NOT-PYTHON.txt`. These are not executable runtime components and are labeled in the report and output name.

## 3. Staging and manifest

- Staging builder: `installer/src/packaging/build_payload.py`.
- Builder exit code 2 with four explicit blocked payloads; **no bypass** of the gate.
- Allowlist validation: **PASS**, 8,188 accepted files initially; 1,625 skipped by exclusion rules.
- Final dev-harness staging: 8,193 included files; manifest contains 8,192 file entries (manifest itself excluded), aggregate SHA-256 `c8d73be70ee3236bb28518706e8d063df3e0e2b5b8976641c8f80af6cb0d428c`.
- `verify_payload.ps1 -InstallDir <staging>`: **PASS — 8,192 files verified**.
- No `.env`, key, local DB, log, POC, historical installer or unrelated file entered staging (allowlist tested).

### Fixes made during this phase (source files owned by P4.2 implementation)
- `installer/src/packaging/allowlist.py`: allow generated `installer/payload_files.nsh`.
- `installer/src/packaging/payload_manifest.py`: `/oname=` now uses the file basename only (previous full-path `/oname=` caused NSIS to install only 3 files).
- `installer/src/packaging/verify_payload.ps1`: ignores NSIS-generated `Uninstall.exe`; added entry index to mismatch diagnostics.
- `installer/src/ApplyMate-Installer.nsi`: added optional `NO_SHORTCUTS` compile define for isolated acceptance.
- `installer/src/lifecycle/{upgrade,repair}.ps1`: use NSIS `/D=` install-directory argument.

## 4. Installer compilation

| Item | Result |
|---|---|
| Compiled successfully | **YES — development harness only** |
| Source | `installer/src/ApplyMate-Installer.nsi` |
| Compile command | `makensis /DPAYLOAD_DIR=<staging> /DOUTPUT=<out>\ApplyMate-0.1.0-DEV-HARNESS-Setup.exe /DNO_SHORTCUTS /DAPPVERSION=0.1.0-DEV-HARNESS` |
| Artifact | `C:\Users\Admin\AppData\Local\Temp\applymate-p43-final3-50a003e3bd88495786a4b78c0f2b47c2\ApplyMate-0.1.0-DEV-HARNESS-Setup.exe` |
| Size | 11,935,025 bytes |
| SHA-256 | `720ae174262e5ae10d28e821f8db07dd9d96cb6d041b42490a995c981b2df068` |
| Build log | same output directory, `build.log` |
| Signature | Unsigned (D-11 conditional; no signing performed) |
| Production installer | **NOT BUILT** |

Earlier historical installer EXEs in `installer/` were not overwritten.

## 5. Acceptance results

| Workflow | Result | Evidence |
|---|---|---|
| Fresh installation (isolated) | **TESTED AND PASSED** | Silent install into unique `%TEMP%` directory, exit 0, 8,194 files installed; `payload-manifest.json`, `ApplyMate.exe`, helper, backend `artisan`, SPA `index.html`, worker launcher and labeled PHP fixture present |
| Installed payload verification | **TESTED AND PASSED** | `verify_payload.ps1` on installed directory: `payload verification OK: 8192 files`, exit 0 |
| Shortcut creation | **NOT TESTED** | Harness compiled with `NO_SHORTCUTS` to avoid modifying the user's Start Menu |
| Runtime Manager detection | **PARTIAL** | Real helper EXE installed; runtime start not executed because qualified PHP/MariaDB/Python payloads are absent (D-12 explicit start honored) |
| Runtime startup / health / application open | **BLOCKED BY MISSING ARTIFACT** | No qualified runtime payloads; no services started |
| Missing browser dependency reporting | **NOT TESTED** | Chromium D-06 blocked; no browser launched |
| Repair (read-only) | **TESTED AND PASSED** | `repair.ps1 -InstallRoot <install>`: manifest verified, no action required, exit 0; no data modified |
| Upgrade wrapper | **PARTIAL — TESTED WITH FAILED POST-VERIFY** | Backup directory created and reinstall executed; post-upgrade manifest verification returned exit 1 in the completed run. A focused reproduction was started but its result was not available at report time; treat upgrade as **NOT ACCEPTED** until resolved |
| Uninstall | **TESTED AND PASSED** | Uninstaller exit 0; install directory removed; `%APPDATA%\ApplyMate` state unchanged (no user data existed/was created by the harness) |
| User-data preservation | **TESTED AND PASSED** | `%APPDATA%\ApplyMate` existence unchanged across install/upgrade/uninstall |

### Automated checks
- `python -m unittest discover -s installer/src/tests -v`: **11 tests, 0 failures, PASS**.
- `python -m py_compile` on all packaging and test modules: PASS.
- PowerShell `Parser::ParseFile` on all installer scripts: 0 parse errors.
- Allowlist inclusion/exclusion, secret-name exclusion, path traversal, missing-payload rejection, manifest tamper/extra-file detection, NSIS include wildcard prohibition: all covered by the passing suite.

## 6. Security and reliability

- Explicit allowlist only; no `File /r` wildcard in the new NSIS source.
- Payload SHA-256 verification and aggregate hash enforced at staging and after install.
- Exclusion rules cover `.env`, keys, credentials, DB files, logs, node_modules, dev vendor, POC trees, historical installers and `.git`.
- No secret value printed or packaged; fixtures are text markers.
- Uninstall removes only the install tree; user data root preserved.
- No process was terminated by port number. The only process launched was the test installer/uninstaller with verified identity; it completed before acceptance checks.
- No signing keys generated, no certificate configured, no code signing performed.

## 7. Remaining blockers

1. D-06 Chromium — BLOCKED; browser automation cannot be accepted.
2. D-07 WebView2 — BLOCKED; fresh-machine compatibility not claimed.
3. D-09 redistribution notices — BLOCKED.
4. D-03/D-04/D-05 qualified PHP/MariaDB/Python artifacts absent — prevents production installer.
5. D-11 signing certificate/custody unresolved.
6. Upgrade post-verify failure — requires diagnosis before upgrade acceptance.
7. Shortcut workflow not tested by design (NO_SHORTCUTS harness).
8. Runtime lifecycle, health, application open, migration and first-run provisioning not tested with real payloads.

## 8. Final verdict

`PARTIAL — DEVELOPMENT INSTALLER BUILT, PRODUCTION BLOCKERS REMAIN`

Compiled: development harness only. Installed: yes (isolated). Payload verification after install: passed. Repair read-only: passed. Uninstall: passed. User data preserved: passed. Upgrade: executed but post-verification failed and is not accepted. Runtime start/application open: not tested. Production installer: not built. No production readiness is claimed.
