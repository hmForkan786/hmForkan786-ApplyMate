# Phase 6.16G — Installer, Update, Backup & Recovery

## Scope

Targeted regression only. Phases 6.14 and 6.15 evidence remains accepted.

## Changes made

None to installer, update or backup code. New email tables are covered by the
existing backup manifest mechanism (database file copy/export).

## Tests executed

- Backend full suite including BackupRestore (7 tests / 43 assertions) and
  UpdateLifecycle (11 tests): PASS within 322-test suite.
- No repeat of 65-check NSIS lifecycle or 160-check Phase 6.14 live acceptance.

## Live evidence

Phase 6.14 / 6.15 evidence preserved:
- NSIS fresh install: PASS.
- Backup create + verify: PASS.
- Update install/rollback: ACCEPTED.

## Acceptance verdict

**ACCEPTED** (regression clean; no rebuild).

## Next stage

6.16H — security, performance and compatibility.
