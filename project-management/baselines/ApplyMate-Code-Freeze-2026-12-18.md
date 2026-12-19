# ApplyMate Code Freeze — 2026-12-18

**Status:** FROZEN (source snapshot) — no git commit, tag, or push
**Owner decisions (2026-12-18):**
- Next update target: **Windows desktop**
- Freeze method: **source-only ZIP + state record**
- Next version scope: **1.0.1 — all working-tree work, including the Excel/CSV import fixes**

This record documents the state of `C:\xampp\htdocs\Laravel\ApplyMate` at freeze time.
No tracked file, installed application file, or running service was changed to create the freeze.

---

## 1. Freeze artifacts

Location: `C:\xampp\htdocs\Laravel\ApplyMate-freeze\2026-12-18\`

| Artifact | Size | SHA-256 |
|---|---|---|
| `ApplyMate-source-0.1.0-baseline-2026-12-18.zip` | 10,707,086 bytes (10.2 MB) | `20b544bdb496ca1aa9a9b3519ff81370f1d25841814ba1cff5d3df6aaad22090` |
| `working-tree.patch` | 412.4 KB | `f79f609d6461c596cb50ff2d7d6105aaef8c6797ff98ee89d38dfabbc3cdd7dc` |
| `git-status.txt` | 6.8 KB | `4163dcb26bf0faafdd69e551a36309b94eae93f6a2b41f9f9b50ba1f74ca15d3` |
| `git-head.txt` | 41 bytes | `98609748163b164e84f11e9dff70a63b57fd0f20583844c18ba5e32a1e853fb2` |
| `git-branch.txt` | 5 bytes | `73b2e4099cfef2c1686ed722b3ad9085c45761fe2e8996a4a3168649958e6a31` |
| `git-log.txt` | 0.7 KB | `81b76d3863562539672dab06ecefaca5af56cbaa9fb47d13c8e30f3456319281` |
| `git-tags.txt` | empty | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `installer-sha256.txt` | 4 installers | `041fe9e177b7a74f236a8d0351252eddaf2d9a628f37ff141a404dd89410b40f` |

`SHA256SUMS.txt` in the same directory lists all of the above.

The ZIP contains **1,610 entries: 1,388 files + 222 directories**.
It is a source snapshot, not an installer.

## 2. Git state at freeze

- Branch: `main`
- HEAD: `3066680f13b32ff1f73ccf34f4854eaddad4d2a8`
  (`feat(backend): add services, models, migrations, providers and runtime configuration`)
- Tags: **none**
- `git status --porcelain`: **169 entries**
  - 87 tracked files modified
  - 82 untracked entries (844 untracked files after `.gitignore`)
- Untracked files after `.gitignore`, by top-level path:

| Path | Files |
|---|---:|
| `project-management/` | 405 |
| `.opencode/` | 172 |
| `runtime-manager/` | 76 |
| `installer/` | 53 |
| `frontend/` | 46 |
| `branding/` | 28 |
| `backend/` | 21 |
| `src-tauri/` | 16 |
| `worker/` | 11 |
| `legal/` | 6 |
| `.agents/` | 4 |
| `scripts/` | 4 |
| `skills-lock.json` | 1 |
| `.env.production.example` | 1 |
| **Total** | **844** |

No `git add`, `commit`, `tag`, `push`, `stash`, `reset`, or `checkout` was performed.
`working-tree.patch` covers the 87 tracked modifications only; all untracked source is inside the ZIP.

## 3. Version state

| Source | Value |
|---|---|
| `backend/config/app.php` (default) | `0.1.0` (`env('APP_VERSION', '0.1.0')`) |
| `.env.example` | `APP_VERSION=0.1.0` |
| `src-tauri/tauri.conf.json` | `"version": "0.1.0"` |
| Installer artifacts (`installer/*.exe`) | named `0.1.0` |
| `installer/src/ApplyMate-Installer.nsi` lines 43, 47, 48 | hardcoded `VIProductVersion` / `FileVersion` / `ProductVersion` = `0.1.0.0` |
| Next target (owner decision) | **`1.0.1`** |

### Observed Windows test installation (read-only inspection)

Path: `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt16-Installer\localappdata9\Programs\ApplyMate\`

- `version.txt` = **`0.1.1`** (mtime 2026-12-10 12:52:38 +06:00)
- Compiled build assets include many accumulated `SourceImport-*.js` chunks dated 2026-12-07 through 2026-12-17 (latest 12:48), i.e. later deployments overlaid old hashed assets instead of replacing the build directory.
- Installed `backend/app/Http/Controllers/Api/V1/JobSourceLibraryController.php` (mtime 2026-12-17 11:30:59) has no `413` / `upload_max` handling references.
- Conclusion: this installation is **not** identical to the frozen source and does **not** include the 2026-12-18 upload-limit/controller changes. The frozen import fixes remain undeployed to it.

## 4. Snapshot scope

**Included in the ZIP:** all source, tests, configs, migrations, routes, resources, docs, `archive/`, `branding/`, `legal/`, `scripts/`, installer source/scripts, `backend/public/build` (0.7 MB compiled SPA), `project-management` docs/reports/baselines, root metadata and `.env.example` files.

**Excluded from the ZIP (left untouched on disk):**

| Excluded path | Approx. size |
|---|---:|
| `src-tauri/target/` | 13,119.7 MB |
| `project-management/builds/` | 10,698.0 MB |
| `runtime-manager/target/` | 6,199.5 MB |
| `project-management/poc/` | 3,398.2 MB |
| `installer/*.exe` (4 files) | 771.5 MB |
| `worker/.venv/` | 153.0 MB |
| `frontend/node_modules/` | 112.2 MB |
| `node_modules/` (root) | 95.2 MB |
| `backend/vendor/` | 57.5 MB |
| `vendor/` (root) | 45.0 MB |
| other (`backend/.env`, root `.env`, `frontend/.env`, `worker/.env`, root `storage/`, `backend/storage/{logs,framework,app/backups,app/private}`, `.git/`, `.opencode/`, `.agents/`, `.qodo/`, `.vscode/`, `skills-lock.json`, `__pycache__/`) | small / secrets / runtime |

No `.env` file is present in the ZIP.

**Installer SHA-256 (also in `installer-sha256.txt`):**

| Installer | Bytes | SHA-256 |
|---|---:|---|
| `ApplyMate-0.1.0-Setup-test.exe` | 197,950,957 | `62612feb0840274472645efc5103f1e8a67307993da4af0752904971fd53f2db` |
| `ApplyMate-0.1.0-Setup-UserTest.exe` | 206,148,058 | `8360e725fe16a32d410d0a4ac45f30a17534cc7008d854a5db6f622e88747ba9` |
| `ApplyMate-0.1.0-Setup.exe` | 206,111,016 | `7287a2a5ff36e3a68796a1363a280bf6acfaa798cda6f413752e28ca6c4fab17` |
| `ApplyMate-Setup-0.1.0-Windows-x64.exe` | 197,932,885 | `50dd04abb48b8979425c4d1723bc231ad2444d888fb0f04f5a58079bf9876dda` |

## 5. Restore / verify the freeze

```powershell
$zip = 'C:\xampp\htdocs\Laravel\ApplyMate-freeze\2026-12-18\ApplyMate-source-0.1.0-baseline-2026-12-18.zip'
(Get-FileHash $zip -Algorithm SHA256).Hash
# must equal 20B544BDB496CA1AA9A9B3519FF81370F1D25841814BA1CFF5D3DF6AAAD22090
```

1. Extract into a fresh directory (never over the installed app).
2. `cd backend; composer install`
3. `cd frontend; npm ci; npm run build` (outputs to `backend/public/build`)
4. `cd worker; python -m venv .venv; .venv\Scripts\pip install -r requirements.txt`
5. Recreate `.env` files from `.env.example`; supply secrets from a secure source (none are in the ZIP).

## 6. Next update — 1.0.1 (Windows desktop) checklist

**Version bump locations**
- `backend/config/app.php` default and `.env.example` → `1.0.1`
- `src-tauri/tauri.conf.json` → `1.0.1`
- `installer/src/ApplyMate-Installer.nsi` → parameterize or update `VIProductVersion` / `FileVersion` / `ProductVersion` (currently hardcoded `0.1.0.0`)
- `installer/build_release.ps1 -Version 1.0.1`
- Update manifest `version` → `1.0.1`

**Scope of 1.0.1:** everything in this frozen working tree, including the 2026-12-18 Excel/CSV import fixes (PHP upload limits 10M/12M, Axios blob downloads, upload error responses, CSV/XLSX parsing) plus audit log, system settings, health, hosted mode, source diagnostics, browser fetch, and other uncommitted work.

**Build and test (in order)**
1. Backend: `php artisan test`
2. Frontend: `npm run lint` (0 errors expected; 46 existing warnings) and `npm run build`
3. Worker: orchestrator and worker test suites
4. Runtime manager: `cargo check --tests` (note: `link.exe` was unavailable in the prior session, so test binary linking could not complete)
5. Installer, test mode first: `installer\build_release.ps1 -Mode test -Version 1.0.1 -SourceRoot C:\xampp\htdocs\Laravel\ApplyMate`
6. Production mode only after the blocked gates in `project-management/builds/P7-1-Hardened-RC-0.1.0-p7-1-rc1/artifacts/OWNER-RELEASE-RUNBOOK.md` are approved (D-03, D-04, D-05, D-06, D-07, D-09, D-11, plus `link.exe`).

**Update manifest / delivery**
- Manifest fields: `version`, `platform` (`windows`), `sha256`, `size_bytes`, `minimum_version`, `package_url` or local upload, `requires_migration`, signature fields.
- Existing Update API: `GET /api/v1/updates/status`; `POST check`, `verify`, `preflight`, `download`, `install`, `rollback`, `recover`, `upload-chunk`, `upload-complete`.
- Production defaults to review: `APPLYMATE_UPDATE_REQUIRE_HTTPS=true`, `APPLYMATE_UPDATE_SIGNATURE_REQUIRED=false`, `APPLYMATE_UPDATE_ALLOW_MIGRATIONS=false`, `APPLYMATE_UPDATE_ALLOW_LOCAL_PACKAGE_SOURCE=false`, `APPLYMATE_UPDATE_REQUIRE_RECOVERY_POINT=true`. Enable signature verification for production; do not disable it silently.
- New migration `2026_12_15_100000_create_audit_logs_and_system_settings_tables.php` exists. If the update declares `requires_migration`, enable `APPLYMATE_UPDATE_ALLOW_MIGRATIONS` only with explicit approvals and a verified backup.

**Before deployment to the installed app**
- Back up `%APPDATA%\ApplyMate`, the database, and the current installed build/installer.
- Deploying to the installed app and restarting ApplyMate still require explicit owner approval. Nothing was deployed as part of this freeze.
- After deployment, verify: template/report downloads, small CSV preview, >10 MB rejection, invalid/missing file messages, and a >2 MB file upload.

**Rollback:** use the Updates page rollback (requires the previous version directory) or restore the pre-deployment backup. The update service records a recovery point by default.

## 7. Safety statement

- No git state was changed; this record file was added to the repo **after** the ZIP was created and is not inside the ZIP.
- No installed application, service, or XAMPP MySQL (port 3306) was started, stopped, or modified. The test installation was only inspected read-only.
- No secret, `.env` content, or token is included in this record or the ZIP.
- A copy of this record is stored alongside the ZIP in `C:\xampp\htdocs\Laravel\ApplyMate-freeze\2026-12-18\`.

## 8. Post-freeze update - 1.0.1 build status (2026-12-19)

- External backup copy: the freeze folder was copied to `F:\ApplyMate-backup\2026-12-18\freeze\`; the ZIP SHA-256 on F: matches `20b544bdb496ca1aa9a9b3519ff81370f1d25841814ba1cff5d3df6aaad22090`.
- Version bump to `1.0.1`: `backend/config/app.php`, `backend/.env.example`, `src-tauri/tauri.conf.json`, `installer/src/ApplyMate-Installer.nsi` (parameterized `APPVERSION` + `${APPVERSION}.0` version metadata), `installer/build_release.ps1` default, and the HealthTest expectation.
- Tests on 2026-12-19: backend `php artisan test` 589 passed, 9 skipped (3241 assertions); worker `unittest` 104 tests OK; frontend `npm run lint` 0 errors, 46 warnings; frontend `npm run build` succeeded.
- Test-mode installer (owner-requested artifact filename `ApplyMate-Setup-1.0.1-Windows-x64.exe`; internal mode remains `test`): `project-management\builds\v1.0.1-test-2026-12-19\artifacts\ApplyMate-Setup-1.0.1-Windows-x64.exe` - 16,810,782 bytes, SHA-256 `c4741c6c9a9c7fda253ebffe28795cee194c182ad7e7f3d9cae24f933dfebbdf`. This is explicitly `-test`, not a signed production installer; production qualification gates remain blocked (D-03, D-04, D-05, D-06, D-07, D-09, D-11, missing `link.exe`).
- Update package: `ApplyMate-update-1.0.1-windows-x64.zip` - 30,453,344 bytes, SHA-256 `ce2bd273da13596f4bc24cfc066fc869de70516837348043ed955ca09dd2f31e`; manifest `update-manifest-1.0.1.json` - 2,050,327 bytes, SHA-256 `a2fcef05faef40dce3a18e73305267f80670cf38d4b668327f923faca08fdba7` (version `1.0.1`, platform `windows`, `requires_migration: true`, `entrypoint: version.txt`, 9734 file hashes). Unsigned under the default `signature.required=false`.
- Isolated verification (temp SQLite + temp managed roots): `verifyPackage` verified; `preflight` passed every check except `migration_policy` under the default `allow_migrations=false`; with migrations enabled for the isolated run, install completed at `1.0.1` with 9734/9734 files hash-verified, `schema_changed=false` (46 migrations already present), and rollback to `0.1.0` succeeded.
- Deliverables for 1.0.1 were copied to `F:\ApplyMate-backup\2026-12-18\v1.0.1-build\` before any C: drive wipe. No git add/commit/tag/push and no installed app, service, or XAMPP MySQL change was made.
