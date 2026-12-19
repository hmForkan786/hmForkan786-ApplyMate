# Path-Fix Update Report — BLOCKED before startup test

**Date:** 2026-12-13
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (short `c4231ed`, unchanged)
**Installed target:** `C:\p16\localappdata9\Programs\ApplyMate`
**Scope:** Approved four-file path-fix update + manifest refresh. No production installer, no rollback, no force termination.

## Verdict

**Update applied, startup verification NOT performed — precondition failed.**

The initial precondition check passed, including XAMPP MySQL PID **5388** listening on **3306**. After the backup/copy/manifest steps, the pre-launch recheck found **no `mysqld.exe` at all** and **port 3306 free**. That violates the required precondition “XAMPP mysqld (PID 5388, port 3306) চলছে”. Per instruction, the startup test was **not started**. Nothing was rolled back or force-stopped.

---

## 1. Preconditions

### 1.1 Initial check (passed, before backup)

| Check | Observed | Result |
|---|---|---|
| git HEAD | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` | PASS |
| porcelain / staged | **256** / **0** | PASS |
| PID 8436 | absent | PASS |
| PID 7188 | `svchost.exe` (Windows PID reuse; ApplyMate mysqld gone) | PASS |
| ApplyMate processes | none | PASS |
| Ports 3313 / 3314 / 8080 / 8100 | free | PASS |
| XAMPP MySQL | PID **5388**, port **3306** LISTEN | PASS |
| Fresh RM SHA-256 | `EC445BF7A1295797A2E222EB85900FD2B6C358762470250D3996816F046E3DB4` | PASS |
| Disk free (C:) | 84,953,190,400 B | PASS |

### 1.2 Pre-launch recheck (FAILED)

Observed at **2026-12-13 11:46:39**:

- `tasklist /FI "PID eq 5388"` → no tasks.
- `tasklist /FI "IMAGENAME eq mysqld.exe"` → no tasks.
- `netstat -ano | findstr ":3306"` → no output.
- Port **3306 FREE**.
- Therefore the required XAMPP precondition no longer held; startup was not attempted.

The initial check showed 3306/PID 5388 alive before 11:32:38. The backup ran 11:33:06–11:43:03. The failure was detected at the post-update recheck. This task did not start, stop, restart, or otherwise touch XAMPP MySQL.

---

## 2. Full backup (successful)

| | |
|---|---|
| Destination | `C:\p16-backup-20261213-113306` |
| Files | **161,303** |
| Bytes | **15,499,961,231** |
| Source reference | 161,303 files / 15,499,961,231 B |
| Robocopy exit code | **1** (0–7 = success) |
| Elapsed | 597.1 s |
| Failed / mismatched | **0 / 0** |
| Reparse points | 9 directory links skipped by `/XJ` (links, not target content) |

Backup key files verified:

| File | SHA-256 |
|---|---|
| `ApplyMate-launch.ps1` (old) | `AC6E9BB30679A19B8031B64D2137A1AFFEFCBF6BD03DEA1A4B9154CB096BA5B2` |
| `ApplyMate.RuntimeManager.exe` | `EC445BF7A1295797A2E222EB85900FD2B6C358762470250D3996816F046E3DB4` |
| `payload-manifest.json` (old) | `0A489A59AE6B34A8EA9AC95AB12726411011A5A3FF6D111314E0D99DEBE04F6C` |

No file was deleted from the live tree.

---

## 3. Installed files replaced (old → new)

All four copies were hash-verified immediately after writing.

| File | Old bytes / SHA-256 | New bytes / SHA-256 | Copy verify |
|---|---|---|---|
| `app/backend/app/Support/RuntimeDataPaths.php` | 6,309 / `27D272DC…D9AE9` | **7,388 / `6099A2D8…CB364C`** | MATCH |
| `app/worker/runtime_orchestrator.py` | 30,188 / `B3531C3A…7C8D5C` | **42,400 / `C2DBEA97…779FA13`** | MATCH |
| `ApplyMate-launch.ps1` | 1,373 / `AC6E9BB3…096BA5B2` | **8,120 / `FF1DCAD7…C2E1F55D`** | MATCH |
| `ApplyMate.RuntimeManager.exe` | 4,418,560 / `EC445BF7…E3DB4` (already fresh) | **4,418,560 / `EC445BF7…E3DB4`** | MATCH |

Source hashes (repo / fresh build):

| Source | Bytes | SHA-256 |
|---|---|---|
| `backend/app/Support/RuntimeDataPaths.php` | 7,388 | `6099A2D8BB2FD07899C504C0779763E42CA5158AF8E44261CEBE59E346CB364C` |
| `worker/runtime_orchestrator.py` | 42,400 | `C2DBEA97DE810DCB4A691D67B077FA0B1951A562DCB0ED7A40ADD67B8779FA13` |
| `installer/src/applymate-launch.ps1` | 8,120 | `FF1DCAD761A99FBC4C7F259DA82FC60C76DDAA81F967DF33AB748B68C2E1F55D` |
| Fresh RM binary | 4,418,560 | `EC445BF7A1295797A2E222EB85900FD2B6C358762470250D3996816F046E3DB4` |

Installed tree:

- Files before/after: **11,499 / 11,499** (unchanged count).
- Bytes before/after: **894,643,818 / 894,663,856** (+20,038 B, expected from the larger files).
- No file outside the approved four was copied by this task.

---

## 4. `payload-manifest.json` refresh

Updated only the four approved entries; every other entry was compared against the backup manifest and is identical.

| Entry | Old | New |
|---|---|---|
| `ApplyMate-launch.ps1` | 1,373 / `ac6e9bb3…` | **8,120 / `ff1dcad7…`** |
| `ApplyMate.RuntimeManager.exe` | 4,418,560 / `0603391a…` | **4,418,560 / `ec445bf7…`** |
| `app/backend/app/Support/RuntimeDataPaths.php` | 6,309 / `27d272dc…` | **7,388 / `6099a2d8…`** |
| `app/worker/runtime_orchestrator.py` | 30,188 / `b3531c3a…` | **42,400 / `c2dbea97…`** |

- Changed file entries: **exactly 4**.
- Unchanged file entries: **11,493**.
- `file_count`: **11,497** (unchanged).
- `application_version`: **0.1.1** (unchanged).
- `aggregate_sha256`: `44ff3135e7663a2c8140d11ecd9f9561b47230da332fba49520303854dc66e4d` → **`7272263fa2d710d7e65663e8044e834c1754ab3669a99742a01584683bad7fa0`** (recomputed from the existing entry order).
- Manifest size: 2,402,348 B; SHA-256 **`90744665BBE2CD35CE8B132E116B6E44742390A73C8F8D6405BC0D2FFFB5B031`**.

No other manifest field was changed.

---

## 5. Startup test — not performed

- Launcher/orchestrator was **not started**.
- No ApplyMate Runtime Manager, MariaDB, PHP, worker, queue worker, scheduler, or shell process was started.
- Ports 3313 / 3314 / 8080 / 8100 remain free.
- `startup-status.json` remains the pre-update failure state file: 579 B, mtime `2026-12-12T11:11:56.7412110+06:00`, SHA `E693339BAF001FD31BF5030867216AFAB7B31CFFDB55670C92FB24054333F0E6`; content was not printed.
- Real datadir `%APPDATA%\ApplyMate\database` remains 311 files, mtime `2026-12-12T11:10:20.1861924+06:00`; nothing deleted or edited.

Therefore the path-fix update is **applied but unverified**.

---

## 6. Current state (11:46:39)

- ApplyMate processes: **none**.
- `mysqld.exe`: **none**.
- Ports 3313 / 3314 / 8080 / 8100 / 3306: **all free**.
- XAMPP MySQL PID 5388 / port 3306: **not running**; this task did not stop or restart it.
- Git: HEAD `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81`, porcelain **256**, staged **0**, no commit.
- Backup `C:\p16-backup-20261213-113306`: **161,303 files / 15,499,961,231 B**, intact.
- Secrets/tokens/passwords: not displayed or modified.
- No rollback, no force kill, no production installer, no `git add`/`commit`/`push`.

## 7. Required decision

Because the startup test never ran, choose one:

1. **Restore the four files + manifest from the backup** (requires explicit approval; no automatic rollback).
2. **Restore/start XAMPP MySQL externally** (the user or XAMPP control panel, not this task), then approve a fresh startup test with the updated files in place.

No further action will be taken without approval.
