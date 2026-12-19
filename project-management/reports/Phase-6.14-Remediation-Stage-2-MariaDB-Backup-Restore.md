# Phase 6.14 Remediation — Stage 2: Live MariaDB Backup and Restore

Date: 2026-11-27
Environment: disposable MariaDB 10.11.20 (packaged runtime binaries)
Instance: `127.0.0.1:3313`, datadir under `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-MariaDB-20261127-01\data`
Database: `applymate_accept` (synthetic data only)
Protected baseline: port 3306, `C:\ApplyMate-Integration-Test\R16-Isolated`, `%APPDATA%\ApplyMate` were **not** touched.

## Implementation

| Component | File | Behaviour |
| --- | --- | --- |
| Backup engine | `backend/app/Services/BackupService.php` | Configurable backup dir, manifest with per-file SHA-256, safe entry validation, multi-entry verification, non-empty dump check, archive finalisation check |
| MariaDB dump | `BackupService::dumpDatabase()` | `mysqldump` via a temporary `--defaults-extra-file` (0600, deleted after use); passwords never appear on the command line |
| Restore engine | `backend/app/Services/RestoreService.php` | Confirmation gate, path-traversal-safe stream extraction, mandatory verified safety backup, SQLite disconnect/reconnect, MySQL client restore with PDO splitter fallback (`DELIMITER` aware), settings/files confinement, table-count reporting |
| API | `backend/app/Http/Controllers/Api/V1/BackupController.php` | list / show / create / verify / import / export / restore (confirmation token) |
| Routes | `backend/routes/api.php` | Admin-gated `v1/backups/*` |

## Live dataset

| Item | Value |
| --- | --- |
| Users | 1 synthetic admin |
| Job listings | 3,000 synthetic rows |
| Applications | 100 synthetic rows |
| Resumes | 1 synthetic row |
| Tables | 32 |
| Indexes | 86 |
| Foreign keys | 27 |
| User files | synthetic CV, cover letter, attachment, generated document, settings |

## Executed evidence

### 1. Backup, corruption rejection, full restore — 27/27 checks PASS

Evidence: `evidence/mariadb-backup-restore.json`

- Backup `backup-dc25a43c-f052-4bec-9a97-8c072571b699`, archive 38,628 bytes, SHA-256 verified.
- Manifest driver = `mysql`; archive contains `database/dump.sql`, `files/private/resumes/synthetic-cv.pdf`, and `settings.json`.
- A copy with `database/dump.sql` deleted was rejected by verification.
- Controlled corruption: deleted applications, mutated a job title, overwrote the CV bytes, changed settings.
- Full restore (`database,files,settings`) succeeded and created a safety backup.
- Post-restore equality:
  - users 1 = 1, jobs 3,000 = 3,000, applications 100 = 100, resumes 1 = 1
  - job id sum 4,501,500 = 4,501,500
  - job title CRC 6,805,022,013,312 = 6,805,022,013,312
  - indexes 86 = 86, foreign keys 27 = 27, tables 32 = 32
  - CV and settings bytes restored exactly
  - zero orphan applications after restore
- `artisan migrate:status` exits 0 after restore; database reachable.

### 2. Database unavailable — 3/3 checks PASS

Evidence: `evidence/mariadb-unavailable.json`

- Instance stopped; direct query failed as expected.
- `BackupService` failed with an explicit message
  (`mysqldump.exe: Got error: 2002: "Can't connect to server ..."`), not a silent empty archive.
- Application bootstrap (classes/config) remained available; backup availability does not block boot.

### 3. Restart recovery — 4/4 checks PASS

Evidence: `evidence/mariadb-after-restart.json`

- Instance restarted on 3313; database reachable.
- 3,000 synthetic jobs preserved through the outage.
- A fresh backup after restart verified (`backup-2a6abf0e-3f8e-48b8-bebf-c9335216f6a4.zip`).
- `artisan migrate:status` exits 0.

## Automated evidence

`backend/tests/Feature/BackupRestore/BackupRestoreTest.php` — 7 tests:

- create → verify → restore round trip
- tampered archive rejected
- archive with path traversal rejected
- restore requires explicit confirmation
- backup and update routes are admin only
- admin can list, import and export backups
- restore endpoint requires confirmation token

Executed as part of the 305-test backend suite and separately as a focused run (7 tests / 43 assertions).

## Accepted limitations

- Logical `mysqldump` backup only; no physical/point-in-time recovery or binary-log replay.
- Credentials are passed through a short-lived 0600 defaults file; the file is deleted,
  but Windows ACLs are not separately audited in this acceptance.
- Backup archives are integrity-checked (SHA-256 + manifest), not encrypted at rest.
- Acceptance used a disposable synthetic dataset on port 3313, not a production database.

## Verdict

**PASS** for Stage 2 (Implemented / Automated Tested / Live Tested) with the
limitations above.
