# Prompt 02/20 — Windows PowerShell 5.1 Payload Verifier Fix

**Date:** 2026-12-08
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Fix the install-time `verify_payload.ps1` incompatibility and prove it by real
Windows PowerShell 5.1 execution. No NSIS source, uninstaller source, manifest generator,
production payload or Git state was changed.

---

## 1. Baseline hashes verified (before editing)

| File | Expected SHA-256 | Actual SHA-256 | Match |
|---|---|---|---|
| `installer/src/packaging/verify_payload.ps1` | `919f0e986d790e36e1803a12ff08a7e1d86b4d4457ad52ca0782e4a73402498c` | same | **PASS** |
| `installer/src/tests/test_packaging.py` | `70c4934bbf85d39b77c16dc7c4973fc62b588a9e450e7a27a6b5a504a37141bc` | same | **PASS** |

Original copies preserved with identical hashes in
`project-management/security-reports/final-completion/originals/`
(`verify_payload.ps1` 2,598 bytes, `test_packaging.py` 7,912 bytes).

---

## 2. Files modified

| File | Before | After |
|---|---|---|
| `installer/src/packaging/verify_payload.ps1` | 2,598 bytes, 72 lines, `919f0e98…2498c` | 6,883 bytes, 183 lines, `2e80fdeb9a9a034e9d630c228f51233134fa8b09235f8b6b266e87d9c4b336b0` |
| `installer/src/tests/test_packaging.py` | 7,912 bytes, 186 lines, `70c4934b…141bc` | 15,097 bytes, 348 lines, `20916b1dd77b65bba46447971294bc505016914ddb19a3313789c9ae73e7fb01` |

Nothing else was edited. `installer/` remains entirely untracked in Git (`?? installer/`).

---

## 3. Exact changes

### 3.1 `verify_payload.ps1`

