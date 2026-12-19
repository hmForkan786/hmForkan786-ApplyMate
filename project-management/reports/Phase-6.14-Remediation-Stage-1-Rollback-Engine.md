# Phase 6.14 Remediation — Stage 1: Real Rollback Engine

Date: 2026-11-27
Root: `C:\xampp\htdocs\Laravel\ApplyMate`
Scope: real, versioned update activation and rollback for the ApplyMate managed runtime.

## Objective

Replace the previous state-only "rollback" with a verifiable update engine that can
stage a package, activate a new version, preserve a rollback baseline, create a
verified pre-update database recovery point, refuse unsafe downgrades, restore the
database when required, and survive interrupted updates.

## Implementation

| Component | File | Behaviour |
| --- | --- | --- |
| Update engine | `backend/app/Services/UpdateService.php` | Manifest validation, preflight, download, staged extraction, activation pointers, migration policy, verification, rollback, interrupted recovery, status, JSONL journal |
| Trust verification | `backend/app/Services/UpdateTrustService.php` | Real Ed25519 detached signature over a canonical manifest payload (sorted keys, excluded signature fields, unescaped slashes/unicode) |
| Policy | `backend/config/updates.php` | Install/staging/recovery roots, minimum free bytes, migration policy, recovery-point requirement, release source, signature trust path/key id |
| Version marker | `backend/config/app.php` | `app.version` from `APP_VERSION` |
| State model | `backend/app/Models/UpdateState.php`, `2026_11_28_100001_create_update_states_table.php` | Ordered state history (`orderByDesc('id')`), transient-state detection |
| API | `backend/app/Http/Controllers/Api/V1/UpdateController.php` | status / preflight / install / rollback / recover, admin gated, `ROLLBACK` confirmation token |
| Routes | `backend/routes/api.php` | `v1/updates/*` behind `auth:sanctum` + admin middleware |

## Managed layout

```
<install_root>/
  versions/<version>/...          # immutable per-version application trees
  state/current.json              # active version pointer (atomic write)
  state/previous.json             # rollback target pointer
  state/journal.jsonl             # append-only transition journal
```

Activation is a pointer swap after staged extraction and verification, so a failed
extraction never replaces a working version. The rollback target is preserved on
disk and verified before activation.

## Rollback semantics

1. Target version is read from the `previous` pointer, then checked for path safety
   and presence.
2. If the recorded schema signature changed (`schema_before` != `schema_after`), a
   verified pre-update recovery point is mandatory. Missing or unverifiable recovery
   data produces `RECOVERY_REQUIRED` instead of a destructive downgrade.
3. Database restore uses `RestoreService::restore(..., 'database', true)` and reports
   `database_restored`.
4. Version activation is verified before the state becomes `ROLLED_BACK`.
5. Any failure inside rollback leaves the state `RECOVERY_REQUIRED` and preserves
   artifacts for manual recovery.
6. Transient states (`CHECKING`, `BACKING_UP`, `PREPARING`, `INSTALLING`,
   `VERIFYING_INSTALLATION`, `ROLLING_BACK`) are detected by `recoverInterrupted()`
   and converted to `RECOVERY_REQUIRED` with the interrupted state recorded.

Rollback intentionally restores the **database only**. User files created after the
update are preserved; file-level reversion is a separate explicit restore.

## Automated evidence

`backend/tests/Feature/UpdateManager/UpdateLifecycleTest.php` — 11 tests:

- valid signed package accepted (real Ed25519 over canonical payload)
- invalid signature rejected
- required trust without key material rejected (`trust_not_configured`)
- checksum / platform / size mismatches rejected
- plain-HTTP release source rejected
- install activates the new version, preserves baseline, creates a verified recovery point
- preflight blocks a declared migration when policy disallows migrations
- rollback without a recovery point on schema change returns `RECOVERY_REQUIRED`
- rollback restores a verified database recovery point and the deleted row
- interrupted `INSTALLING` state becomes `RECOVERY_REQUIRED`
- API status/rollback enforce admin role and `ROLLBACK` confirmation

Latest full backend suite: **305 tests / 1770 assertions PASS** (includes these 11).

## Live evidence

`%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-MariaDB-20261127-01\evidence\integrated-lifecycle-run-02.json`

- 42/42 checks PASS on live MariaDB 10.11.20 (port 3313)
- install 1.0.0 → 1.1.0 completed; baseline retained; recovery point verified
- simulated destructive migration → rollback restored the database exactly
  (rows, CRC, index count, FK count, table count all equal)
- interrupted update detected, state `RECOVERY_REQUIRED`, application still boots
- new install clears recovery state and completes
- final rollback to 1.0.0 without schema change does not touch the database
- journal contains the full lifecycle including `ROLLING_BACK` and `ROLLED_BACK`

## Accepted limitations

- Activation is a managed-layout pointer swap. Replacing the live installed
  `%LOCALAPPDATA%\ApplyMate` binaries in place is not performed by the web service;
  the desktop/runtime layer must honour `state/current.json`. Disposable NSIS
  installer upgrade/rollback is validated separately in Stage 3.
- Rollback reverts the database, not user files. File recovery requires an explicit
  `files` restore from a verified backup (tested in Stage 5).
- No production signing key is configured. Trust verification is real, but production
  trust remains disabled until the owner provisions a public key.
- Schema comparison is structural (table/column/index signature), not a full
  migration-history proof.

## Verdict

**PASS** for Stage 1 (Implemented / Automated Tested / Live Tested) with the
limitations above.
