# Stage 3C-5X-P3-R7-R3 — Database Account Provisioning

**Date:** 2026-11-21
**Decision:** **FAIL** — stopped at the first provisioning failure as required.
**Scope:** Isolated MariaDB v2 on `127.0.0.1:3308` only. No other instance was contacted.

This report documents the executed stage. No secret value, password, or hash of protected credential contents is included.

---

## 1. Preflight results

| Check | Evidence | Result |
|---|---|---|
| Installed helper SHA-256 | `d81de97037886074e2f37bc7fdd883f418d69b3db7d046ecef4e1475adfc9174` | Exact match to expected |
| MariaDB process | PID 16532, `C:\ApplyMate-Integration-Test\install\runtime\mariadb-v2\bin\mysqld.exe`, start 2026-11-21 12:46:01 | Match |
| Command line | `--defaults-file=C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini` | Match |
| Version | FileVersion `10.11.20.0` | Match |
| Listener | `127.0.0.1:3308` owned by PID 16532 | Match |
| P2 isolation | PID 13428 still listening on port 3307 | Untouched |
| XAMPP isolation | Listener on port 3306 present but not contacted | Untouched |
| Wondershare | PID 13028 / port 8090 untouched | Match |
| v2 install ID | Present, distinct from P2 | Verified |
| Identity metadata | `mariadb-identity.json` present: install root `C:\ApplyMate-Integration-Test\install`, user-data root `C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state`, config `C:\ApplyMate-Integration-Test\config\mariadb-v2\my.ini`, port **3308**, shutdown account `applymate_shutdown`, expected identity `10.11.20-MariaDB` | Verified, port 3308 only |
| Protected records | `DbAdmin`, `AppDb`, `DbProbe`, `DbShutdown` all present | Verified without displaying contents |
| Existing database | `C:\ApplyMate-Integration-Test\data\mariadb-v2\applymate` present from the earlier partial attempt | Reused, not dropped |

All preflight checks passed, so provisioning was attempted.

---

## 2. Provisioning sequence and results

### Step 1 — Application and Probe accounts
Command:

```powershell
& 'C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.exe' provision-db-accounts `
  --state-dir 'C:\ApplyMate-Integration-Test\appdata\ApplyMate\mariadb-v2-state' `
  --admin-username root --username applymate_app --database applymate
```

Result:

```text
runtime-manager error: provision_database_operation_failed
EXIT=1
```

- The output contained no password, token, or other secret.
- The isolated MariaDB error log showed no new entries after the attempt.
- The existing `applymate` database directory remained; no drop/recreate/reset was performed.
- No grant evidence was printed, so account creation and privilege state could not be confirmed.

**First failing operation: `provision-db-accounts`.**

### Steps 2–4 — Not executed
- `verify-db-grants` was not run because Step 1 failed.
- `provision-db-shutdown-account` was not run.
- Final grant re-verification was not run.

Per the stage failure-handling rule, work stopped at the first failed operation. No broad grants, privilege escalation, password reset, account deletion, or DPAPI deletion was attempted.

---

## 3. Partial completion state

| Item | State |
|---|---|
| MariaDB v2 | Running, PID 16532, port 3308 |
| Database | Existing `applymate` database reused; untouched beyond `CREATE DATABASE IF NOT EXISTS` |
| Accounts | Not verifiable from available secret-free output; no grant evidence produced |
| Identity metadata | Unchanged, port 3308 |
| Protected credentials | All four records still present and unchanged |
| P2 instance | PID 13428 / port 3307 untouched |
| XAMPP / Wondershare | Untouched |
| Laravel / Worker / services | Not started |
| Queue jobs | Not accessed |
| `.env` / Laravel config / APP_KEY | Not modified |
| Git | Staged 0, modified 21, untracked 39,118 at stage execution; HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` |

---

## 4. Blocker and diagnosis limit

The corrected helper contains the approved identifier formatter, but `provision-db-accounts` still returns the single combined token `provision_database_operation_failed`. The current implementation maps both SQL execution failure and grant-verification failure to this one token, and the MariaDB error log contains no new diagnostic entry.

Therefore the exact sub-cause cannot be determined from the installed binary without an approved diagnostic or source change. No unsafe fallback, port switch, or credential reset was attempted.

### Recommended next authorized work
1. Add distinct, secret-free error tokens for SQL execution failure versus grant-verification failure (source change, approval-gated).
2. Rebuild and reinstall the helper (approval-gated).
3. Re-run `provision-db-accounts` and, if it succeeds, `verify-db-grants` and `provision-db-shutdown-account`.
4. Preserve the existing database, identity, and protected credentials.

---

## 5. Security confirmation

- Only `127.0.0.1:3308` was targeted. Ports 3306 and 3307 were never contacted.
- No password was requested, displayed, logged, placed in argv/environment/files, or included in this report.
- No DPAPI record contents were read or exported.
- No process was started, stopped, restarted, or terminated.
- No file was deleted or cleaned; no dependency, Windows setting, or Git state was changed.
- No application service, queue job, `.env`, Laravel configuration, or APP_KEY was touched.

---

## 6. Decision

**FAIL.** Preflight passed, but account provisioning failed at the first operation. No account or privilege result is claimed. MariaDB v2 remains running with its database, identity metadata, and protected credentials preserved.
