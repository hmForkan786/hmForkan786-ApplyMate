# Prompt 03/20 — Final Uninstaller Safety Implementation

**Date:** 2026-12-08
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Resolve Prompt 01 findings E-2 through E-8 with tested implementation. No installer was built, no real uninstall was run, nothing outside disposable temp fixtures was deleted, and no Git staging or commit was performed.

---

## A. Baseline hashes (verified before editing)

| File | Expected SHA-256 | Match |
|---|---|---|
| `installer/src/lifecycle/uninstall_cleanup.ps1` | `b5db25e84149bc51f920578601efe36baad7bb64dcd7bfc160dc611817f39ac8` | PASS |
| `installer/src/lifecycle/uninstall.ps1` | `92a77343f6d6e94e5ad9d027110bfbbc4a17cddd29d92976582de59650871535` | PASS |
| `installer/src/hooks.nsh` | `52c52aa3e2c356a7829f96a0f61696d7861478d432edc6bc8182da39a90002db` | PASS |
| `installer/src/ApplyMate-Installer.nsi` | `aeb1a053696d7f9de3c01a5e2b224890fb2b4d1227c7f796abe216633d699116` | PASS |

Originals preserved (never overwritten) in
`project-management/security-reports/final-completion/originals/prompt-03/`
with identical hashes.

---

## B. Files changed

| File | Bytes | Lines | New SHA-256 |
|---|---:|---:|---|
| `installer/src/lifecycle/uninstall_cleanup.ps1` | 13,528 | 301 | `98e89e2da08e3975e16c2f97d2ac24476fcc9b57845f4566e7b53c5bce99c91c` |
| `installer/src/lifecycle/uninstall.ps1` | 939 | 27 | `cdebccdfcd6686b2df7791b20e883747ec72cdd7a39fc6595e5894f9229944d7` |
| `installer/src/hooks.nsh` | 1,322 | 28 | `721d8bdc3383ceeb2713248006393c7ed62787967b35e437b93dd7294c3f917b` |
| `installer/src/ApplyMate-Installer.nsi` | 5,054 | 128 | `b4854c7357941b5447f2adbc1f97d1123e3e97f131da3429783128fe383fa8b8` |
| `installer/src/tests/test_packaging.py` | 33,781 | 739 | `e817c6ce47dcf0086216f09a85dda8ab6da1a05b79f5bf74da4b3e360217ca67` |

No other source file was modified.

---

## C. E-2 through E-8 resolution matrix

| ID | Status | Resolution |
|---|---|---|
| E-2 root boundary | **FIXED** | Exact canonical comparison against `%LOCALAPPDATA%\Programs\ApplyMate` (case-insensitive), drive-root/UNC/relative/drive-relative/traversal refusal. Siblings `ApplyMate-old`, `ApplyMate2`, the parent `Programs` and unrelated roots are refused. |
| E-3 acceptance roots | **FIXED** | The acceptance-directory authorization was removed entirely. Only the exact per-user install root is eligible. No bypass switch exists. |
| E-4 reparse safety | **FIXED** | Root and every descendant are inspected; any reparse point (junction, symlink, other) aborts before deletion. Traversal never follows reparse points; every constructed path is re-checked against the root. |
| E-5 GUI wait | **FIXED** | `Start-Process -Wait -PassThru`; user-data check runs after the uninstaller exits. Proven with a real GUI-subsystem stub. |
| E-6 custom directory | **FIXED** | Directory-selection page removed. Installer and uninstaller both use `%LOCALAPPDATA%\Programs\ApplyMate`. |
| E-7 self-deletion | **FIXED (source)** | Cleanup script is copied to NSIS's private `$PLUGINSDIR` and executed from there; it never deletes itself. Runtime verification requires a compiled installer (NOT TESTED). |
| E-8 honest status | **FIXED (source)** | Post-uninstall hook takes the actual cleanup exit code and prints success only for code 0. Runtime verification requires NSIS (NOT TESTED). |

---

## D. Exact source changes and line numbers

### D.1 `uninstall_cleanup.ps1` (rewritten)

- `32`: exit code initialized to 4 (fail closed).
- `34-37`: extended-length path helper.
- `39-43`: canonical path helper.
- `45-52`: approved root derived from `LOCALAPPDATA` (`Programs\ApplyMate`).
- `54-68`: `Test-ApprovedInstallRoot` — rejects relative paths, drive-relative `C:foo`, any raw `..` segment, drive roots, UNC/extended roots; compares canonical full paths with `OrdinalIgnoreCase` for exact equality.
- `70-84`: manifest path normalization (rejects rooted paths, `.`/`..`, empty segments, trailing dot/space, invalid filename characters incl. ADS `:`).
- `86-121`: `Get-PayloadTree` — stack walk with .NET Framework 4.8 APIs, hidden/system entries included, path-containment check, and `reparse_point` refusal for every file and directory (`105`, `115`).
- `123-275`: `Invoke-Cleanup`:
  - `127-133`: root existence and root reparse refusal.
  - `135-153`: manifest read/schema validation.
  - `155-168`: expected map with duplicate/hash/size/path validation.
  - `170-201`: full scan, unknown-file detection, expected-directory derivation, unknown-directory detection.
  - `203-219`: per-file SHA-256 and size verification; any error refuses before deletion (`219-220`).
  - `222-229`: unknown directories preserved; `-PlanOnly` returns without deleting.
  - `232-235`: deletes only verified manifest-listed files.
  - `237-249`: deletes only empty, expected directories (`unknown` directories are explicitly skipped).
  - `251-275`: removes `payload-manifest.json`/`Uninstall.exe` only when nothing else remains; removes the root only when empty; otherwise reports `cleanup_result=partial` and exits 5.
