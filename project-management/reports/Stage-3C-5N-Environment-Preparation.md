# Stage 3C-5N — Isolated Test Environment Preparation

**Status: PREPARATION ONLY — no runtime process launched, no test executed**
**Date:** 2026-11-20
**Authority:** `Stage-3C-5M-Controlled-Integration-Test-Plan.md` and current Runtime Manager source.

---

## 1. Preparation summary

Created one disposable, isolated directory tree outside the repository, XAMPP and POC trees. Verified the exact root was absent before creation. Created only empty directories and non-secret documentation/templates; no executable, database file, credential, account, package or configuration for a real service was created. No file outside the isolated root was modified, except this report.

---

## 2. Exact isolated paths

| Purpose | Path |
|---|---|
| Test root | `C:\ApplyMate-Integration-Test` (verified absent before creation; 29 chars) |
| Future install root | `C:\ApplyMate-Integration-Test\install` |
| Future user-data root | `C:\ApplyMate-Integration-Test\appdata\ApplyMate` |
| Future runtime state | `C:\ApplyMate-Integration-Test\appdata\ApplyMate\runtime-state` |
| Templates | `C:\ApplyMate-Integration-Test\templates` |
| Evidence archive | `C:\ApplyMate-Integration-Test\evidence` |

Created 29 directories total, including the required `InstallLayout` payload dirs (`runtime\mariadb\bin`, `runtime\php\ext`, `runtime\python`, `app\backend`, `app\worker`) and isolated user-data dirs (`mariadb`, `php`, `database`, `runtime-state\secrets`, `logs`).

No reparse point, existing file or existing directory was overwritten; the root did not exist prior to creation.

---

## 3. Created files and SHA-256 hashes

| File | SHA-256 |
|---|---|
| `C:\ApplyMate-Integration-Test\MANIFEST.md` | `82646E8169E3D9D0B330AB320F0883C93A6E8EA65D729A5AA5CE1148052` |
| `templates\README.md` | `C157CC374899F6746DD8672455E37C3B19DF2D24AE660D567B2BFF8A8A1BBD36` |
| `templates\install-layout.txt` | `88748E8C68895FC6475F2B4DE739DB732F7EF491EB6B571E670833976B9D745E` |
| `templates\required-packages.md` | `EE43E8D4EB55BF5E8064C0EBD5D8CF205EB675377A197F1F65E5930FED22B0B8` |
| `templates\runtime-config-requirements.md` | `6D78B57B9F3A4D3C69C3AF4845F23D768BED18A2B32B3C3B0E3B0387B03DA1AA` |
| `templates\my.ini.template` | `2C9E70646BB52C74C599B0BE1E59CA419EAA7FF6F5D56105801CAEFD7A710334` |
| `templates\php.ini.template` | `C29D05606D42A3B7BC41E58F72540093187DEC61F02693107056590E1EBE2500` |

The templates contain only paths, version requirements and non-secret directive placeholders. No token, password, connection string, account name for a real credential, or DPAPI payload is present.

---

## 4. Required packages and versions (documented, not supplied)

- **MariaDB** 10.11 LTS official Windows x64 distribution (`install\runtime\mariadb\`).
- **PHP** 8.4 official Windows CLI with extensions `ctype, dom, fileinfo, filter, hash, iconv, json, libxml, mbstring, openssl, pcre, session, tokenizer, xml, zlib, pdo_mysql` (`install\runtime\php\`).
- **Python** 3.12 official Windows x64 plus venv (`install\runtime\python\`).
- **Pinned Python deps** from `worker/requirements.txt`: `fastapi==0.115.0`, `uvicorn==0.30.6`, `playwright==1.47.0`, `httpx==0.27.2`, `pydantic==2.9.2`, `python-dotenv==1.0.1`.
- **Playwright Chromium** matching 1.47.0 if `/tasks` is exercised (exact revision owner-resolved).
- **Laravel backend payload** from the canonical locked composer set (Laravel 12.72.0, Sanctum 4.4.0, etc.) with `artisan`, `vendor/autoload.php`, `public/index.php`, built SPA manifest.
- **Worker payload** `main.py`, `launcher.py`, `protected_token.py`, `requirements.txt` from the canonical repository plus pinned venv.
- **Helper binary** built from current Runtime Manager source (separate approval).

No item in this list was downloaded, installed or copied.

---

## 5. Missing prerequisites (honest status)

All runtime payloads above are **absent** from the isolated install root. Also absent:

- fresh `install.id` and helper token under test runtime state;
- DPAPI-protected `worker_token.v1.bin`, `runtime_control.v1.bin`, `db_probe.v1.bin`, `db_shutdown.v1.bin`;
- non-secret `my.ini`, `php.ini` and `mariadb-identity.json`;
- isolated MariaDB data directory content;
- approved process-scoped `APPDATA` override for the helper;
- approved dedicated probe/shutdown accounts and verified server identity.

Therefore the environment is **not ready** for integration testing. No prerequisite was fabricated.

---

## 6. Safety verification results

| Check | Result |
|---|---|
| Root absent before creation | Verified `False` via `Test-Path` |
| All created files inside isolated root | Verified: 7 files, all under `C:\ApplyMate-Integration-Test`; only this report is outside |
| Existing application/XAMPP/POC files changed | **None.** Writes were limited to the new root and this report |
| No POC payload copied or moved | Confirmed; POC trees untouched |
| No `.env`, `.qodo`, source, Git, Windows setting changed | Confirmed |
| No database connection, account, privilege or credential created | Confirmed; no DB client invoked |
| No migration, seeder, queue worker or application task run | Confirmed |
| No process launched/stopped/signalled/terminated by this stage | Confirmed. Three pre-existing mysqld/php processes were observed (start times 15:13 and 09:39) and were not touched |
| Six pending Laravel queue jobs | **Untouched and not inspected** — no database connection was made; verifying their count would require forbidden DB access |
| No destructive cleanup | None performed |

---

## 7. Git status (recorded, unchanged)

| | Count |
|---|---|
| Staged | 0 |
| Modified (tracked) | 16 |
| Untracked | 38,891 at the start of this stage; this report adds 1 (38,892 after writing) |

No staging, commit, push, reset, stash or discard. No `.gitignore` or Git config change.

---

## 8. Remaining owner approval requirements

Before any integration test may proceed, the owner must separately approve:

1. Supplying official runtime packages/payloads into the isolated install root (no downloads by this project).
2. Process-scoped `APPDATA` override and helper launch with the test `--install-root`/`--state-dir`.
3. Credential provisioning via the existing DPAPI commands (no secrets created here).
4. Isolated MariaDB account provisioning and identity verification; transient admin credential handling.
5. Any database schema change in the isolated instance (no `migrate:fresh`, `db:wipe`, `DROP`, `TRUNCATE`).
6. Worker task execution and Playwright browser availability, if `/tasks` is included.
7. Graceful Start/Stop test execution and evidence archival.
8. Final disposal of the disposable tree after evidence is preserved.

---

## 9. Stop point

Preparation complete. No installation, credential provisioning, database setup, service startup or integration test was performed. Awaiting explicit owner approval for any subsequent action.
