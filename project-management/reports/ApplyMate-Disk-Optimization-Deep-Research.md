# ApplyMate — Disk Optimization Deep Research

**Date:** 2026-12-05
**Phase:** Strict read-only audit + optimization design + approval matrix.
**Final status:** **RESEARCH COMPLETE — NO CLEANUP PERFORMED**

No deletion, movement, truncation, cache clearing, uninstall, build, migration, database write, process termination, Git operation or global configuration change was performed during this research.

---

## 1. Executive findings

- C: capacity **264.271 GB**, used **252.565 GB**, free **11.706 GB**.
- The ApplyMate source tree is **18.7886 GB** (97,430 files). The largest items are reproducible Rust build outputs: `src-tauri\target` **8.7271 GB** and `runtime-manager\target` **5.853 GB**.
- Historical acceptance roots under `C:\Users\Admin\AppData\Local\Temp\opencode` total **29.9231 GB** across 20 roots; excluding the three protected managed runtimes, historical roots total **25.6472 GB**.
- `project-management\poc\runtime` is **3.3185 GB** of historical POC runtime payloads.
- Disjoint potential savings from reproducible/historical payloads: **~43.55 GB** (Cargo targets 14.58 + POC runtime 3.32 + historical acceptance roots 25.65). Tool-level caches add ~1.19 GB but are not project-owned and need separate owner decision.
- Browser binaries are no longer duplicated in the acceptance roots: a targeted scan found **0 `chrome.dll` files** in the opencode roots after the earlier server-restart cleanup. The only verified Chromium copy found is in the installer staging payload (**240.7 MB**, SHA-256 prefix `06C7523377D3BEB6`), which is required for installer reproducibility.
- All three protected installations are still present and individually identified; the current owner runtime `37c32b63fcab9f08` is active and must be preserved.
- Git working tree has **232 changed entries**: **86 modified tracked files**, **146 untracked files**, **0 staged**. All are preserved.

## 2. Current disk measurements

| Measure | Value |
|---|---:|
| C: total | 264.271 GB |
| C: used | 252.565 GB |
| C: free | **11.706 GB** |
| ApplyMate project tree | 18.7886 GB / 97,430 files |
| Opencode acceptance roots | 29.9231 GB |
| Installer staging payload | 0.8563 GB |
| Tool caches (`.cargo` + Composer) | 1.1858 GB |

## 3. Largest project subdirectories

| Path | Size (GB) | Modified |
|---|---:|---|
| `src-tauri\target` | 8.7271 | 2026-11-27 12:28 |
| `runtime-manager\target` | 5.8530 | 2026-11-24 17:19 |
| `project-management\poc` | 3.3212 | 2026-11-25 11:28 |
| `installer` | 0.3840 | 2026-11-27 13:11 |
| `worker` | 0.1496 | 2026-11-20 17:39 |
| root `node_modules` | 0.0929 | 2026-12-01 15:18 |
| `frontend` | 0.0913 | 2026-11-18 15:47 |
| `backend` | 0.0593 | 2026-11-27 15:36 |
| `vendor` (root) | 0.0440 | 2026-11-13 15:16 |
| `storage` (root) | 0.0340 | 2026-11-13 15:01 |
| `.git` | 0.0231 | 2026-12-04 19:26 |

`src-tauri\target` and `runtime-manager\target` alone account for **77.6%** of the project tree.

## 4. Largest individual files

