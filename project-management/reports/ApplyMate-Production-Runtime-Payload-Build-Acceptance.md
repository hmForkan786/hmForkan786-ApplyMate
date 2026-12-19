# ApplyMate Production Runtime Payload Build Acceptance

**Verdict:** `PARTIAL`

- Date: 2026-11-26
- Project root: `C:\xampp\htdocs\Laravel\ApplyMate` (unchanged; not moved or recreated)
- Final unique build root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03`
- Final staging root: `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03\staging`
- Root manifest: `staging\payload-manifest.json`
- Manifest SHA-256: `b39147c88e3a3fbb40c9e1a48c1679131d48d74f41e62cb3a2d2bf6866a294b5`
- Integrity aggregate SHA-256: `373526ccbade10be008a1609ff9a2358b9a6816c77fdb3404b54a9472933d789`
- Inventory: 8,973 declared files; 8,974 total staged files including the manifest; 913,348,024 total bytes

Earlier unique roots `Run-20261126-Payload-01` and `Run-20261126-Payload-02` are preserved as diagnostic evidence. No staging or payload directory was deleted, cleaned, renamed, moved, or overwritten.

## 1. Scope

This report accepts only the **staged production runtime payload** and its fail-closed manifest validation. It does **not** claim live-runtime acceptance, MariaDB initialization acceptance, first-run execution acceptance, installer acceptance, NSIS acceptance, updater acceptance, signing acceptance, legal approval, or release approval.

Governing documents followed without re-opening architecture, specification, or planning work:

- `project-management/reports/ApplyMate-Runtime-Payload-Architecture.md`
- `project-management/reports/ApplyMate-Runtime-Payload-Manifest-Specification.md`
- `project-management/reports/ApplyMate-Runtime-Payload-Build-and-Verification-Plan.md`
- `project-management/reports/ApplyMate-Runtime-Payload-Preparation-Acceptance.md`

The authoritative path contract remained `runtime-manager/src/install_layout.rs`; no install path was changed.

## 2. Component status

| ID | Component | Version / identity | Status | Evidence |
|---|---|---|---|---|
| C1 | Shell | ApplyMate 0.1.0 | Complete | `ApplyMate.exe` built in release mode from current `src-tauri` source; SHA-256 `49859462083e7b7a94436dbfa4d1ec6e3b3868b9dd7a09c5fbc7fb8740e16bb1`; PE machine `0x8664` |
| C2 | Runtime Manager helper | ApplyMate.RuntimeManager 0.1.0 | Complete | `ApplyMate.RuntimeManager.exe` built in release mode from current `runtime-manager` source; SHA-256 `68482d2f31b67eeb25ee0cc30e64490ceef583e5b177958430e9c58fc590ee8c`; CLI retains `first-run`, `provision`, `serve` and has no `start`, `stop`, `retry`, or `adopt` lifecycle command |
| C3 | MariaDB | 10.11.20 / `10.11.20-MariaDB` | Complete | Official archive `mariadb-10.11.20-winx64.zip`, SHA-256 `aad30008fd9ce30c12366edc6414920d8596e69d7db94de50c63642a6e2982c3` from the official `sha256sums.txt`; pinned initializer SHA-256 `736ef1e33603703749989a031ee5d6858ce85bd9c3b0942fc1125c170b7c7ac4`; `mysqld.exe --version` identity verified without initializing or starting a server |
| C4 | PHP | 8.4.28 TS VS17 x64 | Complete | Official archive `php-8.4.28-Win32-vs17-x64.zip`, SHA-256 `59ccaa095d0f0c3fbb9f7e2bfd86713ebac032d5783cc22bc8934e2285629999` from official `windows.php.net` checksum text; `php.exe -m` proved all 16 allowed extensions including `pdo_mysql` |
| C5 | Python | 3.12.10 embeddable x64 | Complete | Official embeddable archive SHA-256 `4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3`; official Sigstore tlog subject digest matched the downloaded bytes; release-page checksum is stale and was not substituted |
| C6 | Worker dependencies | Pinned direct + transitive wheels | Complete | 19 `cp312/win_amd64` and compatible wheels downloaded to the wheelhouse and each SHA-256 verified against the official PyPI JSON record; staged imports succeeded for FastAPI `0.115.0`, Uvicorn `0.30.6`, Playwright `1.47.0`, httpx `0.27.2`, Pydantic `2.9.2`, python-dotenv `1.0.1` |
| C7 | Playwright Chromium | r1134 / `129.0.6668.29` | Staged; evidence gate blocked | Official Playwright 1.47.0 `browsers.json` pinned revision `1134` and browser version `129.0.6668.29`; official CDN archive staged with local SHA-256 `df4985eadc040e030fcadf678519e1acd366c718be26d5ad313b21c5462bc519`; no vendor-published SHA-256 was discoverable |
| C8 | Playwright ffmpeg | r1010 | Staged; evidence limitation | Official Playwright CDN archive staged with local SHA-256 `b295ff06a2095ab1cbbb34acac8f0ccded27ff390fc02c0859382ff1b74d7a0a`; no vendor-published SHA-256 was discoverable |
| C9 | Laravel backend | `laravel/framework 12.72.0` | Complete | Production-only Composer install from `backend/composer.lock`; tests, dev-only packages, `.env` files, caches, databases, and user uploads excluded; `artisan` and `public/index.php` present |
| C10 | SPA build | 0.1.0 | Complete | Existing Laravel/Vite build preserved with both required `isEntry` entries and non-empty JavaScript output; SPA shell contains `<div id="app">` |
| C11 | Worker source | main / launcher / token protection | Complete | `main.py`, `launcher.py`, `protected_token.py`, `requirements.txt`, and health-ready token documentation staged; tests, caches, bytecode, and virtualenvs excluded |
| C12 | Non-secret config templates | 1 | Complete | `config/php.ini.template`, `config/playwright.template.txt`, and `config/runtime-ports.template.txt` contain placeholders and policy values only; MariaDB port `3313` declared and `3306` absent |
| C13 | Legal notices | 1 | Staged; review gate blocked | Official license texts and `legal/NOTICE.md` staged; transitive package licenses retained in vendor/site-packages; O-L1 legal review authority/evidence remains outside this acceptance |

## 3. Open decisions resolved by evidence or compatibility checks

- **Version closure:** MariaDB `10.11.20`, PHP `8.4.28`, Python `3.12.10`, Playwright `1.47.0`, Chromium r1134, and the six pinned worker packages were kept because they match the source constants, locked manifests, and earlier candidate matrix. No replacement version was invented.
- **Python checksum discrepancy:** The release-page digest `fe8ef205f2e9c3ba44d0cf9954e1abd3` was found to be stale. The downloaded bytes matched the official Python Sigstore tlog subject digest, so the Sigstore evidence was recorded and the artifact was retained.
- **PHP extension proof:** The fixed 16-extension allowlist from `runtime-manager/src/php_config.rs:25-42` was proved against the packaged PHP binary with a confined temporary INI; no XAMPP PHP extension list was used.
- **Playwright revision proof:** Playwright `1.47.0` `browsers.json` confirms Chromium r1134 / `129.0.6668.29` and ffmpeg r1010. No newer browser build was substituted.
- **WebView2 strategy at the payload boundary:** Official Microsoft distribution guidance confirms Evergreen is recommended and that runtime presence must be detected; Stage 3D-2 D3 permits block-with-diagnostic for offline builds. Because no WebView2 installer/bootstrapper was acquired or packaged, the payload declares an external prerequisite only and does not claim bootstrap handling. The exact minimum build (O-B3) is still an owner decision and is not resolved here.
- **Legal-notice assembly:** License texts were assembled from official sources, but O-L1 review authority/evidence is still owner-gated and is not represented as approved.

## 4. Fail-closed validation result

Validator: `build-logs\verify_payload.py`
Report: `evidence\manifest-validation.json`
Result: `FAIL` — 16 checks passed, 2 checks failed. The validator stopped no later integrity check, and a post-validation integrity pass confirmed that no validation probe added files to the staged payload.

| Check | Result | Detail |
|---|---|---|
| `manifest_schema` | PASS | schema `1.0`; target `windows/x86_64/0x8664` |
| `components` | PASS | 11 required components present with approved versions |
| `source_evidence` | FAIL | `chromium` has no vendor-published SHA-256 |
| `dependencies` | FAIL | unapproved external prerequisite `webview2` |
| `inventory_and_checksums` | PASS | 8,973 files verified; aggregate digest matched |
| `zero_byte_files` | PASS | 36 documented empty files accepted: 2 browser markers, 1 Vite CSS entry, 33 Python package markers |
| `exclusions_and_licenses` | PASS | forbidden patterns and license notice paths checked |
| `executables` | PASS | entrypoints non-empty and PE machine `0x8664` |
| `mariadb_identity` | PASS | initializer hash and `10.11.20-MariaDB` identity verified |
| `php_extensions` | PASS | 16 required extensions present |
| `python_dependencies` | PASS | pinned package imports succeeded |
| `playwright_assets` | PASS | Chromium r1134, ffmpeg r1010, and offline cache markers present |
| `spa_build` | PASS | both required SPA entries and shell mount present |
| `helper_cli` | PASS | required CLI names present; forbidden lifecycle CLI names absent |
| `port_policy` | PASS | MariaDB `3313` declared; `3306` absent |
| `post_validation_integrity` | PASS | payload unchanged after all one-shot probes |

The two failures are policy/source-evidence gates, not checksum drift, path escape, undeclared file, forbidden content, or executable identity failures.

## 5. Blocked items

1. **Chromium source digest:** Manifest specification §4.1 requires a vendor-published SHA-256 for `official_archive` components. Playwright 1.47.0 publishes revision and browser version only; `.sha256` probes returned HTTP 400, and the official repository documents that Playwright browser downloads lack checksum verification. The staged local digest is recorded but cannot satisfy that gate.
2. **WebView2 O-B3:** No approved minimum WebView2 build exists in the governing documents or Tauri configuration. Official Microsoft guidance supports Evergreen detection and online/offline deployment paths but does not grant product-owner approval of a minimum build.
3. **WebView2 O-B2:** The payload-stage strategy is detect-and-block with no bundled bootstrapper; installer-level online-bootstrap versus offline-standalone selection remains a future NSIS decision.
4. **O-L1:** Legal review authority/evidence for notice approval remains open.
5. **O-J1 / NEW-1:** Signing certificate workflow and updater policy remain open; no signing or updater work was performed.
6. **Installer:** No NSIS artifact was compiled. `src-tauri/tauri.conf.json` bundle state remained inactive; the Inno draft was not used, repaired, or packaged.

## 6. Safety confirmation

Confirmed for this build phase:

- No `R16-Isolated`, `R11`, or `R8` resource was accessed.
- No XAMPP database, XAMPP port `3306`, Apache config, XAMPP PHP, or XAMPP MariaDB binary was used as payload.
- No `.env`, password, token value, certificate, key, DPAPI record, or live secret was read or packaged.
- No MariaDB data directory was initialized; no MariaDB, Laravel, worker, queue, or scheduler service was started.
- Only one-shot, non-mutating version/import/help probes were run against the packaged executables.
- No project source, config, report, or existing working-tree change was modified by this phase other than the creation of this acceptance report.
- No cleanup, deletion, overwrite, move, or rename of any pre-existing file or staging directory occurred.
- No installer, NSIS, signing, updater, live-runtime, or release action occurred.

## 7. Acceptance statement

A real, unique, non-overwriting staged payload now exists with a schema `1.0` root manifest, complete per-file and aggregate SHA-256 inventory, production-only Laravel dependencies, pinned worker wheels, official Windows x64 runtimes, Runtime Manager helper, non-secret templates, and legal-notice files. All structural, checksum, path, exclusion, executable-identity, extension, dependency-import, SPA, and port-policy checks passed.

Payload acceptance is still incomplete because the manifest fail-closed validator correctly rejects the missing vendor-published Chromium digest and the unapproved WebView2 external prerequisite. Live-runtime, installer, and release acceptance were not attempted.
