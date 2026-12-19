# W-03 — Long Path Remediation & Git Repository Protection Audit

**Stage:** W-03 (audit and planning only)
**Date:** 2026-11-20
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate` (33 characters)
**POC location:** `C:\xampp\htdocs\Laravel\ApplyMate\project-management\poc\runtime\`
**Mode:** read-only. No file moved, no `.gitignore` or Git config written, no registry/setting changed, nothing staged.
**Inputs reused:** `POC1-Recovery-Investigation.md`, `ApplyMate-Organization-Report.md`, W-01/W-02/W-02-R1/W-02-R2 results. No new full POC scan and no re-hashing was performed.

**Bottom line:** the repository itself is short-path clean (longest tracked path = 121 characters). All path problems come from the relocated POC trees, and they are a *measurement/tooling* problem, not data loss. Recommended minimal fix: move the seven POC folders to a short path outside the working tree (`C:\ApplyMate-POC\`) **and** add one narrowly scoped ignore rule as a safety net — no administrator rights, no reboot, no Windows policy change.

---

## 1. Current Git state

| Item | Value |
|---|---|
| Branch | `main` |
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` |
| Working tree root | `C:\xampp\htdocs\Laravel\ApplyMate` (33 chars) |
| Worktrees | 1 (`C:/xampp/htdocs/Laravel/ApplyMate a5c885b [main]`) |
| Staged | 0 |
| Modified (tracked) | 13 — pre-existing, out of scope |
| Untracked | 38,862 before this audit file was written (38,863 including it) |
| Tracked files | 370 |
| POC files tracked | **0** |
| `project-management/` files tracked | **0** |
| Object store | 3,599 objects in pack, 23.48 MiB (clean) |

The 13 modified tracked files are the pre-existing set: `README.md`, `app/Http/Controllers/Api/V1/AuthController.php`, `app/Models/User.php`, `frontend/package.json`, `frontend/vite.config.ts`, `resources/js/components/navigation/SidebarNav.vue`, `resources/js/pages/Applications.vue`, `resources/js/pages/Jobs.vue`, `resources/js/pages/Profile.vue`, `resources/js/router/index.ts`, `routes/api.php`, `worker/.env.example`, `worker/main.py`. None was touched by W-01/W-02.

**No POC file is accidentally tracked.** `git ls-files -- project-management/poc` returns 0, and `git ls-files -- project-management` returns 0. The entire `project-management/` tree is untracked by design (created in W-01).

---

## 2. Git untracked-entry analysis

### 2.1 What the 38,862 entries are

| Group | Entries |
|---|---|
| `project-management/poc` | **38,741** |
| `project-management/documentation` | 12 |
| `project-management/inventory` | 5 |
| `runtime-manager` | 46 |
| `app` | 16 |
| `src-tauri` | 11 |
| `worker` | 7 |
| `database` | 7 |
| `resources` | 7 |
| `tests` | 4 |
| `scripts` | 4 |
| `frontend` | 2 |
| **Total** | **38,862** |

So the POC tree accounts for **99.7 %** of the untracked count. Only 17 entries under `project-management/` are legitimate documentation/inventory content that should stay visible to Git. (Counts in this table were captured before this audit file was written; including it, the total is 38,863 and the non-POC remainder is 122.)

### 2.2 Why Git sees 38,741 POC files when there are 47,646

Total POC content (W-02 / W-02-R1 baseline): 34,246 + 81 + 819 + 6,335 + 86 + 3,040 + 3,039 = **47,646 files**.

Git's default enumeration sees 38,741. The 8,905-file gap has two causes, both verified:

| Cause | Files | Evidence |
|---|---|---|
| Windows path length > 260 | 6,240 | POC1: 34,246 actual → 25,341 visible by default; persistent with 1,982 `warning: unable to access … Filename too long` messages |
| POC's own virtualenv ignore rule | 2,665 | `…\ApplyMate-Runtime-POC\python\.venv\.gitignore` contains `*` (standard venv behaviour), so Git legitimately ignores `python\.venv` (2,665 files; `python\` has 4 files outside it) |