| Lines (new) | Change |
|---|---|
| 5-15 | Documents the unchanged exit-code contract: `0` verified, `1` payload failure, `2` manifest missing/invalid. |
| 17-25 | `Fail` helper writes to stderr via `[Console]::Error.WriteLine` (avoids `Write-Error` + `$ErrorActionPreference='Stop'` turning an intended exit code into `1`); `Get-ExtendedPath` prefixes `\\?\` once. |
| 27-44 | Root normalization, extended-length root, root existence and root reparse-point refusal. |
| 46-70 | Manifest read through extended path; JSON/schema/`files`/`file_count` validation (still schema 1). |
| 72-87 | `Normalize-ManifestPath`: rejects empty, leading/trailing separators, rooted/drive/UNC paths, `.`/`..` segments, segments ending in dot/space, and Windows-invalid filename characters (including `:` for alternate data streams). |
| 89-114 | Expected map: duplicate detection, 64-hex hash validation, non-negative size validation, and a final `GetFullPath` containment check against the install root (case-insensitive). |
| 116-144 | Per-entry verification via `[System.IO.File]::OpenRead` on the extended path: existence, reparse-point refusal, SHA-256, exact size. |
| 146-180 | **Replacement for `System.IO.EnumerationOptions`**: explicit stack walk with `Directory.EnumerateFiles/EnumerateDirectories(..., SearchOption::TopDirectoryOnly)` (.NET Framework 4.0 APIs), extended paths, hidden/system entries included, every file and directory checked for `ReparsePoint` and refused. Relative paths are accumulated during traversal instead of subtracting string lengths. |
| 182-183 | Unchanged success output (`payload verification OK: N files`) and `exit 0`. |

The previous `$file.Substring($root.Length + 1)` arithmetic (old lines 59-60), which was
wrong for extended-length enumeration results, is gone: relative paths are built from the
traversal state. `payload-manifest.json` and `Uninstall.exe` remain the only tolerated
extra files, preserving the existing install/upgrade contract.

### 3.2 `test_packaging.py`

- Added `os`, `shutil`, `subprocess` imports.
- Added `VerifyPayloadRuntimeTests` (new lines 188-348): executes the real
  `verify_payload.ps1` with the real `powershell.exe` through `subprocess.run`, using
  only `tempfile.TemporaryDirectory` fixtures.

---

## 4. Windows PowerShell version used

Executed and asserted by the test suite:

```
PS_VERSION=5.1.26100.9818
Name                           Value
----                           -----
PSVersion                      5.1.26100.9818
```

The test `test_runtime_is_windows_powershell_5` asserts major version `5`, so the runtime
tests cannot silently run under PowerShell 7.

---

## 5. Original failure reproduced

The preserved original was re-executed against the same valid one-file fixture using the
same command line NSIS uses (`powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File ... -InstallDir ...`):

```
Unable to find type [System.IO.EnumerationOptions].
ORIGINAL_EXIT=1
```

This is the E-1 blocker from the Prompt 01 audit, reproduced from the preserved baseline
under PowerShell 5.1.26100.9818.

---

## 6. Corrected verifier output

Same fixture, same command line, corrected script:

```
--- CORRECTED ---
payload verification OK: 1 files
CORRECTED_EXIT=0
```

---

## 7. Individual test results

Command executed:

```
python -m unittest discover -s installer/src/tests -p "test_*.py" -v
```

| # | Test | Result |
|---|---|---|
| 1 | `AllowlistTests.test_approved_paths` | PASS |
| 2 | `AllowlistTests.test_excluded_paths` | PASS |
| 3 | `AllowlistTests.test_staging_validation_is_fail_closed` | PASS |
| 4 | `AllowlistTests.test_unexpected_path` | PASS |
| 5 | `BlockedPayloadTests.test_missing_payloads_reported_not_fabricated` | PASS |
| 6 | `LifecycleWrapperTests.test_installer_invocations_wait_for_gui_process` | PASS |
| 7 | `ManifestTests.test_generate_verify_and_tamper` | PASS |
| 8 | `ManifestTests.test_nsis_include_has_no_wildcard` | PASS |
| 9 | `ManifestTests.test_unmanifested_file_fails` | PASS |
| 10 | `NSISSourceTests.test_clean_installer_source` | PASS |
| 11 | `NSISSourceTests.test_installer_source_files_exist` | PASS |
| 12 | `OfflineHardeningTests.test_launcher_is_console_free_and_sets_offline_variables` | PASS |
| 13 | `OfflineHardeningTests.test_nsis_uninstall_uses_bounded_cleanup` | PASS |
| 14 | `OfflineHardeningTests.test_worker_launcher_derives_browser_path_from_install_root` | PASS |
| 15 | `PowerShellSyntaxTests.test_all_installer_scripts_parse` | PASS |
| 16 | `VerifyPayloadRuntimeTests.test_runtime_is_windows_powershell_5` | PASS |
| 17 | `VerifyPayloadRuntimeTests.test_valid_payload_exits_zero` | PASS |
| 18 | `VerifyPayloadRuntimeTests.test_modified_file_contents_fails` | PASS |
| 19 | `VerifyPayloadRuntimeTests.test_modified_file_size_fails` | PASS |
| 20 | `VerifyPayloadRuntimeTests.test_missing_manifest_entry_file_fails` | PASS |
| 21 | `VerifyPayloadRuntimeTests.test_unexpected_extra_file_fails_including_hidden` | PASS |
| 22 | `VerifyPayloadRuntimeTests.test_unsafe_manifest_paths_are_rejected` | PASS |
| 23 | `VerifyPayloadRuntimeTests.test_reparse_point_is_rejected` | PASS (real junction created and refused) |
| 24 | `QualificationTests.test_blocked_decisions_are_reflected` | PASS |
| 25 | `QualificationTests.test_exact_version_pinning` | PASS |
| 26 | `QualificationTests.test_gate_accepts_only_fully_qualified_set` | PASS |
| 27 | `QualificationTests.test_no_component_is_qualified_without_artifact` | PASS |
| 28 | `QualificationTests.test_official_sources_use_official_domains` | PASS |
| 29 | `QualificationTests.test_production_gate_is_fail_closed` | PASS |
| 30 | `QualificationTests.test_required_components_present` | PASS |

No test was reported as PASS without execution. No test was skipped in this run.

---

## 8. Total test count

**30 tests** (22 pre-existing + 8 new runtime integration tests), **30 PASS, 0 FAIL, 0 SKIP**.

---

## 9. Final exit code

`Ran 30 tests in 14.951s` — `OK` — **process exit code 0** (captured through `cmd /c` so
PowerShell stderr handling cannot mask it).

---

## 10. Regression safety

| Check | Result |
|---|---|
| `installer/src/lifecycle/uninstall_cleanup.ps1` unchanged | PASS (`b5db25e8…f39ac8`) |
| `installer/src/ApplyMate-Installer.nsi` unchanged | PASS (`aeb1a053…d699116`) |
| `installer/src/hooks.nsh` unchanged | PASS (`52c52aa3…a90002db`) |
| `payload_manifest.py` unchanged | PASS (`dea9e754…94a635c0`) |
| `build_payload.py` unchanged | PASS (`4ad39b29…7234f9b`) |
| `allowlist.py` unchanged | PASS (`73e90b4a…5ddcfb8`) |
| `production-payload-qualification.json` unchanged | PASS (`91687334…82dba77e`) |
| Git staging / commit performed | **No** (`git diff --cached --stat` empty) |
| Working-tree shape | Unchanged: 96 `' M'`, 217 `'??'`, 0 staged, 0 stashes |

---

## 11. Remaining installation blockers

| Blocker | Status | Evidence |
|---|---|---|
| NSIS compiler absent (`makensis`) | **BLOCKED** | `Get-Command makensis` fails; `C:\Program Files(x86)\NSIS\makensis.exe` absent |
| Production runtime payloads absent | **BLOCKED** | No `runtime/php`, `runtime/mariadb`, `runtime/python`, `runtime/chromium`, `runtime/webview2`; all five manifest entries `BLOCKED` |
| Redistribution approval (D-09) | **BLOCKED** | All payload descriptors `redistribution: BLOCKED (D-09)` |
| Code signing (D-11) | **BLOCKED** | Unsigned development artifacts only |
| Upgrade over older install may fail integrity gate | **NOT TESTED / open** | Stale unmanifested files are rejected by the verifier; no stale-file reconciliation exists yet |
| `uninstall.ps1` GUI wait race and cleanup prefix guard | **NOT TESTED / open** | Prompt 01 findings E-2/E-4/E-5; outside this prompt's scope |
| Aggregate manifest hash never verified | **open** | `payload_manifest.py` generates it; no consumer |
| Real NSIS compile + install/uninstall E2E | **NOT TESTED** | Requires `makensis`; not available and not permitted in this prompt |

The installer is **not complete**: the verifier blocker is fixed and proven, but no installer
can be compiled or end-to-end accepted until the remaining payload, tooling and signing
blockers are resolved.