- `277-301`: production entry. Root identity is checked first (`281-284`, exit 3), `%APPDATA%` is explicitly refused as defense in depth (`286-295`), unexpected errors exit 4.

**Removed:** the unrestricted `[System.IO.Directory]::Delete($extended, $true)` call and the acceptance-root prefix authorization.

**Manifest trust limitation (documented in the script header):** the manifest is an unsigned integrity inventory, not an authenticated artifact. A local attacker who can rewrite both payload and manifest can forge the inventory. This implementation does not claim otherwise; it refuses on any mismatch or unknown file.

### D.2 `uninstall.ps1`

- `15-17`: replaced `& $uninstaller /S; $code = $LASTEXITCODE` with
  `Start-Process -FilePath $uninstaller -ArgumentList @('/S') -Wait -PassThru; $code = $proc.ExitCode`.
- `18-22`: user-data preservation check now runs after the process has actually exited.
- `27`: exit code propagated unchanged.

### D.3 `hooks.nsh`

- `22-28`: `NSIS_HOOK_POSTUNINSTALL` now takes the cleanup `RESULT`; success text only when `RESULT == "0"`, otherwise an explicit incomplete message. The unconditional preservation claim was removed.

### D.4 `ApplyMate-Installer.nsi`

- `18,30`: fixed per-user root `$LOCALAPPDATA\Programs\ApplyMate`.
- `41-43`: `MUI_PAGE_DIRECTORY` removed (no custom destination is advertised).
- `98`: existing self-delete of `Uninstall.exe` retained.
- `99-111`: cleanup copied to `$PLUGINSDIR` and executed from there; exit code captured in `$R0`, output in `$R1`.
- `112-115`: missing-script path reports failure instead of claiming success.
- `116-126`: explicit messages for complete (`0`), refused root (`3`), refused inventory (`4`) and partial cleanup (other).
- `127`: conditional post-uninstall status receives `$R0`.

---

## E. Root-boundary test results

All executed with the real script and a controlled `LOCALAPPDATA` in disposable temp directories.

