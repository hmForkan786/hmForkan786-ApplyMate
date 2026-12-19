# ApplyMate Priority 4 — Installer Security and Failure Analysis

**Research date:** 2026-12-05
**Source revision / Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only research. No installer build, execution, service change, registry change, process termination or database access.
**Evidence base:** source files listed in the architecture research report; official Tauri v2 Windows Installer guide accessed 2026-12-05.

---

## 1. Security threat and mitigation register

| ID | Threat / risk | Evidence | Current state | Required mitigation | Owner decision |
|---|---|---|---|---|---|
| T-01 | Unsigned installer triggers SmartScreen/Defender warnings; users bypass | No signing config or certificate in repo; Tauri docs reference signing separately | NOT VERIFIED | Sign final EXE/MSI with owner-controlled certificate; publish hashes | Certificate custody |
| T-02 | Payload poisoning: stale or foreign binaries installed | Two setup EXEs from 2026-11-27 predate current Rust source; `PAYLOADDIR` hardcoded in admin NSIS; no hash gate | PARTIAL | Build-time SBOM + SHA-256 manifest verified by installer before copy | None |
| T-03 | Secrets copied into payload | `backend/.env`, `worker/.env` exist locally with dev credentials; `File /r "${PAYLOADDIR}\*.*"` has no exclusions | PARTIAL | Clean staging with explicit exclusions; no `.env`, DPAPI, tokens, DB files, logs | None |
| T-04 | Admin elevation by default | `installer/ApplyMate.nsi:31 RequestExecutionLevel admin`; default `$PROGRAMFILES64` | PARTIAL | Prefer per-user install; require owner approval for per-machine | Per-user vs per-machine |
| T-05 | DB/port collision or unintended XAMPP reuse | `db_accounts.rs` rejects 3306/3307; `port_alloc.rs` stub returns empty listener list | PARTIAL | Fix allocation inspection; verify 3313 free before first-run | None |
| T-06 | Local service exposed beyond loopback | Helper binds loopback pipes; Laravel `-S 127.0.0.1`; worker host forced `127.0.0.1`; DB config host `127.0.0.1` | IMPLEMENTED | Keep loopback-only; no firewall rule needed | None |
| T-07 | Unauthorized pipe command / APP_KEY theft | `auth.rs` token + constant-time compare; `app_key_auth.rs` SID + PID/FILETIME/cmd-hash; challenge/replay cache; DPAPI CurrentUser | IMPLEMENTED (cold-start SID-only caveat) | Keep helper/shell same user and integrity level; never elevate only helper | None |
| T-08 | Process spoofing / PID reuse | `identity.rs` v3 full tuple; `inspect.rs` FILETIME + command hash; `verify_owner()` PEB read | IMPLEMENTED | Do not trust PID or name alone in installer/repair | None |
| T-09 | Helper killed or children orphaned | Job Object has no `KILL_ON_JOB_CLOSE`; quarantine retains unidentified children; no auto-start | IMPLEMENTED by design | Document that closing desktop does not stop services; require explicit Stop; no broad kill | Auto-start policy |
| T-10 | Downgrade / version mismatch | APPLYRM2 rejects APPLYRM1; identity schemas v2/v3; identity schema v3; MariaDB version string pinned; no installer version gate | PARTIAL | Enforce installer/app/helper/worker compatibility matrix and downgrade refusal | None |
| T-11 | Unsafe uninstall deletes user data | Current NSIS preserves `%APPDATA%\ApplyMate` but uses `RMDir /r "$INSTDIR"`; stale `.iss` deletes logs/cache | PARTIAL | Keep data outside install root; never recursive-delete user dirs; explicit confirmation for optional removal | None |
| T-12 | Backup/restore secrets on command line | `BackupService.php` uses `--defaults-extra-file` with 0600 and deletes it; restore confirmation `RESTORE`; zip-slip guards | IMPLEMENTED | Wire `mysqldump.exe`/`mysql.exe` paths so PATH dependence does not break | None |
| T-13 | Log leakage of tokens/secrets | `logging.rs::redact()` 64-hex + known keys; fixed error codes; generic 500 responses | IMPLEMENTED | Preserve redaction; never log request bodies | None |
| T-14 | WebView2 download at install time | Default Tauri mode `downloadBootstrapper` requires internet | NOT VERIFIED | Choose `offlineInstaller` (~127 MB) or `fixedVersion` (~180 MB) for offline installs | Offline requirement |
| T-15 | Corrupted installer file | No hash/signature verification in NSIS script | MISSING | Verify embedded payload hashes before copy; signed installer | None |
| T-16 | Untracked installer-critical source | `runtime-manager/`, `installer/`, `src-tauri/`, worker helpers untracked in Git | MISSING | Commit sources before release build; do not build from an unverified worktree | Owner Git approval |

