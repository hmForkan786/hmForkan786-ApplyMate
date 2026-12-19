# Phase 6.14 Remediation — Final Integration Reacceptance

Date: 2026-11-27
Root: `C:\xampp\htdocs\Laravel\ApplyMate`
Scope: reacceptance of the remediated Phase 6.14 backup, restore, update, rollback,
installer, and update-security behaviour.

## Why remediation was required

The pre-remediation Phase 6.14 closure report explicitly recorded:

- Rollback: not fully implemented or tested.
- Installer upgrade/rollback: not tested.

The remediation addressed both, plus real MariaDB live backup/restore and a real
update-security matrix.

## Executed evidence (all in this session)

| Evidence | Result |
| --- | --- |
| Baseline inventory | `Phase-6.14-Remediation-Baseline.md` recorded before changes |
| Backend full suite | **305 tests / 1770 assertions PASS** (67.22 s) |
| Backup/restore feature tests | 7 tests / 43 assertions PASS |
| Update lifecycle feature tests | 11 tests PASS |
| Frontend production build | PASS (`vite build`, `backend/public/build` emitted) |
| Live MariaDB backup/restore | 27/27 checks PASS |
| Live DB unavailable | 3/3 checks PASS |
| Live DB restart recovery | 4/4 checks PASS |
| Live NSIS upgrade/rollback | 65/65 checks PASS |
| Live update security | 19/19 checks PASS |
| Live integrated lifecycle | 42/42 checks PASS |
| **Total live acceptance checks** | **160/160 PASS** |

Artifacts are preserved under `%LOCALAPPDATA%\ApplyMate-Acceptance\` and are not
deleted. No protected directory, production database, or port 3306 was touched.

## Defects found and fixed during remediation

| Defect | Root cause | Fix |
| --- | --- | --- |
| Backup manifest missing after create | Relative path handling in directory copy/archive assembly | Absolute path normalisation; create + verify round trip now passes |
| Platform mismatch reported as `invalid_manifest` | Manifest validation ran before platform check | Platform check moved ahead of manifest validation |
| Windows `file://` source path failed | `parse_url` path retained the leading `/C:/` form | Added `localFilePath()` normalisation (`/C:/...` → `C:/...`) |
| Stale DB connection after client restore | PDO handle kept using the pre-restore connection | `DB::purge()` + `DB::reconnect()` after client restore |
| Update state occasionally resolved to an older record | Timestamp ties in ordering | Order by descending id in `UpdateState` |
| Acceptance assertion expected DB rollback to revert user files | Harness defect, not product | Kept database-only rollback by design; added explicit files restore test |

## Status by category

### Implemented

- Real managed-install rollback engine with versioned trees, atomic pointers,
  preflight, recovery points, schema-downgrade gate, recovery state, journal.
- Ed25519 manifest trust verification (real signature check, key-id match,
  fail-closed when required but unconfigured).
- Hardened MariaDB/SQLite backup and restore with credential files, safe extraction,
  mandatory safety backup, confirmation tokens, admin gating.
- Parameterised NSIS user-level test installer (defaults preserved).
- Expanded admin Backup & Restore and Update Manager UI (list/details/verify/export/
  import/restore confirmation; status/preflight/install/rollback/recover) with
  admin-only routing and navigation.

### Automated Tested

- 305 backend tests / 1770 assertions.
- 7 backup/restore feature tests, 11 update lifecycle feature tests.
- Frontend production build.

### Live Tested

- Disposable MariaDB 10.11.20 on port 3313: backup, corruption rejection, full
  restore, outage, restart, integrated update/rollback lifecycle.
- Disposable NSIS 0.1.0 / 0.1.1 installers: install, upgrade, failed upgrade,
  installer rollback, uninstall, user-data preservation, desktop launch identity.
- Update security matrix incl. interrupted download and unreachable release source.

### Accepted limitations

- Rollback restores the database; user files are preserved and require an explicit
  files restore.
- Activation is a managed-layout pointer swap; in-place replacement of the live
  installed binaries is delegated to the desktop/runtime layer and the NSIS flow.
- Logical backups only (no point-in-time/binary-log recovery).
- Backup archives are verified, not encrypted at rest.
- User-level installer only; admin/elevated variant untested.
- Test installers are unsigned.

### Blocked

- **Production signing identity:** no production public key or code-signing
  certificate exists. Production trust is intentionally disabled; test keys were
  generated inside the acceptance directory and never committed.
- **Admin/elevated install acceptance:** elevation approval unavailable.

### Not Tested (carry-forward, outside this remediation)

- Full real Tauri Desktop E2E (OS-level WebView2, packaged desktop flow).
- Real job-website browser workflow.
- Chromium vendor-published SHA-256 provenance (no inventoried checksum).
- WebView2 exact minimum version (owner decision).

## Verdict

**PASS WITH ACCEPTED LIMITATIONS** for the Phase 6.14 remediation scope.

Phase 6.14's remediation objective (real rollback, live MariaDB backup/restore,
NSIS upgrade/rollback, production update security, integrated lifecycle) is
**implemented, automated tested, and live tested**.

Product-level production release readiness remains **NOT CLOSED** because production
signing, elevated install acceptance, and the Phase 6.12/6.13 carry-forward items are
still open.