| Candidate | Expected | Actual | Result |
|---|---|---|---|
| `<fake>\Programs\ApplyMate` (valid inventory) | clean (0) | 0, root removed | **PASS** |
| `<fake>\Programs\ApplyMate-old` | refuse (3) | 3, marker intact | **PASS** |
| `<fake>\Programs\ApplyMate2` | refuse (3) | 3, marker intact | **PASS** |
| `<fake>\Programs` | refuse (3) | 3, marker intact | **PASS** |
| `C:\` | refuse (3) | 3 | **PASS** |
| Unrelated temp directory | refuse (3) | 3, marker intact | **PASS** |
| `<fake>\ApplyMate-Acceptance\p7-1-fixture` | refuse (3) | 3, marker intact | **PASS** |
| `...\ApplyMate\..\ApplyMate` (traversal) | refuse (3) | 3, files intact | **PASS** |

---

## F. Reparse-point test results

| Scenario | Result |
|---|---|
| Junction directly under install root | **PASS** — exit 4, `reparse_point:junction-link`, no file deleted |
| Junction in a descendant directory | **PASS** — exit 4, `reparse_point:sub\junction-link` |
| Symbolic link | **SKIPPED** — Windows requires elevation/developer mode to create symlinks in this environment (`PermissionDenied`). The detection code path is the same attribute check proven by the junction tests. |

---

## G. User-data preservation test results

- A `%APPDATA%\ApplyMate\documents\cv.pdf` fixture survived a full successful cleanup of the install root: **PASS**.
- Passing the user-data root as `-InstallRoot` was refused with exit 3 and the file survived: **PASS**.
- Cleanup only accepts `%LOCALAPPDATA%\Programs\ApplyMate`; `%APPDATA%` is also explicitly refused in the entry point.

---

## H. Uninstall process-wait test results

A real GUI-subsystem stub `Uninstall.exe` was compiled with `Add-Type -OutputType WindowsApplication`; it sleeps 1,500 ms and returns 7.

- `uninstall.ps1` returned exit code **7** (PASS).
- Elapsed time was **>= 1.2 s**, proving the wait (PASS).
- `%APPDATA%\ApplyMate` still existed afterwards (PASS).

Without `-Wait`, a GUI-subsystem executable returns immediately and the exit code would not be 7.

---

## I. Test execution summary

Command:

```
python -m unittest discover -s installer/src/tests -p "test_*.py" -v
```

**54 tests ran: 53 PASS, 1 SKIPPED, 0 FAIL. Process exit code 0. `OK (skipped=1)`.**

New runtime integration tests (all PASS unless noted):

| Test | Result |
|---|---|
| `test_exact_approved_root_is_cleaned` | PASS |
| `test_applymate_old_sibling_refused` | PASS |
| `test_applymate2_sibling_refused` | PASS |
| `test_programs_parent_refused` | PASS |
| `test_drive_root_refused` | PASS |
| `test_unrelated_directory_refused` | PASS |
| `test_acceptance_root_refused` | PASS |
| `test_parent_traversal_refused` | PASS |
| `test_modified_inventory_refused_before_deleting` | PASS |
| `test_missing_inventory_file_refused` | PASS |
| `test_unsafe_manifest_path_refused` | PASS |
| `test_unknown_file_preserved` | PASS |
| `test_unknown_directory_preserved` | PASS |
| `test_junction_refused` | PASS |
| `test_descendant_junction_refused` | PASS |
| `test_symbolic_link_refused` | SKIPPED (symlink creation privilege) |
| `test_user_data_preserved` | PASS |
| `test_plan_only_deletes_nothing` | PASS |
| `test_deletion_failure_reported_as_partial` | PASS |
| `test_waits_for_gui_uninstaller_and_propagates_exit_code` | PASS |
| `test_no_recursive_directory_delete` | PASS (source contract) |
| `test_nsis_cleanup_uses_private_temp_and_conditional_status` | PASS (source contract) |
| `test_no_directory_page_offered` | PASS (source contract) |
| `test_post_uninstall_status_is_conditional` | PASS (source contract) |

All 22 pre-existing verifier/allowlist/manifest tests and 7 qualification tests also PASS. No test was reported PASS without execution; source-contract tests are labeled as such.

---

## J. Known limitations

1. **Unsigned manifest.** The inventory proves integrity against accidental corruption and casual tampering only. It is not cryptographically authenticated; a local attacker able to rewrite both files and manifest is out of scope.
2. **Runtime-generated files under the install tree.** Laravel writes logs, sessions, cache and possibly uploaded documents under `app/backend/storage`. These are unknown to the manifest, so cleanup refuses and preserves everything. This is deliberate fail-closed behavior: a safe incomplete uninstall rather than possible user-data loss. The owner must inspect and remove such files manually.
3. **Empty unknown directories** are preserved and cause exit 5 (partial) instead of silent deletion.
4. **Custom install directories from older builds** are no longer advertised but may exist; cleanup safely refuses them (exit 3) and leaves the files in place.
5. **NSIS changes are not compiled or executed.** `makensis` is unavailable, so E-7 and E-8 runtime behavior is NOT TESTED; only source contracts and the PowerShell side are tested.
6. **Symbolic-link runtime test** is skipped in this environment due to Windows symlink privilege; junction coverage exercises the same reparse-point refusal.
7. **Aggregate manifest hash** is still generated but not consumed (carried over from Prompt 01; outside this prompt's scope).

---

## K. New file SHA-256 values

See section B for the five modified files. Preserved originals:

| Evidence file | SHA-256 |
|---|---|
| `originals/prompt-03/uninstall_cleanup.ps1` | `b5db25e84149bc51f920578601efe36baad7bb64dcd7bfc160dc611817f39ac8` |
| `originals/prompt-03/uninstall.ps1` | `92a77343f6d6e94e5ad9d027110bfbbc4a17cddd29d92976582de59650871535` |
| `originals/prompt-03/hooks.nsh` | `52c52aa3e2c356a7829f96a0f61696d7861478d432edc6bc8182da39a90002db` |
| `originals/prompt-03/ApplyMate-Installer.nsi` | `aeb1a053696d7f9de3c01a5e2b224890fb2b4d1227c7f796abe216633d699116` |

---

## L. Final Git status

- Branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
- 313 porcelain entries: 0 staged, 96 unstaged modifications (unchanged tracked set), 217 untracked.
- `installer/` remains entirely untracked (one `?? installer/` entry).
- 0 stashes. `git diff --cached --stat` is empty.
- No staging or commit was performed by this prompt.

---

## Test verdict summary

| Area | Verdict |
|---|---|
| Root boundary | PASS |
| Acceptance-root isolation | PASS |
| Junction/reparse refusal | PASS |
| Symbolic-link refusal | SKIP (OS privilege; code path shared with junction) |
| Inventory verification/refusal | PASS |
| Unknown file/directory preservation | PASS |
| User-data preservation | PASS |
| Uninstaller wait + exit code | PASS |
| Conditional NSIS status | PASS (source contract; runtime NOT TESTED without makensis) |
| Recursive whole-root deletion removed | PASS (source contract) |
| NSIS compile / real uninstall | NOT TESTED (makensis unavailable; real uninstall prohibited) |
