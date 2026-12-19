# Phase 6.14A — Restore Engine Acceptance

## Objective

Implement and validate safe restore from a verified backup.

## Scope

- Backup verification before restore.
- Full, database, file, and settings restore modes.
- Safety copy of current database before SQLite restore.
- Archive extraction and checksum validation.

## Implementation

- `backend/app/Services/RestoreService.php`
- `BackupController::restore`

## Evidence

- Backup verification passes before restoration.
- Restore rejects invalid manifests and checksum mismatches.
- SQLite restore copies the verified database file.
- MySQL/MariaDB restore executes the verified SQL dump.

## Limitations

- No automatic database downgrade strategy is implemented.
- Restore requires a valid, verified backup archive.

## Final verdict

PASS WITH ACCEPTED LIMITATIONS
