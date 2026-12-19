# Stage 3C-5O — Isolated Runtime Package Acquisition & Preparation

**Status: ACQUISITION COMPLETE — no process launched, no credential/database created**
**Date:** 2026-11-20
**Target root:** `C:\ApplyMate-Integration-Test`

---

## 1. Package acquisition table

All downloads used official vendor sources on 2026-11-20. Computed SHA-256 values were compared with the vendors' published checksums where available. No signature verification tool (GPG/OpenSSL) is installed, so no signature claim is made.

| Package | Version | Arch | Official URL | Archive | SHA-256 (computed) | Official checksum check | Signature |
|---|---|---|---|---|---|---|---|
| MariaDB | 10.11.20 LTS | x64 | https://archive.mariadb.org/mariadb-10.11.20/winx64-packages/mariadb-10.11.20-winx64.zip | mariadb-10.11.20-winx64.zip | `aad30008fd9ce30c12366edc6414920d8596e69d7db94de50c63642a6e2982c3` | MATCH (`sha256sums.txt`) | Not verified |
| PHP | 8.4.28 TS VS17 | x64 | https://windows.php.net/downloads/releases/php-8.4.28-Win32-vs17-x64.zip | php-8.4.28-Win32-vs17-x64.zip | `59ccaa095d0f0c3fbb9f7e2bfd86713ebac032d5783cc22bc8934e2285629999` | MATCH (`sha256sum.txt`) | Not verified |
| Python | 3.12.10 embeddable | x64 | https://www.python.org/ftp/python/3.12.10/python-3.12.10-embeddable-amd64.zip | python-3.12.10-embeddable-amd64.zip | `156c7eea90d58cd7e91a23f28a0056616b13e9f4cf4901b7b99b837b7848c6da` | MATCH (`windows-3.12.10.json`) | Not verified |

Python version note: 3.12.16 is the latest 3.12 security release, but python.org states binary/embeddable packages ended at 3.12.10; 3.12.10 is the last official embeddable package for the approved 3.12 series.

MariaDB download note: initial transfer attempts failed with Schannel close-notify errors; a bounded retry with HTTP/1.1 and `--ssl-no-revoke` completed and the file matched the official SHA-256. No unofficial mirror was used.

## 2. Playwright browser

- Revision derived from the official `playwright==1.47.0` wheel's `browsers.json` (read, not executed): Chromium revision **1134**, browser version 129.0.6668.29.
- Official CDN: https://cdn.playwright.dev/dbazure/download/playwright/builds/chromium/1134/chromium-win64.zip
- Local: `browser-cache\chromium-win64-r1134.zip`, 146,942,616 bytes, SHA-256 `df4985eadc040e030fcadf678519e1acd366c718be26d5ad313b21c5462bc519`.
- No published checksum/signature; verification is official CDN path + revision from pinned wheel. Chromium was not extracted or launched.

## 3. Python wheelhouse

`packages\wheelhouse\` contains **19** cp312/win_amd64-compatible wheels downloaded from the official Python Package Index using `pip download --only-binary=:all:` (no install). Exact pins from `worker/requirements.txt` are present: fastapi 0.115.0, uvicorn 0.30.6, playwright 1.47.0, httpx 0.27.2, pydantic 2.9.2, python-dotenv 1.0.1. Transitive pins resolved by pip are recorded with per-wheel SHA-256 in `ACQUISITION-MANIFEST.md`; wheelhouse aggregate `15332769377754c3a587041074e8fa4c70067706dfc89e0b76373ca00105ba38`. Official per-wheel PyPI digest cross-check was not performed separately.

## 4. Extraction and application payload locations

| Item | Isolated destination | Result |
|---|---|---|
| MariaDB | `install\runtime\mariadb\bin\mysqld.exe` | Present. Official nested folder copied to layout root; `_archive_extract\` retained (not deleted). 1,222 files. |
| PHP | `install\runtime\php\php.exe`, `ext\` | Present. 80 files. Shared DLLs include `php_fileinfo.dll`, `php_mbstring.dll`, `php_openssl.dll`, `php_pdo_mysql.dll`. |
| Python | `install\runtime\python\python.exe`, `Lib\site-packages\` | Present. Empty site-packages created. 36 files. |
| Chromium | `browser-cache\chromium-win64-r1134.zip` | Downloaded, not extracted/launched. |
| Backend | `install\app\backend` | 9,595 filtered files copied; source/destination aggregate `0b97e1a3362691e5a16c63b1a400a64390013ca719c551cf6bc0957f55ee8315` — MATCH. Excluded `.env`, `.env.example`, `*.sqlite*`, `*.log`, caches, `node_modules`, `.git`. |
| Worker | `install\app\worker` | 4 canonical files copied; aggregate `089f13968e664b68d77d4778a1e18b8a624a0c75f1c3851d05394dee05cb67b1` — MATCH. Development venv not copied. |

Full details are in `C:\ApplyMate-Integration-Test\ACQUISITION-MANIFEST.md` (SHA-256 `7ec2180993a681ef47848d99e6a65e5753c2bc51493c04f11e30c3ae8ef01658`).

## 5. Safety verification

| Check | Result |
|---|---|
| All 11,016 created files under isolated root | Verified: 0 outside paths |
| No `.env` file created | Verified: 0 |
| No DPAPI secret / install.id / identity file created | Verified: 0 |
| No database initialization or account provisioning | Confirmed; no `data` directory from MariaDB archive was used/created under user data |
| No XAMPP / canonical source / POC modification | Confirmed |
| No executable launched (MariaDB, PHP, Python, Uvicorn, Chromium, helper) | Confirmed. Pre-existing Chrome/PHP/MySQL processes were observed with start times before this stage and were not touched |
| No Git staging/commit/push/reset/stash | Confirmed |
| Git status before / after | staged 0 / 0; modified 16 / 16; untracked 38,892 / 38,892 (this report adds 1 after writing) |
| Six pending Laravel queue jobs | Untouched and not inspected — no database connection was made |

## 6. Missing prerequisites and limitations

1. MariaDB data directory not initialized; no probe/shutdown account or privilege created.
2. No DPAPI-protected credentials, helper token, Laravel APP_KEY or runtime `.env` generated.
3. Python embeddable runtime has no pip; wheels are present but not installed into `site-packages`. Installing them requires running Python/pip under separate approval.
4. PHP extension completeness not verified by executing `php.exe` (prohibited). Other required extensions are expected compiled into the official CLI build but remain unverified.
5. GPG/Sigstore signature verification not performed (no verifier installed only; checksums matched).
6. Runtime Manager helper binary not built or copied; separate approval required.
7. Chromium archive not extracted; revision verified indirectly from the pinned wheel and official CDN path only.

## 7. Exact blockers

**No acquisition blocker remains.** All required official packages and canonical payloads were obtained. The limitations above are prerequisites for the next stage, not failures of this stage. The MariaDB transfer required retries but completed with an exact official checksum match.

## 8. Recommended next step (requires explicit owner approval)

1. Approve helper build/copy into the isolated install root.
2. Approve isolated DPAPI credential provisioning (worker token, runtime control, DB probe, DB shutdown) and transient admin credential handling.
3. Approve MariaDB data-directory initialization and dedicated account provisioning against the isolated instance only, with identity verification.
4. Approve isolated Laravel environment generation (no secrets in source) and Python wheel installation into the embeddable runtime.
5. Then approve the Stage 3C-5M controlled integration tests.

**Stop point:** acquisition and preparation complete. No credential provisioning, database setup, runtime startup, test execution or cleanup performed. Await explicit owner approval.
