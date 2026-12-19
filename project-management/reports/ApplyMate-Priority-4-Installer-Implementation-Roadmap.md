# ApplyMate Priority 4 — Installer Implementation Roadmap

**Research date:** 2026-12-05
**Source revision / Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only research; nothing implemented, built, downloaded or installed.
**Scope:** Distribution-size estimate, update/versioning architecture, phased roadmap.

---

## 1. Distribution-size estimate (measured where possible)

| Component | Evidence | Measured / estimated size | Status |
|---|---|---|---|
| Laravel backend source + current vendor | `Get-ChildItem backend -Recurse` | 61 MB / 9,800 files (includes dev packages) | MEASURED |
| Production-only backend vendor | not built in this task | ESTIMATE ~30–45 MB after `--no-dev --optimize-autoloader` | ESTIMATE |
| Built SPA (`backend/public/build`) | 44 files | 570,626 B (0.54 MiB) | MEASURED |
| Tauri shell binary | `src-tauri/target/release/appmate-shell.exe` | 8,968,192 B (8.6 MB) | MEASURED |
| Runtime Manager binary (current-ish) | `runtime-manager/target/release/appmate-runtime-manager.exe` | 4,300,800 B (4.3 MB), 2026-12-02, older than source | MEASURED / STALE |
| PHP runtime | no `runtime/php`; only POC snapshots | ESTIMATE ~100–200 MB with 16 extensions | NOT VERIFIED |
| MariaDB runtime | POC full tree ~3,398 MiB incl. data/backups; `mysqld.exe` 16.6 MB | ESTIMATE ~250–400 MB for clean binaries | PARTIAL / EXTERNAL |
| Python 3.12.10 embeddable + pinned packages | local dev venv 153 MiB (3.14.7, drifted) | ESTIMATE ~60–120 MB | PARTIAL |
| Chromium r1134 + ffmpeg | `%LOCALAPPDATA%\ms-playwright\chromium-1134` 344.5 MiB (+ ffmpeg) | ESTIMATE ~350–450 MB bundled | MEASURED cache / EXTERNAL payload |
| WebView2 | Tauri official doc | 0 MB default; +~1.8 MB bootstrapper; +~127 MB offline; +~180 MB fixed | OFFICIAL FACT |
| Existing setup EXE (historical) | `installer/ApplyMate-0.1.0-Setup.exe` | 206,111,016 B (~196.6 MiB) | MEASURED / STALE |
| Installer directory total | 5 files | 412,265,766 B (393.17 MiB) | MEASURED |
| Source `src-tauri/target` (build cache) | 9,814 files | 8,937 MB | MEASURED — exclude from payload |
| Source `runtime-manager/target` | 16,907 files | 5,997 MB | MEASURED — exclude from payload |

### Derived estimates (clearly labeled)

- **Minimum installed footprint (online WebView2, external Chromium cached):** roughly 0.5–1.0 GB.
- **Typical offline installed footprint:** roughly 1.0–1.5 GB (adds bundled Chromium ~350–450 MB and WebView2 ~127 MB if offline mode).
- **Offline distribution EXE:** roughly 250–600 MB depending on compression and whether Chromium is embedded; historical artifact is 196.6 MB but is stale and may omit current source features.
- **Temporary staging space:** plan 2–3× installer size (reports reference ~900 MB staging trees); keep at least 3–5 GB free during build.
- **Upgrade space:** plan one full copy of install tree plus DB backup; 1–2 GB headroom recommended.

No build was attempted to refine these numbers.

---

## 2. Update and versioning architecture (PROPOSED)

Current version evidence: Tauri `version=0.1.0`; NSIS `APPVERSION=0.1.0`; helper crate `0.1.0`; worker `WORKER_VERSION=1.1.0`; MariaDB expected `10.11.20-MariaDB`; protocol `APPLYRM2`; identity schema v3; runtime state schema v2; provisioning marker schema v1.

### Compatibility matrix (proposed)

| Component | Must match | Enforcement |
|---|---|---|
| Desktop shell ↔ helper | APPLYRM2 protocol, install.id, control token | helper rejects APPLYRM1; shell verifies helper identity |
| Helper ↔ PHP clients | identity schema v3, APP_KEY slot(s) | `app_key_auth.rs` SID + full process identity |
| Helper ↔ MariaDB | exact `10.11.20-MariaDB` and pinned initializer hash | `mariadb_bootstrap.rs`, `mariadb_init.rs` |
| Helper ↔ worker | `requirements.txt` pins + browser revision r1134 | `python_config.rs` preflight |
| Laravel ↔ SPA | `backend/public/build/manifest.json` entries | `laravel_probe.rs` asset checks |
| Installer ↔ all | application version + payload hash manifest | NOT IMPLEMENTED — required |