**No CRITICAL current-code security defect found in the protected pipe/DPAPI design.** The critical installer risks are process/packaging gaps (T-02, T-03, T-15, T-16), not the runtime secret channel.

---

## 2. Failure-mode analysis

Each row: detection → user-visible message → recovery → data preservation → administrator intervention.

| # | Scenario | Detection | User-visible message | Recovery | Data preservation | Admin? |
|---|---|---|---|---|---|---|
| 1 | Insufficient disk space | Installer disk check (proposed) | "Not enough free disk space to install." | Abort before copy; free space and retry | No data touched | No |
| 2 | Unsupported Windows version | OS version check (proposed) | "This Windows version is not supported." | Abort | None | No |
| 3 | Missing runtime dependency | `runtime_preflight.rs` checks PHP/MariaDB/Python/SPA | "A required component is missing: <id>." | Abort first-run; install correct payload | Existing data untouched | No |
| 4 | Corrupted installer | SHA/signature check (proposed) | "Installer integrity check failed." | Re-download; do not run | None | No |
| 5 | Interrupted installation | NSIS temp state / marker absence | "Installation was incomplete. Rerun setup." | Reinstall over same install root | `%APPDATA%` preserved | No |
| 6 | DB initialization failure | `first_run_complete.rs` typed errors | "Database setup failed; see migration diagnostics." | Fix cause, rerun first-run; no auto-retry | Partial datadir preserved; no overwrite | Sometimes |
| 7 | Port collision | `port_alloc.rs` / `port.rs` (allocation stub caveat) | "Required local port is in use." | Free port or stop conflicting app | No data change | No |
| 8 | Backend startup failure | `laravel_probe.rs` `/up`, `/api/v1/health` | "Backend did not become healthy." | Check logs, repair payload, Start again | Preserved | No |
| 9 | Frontend startup failure | SPA manifest/asset check | "Application interface files are missing." | Reinstall app files only | User data preserved | No |
| 10 | Worker startup failure | `worker_probe.rs` `/health/ready` | "Browser worker is unavailable." | Start again; check DPAPI token | Preserved | No |
| 11 | Scheduler failure | `command_supervision.rs` bounded restarts | "Background scheduler stopped." | Helper restarts ≤2; then Start again | Preserved | No |
| 12 | Permission denied | NSIS execution level / file ACL check | "Cannot write to the chosen folder." | Choose per-user location or run as admin | Preserved | Per-machine only |
| 13 | Locked application files | File open failure during upgrade | "Close ApplyMate and retry." | Stop via helper, then retry | Preserved | No |
| 14 | Failed upgrade | File snapshot + DB backup (proposed) | "Upgrade failed; rollback available." | Restore snapshot and DB backup | Restored | Sometimes |
| 15 | Failed rollback | Backup verification failure | "Rollback failed; contact support with logs." | Manual restore from backup | Backups retained | Yes |
| 16 | Interrupted uninstall | NSIS uninstall log/state | "Uninstall incomplete; rerun." | Rerun uninstaller | User data preserved | No |
| 17 | Existing installation detected | Install marker/version file | "ApplyMate is already installed." | Choose upgrade path | Preserved | No |
| 18 | Multiple runtime instances | Singleton mutex `Local\ApplyMate.RuntimeManager.<id>` | "Another runtime instance is running." | Close other shell or use its instance | Preserved | No |
| 19 | Existing user data detected | `%APPDATA%\ApplyMate` classification (`classify_recovery_state`) | "Existing data found; it will be preserved." | Continue or abort | Explicitly preserved | No |
| 20 | Missing encryption key | `state.rs` / DPAPI record absence | "Protected setup data is missing; first-run required." | Re-run first-run with owner guidance | Never fabricate key | Yes |

---

## 3. Security review answers

- **Loopback-only:** verified in source for all service endpoints.
- **Least privilege:** per-user install recommended; current admin NSIS should be changed unless owner requires per-machine.
- **Downgrade protection:** protocol and identity schemas reject old clients, but installer-level version gating is not implemented.
- **Backup security:** DPAPI and manifest hashes are used; packaged `mysqldump` path is not wired.
- **Process termination safety:** helper verifies PID/path/FILETIME/command hash before any stop; no kill-on-close; no broad process kill in shell; installer must not add one.
- **Windows Defender/SmartScreen:** external facts require actual Windows testing; no claim made.

## 4. Limitations / unverified assumptions

No installer execution, code signing, registry change, service registration, DPAPI decryption, pipe handshake or process termination was performed. Existing installer EXEs were not run. WebView2 and Windows compatibility were not tested.

## 5. Recommended next steps

1. Add signed payload hash verification to installer staging.
2. Parameterize NSIS and remove admin-by-default.
3. Fix port allocation stub before release.
4. Add installer-level version/downgrade gate.
5. Validate WebView2 mode and code signing with owner-provided infrastructure.
