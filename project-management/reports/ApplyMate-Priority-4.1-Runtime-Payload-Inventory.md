# ApplyMate Priority 4.1 — Runtime Payload Inventory

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Repository state:** branch `main`; 249 dirty entries (88 modified tracked, 161 untracked collapsed); 0 staged; ~12.55 GB free.
**Mode:** Read-only. No download, install, build, database connection, browser launch or binary execution.

---

## 1. Files inspected (exact paths)

- `runtime-manager/src/{php_config.rs,python_config.rs,mariadb_config.rs,mariadb_bootstrap.rs,mariadb_init.rs,port_alloc.rs,install_layout.rs,first_run_complete.rs}`
- `backend/composer.json`, `backend/composer.lock`, `worker/requirements.txt`, `worker/.venv/pyvenv.cfg`
- `src-tauri/tauri.conf.json`, `installer/*.nsi`, `installer/*.iss`
- `project-management/poc/runtime/**` (POC binaries and license texts), `project-management/reports/{Stage-3C-5O-Runtime-Package-Acquisition,ApplyMate-Production-Runtime-Payload-Build-Acceptance,ApplyMate-Runtime-Payload-Architecture,Stage-3D-2-Desktop-Packaging-Architecture-Decisions}.md`
- Expected root payload directories: `runtime/php`, `runtime/mariadb`, `runtime/python`, `runtime/chromium`, `payload-manifest.json`.

---

## 2. Availability verdict

| Expected path | Result |
|---|---|
| `runtime/php` | **MISSING** |
| `runtime/mariadb` | **MISSING** |
| `runtime/python` | **MISSING** |
| `runtime/chromium` | **MISSING** |
| `payload-manifest.json` | **MISSING** |

No `chrome.exe`, `headless_shell.exe`, `chromium-*`, `ms-playwright`, or browser cache directory exists anywhere in the repo (0 matches). POC `playwright/driver/package/lib/server/chromium` contains only `appIcon.png`, not a browser.

---

## 3. Required versions from current source

| Component | Source requirement |
|---|---|
| PHP | `php ^8.2` (`backend/composer.json:9`; lock platform `^8.2`); packaged target 8.4 (`php_config.rs:16-21`), min 8.2, 16 required extensions incl. `pdo_mysql`, `openssl`, `sodium`, `fileinfo`, `curl`, `zip` (`php_config.rs:25-42`); acquired target 8.4.28 TS VS17 x64 |
| MariaDB | target 10.11 (`mariadb_config.rs:34`), exact identity `10.11.20-MariaDB` (`mariadb_bootstrap.rs:27`), port 3313 + initializer hash pinned (`mariadb_init.rs:24-33`); x64 Windows |
| Python | min/target 3.12 (`python_config.rs:16-19`); pins in `worker/requirements.txt:1-6` and mirrored in `python_config.rs:22-29`; acquired target 3.12.10 embeddable x64 |
| Playwright / Chromium | `playwright==1.47.0` → Chromium **r1134 / 129.0.6668.29** (`Stage-3D-2…:38`, payload acceptance L36-39); ffmpeg r1010 |
| WebView2 | required for desktop UI; minimum build **OPEN O-B3**, offline strategy **OPEN O-B2**; no binary in repo |

---

## 4. PHP payload findings

- No portable PHP in the expected path. POC copies exist under `project-management/poc/runtime/ApplyMate-Runtime-POC*/php/php.exe`: 8.4.24 (182,272 B) and 8.4.27 (183,296 B), x64 CLI, The PHP Group, unsigned.
- Required production version is 8.4.28, not present in repo. POC binaries have no recorded hash in repo and no assembled license notice (license text `license.txt`, PHP License 3.01, present in POC2/5/6/7).
- PHP can run portably by design: helper generates `php.ini` with confined `extension_dir` and required extensions (`php_config.rs`). Local XAMPP PHP 8.4.24 is explicitly not the payload.

## 5. MariaDB payload findings

- No production MariaDB in expected path. POC trees contain:
  - 10.4.32 `mysqld.exe` (16,664,488 B, valid MariaDB signature) — explicitly incompatible with target and refused by source.
  - 10.11.20 `mysqld.exe` (13,312 B shim) and `mariadb-install-db.exe` (4,271,104 B, hash `736EF1E3…7AC4` matching source constant) — unsigned; initializer is the only source-pinned hash.
  - `mysqldump.exe` 4,792,320 B — no hash record; relevant to backup/restore wiring.
- Data dirs and backups exist in POC trees but must never enter a payload (`install_layout.rs:54-56` puts datadir under `%APPDATA%`).
- GPLv2 `COPYING` + `THIRDPARTY` present; notice assembly/legal review open.

## 6. Python payload findings

- No `runtime/python`. Dev `worker/.venv` is Python **3.14.7** with drifted packages (fastapi 0.163.1, uvicorn 0.54.0, playwright 1.65.2, httpx 0.28.1, pydantic 2.14.3, python-dotenv 1.2.4) — none match the six direct pins; `all_pins_present()` would fail.
- POC trees contain Python 3.12.9 (target 3.12.10) and a POC7 venv with all six pins present.
- No transitive lock or wheel hash manifest in source. Embedded/portable Python is the documented strategy but not present in repo.

## 7. Playwright / Chromium findings

- Source pins Playwright 1.47.0 and therefore Chromium r1134. POC wheel licenses present; browser executable absent from repo.
- Acquisition record reports Chromium archive hash `df4985…` (146,942,616 B) but **no vendor-published digest**, so payload manifest `source_evidence` check FAILS in the recorded acceptance.
- Browser discovery is Playwright default (`p.chromium.launch()` with no executable path), so browser revision must match the wheel exactly.

## 8. WebView2 findings

- Tauri 2 requires WebView2 for the desktop UI; Windows 10/11 commonly ships it (platform assumption, not verified for target PCs).
- No WebView2 binary or bootstrapper in repo. Minimum version and offline strategy are owner-open decisions (O-B2/O-B3); recorded payload validator `dependencies` gate FAILS.

## 9. Manifest / licensing status

- `payload-manifest.json` absent; only a specification exists (`ApplyMate-Runtime-Payload-Manifest-Specification.md`). In-repo `scripts/spa-checksum.mjs` covers SPA only.
- License texts present for PHP, MariaDB, Python, Playwright; no assembled `legal/` notices; legal review O-L1 open.
- Archive hashes for PHP/MariaDB/Python were recorded in external acquisition reports (outside repo target), matching vendor checksum files; Chromium lacks vendor digest.

## 10. Risk assessment

- CRITICAL: all four production payload directories absent; installer cannot form a valid install tree.
- HIGH: Python dev drift, Chromium source evidence gap, WebView2 decision gap.
- MEDIUM: license notice assembly pending; POC binaries not production versions.

## 11. Unverified items

No binaries executed; no external acquisition directory accessed; no database/ports touched; no browser launched; no WebView2 test.

## 12. Recommended action

Owner approves exact payload versions and acquisition sources; build a clean staged payload with a per-file SHA-256 manifest and vendor digests; resolve Chromium source evidence and WebView2 offline strategy.

**Gate verdict:** `FAIL` — runtime payload inventory is not satisfied.