| Size (MB) | Modified | Path |
|---:|---|---|
| 633.4 | 2026-11-26 18:41 | `src-tauri\target\debug\build\applymate-shell\cc185f839edb0e30\out\applymate_shell_lib.lib` |
| 633.4 | 2026-11-25 19:25 | `src-tauri\target\debug\applymate_shell_lib.lib` |
| 632.7 | 2026-11-18 15:26 | `src-tauri\target\debug\build\applymate-shell\072dfdb9e0957a6f\out\applymate_shell_lib.lib` |
| 632.6 | 2026-11-18 15:24 | `src-tauri\target\debug\build\applymate-shell\9bb51095a20150bc\out\applymate_shell_lib.lib` |
| 257.0 | 2026-11-26 18:41 | `src-tauri\target\debug\build\applymate-shell\cc185f839edb0e30\out\libapplymate_shell_lib.rlib` |
| 257.0 | 2026-11-25 19:26 | `src-tauri\target\debug\libapplymate_shell_lib.rlib` |
| 255.9 / 255.5 | 2026-11-18 | two older `libapplymate_shell_lib.rlib` files |
| 202.5 / 202.4 | 2026-12-03 | six historical installer `.exe` packages in Prompt3/4/5 roots |
| 196.6 | 2026-11-27 | `installer\ApplyMate-0.1.0-Setup.exe` and `...-UserTest.exe` |
| 117.4 | 2026-11-18 / 12-03 | two `libwindows-*.rlib` files (project + Prompt2 target) |
| 103.6 / 103.5 | 2026-11-18/25 | four `applymate_shell.pdb` files |

Installer hashes are all distinct (prefixes `7287A2A5FF36`, `8360E725FE16`, `D4C32E337048`, `A81E0704E864`, `6E918865788D`, `2BFCC68388F5`, `BCD6F502B2A0`) — they are different builds, not byte-identical duplicates.

## 5. Historical acceptance roots

| Root | Size (GB) | Modified | Classification | Notes |
|---|---:|---|---|---|
| `ApplyMate-Prompt5-Acceptance` | 5.3965 | 2026-12-04 | C/D | Historical installers and payload |
| `ApplyMate-Prompt7-Acceptance` | 4.9862 | 2026-12-03 | D | Historical payload |
| `ApplyMate-Prompt2-Acceptance-20261203` | 3.5898 | 2026-12-04 | D | Historical target + payload |
| `ApplyMate-Prompt10-Acceptance` | 3.3367 | 2026-12-05 | **A** | Protected install `f1a264d1ab7a2293` |
| `ApplyMate-Prompt4-Acceptance` | 3.0519 | 2026-12-04 | D | Historical installer + payload |
| `ApplyMate-Prompt9-Acceptance` | 2.7996 | 2026-12-05 | D | Historical payload |
| `ApplyMate-Prompt8-Acceptance` | 2.5086 | 2026-12-03 | D | Historical payload |
| `ApplyMate-Prompt3-Acceptance` | 2.2669 | 2026-12-04 | D | Historical installer + target |
| `ApplyMate-Prompt1-Verify-20261203` | 2.1999 | 2026-12-04 | D | Historical payload |
| `ApplyMate-Priority1` | 2.1889 | 2026-12-04 | D | Historical Cargo target |
| `ApplyMate-Prompt1-Acceptance-20261203-01` | 1.6151 | 2026-12-04 | D | Historical payload |
| `ApplyMate-Priority1-Completion` | 1.4200 | 2026-12-04 | D | Historical Cargo target |
| `ApplyMate-Owner-Seeded-Run3` | 0.7522 | 2026-12-05 | **A** | Current active runtime `37c32b63fcab9f08` |
| `ApplyMate-Owner-RBAC-Run1` | 0.1870 | 2026-12-04 | **A** | Protected install `7a7879e878ad1934` |
| Six tiny temp roots | ~0.012 | 2026-12-04 | D | Build/temp helper dirs |

Historical roots are reproducible from source + installers + preserved Markdown reports, but can contain unique screenshots/logs referenced by reports; an exact evidence subset must be retained before any bulk removal.

## 6. Runtime preservation verification

| Install ID | State root | Status |
|---|---|---|
| `37c32b63fcab9f08` | `ApplyMate-Owner-Seeded-Run3\appdata\ApplyMateOwner\runtime-state` | Active owner runtime; state, marker, DB and identity present; helper/Laravel/MariaDB running |
| `7a7879e878ad1934` | `ApplyMate-Owner-RBAC-Run1\appdata\ApplyMateOwner\runtime-state` | Gracefully stopped earlier via authenticated helper; state, marker, identity and DB intact |
| `f1a264d1ab7a2293` | `ApplyMate-Prompt10-Acceptance\run1\appdata\ApplyMate4\runtime-state` | Prior managed runtime; state, marker and identity intact |

