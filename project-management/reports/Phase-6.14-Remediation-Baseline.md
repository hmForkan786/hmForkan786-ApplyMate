# Phase 6.14 Remediation — Baseline (Stage 0)

**Date:** 2026-11-27
**Scope:** Read-only repository and acceptance baseline before remediation.
**Project root:** `C:\xampp\htdocs\Laravel\ApplyMate`

## 1. Method

Read-only inspection of:

- Phase 6.13 / 6.14 reports in `project-management/reports/`.
- `backend/app/Services/BackupService.php`
- `backend/app/Services/RestoreService.php`
- `backend/app/Services/UpdateService.php`
- `backend/app/Http/Controllers/Api/V1/{BackupController,UpdateController}.php`
- `backend/app/Models/{BackupRecord,UpdateState}.php`
- Phase 6.14 migrations.
- `backend/routes/api.php`.
- `installer/ApplyMate.nsi`, `installer/ApplyMate-UserTest.nsi`.
- `src-tauri/` shell and capabilities.
- `runtime-manager/` source inventory.
- `frontend/src/{pages,services,router}`.

No tests were executed in Stage 0; this document records the state found on disk.

## 2. Implemented (pre-remediation)

| Area | State | Evidence location |
|---|---|---|
| Backup Engine | Present: DB + private/public files + settings + manifest + SHA-256 aggregate | `BackupService.php` |
| Restore Engine | Present: verify-before-restore, sqlite copy, mysql `PDO::exec`, file copy | `RestoreService.php` |
| Update Manager | Present: version check, checksum/size verify, local copy download, versioned install directory | `UpdateService.php` |
| Update states | Present: 16-state list incl. ROLLING_BACK / ROLLED_BACK / RECOVERY_REQUIRED | `UpdateService.php` |
| Update state persistence | Present: `update_states` table | migration `2026_11_28_100001` |
| Backup metadata | Present: `backup_records` table | migration `2026_11_28_100000` |
| Backup/Update API | Present: create/verify/restore, check/verify/download/install | `routes/api.php` |
| Frontend pages | Present but minimal: create-backup and check-update only | `frontend/src/pages/{BackupRestore,Updates}.vue` |
| Tauri shell | Present: six compiled-in runtime commands only | `src-tauri/src/lib.rs` |
| NSIS installer | Present: 3.13, admin production + user test variant | `installer/*.nsi` |
| Runtime Manager | Present: full local runtime lifecycle | `runtime-manager/src/` |
| MariaDB runtime binary | Present: 10.11.20-MariaDB Win64 | packaged payload |

## 3. Automated coverage found

| Suite | Last recorded result | Rerun in Stage 0 |
|---|---|---|
| Backend PHPUnit | 287 tests / 1669 assertions PASS | No |
| Frontend build | PASS | No |
| Python worker | 11 tests PASS | No |
| Runtime Manager cargo | 60 tests PASS (Phase 6.13) | No |
| Tauri release build | PASS (Phase 6.13) | No |

No feature tests exist for backups, restore, updates, rollback, or signature trust. This is a gap.

## 4. Manual / live evidence found

| Evidence | Result |
|---|---|
| SQLite backup create + verify | PASS (Phase 6.14) |
| SQLite restore path | Not executed end-to-end |
| Update check + verify with local manifest | PASS (Phase 6.14) |
| MariaDB live backup/restore | Not executed |
| NSIS disposable install | PASS (Phase 6.13) |
| NSIS disposable uninstall | PASS (Phase 6.13) |
| NSIS upgrade | Not executed |
| NSIS rollback | Not executed |
| Actual rollback execution | Not implemented |
| Signature / publisher trust | Not implemented (`config/updates.php` does not exist) |
| HTTPS release source | Not implemented |
| Backup list/details/import/export | Not implemented |
| Restore confirmation gate | Not implemented |

## 5. Verified defects / gaps to remediate

1. `config/updates.php` is missing; `UpdateService` reads `config('updates.manifest_path')` and silently falls back. No trusted source, no signature configuration.
2. `installUpdate()` only copies the package into `storage/app/updates/installed/<version>`. It does not stage, activate, migrate, verify, or roll back. Status `COMPLETED` is therefore not a truthful installation.
3. No rollback execution exists. `ROLLED_BACK` was never reachable.
4. No database schema compatibility check or recovery-point handling.
5. `RestoreService` extracts archives with `ZipArchive::extractTo()` before any path-traversal validation, and executes MySQL dumps through a single `PDO::exec()` (multi-statement / routine dumps fail).
6. Backup manifest verification does not validate archive entry names, so a crafted archive can contain traversal paths.
7. Backup/Update routes are available to any authenticated user, including destructive restore, with no explicit confirmation.
8. `mysqldump` password is passed on the command line, which exposes it in the process command line.
9. Backup list/details/import/export APIs are absent.
10. Update UI shows only a status string; no version, recovery or rollback information.
11. `config('app.version')` does not exist, so version detection always falls back to `0.1.0`.

## 6. Preservation constraints confirmed

- No rewrite of Laravel, Vue, Tauri, MariaDB, Python worker, or NSIS.
- Existing runtime-manager and Tauri command surface to remain intact.
- Protected resources (`R16`, `R11/R8`, port 3306, `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate`) will not be touched.
- All live work will use fresh unique directories under `%LOCALAPPDATA%\ApplyMate-Acceptance\` and port 3313 only.

## 7. Baseline verdict

**PASS WITH ACCEPTED LIMITATIONS** (as previously recorded) — the foundation exists, but rollback, MariaDB live acceptance, NSIS upgrade/rollback, and production update trust remain unimplemented. Remediation proceeds at Stage 1.
