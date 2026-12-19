# ApplyMate Priority 5.1 — Production Readiness & Acceptance Report

**Date:** 2026-12-06
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (before and after)
**Final verdict:** `COMPLETE`

---

## 1. Executive verdict

All engineering, security, live MariaDB backup/restore, cross-component rollback, isolated update/signature and isolated rollback acceptance criteria passed in the owner-authorized disposable environment. Remaining work is limited to external production release inputs (production signing key custody and HTTPS update hosting URL/keys), which are owner-supplied and do not indicate an internal engineering blocker. Priority 5 therefore receives final acceptance.

## 2. Priority 5.1 fixes / hardening applied

| Fix | Reason | File |
|---|---|---|
| Chunked AES-256-GCM v2 envelope (bounded 64 KiB–1 MiB chunks, unique nonce per chunk, per-chunk GCM tag/AAD) | v1 whole-file encryption read the entire archive into memory; large backups could exceed PHP memory | `backend/app/Services/Backup/BackupEncryptionService.php`, `backend/config/backup.php` |
| v1 backward-compatible decryption | Preserve existing encrypted backups | same |
| Restore client binary discovery via `BackupPolicyService::findBinary('client')` with configured `mysql_path` precedence | Restore previously relied on `mysql_path` only, which is absent in packaged runtime | `backend/app/Services/RestoreService.php` |
| Restore file-write failure detection | `File::copy()` return value was ignored; a blocked target could be reported as successful | same |
| Runtime activity Windows rename race hardening (bounded retry + verified copy fallback) | Full-suite flaky `runtime_activity_replace_failed` on Windows | `backend/app/Support/RuntimeActivity.php` |
| Release-pipeline config keys (`manifest_url`, `channel`, `trusted_public_keys`) | Allow owner to supply production hosting/trust without code changes | `backend/config/updates.php` |
| P5.1 acceptance tests | Live MariaDB, cross-component rollback, Ed25519 update/rollback qualification | two new test files |

## 3. Modified and created files

**Created:** `backend/tests/Feature/BackupRestore/P51MariaDbAcceptanceTest.php`; `backend/tests/Feature/UpdateManager/P51UpdateAcceptanceTest.php`; this report.

**Modified:** `backend/app/Services/Backup/BackupEncryptionService.php`; `backend/config/backup.php`; `backend/app/Services/RestoreService.php`; `backend/app/Support/RuntimeActivity.php`; `backend/config/updates.php`; `backend/tests/Feature/BackupRestore/P5BackupRestoreTest.php`.

No application source outside these narrowly scoped files was changed. No existing report, installer artifact or historical evidence was overwritten.

## 4. Live MariaDB backup & restore acceptance

**Environment:** owner-authorized `%LOCALAPPDATA%\ApplyMate-Acceptance\P5-1-Isolated\`; MariaDB 10.4.32 portable binaries copied from POC inside the project; newly created `data/` datadir; port **3317** (within 3310–3399, explicitly not 3306).

**PID lifecycle:** first spawned PID **13476** (start 12/6/2026 12:18:39 PM), verified executable path and command line inside the isolated root, stopped after Stage 1–3 work; second spawned PID **17280** (start 12/6/2026 12:36:33 PM) for cross-component rollback rerun, verified and stopped. After stop: process absent, port 3317 free. Ports 3306 and 8000 had pre-existing listeners throughout and were never connected to or modified.

**Results (4 tests, 23 assertions PASS):**
- Real `mysqldump.exe` database backup, manifest database driver `mysql`, file backup of CV/settings.
- Full restore recreated deleted database user and restored mutated user files, with mandatory safety backup.
- Corrupted/path-traversal archive rejected with no database or file mutation.
- Encrypted backup rejected wrong password and accepted correct password with a real SQL dump.

## 5. Failure and cross-component rollback verification

- Corrupted archive: verified no mutation of database or user files.
- Simulated file-write failure after database restore: detected as `Restore file write failed`, no false success.
- Recovery point created before the failing operation restored **both** the database state and user files to the exact pre-restore state (verified row absence and both file contents).
- Insufficient disk and capacity failures were covered by isolated P5 tests; no pruning occurred outside authorized test directories.

## 6. Update and rollback qualification

**Environment:** same isolated root, generated Ed25519 keypair (public key file inside isolated root; secret key held only in test memory), local update package fixture, `LocalFixtureUpdateProvider`, no production URL.

**Results (3 tests, 14+ assertions PASS):**
- Signed manifest discovered via provider; package downloaded, SHA-256/size verified, signed with trusted test key, installed to staged version, recovery path retained.
- User data (`cv.txt`) preserved unchanged across install and rollback.
- Simulated post-update health failure followed by controlled rollback restored previous version `1.0.0`; update journal/state retained.
- Unsigned, tampered checksum, untrusted signer/key id, and downgrade manifests rejected.
- HTTPS-only remote provider descriptor and producer config keys verified; no production signing key or URL invented.

## 7. Full automated suite and build

- Backend: **456 tests, 2607 assertions, 2 skipped — OK** (skips are pre-existing approval-gated cases).
- P5 focused: 12 backup/restore tests, 6 update-provider tests, 4 live MariaDB tests, 3 isolated update tests.
- PHP lint: PASS on all modified/created files.
- Frontend `npm run build`: PASS (6.23 s); UI secret scan: 0 hits.
- No secret values, private keys, database passwords or test credentials appeared in built assets or UI source.

## 8. Git status before and after

| Point | HEAD | Dirty entries | Staged |
|---|---|---:|---:|
| Before Priority 5.1 | `a5c885ba…` | 255 | 0 |
| After Priority 5.1 | `a5c885ba…` | 255 | 0 |

No stage, commit, push, reset, clean, stash or history rewrite.

## 9. Protected resource confirmation

XAMPP Apache/MySQL untouched; port 3306 and 8000 never connected or modified; protected runtime IDs `37c32b63fcab9f08`, `7a7879e878ad1934`, `f1a264d1ab7a2293` untouched; `%LOCALAPPDATA%\ApplyMate-Acceptance\R16-Isolated\`, `%APPDATA%\ApplyMate` and `C:\Program Files\ApplyMate` never used as targets; no R11/R8 interaction; no unrelated process termination; no `.env` or global configuration change; no download or package install.

## 10. Remaining external release dependencies and owner checklist

1. **D-11:** supply production signing certificate/key custody and timestamping policy; no key was generated or accessed.
2. Supply production HTTPS update manifest URL (`APPLYMATE_UPDATE_MANIFEST_URL`) and release channel.
3. Supply owner trusted public keys (`APPLYMATE_UPDATE_TRUSTED_PUBLIC_KEYS`) with matching `key_id`.
4. Provision qualified MariaDB client binaries in the packaged runtime for field backups.
5. Approve production publication (no upload performed).

Until items 1–3 are supplied, updates are correctly treated as development/unsigned per D-11. These are release-pipeline inputs, not internal engineering blockers.

**Final verdict:** `COMPLETE` — Priority 5 acceptance is achieved; only external owner-provided release secrets/hosting remain.