No runtime was stopped, restarted or modified during this audit. Protected ports 3306 and 8000 were not interacted with. R11/R8 resources and the forbidden R16 directory were not accessed.

## 7. Dependency and browser analysis

| Item | Size | Finding |
|---|---:|---|
| `backend\vendor` | 0.056 GB | Required Composer dependencies; `backend/composer.lock` present |
| root `vendor` | 0.044 GB | Duplicate/legacy dependency tree; requires verification |
| `frontend\node_modules` | 0.0913 GB / 2,449 files | Active frontend dependencies; `frontend/package-lock.json` present |
| root `node_modules` | 0.0929 GB / 4,620 files | Separate root npm install; current build commands run from `frontend/`; conditional duplicate |
| `worker\.venv` | 0.1496 GB | Active Python worker env; `worker/requirements.txt` pins `playwright==1.47.0` |
| `.cargo` cache | 1.0667 GB | Tool-level cache; outside project; owner decision |
| Composer cache | 0.1191 GB | Tool-level cache; outside project; owner decision |
| Chromium in opencode roots | 0 files | Previously duplicated browser payloads were removed by the earlier server-restart cleanup |
| Installer staging Chromium | 240.7 MB | Required for reproducible installer; preserve |

Lockfiles exist for frontend npm, backend Composer, and both Rust crates. No dependency should be removed without an independently verified replacement and separate approval.

## 8. Git preservation

