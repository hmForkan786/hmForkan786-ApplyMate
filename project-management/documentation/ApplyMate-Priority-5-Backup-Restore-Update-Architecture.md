# ApplyMate Priority 5 — Backup, Restore & Update Architecture

**Status:** implemented; production update hosting/signing externally blocked.

## Backup

- Authoritative user data: `storage/app/private` (CVs), `storage/app/public`, `storage/app/settings.json`, MariaDB dump, plus application metadata.
- Excluded from normal backups: runtime binaries, application install files, caches, logs, `.env`, secrets, POC trees, historical installers.
- Central service: `App\Services\BackupService` (extended, not replaced).
- Policy: `config/backup.php` and `App\Services\Backup\BackupPolicyService`.
- Binary discovery: `mariadb-dump.exe`/`mysqldump.exe` from configured install root, extra dirs and APPDATA candidate; no global PATH assumption.
- Engine: unique temporary work dir, per-file SHA-256, aggregate SHA-256, versioned manifest, atomic completion (`verified` status only after verification).
- Scheduling: opt-in `applymate:backup:run` via Laravel scheduler (`backups:daily`), no daemon.
- Retention: default preserves all backups; pruning requires config opt-in plus `PRUNE` confirmation.

## Backup manifest (schema 2, format 1.0)

Includes backup ID, format/schema versions, application version, timestamp, database metadata (driver/schema/component status), file inventory with size and SHA-256, component status, completeness, compatibility bounds, restore prerequisites, encryption descriptor and aggregate hash. Manifest is verified before restore; unsafe paths, hash mismatches, corrupt archives and unsupported versions are rejected.

## Encryption

`App\Services\Backup\BackupEncryptionService` is the sole archive encryption handler: Argon2id key derivation + AES-256-GCM authenticated encryption via OpenSSL. Password is never stored. Encrypted backups end in `.applymatebak`; verification and restore require the password. **Recovery warning:** losing the password makes the backup unrecoverable. No DPAPI portability claim is made.

## Restore

`App\Services\RestoreService` provides:
- read-only `preview()` with compatibility verdict and replacement list;
- explicit `RESTORE` confirmation;
- mandatory pre-restore recovery point for database restores;
- safe extraction with Zip Slip/path-traversal rejection;
- encrypted archive support;
- post-restore JSON reports in `storage/app/restore-reports`.
Newer backups, unsupported schemas, incomplete manifests and missing required components are rejected. Failed restores preserve the recovery point and do not report success.

## Update

- Existing `UpdateService` (version pointers, staged activation, rollback, journal) reused.
- `App\Contracts\UpdateSourceProvider` with `LocalFixtureUpdateProvider` and HTTPS-only `RemoteUpdateProvider`, selected by `config('updates.provider')`. No production endpoint is invented.
- Manifest validation, SHA-256, size limits, safe archive extraction, anti-downgrade and Ed25519 signature verification (`UpdateTrustService`) retained.
- Production trust/signing remains blocked by owner decision D-11.

## UI

`frontend/src/pages/BackupRestore.vue` and `services/backup.ts` are wired to real endpoints: list, status, create (with encryption), verify, preview, restore (with password), prune (confirmed), import and export. `Updates.vue` and `services/updates.ts` remain connected to the real update endpoints.

## Runtime Manager

Backup/restore/update continue to use the existing protected DB-config pipe via `RuntimeDatabaseConfigServiceProvider`; no arbitrary shell endpoint or new process-control surface was added. No protected runtime was contacted.

## Known limitations

Production update hosting/signing (D-11) and MariaDB client binaries for packaged MySQL/MariaDB backup require owner provisioning; SQLite and local fixture paths are fully tested in isolated directories.