With a transient `-c core.longpaths=true` override (no configuration written — see §3), Git sees **44,981** files, which is exactly 47,646 − 2,665. That proves the residual gap is the venv ignore, not a failure.

### 2.3 Which files must remain visible to Git

- `project-management/documentation/` — 12 files, W-01 records. **Keep visible.**
- `project-management/inventory/` — `ApplyMate-File-Inventory.md`, `ApplyMate-Relocation-Manifest.csv`, `ApplyMate-Organization-Report.md`, `POC1-Recovery-Investigation.md`, `W-03-Long-Path-Git-Audit.md` (this file), plus `w02_results.txt` (transient W-02 log). **Keep visible.**
- `project-management/` reserved directories (`reports/`, `research/`, `builds/`, `backups/`, `logs/`, `archive/`, `inventory/manifests/`, `inventory/audit/`). **Keep visible** (empty shells; cost nothing).
- Everything else in the repository (370 tracked files). **Must stay visible.**

### 2.4 Are the Git errors path-length, access, or something else?

The failures are **path length**, not permissions or filesystem damage. Evidence chain:

1. Warning text names the deepest subtree: `warning: unable to access '…/php/opcache/2a44…/660f…/C/xampp/htdocs/Laravel/startup/vendor/laravel/framework/src/Illuminate/Auth/Access/Events/.gitignore': Filename too long` (278-char message; target path is 353 chars).
2. 1,982 such warnings, all under POC1's OPcache tree — the same subtree W-02-R1 proved to hold the 5,909 "missing" files.
3. Re-running the identical command with `-c core.longpaths=true` (in-memory, nothing persisted; `git config --get core.longpaths` still exits 1 afterwards) **eliminates all path-length losses**.
4. W-02-R1 proved every one of those files is readable via a `\\?\` handle, so the filesystem and ACLs are fine.

Note the warnings only appear during **full traversal** (`ls-files --others`, `status -uall`), not during collapsed `git status` (default `-unormal`), which lists `project-management/poc/` as a single untracked directory.

### 2.5 Repository performance

| Command | Time | Notes |
|---|---|---|
| `git status --porcelain -uno` | 0.22 s | tracked-only |
| `git status --porcelain -unormal` | 0.17 s | POC shown as one untracked dir |
| `git ls-files --others --exclude-standard` | 4.97 s | full traversal, emits 1,982 warnings |
| `git status -uall` | traverses all 38k+ entries | equivalent cost, plus warning noise |

Current cost is tolerable only because Git collapses the untracked POC directory. If the POC were ever tracked (or `-uall` were used routinely), every status would pay the full 3.5 GB / 45k-file scan and would still be unable to see 6,240 files by default.

---

## 3. Windows and Git long-path settings

| Setting | Value | Source |
|---|---|---|
| Windows edition | Windows 11 Pro, build 26300 | `Win32_OperatingSystem` |
| `LongPathsEnabled` | **0 (disabled)** | `HKLM\SYSTEM\CurrentControlSet\Control\FileSystem` |
| PowerShell | **5.1.26100.9818**, Desktop edition | `$PSVersionTable` |
| PowerShell 7 (`pwsh`) | **not installed** | `Get-Command pwsh` → not found |
| Volume / filesystem | `C:` — NTFS, fixed, 264.3 GB | `Get-Volume` |
| Repo on junction/symlink? | No (`Attributes=Directory`, no `LinkType`) | `Get-Item` |
| Git version | **2.55.0.windows.3** | `git version` |
| Git executable | `C:\Program Files\Git\cmd\git.exe` | `Get-Command git` |
| Git exec path | `C:/Program Files/Git/mingw64/libexec/git-core` | `git --exec-path` |
| `core.longpaths` — system | unset (exit 1) | `git config --system --get` |
| `core.longpaths` — global | unset (exit 1) | `git config --global --get` |
| `core.longpaths` — local | unset (exit 1) | `git config --get` |
| **Effective `core.longpaths`** | **false** | no value in any scope |
| Other relevant config | `core.autocrlf=true` (system+global), `core.symlinks=false`, `core.ignorecase=true`, `core.filemode=false` | `git config --list --show-origin` |
| `.gitignore` (root) | ignores `/vendor`, `/node_modules`, `/public/build`, `/public/hot`, `/public/storage`, `.env*`, IDE dirs, logs — **no `project-management` rule** | file read |
| `.git/info/exclude` | no patterns | file read |
| Nested ignores | one: `project-management/poc/runtime/ApplyMate-Runtime-POC/python/.venv/.gitignore` = `*` | file read |
| Nested `.git` dirs in POC | none | targeted check |

Notes:

- Git for Windows' `core.longpaths` is an **application-level** switch (it prefixes file operations with `\\?\`). It is not the same as the Windows policy, and it does not make other tools long-path aware.
- `LongPathsEnabled=0` means only applications whose manifest declares `longPathAware` and that opt in would benefit — and even then the policy must be enabled. PowerShell 5.1 is not long-path aware regardless of the policy. No `pwsh` 7 is installed, so the only reliable enumeration route today is `\\?\` through .NET or `robocopy`.
- Settings were only **read**; nothing was changed, and no elevation was requested.

---

## 4. Tool compatibility findings

| Tool | Version found | Long-path behaviour | Impact here |
|---|---|---|---|
| Git | 2.55.0.windows.3 | `core.longpaths` off by default; when on, Git traverses the deep tree successfully (verified). Directory enumeration beyond 260 still emits warnings when the switch is off. | **Confirmed failure** (default) / **confirmed fixed** by `core.longpaths=true` |
| Windows PowerShell 5.1 | 5.1.26100.9818 | Not long-path aware; `Get-ChildItem -Recurse` silently truncates at 260 (measured: 28,337 vs 34,246) | **Confirmed failure**; workaround `\\?\` or `robocopy /L` |
| PowerShell 7 | absent | Would be long-path aware | Not available |
| Windows Explorer / shell copy | n/a | Historically MAX_PATH-bound; behaviour on build 26300 not tested here | **Potential risk** (not verified) |
| Windows backup / archive tools | n/a | Many still silently skip > 260 | **Potential risk** (not verified) |
| `robocopy` | 10.0.26100.9818 | Native long-path support; `/L` gives safe listing, `/MOVE` can relocate deep trees | Recommended verification/relocation tool |
| PHP | 8.4.24 (`C:\xampp\php`) | Windows PHP has partial long-path support; its own OPcache file cache produced the 267-char relative paths | **Potential risk** if POC PHP is ever run from the new location; not exercised (no services launched) |
| Node.js | 24.19.0 | libuv converts to `\\?\` for most fs calls; generally OK beyond 260, but not for all tools in the chain | **Potential risk**, low |
| Playwright | pinned 1.47.0 (POC venvs) / 1.65.2 (dev) | Node-based driver; browser payload lives in a short AppData path | **Low risk** |
| Python | 3.14.7 global; POC venvs 3.12.9 | Python ≥ 3.6 is `longPathAware`; needs the Windows policy for transparent > 260, but `\\?\` paths always work | **Potential risk** if policy stays off; no execution performed |
| Rust / Cargo | cargo + rustc present (`~/.cargo/bin`) | Rust std converts to verbatim paths for many operations; MSVC toolchain steps are less tolerant | **Low risk** — longest tracked source path is 121 chars |
| MSBuild / Vite / npm scripts | n/a | Operate on repo paths ≤ 121 chars | **No impact** measured |

Repository path headroom (tracked content only): **370 tracked files, longest absolute path 121 characters, zero tracked paths ≥ 240**. The canonical application (Laravel backend, Vue frontend, Python worker, Rust Runtime Manager, Tauri shell) is therefore unaffected by the long-path problem.

---

## 5. Confirmed path-related failures

| # | Failure | Scope | Evidence | Status |
|---|---|---|---|---|
| 1 | Git cannot traverse 6,240 POC1 files; 1,982 `Filename too long` warnings | Git, default config | measured count 25,341 vs 34,246; 1,982 warnings; vanishes under `-c core.longpaths=true` | **Confirmed** |
| 2 | PowerShell 5.1 recursive enumeration under-reports POC1 by 5,909 files | Verification scripts | 28,337 vs 34,246 (W-02-R1) | **Confirmed** |
| 3 | 18,819 entries exceed 260 chars; 1,320 directories at/over 260; max path 353 | Filesystem layout | W-02-R1 measurements | **Confirmed** |
| 4 | POC virtualenvs contain baked absolute paths from their original location | POC only | `POC6\python\venv\pyvenv.cfg` → `home = C:\ApplyMate-Runtime-POC4\python`, `executable = C:\ApplyMate-Runtime-POC4\python\python.exe` | **Confirmed** (pre-existing since W-02; experimental only) |
| 5 | Explorer/backup/archiver truncation at these depths | OS tools | not exercised | **Potential** |
| 6 | PHP/Node/Python runtime failures inside the relocated POC | POC only | not exercised (no processes launched) | **Potential** |
| 7 | Build/packaging breakage | Application | longest tracked path 121 chars | **Not present** |

No evidence of data loss, corruption, permission failure, or repository damage was found in this audit. Consistent with W-02-R1: all 34,246 POC1 files are present and readable.

---

## 6. Comparison of remediation options A–E

Current baseline for comparison: POC1 root **86** chars, longest directory **301**, longest entry **353**, 1,320 dirs ≥ 260, 18,819 entries ≥ 260.

### Option A — Move the seven POC folders outside the repository to a short path

Proposed target: `C:\ApplyMate-POC\` containing all seven folders directly (names unchanged, siblings preserved). New POC1 root = **39** chars (`C:\ApplyMate-POC\ApplyMate-Runtime-POC`).

| Aspect | Assessment |
|---|---|
| Benefits | Longest **directory** becomes 254 chars (6 chars of headroom, all dirs < 260) → PowerShell 5.1, `dir`, Explorer traversal and Git all work again; removes 3.5 GB / 38,741 entries from the working tree; status returns to sub-second without warnings; no system-wide change |
| Risks | Second relocation of experimental data; POC venvs are already path-stale and stay stale; docs/manifest must be updated; creating a folder in `C:\` may prompt for elevation depending on ACLs (untested) |
| Required changes | Move 7 directories; update manifest rows 14–20; update inventory/organization reports; record new location |
| Admin needed | No (may prompt for `C:\` root creation; verifiable without changing anything) |
| Reboot / restart | No |
| Relative paths | Preserved if all seven move together into one parent (POC scripts use intra-POC relative paths and sibling references). No tracked file references the POC path (`git grep` = 0 matches) |
| Git status / performance | Untracked drops from 38,862 to ≈122; no long-path warnings; traversal cost disappears |
| Residual path length | Longest entry 306 chars (> 260) — same class as the original 290-char layout that worked; only *files* exceed 260, not directories |

### Option B — Keep POC inside the repository, add a narrow ignore rule

Proposed rule: one line, `project-management/poc/`.

| Aspect | Assessment |
|---|---|
| Benefits | No data movement; instant; no admin; no reboot; Git stops traversing the tree (no warnings, no 5 s traversal); documentation and inventory stay visible |
| Risks | Does not fix the underlying 260+ paths: Explorer, backup tools, archivers, IDE indexers and PowerShell 5.1 remain affected; problem is hidden from Git rather than solved |
| Required changes | 1 line in `.gitignore` |
| Admin needed | No |
| Reboot / restart | No |
| Relative paths | Unchanged |
| Git status / performance | 38,862 → ≈122 untracked; status ~0.2 s; no warnings |

### Option C — Enable Git long-path support (`core.longpaths=true`, repo-local)

| Aspect | Assessment |
|---|---|
| Benefits | Verified in-memory to eliminate **all** Git path-length failures (44,981 of 47,646 files visible; remainder is the venv's own `*` ignore); no admin; no reboot; applies immediately |
| Risks | Masks the layout problem; makes it safe-looking to `git add` 45k files / 3.5 GB; does not help PowerShell, Explorer or backups; Git status becomes slower (full traversal ~5 s) and noisier |
| Required changes | `git config core.longpaths true` (one local setting) |
| Admin needed | No |
| Reboot / restart | No |
| Relative paths | Unchanged |
| Git status / performance | Correct but **slower** and more dangerous if anything is accidentally staged |

### Option D — Enable the Windows long-path policy (`LongPathsEnabled=1`)

| Aspect | Assessment |
|---|---|
| Benefits | Helps `longPathAware` applications (Python, some Node paths, modern MSVC tooling); supported by Windows 11 build 26300 |
| Risks | System-wide policy change requiring elevation and a reboot; does **not** fix PowerShell 5.1 (not long-path aware) and does not make Explorer or legacy backup tools safe; invisible global change for a personal machine; contradicts the minimal-change principle for an experimental POC |
| Required changes | Registry value + reboot |
| Admin needed | **Yes** |
| Reboot / restart | **Yes** (all processes must restart to pick it up) |
| Relative paths | Unchanged |
| Git status / performance | Minor effect; Git uses its own switch |

### Option E — Combine short POC location + narrow Git protection (+ optional Git long-path support)

| Aspect | Assessment |
|---|---|
| Benefits | Fixes the physical cause (A) *and* removes the Git exposure (B); inert ignore rule defends against future accidental re-introduction; no admin, no reboot, no system policy; documentation/inventory stay version-eligible; C remains available as a local, reversible switch if the canonical repo ever needs deep paths |
| Risks | Still requires one data move (A) and documentation updates; ignore rule must be scoped exactly to `project-management/poc/` to avoid hiding anything else |
| Required changes | A + B (+ optionally C) |
| Admin needed | No |
| Reboot / restart | No |
| Relative paths | Preserved (all seven move together) |
| Git status / performance | Returns to baseline (≈122 untracked, ~0.2 s, no warnings) |

### Summary matrix

| | Fixes Git | Fixes PowerShell 5.1 | Fixes Explorer/backup | Admin | Reboot | Touches system | Repo bloat risk |
|---|---|---|---|---|---|---|---|
| A | ✅ | ✅ | ✅ | No | No | No | ✅ removed |
| B | ✅ | ❌ | ❌ | No | No | No | ❌ still present |
| C | ✅ | ❌ | ❌ | No | No | No | ⚠️ enables it |
| D | ⚠️ partial | ❌ | ⚠️ partial | **Yes** | **Yes** | **Yes** | ❌ |
| **E (A+B)** | ✅ | ✅ | ✅ | No | No | No | ✅ removed |

---

## 7. Recommended remediation plan

**Adopt Option E: Option A (short, out-of-tree POC location) + Option B (one-line, narrowly scoped ignore rule). Do not apply Option D. Treat Option C as a deferred, optional local switch.**

Rationale:
1. Only Option A removes the physical cause. Every confirmed failure (Git traversal, PowerShell truncation, Explorer/backup risk) stems from directories beyond 260 characters, and moving to a 39-character root puts all 1,320 offending directories back under the limit.
2. Option B is free insurance: if a POC folder is ever re-introduced under `project-management/`, Git will not begin walking 3.5 GB again, and nothing else in `project-management/` is hidden.
3. Option D is disproportionate: it needs elevation and a reboot, changes a machine-wide policy for an experimental payload, and still does not fix PowerShell 5.1.
4. Option C alone would make the repository *look* healthy while leaving the deep paths in place — and would make an accidental `git add -A` far more damaging.
5. The canonical application is already safe (longest tracked path 121 characters), so nothing in the architecture needs to move.

### Why `C:\ApplyMate-POC\` and not a deeper path

| Layout | POC1 root | Longest dir | Longest entry |
|---|---|---|---|
| Original (pre-W-02) | 23 | 238 | 290 |
| Current (in repo) | 86 | 301 | 353 |
| **`C:\ApplyMate-POC\<name>` (recommended)** | **39** | **254** | **306** |
| `C:\POC\<name>` (extra headroom variant) | 29 | 244 | 296 |

`C:\ApplyMate-POC\` restores directory-level compliance (all < 260, 6 chars spare) while keeping a recognisable name, preserving the seven folder names and their sibling relationships. `C:\POC\` is acceptable if the owner prefers ~10 more characters of headroom; it is a naming choice, not a technical requirement.

---

## 8. Exact proposed file/configuration changes

Nothing below has been applied. Each item is the complete change set for the future remediation stage.

**8.1 Filesystem (Option A)**

1. Create `C:\ApplyMate-POC\` (single directory; no elevation expected, but the user may be prompted depending on `C:\` ACLs).
2. Move, preserving names and internal structure — one `Move-Item` per top-level folder (same-volume rename, so no per-file copy and no content rewrite):
   - `project-management\poc\runtime\ApplyMate-Runtime-POC`  → `C:\ApplyMate-POC\ApplyMate-Runtime-POC`
   - `project-management\poc\runtime\ApplyMate-Runtime-POC2` → `C:\ApplyMate-POC\ApplyMate-Runtime-POC2`
   - … through `ApplyMate-Runtime-POC7` (all seven, in one operation).
3. Leave `project-management\poc\` in place with a short `README.md` pointer (recommended), or remove the empty shells only after explicit approval. No POC content is deleted either way.

**8.2 Git (Option B)**

4. `.gitignore` — append exactly one line under a new comment:

   ```
   # Experimental runtime POCs live outside the working tree (see W-03 audit)
   project-management/poc/
   ```

   Scoped to that directory only. `project-management/documentation/`, `project-management/inventory/`, the reserved shells and all 370 tracked files remain visible. No `-f`/negation rules, no broad `project-management/` ignore.

**8.3 Documentation (records of record)**

5. `project-management/inventory/ApplyMate-Relocation-Manifest.csv` — update `final_absolute_path` for the seven POC rows to `C:\ApplyMate-POC\<name>`; keep `original_absolute_path` (`C:\ApplyMate-Runtime-POC*`) and all historical hashes/SHA-256 records intact; note the second relocation in `status` (e.g. `Moved — fully verified by long-path-aware enumeration; no data loss; relocated out of working tree under W-03`).
6. `project-management/inventory/ApplyMate-File-Inventory.md` — update the POC location, the directory tree, and the long-path section (issue resolved).
7. `project-management/inventory/ApplyMate-Organization-Report.md` — update `Final structure`, `What was relocated`, `Remaining risks`.
8. `project-management/inventory/W-03-Long-Path-Git-Audit.md` — append an implementation record (counts, timings, verification) once executed.

**8.4 Explicitly not changed**

- No `.git/config` change (Option C deferred; if ever adopted, one command: `git config core.longpaths true`).
- No `LongPathsEnabled` registry change, no Group Policy, no environment variable.
- No application source, build script, `composer.json`, `package.json`, `Cargo.toml`, Tauri config, PHP config or MariaDB config.
- No `.env`, `.qodo`, database, secret, runtime-state or XAMPP change.
- No POC content edited; venvs left stale and unused.

---

## 9. Rollback plan

| Step | Rollback | Cost |
|---|---|---|
| Move to `C:\ApplyMate-POC\` | Move the seven folders back to `project-management\poc\runtime\` (same-volume rename, no copy) | < 1 minute, no data risk |
| `.gitignore` line | Delete the added line (file is untracked today, so this is a plain text revert) | seconds |
| Manifest / inventory / report edits | Re-apply the previous values from the preserved records in the same files (original paths and hashes are never removed) | minutes |
| Optional `core.longpaths` (if ever enabled) | `git config --unset core.longpaths` | seconds |

Because the relocation is a rename, there is no intermediate copy to clean up, and no Git history exists to unwind (nothing staged/committed). Rollback is complete when the long-path-aware counts and byte totals match the recorded baseline again.

**Stop conditions during the future move:** any count or byte-total mismatch, any unreadable file, any non-empty destination, or any warning from the move operation → stop immediately, do not delete anything, and re-run W-02-R1-style verification on both locations.

---

## 10. Verification plan

Pre-move baseline (already recorded, no new scan needed): POC1 34,246 files / 1,799,569,102 bytes; POC2 81 / 96,809,602; POC3 819 / 421,538,293; POC4 6,335 / 236,226,034; POC5 86 / 96,814,451; POC6 3,040 / 513,520,353; POC7 3,039 / 513,519,462; total 47,646 files.

After the move (read-only checks unless stated):

1. **Counts and bytes** — `\\?\`-aware enumeration per folder; must match the baseline exactly. Standard `Get-ChildItem` must now return 34,246 for POC1 too (proof the truncation is gone).
2. **Longest paths** — recompute: expect longest directory 254 (< 260) and longest entry 306.
3. **Spot SHA-256** — first three files of each folder, including three deep `php\opcache\…\*.bin` files; compare with the hashes recorded in `POC1-Recovery-Investigation.md`.
4. **Readability** — open each relocated file read-only; expect 0 unreadable. (Full 34k open test optional; sample-based is acceptable for an experimental payload.)
5. **Git** — `git status --porcelain` must show no POC entries and **zero** `Filename too long` warnings; `git ls-files --others --exclude-standard | Measure-Object` must return ≈122 (documentation + inventory + pre-existing untracked source files); `git ls-files -- project-management` must be unchanged (0).
6. **Ignore-rule scoping** — `git check-ignore -v project-management/documentation/ApplyMate-Organization-Report.md` must return nothing (still visible); `git check-ignore -v project-management/poc/` must report the new rule.
7. **Reference check** — `git grep "C:/ApplyMate-POC"` and `git grep "project-management/poc"` must return 0 (no tracked code depends on either path).
8. **Documentation consistency** — manifest rows, inventory and organization report all state `C:\ApplyMate-POC\`; row count still 23 + header; historical hashes untouched.
9. **Safety** — 0 `*applymate*` processes; 0 staged changes; the 13 pre-existing modified files still exactly 13.

---

## 11. Risks and unresolved questions

| Item | Detail |
|---|---|
| `C:\` root creation may prompt for elevation | Authenticated users normally may create folders in `C:\`, but ACLs vary; verify before the move (a `Test-Path C:\ApplyMate-POC` check is non-destructive, creation is the first real change) |
| File-level paths still > 260 after the move | Longest entry becomes 306 chars. Directories are all < 260, so traversal works. Tools that open files with `\\?\` or Win32 handles are fine (proven at the original 290-char layout). Legacy tools that refuse > 260 filenames could still fail on those 5,909 OPcache files, which are disposable cache data |
| POC virtualenvs are path-baked and already stale | `POC6\python\venv\pyvenv.cfg` points at `C:\ApplyMate-Runtime-POC4`. Any POC reuse requires recreating the venv, not repairing it. Out of scope |
| PHP/Node/Python runtime behaviour at the new location | Not tested (no services launched). Low impact: the POC is experimental and its OPcache files are regenerable |
| Explorer / backup tool truncation | Not tested. Option A materially reduces the risk but cannot be proven for every third-party tool |
| Manifest duplication of history | The manifest will hold both the W-02 origin (`C:\ApplyMate-Runtime-POC*`) and the W-03 destination; the W-02 destination becomes an intermediate location and must be recorded as such, not deleted from history |
| `project-management/poc/` shell after the move | Recommend keeping a `README.md` pointer so the ignore rule and the external location are self-documenting; deleting the empty shells is optional and needs approval |
| `w02_results.txt` | Transient W-02 move log retained in `inventory/`; not documentation, owner may discard later |
| Option C timing side effect | If ever enabled while a POC is present, status cost rises to ~5 s and accidental staging risk grows sharply — reason to prefer A+B before considering C |
| No production/build impact found | 370 tracked files, longest path 121 chars, zero tracked paths ≥ 240; the application architecture needs no relocation |

---

## Scope compliance

- Read-only: no file moved, copied, renamed or deleted; no `.gitignore` or Git configuration written; `core.longpaths` was overridden only in memory for a measurement (`-c`), verified still unset afterwards.
- No registry, Group Policy, environment variable, Windows setting, XAMPP, `.env`, `.qodo`, database, secret or runtime-state change.
- No software installed; no service started or stopped; 0 `*applymate*` processes throughout.
- No Git staging, commit, push, reset, stash or discard.
- No full POC scan or re-hashing; measurements reused from W-02-R1 plus targeted counts needed to answer specific questions.

**Stop point:** audit complete — awaiting owner approval before any remediation is applied.
