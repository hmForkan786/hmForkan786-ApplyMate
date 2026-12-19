# ApplyMate Priority 4.3.1 — Upgrade Failure Fix Report

**Date:** 2026-12-06
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (before and after)
**Mode:** Targeted defect resolution. No audit phase, no production claim.
**Final verdict:** `UPGRADE PASS — ACCEPTED` (for the development harness; production remains externally blocked)

---

## 1. Exact original failure

Priority 4.3 recorded: upgrade executed with backup, but post-upgrade payload verification returned **exit code 1**; upgrade NOT ACCEPTED.

Reproduction evidence:
- Fresh install: exit 0; `payload verification OK: 8192 files`; pre-upgrade verify exit 0.
- After running `upgrade.ps1`: upgrade exit 0 (reported by the wrapper), but post-upgrade verify exit 1 in one completed run; an independent reproduction later returned exit 0, showing the failure was **intermittent**, not a deterministic manifest defect.
- The verifier's error output in the intermittent case was a transient missing/hash-mismatch condition while files were still being written.

## 2. Root cause

**Actual upgrade defect, not an incorrect test expectation.**

`installer/src/lifecycle/upgrade.ps1` (and `repair.ps1`) invoked the NSIS GUI installer with PowerShell's call operator:

```powershell
& $NewInstallerPath /S "/D=$InstallRoot"
```

PowerShell does **not** wait for GUI executables launched with `&`. The wrapper therefore reported completion and the post-upgrade verifier started while NSIS was still extracting/overwriting files. Depending on timing, verification saw partially written files and failed with exit 1.

This also explains the intermittency: on faster/slower runs the extraction finished before verification.

## 3. Files changed (smallest safe correction)

| File | Change |
|---|---|
| `installer/src/lifecycle/upgrade.ps1` | Replaced `& $NewInstallerPath /S "/D=$InstallRoot"` with `Start-Process -FilePath $NewInstallerPath -ArgumentList @('/S', "/D=$InstallRoot") -Wait -PassThru`; checks `$proc.ExitCode`. Added comment explaining GUI wait requirement. |
| `installer/src/lifecycle/repair.ps1` | Same fix for `-Reinstall` path: `Start-Process … -Wait -PassThru`, exits with `$proc.ExitCode`. |
| `installer/src/tests/test_packaging.py` | Added `LifecycleWrapperTests.test_installer_invocations_wait_for_gui_process` asserting both wrappers use `Start-Process`, `-Wait`, `-PassThru` and no longer use bare `&` calls for the installer. |

No installer script, manifest logic, staging builder, Runtime Manager source, `.env` or historical report was changed.

## 4. Regression test

- New test: 12 tests total, `python -m unittest discover -s installer/src/tests -v` → **12 tests, 0 failures, PASS**.
- PowerShell parse of both modified wrappers: 0 parse errors.
- The test fails if either wrapper reverts to a non-waiting call operator.

## 5. Upgrade reproduction result (fresh, uniquely named disposable directory)

| Step | Result |
|---|---|
| Fresh install (precondition) | exit 0 |
| Pre-upgrade verification | `payload verification OK: 8192 files`, exit 0 |
| Upgrade via fixed `upgrade.ps1` | exit 0 |
| Post-upgrade verification | `payload verification OK: 8192 files`, exit 0 |
| File count after upgrade | 8,194 files (8,192 manifest files + `payload-manifest.json` + `Uninstall.exe`) |
| Root entries verified | `app`, `installer`, `runtime`, `ApplyMate.exe`, `ApplyMate.RuntimeManager.exe`, `payload-manifest.json`, `Uninstall.exe` |
| Misleading success state | none — verification ran after installer completion and passed |

A second diagnostic reproduction with the fixed wrapper also returned pre-verify 0, upgrade 0, post-verify 0, with no mismatch/missing/unmanifested errors.

## 6. Data preservation and backup/recovery

- `%APPDATA%\ApplyMate` existence checked before and after install/upgrade/uninstall: **unchanged** (user data preserved).
- Backup created by `upgrade.ps1` in an isolated backup root: **1 file** (`payload-manifest.json`) retained; no user-data directory existed in the harness, so no user-data copy was needed.
- Recovery path: on non-zero installer exit the wrapper reports the backup location and does not claim success.
- Uninstall after upgrade: exit 0; install directory removed.

## 7. Remaining blockers (unchanged from Priority 4.3)

- D-06 Chromium, D-07 WebView2, D-09 redistribution notices — owner blocked.
- PHP 8.4.28 / MariaDB 10.11.20 / Python 3.12.10 qualified payloads absent — production installer not built.
- D-11 signing unresolved; dev harness unsigned.
- Runtime start, health, first-run provisioning and application open not tested with real payloads.
- This is a **development harness** acceptance, not production readiness.

## 8. Safety and Git

No protected runtime, database, port 3306/8000, XAMPP, `.env`, global config or user data was modified. No package downloaded, no build installer artifact overwritten, no broad cleanup, no Git staging/commit/push. Git HEAD unchanged; 249 dirty entries; **0 staged**. Disk ~33.64 GB free.

**Final verdict:** `UPGRADE PASS — ACCEPTED` — the upgrade workflow defect is resolved and the acceptance test passes in an isolated development harness.
