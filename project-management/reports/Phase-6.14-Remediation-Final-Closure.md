# Phase 6.14 Remediation — Final Closure

Date: 2026-11-27
Verdict: **PASS WITH ACCEPTED LIMITATIONS**
Phase 6.14 remediation scope: **can be formally closed**
Product-level production release: **not closed**

## Closure statement

Phase 6.14 originally could not be closed because "Rollback: not fully implemented
or tested" and "Installer upgrade/rollback: not tested." Both gaps now have executed
evidence, and the remaining Phase 6.14 remediation scope (live MariaDB backup/restore,
production update security, integrated lifecycle) is implemented, automated tested,
and live tested.

Therefore:

- **Phase 6.14 remediation can be formally closed as PASS WITH ACCEPTED LIMITATIONS.**
- **Phase 6.14 as a production-signed release cannot be declared fully closed** until
  the owner provisions a production trust identity and the open carry-forward items
  are decided.

No production signing identity, production trust, or elevated-install capability is
claimed anywhere in this closure.

## Evidence index

| Report | Content |
| --- | --- |
| `Phase-6.14-Remediation-Baseline.md` | Stage 0 baseline and defect inventory |
| `Phase-6.14-Remediation-Stage-1-Rollback-Engine.md` | Managed layout, activation, schema-gated rollback, recovery |
| `Phase-6.14-Remediation-Stage-2-MariaDB-Backup-Restore.md` | Live MariaDB 10.11 backup/restore, corruption, outage, restart |
| `Phase-6.14-Remediation-Stage-3-NSIS-Upgrade-Rollback.md` | Disposable install/upgrade/failed-upgrade/rollback/uninstall |
| `Phase-6.14-Remediation-Stage-4-Update-Security.md` | Ed25519 trust, transport, integrity, interrupted download |
| `Phase-6.14-Remediation-Stage-5-Final-Lifecycle-Acceptance.md` | Full integrated update + rollback lifecycle |
| `Phase-6.14-Remediation-Final-Reacceptance.md` | Consolidated status and verdict |
| `Phase-6.14-Remediation-Final-Closure.md` | This closure |

Live artifacts (preserved, not deleted):

```
%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-MariaDB-20261127-01\
  evidence\mariadb-backup-restore.json
  evidence\mariadb-unavailable.json
  evidence\mariadb-after-restart.json
  evidence\integrated-lifecycle-run-02.json
%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-NSIS-20261127-01\
  ApplyMate-0.1.0-Setup.exe
  ApplyMate-0.1.1-Setup.exe
  ApplyMate-AbortUpgrade.exe
  evidence\nsis-upgrade-rollback.json
%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-UpdateSecurity-20261127-01\
  evidence\update-security.json
```

## Final results

| Area | Result |
| --- | --- |
| Backend tests | 305 tests / 1770 assertions PASS |
| Frontend build | PASS |
| Live MariaDB backup/restore | 27/27 |
| Live DB outage | 3/3 |
| Live DB restart | 4/4 |
| Live NSIS lifecycle | 65/65 |
| Live update security | 19/19 |
| Live integrated lifecycle | 42/42 |
| **Live checks total** | **160/160 PASS** |

## Remaining owner actions before production release

1. Provision the production Ed25519 public key (and keep the private key offline);
   set `UPDATES_PUBLIC_KEY_PATH` / key id; flip `UPDATES_SIGNATURE_REQUIRED=true`.
2. Provide code signing for the NSIS installers and decide the elevated (admin)
   install model; execute elevated install acceptance on a disposable machine.
3. Decide the exact WebView2 minimum version.
4. Resolve Chromium vendor-published SHA-256 provenance (currently blocked: no
   inventoried checksum, CDN `.sha256` returned 400).
5. Complete the carry-forward real Tauri Desktop E2E and job-site browser workflow.

Until items 1–2 are completed, update security is verified but **production trust and
signed-install acceptance remain open**.

## Boundaries observed

- Fixed root `C:\xampp\htdocs\Laravel\ApplyMate`; no move/rename/recreate.
- No architecture replacement; Laravel/Vue/Tauri/MariaDB/Python/NSIS preserved.
- Protected paths and port 3306 untouched: `C:\ApplyMate-Integration-Test\R16-Isolated\`,
  R11/R8, `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate`, production databases.
- Live tests used fresh unique directories under `%LOCALAPPDATA%\ApplyMate-Acceptance\`
  and only the approved unused port 3313.
- No `git reset`/`clean`/`checkout`, no history rewrite, no existing report overwritten.
- Existing uncommitted user work was preserved; changes remain uncommitted.