### Update manifest (proposed, not implemented)

Fields: `application_version`, `installer_version`, `helper_version`, `backend_version`, `worker_version`, `database_schema_version`, `runtime_versions` (PHP/MariaDB/Python/Chromium), `payload_manifest` (path + SHA-256), `signature`, `minimum_supported_version`, `migration_required`, `rollback_package`.

### Update flow (proposed)

```mermaid
flowchart TD
  A[Signed update manifest] --> B[Verify signature + version >= installed]
  B --> C[Drain + Stop via helper]
  C --> D[Backup DB + user data]
  D --> E[Atomic file replacement]
  E --> F[Migrations only if explicitly authorized]
  F --> G[Start + health]
  G --> H{Success?}
  H -- yes --> I[Commit version marker]
  H -- no --> J[Restore snapshot + DB backup]
```

- Current backend update endpoints (`frontend/src/services/updates.ts`, `backend/app/Http/Controllers/Api/V1/UpdateController.php`) provide status/check/verify/preflight/download/install/rollback/recover, but `config/updates.php` defaults `APPLYMATE_UPDATE_ALLOW_MIGRATIONS=false`. No Tauri updater is configured.
- Signed updates and key custody are unresolved owner decisions (architecture doc records blocker NEW-1).

---

## 3. Phased implementation roadmap (proposed)

### Gate 0 — Owner decisions (before any work)
- Per-user vs per-machine installation.
- Offline WebView2 mode (`offlineInstaller` vs `fixedVersion` vs download bootstrapper).
- Code-signing certificate custody and update signing keys.
- Auto-start policy (keep explicit start vs supervised host).
- Repair scope and authority.
- Version/update policy and channel.

### Phase 1 — P0 source integrity (estimated 1–2 weeks)
1. Bring `runtime-manager/`, `installer/`, `src-tauri/`, worker helpers under version control (G-01).
2. Parameterize `ApplyMate.nsi` with overridable `PAYLOADDIR`/`INSTALLDIR`/`OUTFILE` and a hash manifest (G-02).
3. Create clean staging payload with explicit exclusions and validated layout (G-03, G-04, G-20).
4. Rebuild all binaries from current source; verify hashes (G-11, G-12).

Exit: an installer can be rebuilt reproducibly from a clean checkout and its payload hash verified.

### Phase 2 — P1 installation correctness (estimated 2–3 weeks)
1. NSIS hooks: pre-install compatibility/disk/dependency checks; post-install launch of first-run handoff; pre-uninstall drain; post-uninstall verification (G-07).
2. Fix production port allocation to use real listener inspection (G-08).
3. Add WebView2 mode and code signing (G-14, G-15).
4. Define production APP_ENV/config packaging and config-cache exclusion (G-22, G-23).
5. Define repair diagnostic entry point (G-09) and version/downgrade gate (G-24).

Exit: fresh install reaches healthy state; uninstall preserves user data; upgrade test passes on an isolated machine.

### Phase 3 — P2 operations (estimated 2–3 weeks)
1. Wire `mysqldump.exe`/`mysql.exe` paths for backup/restore (G-17).
2. Decide and implement update/signing architecture (G-18).
3. Clean stale frontend/installer duplicates (G-05, G-21).
4. Formalize data preservation and optional destructive-removal confirmation (G-19).

### Phase 4 — P3 polish
Remove stale Tauri UI fallback and docs contradictions (G-25); consider MSI/WiX only if enterprise deployment is required.

---

## 4. Limitations / unverified assumptions

- No build, installer compile, DB, port, package installation or protected-runtime interaction occurred.
- Size estimates for externally staged runtime binaries are not byte-verified.
- Effort estimates are rough planning figures, not measured delivery commitments.
- Git state: HEAD `a5c885ba…`, 249 dirty files, 0 staged; no Git operation performed.

## 5. Recommended next steps

Resolve Gate 0 owner decisions, then execute Phase 1. Do not start installer scripting before P0 gaps are closed.
