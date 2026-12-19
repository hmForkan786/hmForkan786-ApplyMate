# ApplyMate Priority 7 — Batch 1 Checkpoint (Stages 0–6)

**Date:** 2026-12-06
**Version:** `0.1.0-p7-rc1`
**Verdict:** **PARTIAL — UNSIGNED RELEASE CANDIDATE, NOT FOR DISTRIBUTION**
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` · dirty 304 · staged 0
**Disk:** 31.66 GB free before/after staging (requirement: >= 10 GB; satisfied)
**Ports:** 3306 and 8000 had pre-existing listeners and were never contacted; 3318 free (P6 instance stopped).

Stage 7–8 live installation acceptance was **not executed**. Owner authorization is required.

## Stage 0–1 — Inventory and qualification

| Component | Version | Arch | Local availability | SHA-256 (executable) | Official source | License / redistribution | Qualification |
|---|---|---|---|---|---|---|---|
| PHP CLI | 8.4.24 (XAMPP) | x64 | Present, required extensions present except `gd` | `6b2e00f0…f20186d2b` | windows.php.net | PHP License 3.01 / owner notices pending | **BLOCKED D-03** (approved 8.4.28; local 8.4.24) |
| MariaDB server + clients | 10.11.20 | x64 | Present: `mysqld`, `mariadb`, `mariadb-dump`, DLLs | `a5afb817…576764` | mariadb.org | GPLv2 + THIRDPARTY / D-09 pending | Version qualifies D-04; **BLOCKED D-09** |
| Python + Playwright | 3.14.7 / Playwright r1255 | x64 | Present in `worker/.venv`, all worker deps import | `9b7bffc2…339b82d9` | python.org / PyPI | PSF + package licenses / D-09 pending | **BLOCKED D-05** (approved 3.12.10 embeddable) |
| Chromium (Playwright) | 159.0.8154.6, r1255 | x64 | Cache present (`chrome-win64`, 451.9 MB) | `9b5b0b9d…de1757e` | Playwright CDN | BSD + third-party | **BLOCKED D-06 — not bundled** |
| WebView2 fixed runtime | 158.0.4370.61 | x64 | Present under Program Files (x86) | `d59fa85f…35f786` | Microsoft Edge WebView2 | Microsoft runtime license | **BLOCKED D-07 — not bundled** |
| NSIS | 3.13 | x86 | Present at `C:\Program Files (x86)\NSIS` | `4ec390d0…e151c0` | nsis.sourceforge.io | zlib/libpng style | Qualified build tool |
| Tauri shell / Runtime Manager | 0.1.0 prebuilt | x64 | Prebuilt release EXEs present | in `bundle-inventory.json` | first-party | first-party | Prebuilt; fresh rebuild blocked (no MSVC `link.exe`/`cl.exe`) |
| Laravel backend + Vue frontend | 0.1.0 | — | Authoritative trees present | per-file in bundle inventory | first-party | first-party | Qualified from source |

Previous owner gates D-06, D-07 and D-09 remain **BLOCKED** and were not treated as qualified.

## Stage 2 — Production builds

- Frontend `npm run build`: **passed** (`vue-tsc -b && vite build`); all 11 Priority 6 source views emitted.
- Backend staged as 8,249 allowlisted files (no `.env`, no dev logs, no test DBs, no `bootstrap/cache/config.php`).
- Python worker `py_compile`: **passed**; worker unittest suite: **48 tests OK**.
- Rust `cargo check --release`: Runtime Manager **passed**; Tauri shell blocked by missing `cl.exe`.
- Rust `cargo build --release`: blocked by missing MSVC linker; prebuilt release binaries were used and hashed.

## Stage 3 — First boot and secrets

- New `.env.production.example` created at repository root with placeholders only.
- Verified in code: first boot generates install ID + control token (`state.rs`), APP_KEY (`app_key.rs`),
  worker token, runtime control secret and DB credentials (`provisioning.rs`) into CurrentUser
  DPAPI records with single-user DACLs, fresh nonce per request, replay cache and fail-closed reads.
- **Gap:** a distinct `WORKER_HMAC_SECRET` is not provisioned anywhere. The P6 bridge derives from
  `SOURCE_WORKER_SECRET`, which is not provisioned by Runtime Manager. Marked **BLOCKED**; no secret was fabricated.

## Stage 4–5 — Bundle and installer

- Staging: `project-management\builds\P7-Unsigned-RC-0.1.0-p7-rc1\staging` — 10,484 packaged files.
- Explicit allowlist only; no `File /r` wildcard. Excluded `.env*`, keys, test artifacts, dev caches,
  opcache `.php.bin`, `bootstrap/cache/config.php`, logs, DB files and historical installers.
- `payload-manifest.json` verifies **10,483 hashed files**, aggregate
  `df10ce7c872c931edd8e6689e75fa09ad3403d7e25c0727e4668855dbd7da518` (manifest itself excluded from self-hash).
- NSIS fixed three pre-existing defects: build-machine path checks at install time, manifest not packaged,
  and missing install-time hash verification. The generated installer checks `$INSTDIR\payload-manifest.json`,
  runs `installer\verify_payload.ps1`, and aborts on mismatch.
- Installer: `ApplyMate-Setup-0.1.0-p7-rc1-unsigned.exe`, 92,845,845 bytes,
  SHA-256 `b49caa4c780bd3b9c14043cd8ea5b757cc94dd1626dda4d855bc8bef7b2da270`.
- Bundle aggregate SHA-256: `aad2c5ae9e464651c1460c4d16be539a614893f3a39634964fad65fa368cbd20`.

## Stage 6 — Security and secret scan

- `sign-release.ps1` dry-run: readiness confirmed; refuses placeholder thumbprints; no signing performed.
- Update Engine Ed25519 checks were not disabled; unsigned manifest is expected to be rejected in production.
- Secret scan: **PASS** — 10,484 staging files, 77,390,572 text bytes against 8 secret patterns,
  456,121,569 binary bytes hash-verified, 92,845,845 installer bytes scanned; zero `.env`, key,
  credential, private-key or installer-string findings. Report: `...\artifacts\secret-scan-report.json`.
- Artifacts are explicitly labelled `UNSIGNED RELEASE CANDIDATE — NOT PRODUCTION SIGNED`.

## Checkpoint gate — owner authorization required

**D-06 Chromium:** `chrome.exe` r1255 / 159.0.8154.6, x64,
SHA-256 `9b5b0b9d91b08bc432f53ddf9946aaec7ab100b3f887819656c2ee63cde1757e`, source Playwright CDN,
license BSD/Chromium + third-party. Not bundled. Owner must approve acquisition/redistribution.

**D-07 WebView2:** `msedgewebview2.exe` 158.0.4370.61, x64,
SHA-256 `d59fa85f4b244c71d4349203e72a78a923162dd2d503df66bdab93412035f786`, source Microsoft Edge WebView2,
proprietary runtime license. Not bundled. Evergreen bootstrapper would violate offline mode.

**D-09 License/redistribution:** notices absent from staging; `installer/docs/LICENSE-NOTICES-REQUIRED.md`
lists required notices. Owner legal approval required before bundling any third-party runtime.

**Proposed isolated Stage 7–8 target (not yet used):**
- Directory: `%LOCALAPPDATA%\ApplyMate-Acceptance\P7-Installer-Isolated\` (new).
- Database: newly created disposable MariaDB on an owner-approved free non-3306 port.
- Processes: only identity-verified P7-owned PIDs may be stopped; protected identities untouched.
- Teardown: stop owned PIDs, run isolated uninstaller, verify program files removed, user data/backups
  preserved, DB port free, zero orphan processes.
- No `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate`, port 3306/8000, or prior acceptance roots.

**Pause:** Stage 7–8 will not start until the owner explicitly authorizes the target plan and resolves the
blocked gates above.