- HEAD: `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
- 86 modified tracked files, 146 untracked files, 0 staged entries.
- All uncommitted source/config work and all untracked files must be preserved. No `git clean`, reset, checkout, stash, stage, commit or push was performed.

## 9. Recommended lightweight architecture

Keep the existing source tree; do not move files in this phase. Proposed operating policy:

```text
ApplyMate/
├── backend/            # canonical Laravel source + vendor + public/build
├── frontend/           # canonical Vue source + node_modules
├── worker/             # canonical Python worker + .venv
├── src-tauri/          # Tauri source/config; target dir external
├── runtime-manager/    # Rust helper source; target dir external
├── installer/          # installer source + latest verified installer
├── project-management/
│   ├── reports/        # acceptance, security, disk reports
│   ├── architecture/
│   └── documentation/
└── README.md
```

### Build output policy
- Use a project-scoped external Cargo target directory (for example `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Build\<crate>\target`) passed explicitly via `--target-dir` / `CARGO_TARGET_DIR` per command — no user-wide config.
- Do not retain debug artifacts unless actively needed.
- Keep the latest verified installer; older installers are conditional evidence.
- One external Cargo target directory per crate avoids duplicate `.rlib`/`.lib`/`.pdb` chains.

### Dependency policy
- Preserve locked Composer/npm dependencies and the one canonical Python worker environment.
- Do not download models, browsers or dependencies to measure disk usage.
- Retain only the Playwright browser version pinned by the worker/installer.

### Recovery policy
- Keep source, lockfiles, migration history, runtime identity/keys, latest verified installer or reproducible staging payload, and essential acceptance/security reports.
- Avoid multiple full application copies for historical testing; use fresh isolated DB/state with shared source instead.

## 10. Cleanup approval matrix

Disjoint sizes; no double-counting. All actions require explicit owner approval.

| Exact path | Current size | Category | Proposed action | Est. savings | Risk | Rebuild cost | Verification |
|---|---:|---|---|---:|---|---|---|
| `C:\xampp\htdocs\Laravel\ApplyMate\src-tauri\target` | 8.7271 GB | C | Remove after approving an external target-dir policy; no active build references found | 8.73 GB | Low if no active build; latest verified binary is in installer/current runtime | High CPU/time to rebuild | Frontend build + Tauri release build to external target |
| `C:\xampp\htdocs\Laravel\ApplyMate\runtime-manager\target` | 5.8530 GB | C | Same as above | 5.85 GB | Low; helper binary exists in current runtime | Medium | `cargo check` to external target |
| `C:\xampp\htdocs\Laravel\ApplyMate\project-management\poc\runtime` | 3.3185 GB | D | Archive/remove historical POC runtimes; keep POC docs/reports | 3.32 GB | Medium if any unique evidence exists | Low if docs retained | Confirm no report references runtime binaries |
| 12 historical opencode roots listed in §5 (excluding the three protected) | 25.6472 GB | D/C | Retain Markdown-referenced evidence subset, then remove bulk payloads | up to 25.65 GB | Medium: unique screenshots/logs may exist in roots | High for payload rebuild; low for reports | Cross-check report references before removal |
| `C:\xampp\htdocs\Laravel\ApplyMate\node_modules` | 0.0929 GB | E? | Verify root vs `frontend\node_modules`; only remove if proven unused | 0.09 GB | Medium | Low | Run frontend build from `frontend/` only |
| `C:\xampp\htdocs\Laravel\ApplyMate\vendor` (root) | 0.0440 GB | E? | Verify no root Composer manifest uses it before removal | 0.04 GB | Medium | Low | Run backend tests |
| `C:\Users\Admin\.cargo`, `C:\Users\Admin\AppData\Local\Composer` | 1.1858 GB | G | Owner decision; not project-owned, not touched | 1.19 GB | Unknown | Unknown | N/A |
| Installer `.exe` files in historical roots | ~1.2 GB | C/D | Keep latest verified installer; older distinct builds conditional | ~1.2 GB (included in root totals) | Low if latest kept | Medium | Verify installer hash from report |
| Protected runtimes and current runtime | 4.2759 GB | A | Must preserve | 0 | Critical | N/A | Identity/marker checks |
| `project-management\reports`, migrations, `.git`, lockfiles, `.venv`, active vendor/node_modules | ~0.5 GB | A | Must preserve | 0 | Critical | N/A | Git status + tests |

**Safe candidates:** project Cargo target dirs (14.58 GB) if external target policy is adopted.
**Conditional candidates:** POC runtime (3.32 GB), historical roots (25.65 GB), root `vendor`/`node_modules`, installer history, tool caches.
**Must preserve:** protected/current runtimes, source, uncommitted Git work, reports, keys, DB, lockfiles, active dependencies, installer staging Chromium.
**Unknown:** root `vendor` and root `node_modules` need manifest/reference verification before any action.

## 11. Estimated recoverable disk space

- Disjoint project/historical payload candidates: **~43.55 GB**.
- Including non-project tool caches (owner decision): **~44.73 GB**.
- No saving is guaranteed; exact results require fresh measurement after approved cleanup.

## 12. Risks and rollback

- Removing Cargo targets is reproducible but expensive; keep source and lockfiles.
- Historical roots may contain unique screenshots or logs referenced by Markdown reports; inventory evidence before removal.
- Root dependency trees may be used by scripts not obvious from `frontend/package.json`; verify manifests.
- Prefer reversible archival if free space permits; permanent deletion only after explicit approval.
- Never clean active runtime state, identity, keys, DB, reports, or uncommitted source.

## 13. Exact next actions

1. Owner reviews this report and the approval checklist.
2. Owner explicitly approves exact cleanup groups by path and action.
3. For each approved path: recheck path, size, active status, unique data, and approved action.
4. Perform only approved operations, one path at a time, no broad wildcards.
5. Re-measure disk and verify source tree, Git status, active runtime health and key reports.
6. Update status from `RESEARCH COMPLETE — NO CLEANUP PERFORMED` only after approved work is actually completed.

**Final status:** **RESEARCH COMPLETE — NO CLEANUP PERFORMED**. Priority 3 was not started.
