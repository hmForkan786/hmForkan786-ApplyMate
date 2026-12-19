# Phase 6.14 Remediation — Stage 5: Final Integrated Lifecycle Acceptance

Date: 2026-11-27
Environment: disposable MariaDB 10.11.20 on `127.0.0.1:3313`
Acceptance root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-MariaDB-20261127-01\integrated-runs\run-02`
Evidence: `evidence/integrated-lifecycle-run-02.json`
Duration: 9.27 s

This stage exercises the real update engine, the real Ed25519 test trust path, the
real MariaDB backup engine, and the real restore path together on the live synthetic
dataset (3,000 jobs, 100 applications, 1 user, 1 resume, 32 tables, 86 indexes,
27 foreign keys).

## Executed sequence — 42/42 checks PASS

| Phase | Action | Result |
| --- | --- | --- |
| 1 | Verify MariaDB 10.11, synthetic dataset, synthetic CV | PASS |
| 2 | Create verified pre-update backup | PASS |
| 3 | Build and sign 1.1.0 package (test Ed25519 key) | PASS |
| 4 | `checkForUpdates` on signed local manifest | `update_available` 1.1.0, state persisted |
| 5 | Preflight | PASS, including rollback baseline check |
| 6 | Install 1.1.0 | `completed`; current 1.1.0, previous 1.0.0; baseline preserved |
| 7 | Recovery point | Created and independently verified |
| 8 | Data after install | Exactly equal to pre-update snapshot |
| 9 | Simulate destructive migration | 25 applications deleted, job title corrupted, CV corrupted; a new post-update CV file created |
| 10 | Rollback with schema change | `rolled_back`; `database_restored=true`; current 1.0.0; state `ROLLED_BACK` |
| 11 | Data after rollback | Rows, id sums, title CRC, indexes, FKs, tables all identical to pre-update |
| 12 | Post-update user file | Preserved (rollback does not revert user files by design) |
| 13 | Explicit files restore from verified backup | CV restored byte-for-byte |
| 14 | Interrupted update (`INSTALLING`) | `recoverInterrupted()` → `RECOVERY_REQUIRED`, prior state recorded |
| 15 | Availability during recovery | Application boots; data intact |
| 16 | Continue updating after recovery | Install 1.1.0 again → `COMPLETED`; recovery cleared |
| 17 | Final rollback without schema change | `rolled_back`; `database_restored=false`; version 1.0.0 |
| 18 | Final integrity | Data intact; journal complete; `migrate:status` exit 0; fresh backup verifies |

## Journal observed

```
CHECKING, UPDATE_AVAILABLE, BACKING_UP, PREPARING, INSTALLING,
VERIFYING_INSTALLATION, COMPLETED, FAILED, ROLLING_BACK, ROLLED_BACK,
INSTALLING, RECOVERY_REQUIRED, CHECKING, UPDATE_AVAILABLE, BACKING_UP,
PREPARING, INSTALLING, VERIFYING_INSTALLATION, COMPLETED,
ROLLING_BACK, ROLLED_BACK
```

## Harness correction during acceptance

The first integrated run recorded two failed assertions:

1. it expected a database-only rollback to revert a corrupted user file;
2. it read the journal using the wrong key name (`to_state` instead of `state`).

Both were acceptance-harness defects, not product defects. Run 02 corrected the
expectation to the documented design (rollback restores the database; file recovery
is an explicit `files` restore) and reads the real journal field. The first run's
evidence file is retained unmodified as an artifact.

## Accepted limitations

- The managed install is a versioned layout with pointer-based activation, not an
  in-place replacement of the live installed binaries (see Stage 1/Stage 3).
- User files are preserved on rollback; reverting them requires an explicit files
  restore and reintroduces the normal restore risk to newer user work.
- No production trust key; the recovery point is unencrypted local data.
- Single-node, single-database instance; no multi-tenant or concurrent-update load.

## Verdict

**PASS** for Stage 5 (Implemented / Automated Tested / Live Tested) with the
limitations above.
