# Stage 3C-5X-P4-R8-R20 — Isolated Runtime Environment Provisioning

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R20  
**Type:** Offline provisioning and validation only  
**Verdict:** **PARTIAL** — the offline runtime payload, application payload, and contract-compliant MariaDB configuration were provisioned and verified inside the isolated R16 root. Protected first-run provisioning (`control.token`, `runtime.json`, DPAPI secrets, MariaDB identity/accounts/grants) cannot be completed offline without executing the R16 Runtime Manager, which is prohibited by this task. No Runtime Manager binary was executed.

---

## 1. Preflight results

The complete R19 report was read before changes: `Stage-3C-5X-P4-R8-R19-Isolated-Live-Lifecycle-Acceptance.md`.

| Preflight gate | Result |
|---|---|
| Read complete R19 report | **PASS** |
| Inspect existing R16 isolated installation | **PASS** — 3 files before R20 changes |
| Verify installed SHA-256 | **PASS** — `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Verify x64 PE architecture | **PASS** — `PE`, machine `0x8664`, magic `0x020B` |
| Inspect canonical `backend`, `frontend`, `worker`, `runtime-manager`, `src-tauri` | **PASS** — all present; read-only |
| Identify exact provisioning/first-run mechanism | **PASS** — `runtime-manager/src/install_layout.rs`, `state.rs`, `main.rs`, `provisioning.rs`, `mariadb_bootstrap.rs`, `db_accounts.rs`, `protected_secret.rs`, `app_key.rs`, plus `C:\ApplyMate-Integration-Test\templates\*` and `ACQUISITION-MANIFEST.md` |
| Inspect R8/R11/R16 packaging rules and manifests | **PASS** — `MANIFEST.md`, `ACQUISITION-MANIFEST.md`, `templates\install-layout.txt`, `templates\required-packages.md`, `templates\runtime-config-requirements.md` |
| Verify all R20 destinations inside isolated root or dedicated R16-isolated cache | **PASS** — every write was under `C:\ApplyMate-Integration-Test\R16-Isolated\` |
| Confirm no overwrite of user data, R11/R8 files, backups, or protected files | **PASS** — destination emptiness/absence checked before each write; R11/R8 hashes unchanged |

Preflight timestamps: `2026-11-24T10:12:14Z` (R19 re-verification), `2026-11-24T10:23:39Z` (R20 preflight), `2026-11-24T10:31:57Z`–`10:45:00Z` (offline validation).

### Verified provisioning contract

Authoritative source: `runtime-manager/src/install_layout.rs`. The helper derives `install_root` from the parent directory of its own executable. Because the executable is at `R16-Isolated\install\ApplyMate.RuntimeManager.R16.exe`, the helper-valid payload root is:

```text
C:\ApplyMate-Integration-Test\R16-Isolated\install\
```

Required relative entries confirmed: `runtime\mariadb\bin\mysqld.exe`, `runtime\php\php.exe`, `runtime\python\python.exe`, `app\backend\artisan`, `app\backend\vendor\autoload.php`, `app\backend\public\index.php`, `app\backend\public\build\manifest.json`, `app\worker\main.py`, `app\worker\launcher.py`, `app\worker\protected_token.py`, `app\worker\requirements.txt`.

Supported command surface was identified in `runtime-manager/src/main.rs` and `runtime-manager/src/provisioning.rs`: 20 `PROVISION_COMMANDS`, plus `provision` and `serve`. There are no `start`, `stop`, `retry`, or `adopt` CLI commands. No command was executed.

---

## 2. Exact directories created

All paths below are under `C:\ApplyMate-Integration-Test\R16-Isolated\`.

### Contract-compliant payload locations

```text
install\runtime\
install\runtime\mariadb\               (611 files, including bin\mysqld.exe)
install\runtime\php\                   (80 files, including php.exe and ext\*)
install\runtime\python\                (1,324 files, including python.exe and Lib\site-packages)
install\runtime\chromium\              (84 files, including chrome.exe)
install\app\                           (9,618 files)
install\app\backend\                   (9,614 files)
install\app\worker\                    (4 files)
appdata\mariadb\                       (my.ini only; no logs created)
appdata\database\                      (empty; initialized on first run only)
```

### Verification/staging directories (non-contract duplicates)

These were created before the exact install-root contract was confirmed. They are retained because deletion is prohibited by this task; they are not used by the helper and must not be treated as authoritative:

```text
cache\mariadb-archive\                 (extracted archive staging)
cache\php-archive\
cache\python-archive\
cache\chromium-archive\
runtime\mariadb\, runtime\php\, runtime\python\, runtime\chromium\
app\backend\, app\worker\
database\                              (empty; superseded by appdata\database\)
```

### Files written in `config\`

| File | Purpose | Status |
|---|---|---|
| `config\my.ini` | Early non-secret staging copy from `templates\my.ini.template` | Non-contract path; retained, not authoritative |
| `config\php.ini` | Early non-secret staging copy from `templates\php.ini.template` | Non-contract path; retained, not authoritative |

`config\isolated-install.json` and `state\install.id` were **not** modified.

---

## 3. Runtime package sources and integrity evidence

Authoritative acquisition record: `C:\ApplyMate-Integration-Test\ACQUISITION-MANIFEST.md`. All archives were independently re-hashed during R20.

| Component | Archive | Expected SHA-256 | Recalculated SHA-256 | Match |
|---|---|---|---|---|
| MariaDB 10.11.20 LTS x64 | `mariadb-10.11.20-winx64.zip` | `aad30008fd9ce30c12366edc6414920d8596e69d7db94de50c63642a6e2982c3` | same | **Yes** |
| PHP 8.4.28 TS VS17 x64 | `php-8.4.28-Win32-vs17-x64.zip` | `59ccaa095d0f0c3fbb9f7e2bfd86713ebac032d5783cc22bc8934e2285629999` | same | **Yes** |
| Python 3.12.10 embeddable x64 | `python-3.12.10-embeddable-amd64.zip` | `156c7eea90d58cd7e91a23f28a0056616b13e9f4cf4901b7b99b837b7848c6da` | same | **Yes** |
| Chromium r1134 | `chromium-win64-r1134.zip` | `df4985eadc040e030fcadf678519e1acd366c718be26d5ad313b21c5462bc519` | same | **Yes** |

Official sources recorded in the acquisition manifest:

- MariaDB: `https://archive.mariadb.org/mariadb-10.11.20/winx64-packages/mariadb-10.11.20-winx64.zip`
- PHP: `https://windows.php.net/downloads/releases/php-8.4.28-Win32-vs17-x64.zip`
- Python: `https://www.python.org/ftp/python/3.12.10/python-3.12.10-embeddable-amd64.zip`
- Chromium: `https://cdn.playwright.dev/dbazure/download/playwright/builds/chromium/1134/chromium-win64.zip`

Python wheelhouse: `C:\ApplyMate-Integration-Test\packages\wheelhouse`, 19 wheels, aggregate SHA-256 of sorted `name|hash` lines `15332769377754c3a587041074e8fa4c70067706dfc89e0b76373ca00105ba38` — matches the acquisition manifest. The Python dependency set was copied from the approved R11 `site-packages` tree (package code only; no secrets) into the R16 runtime.

Not performed: GPG/Sigstore signature verification, official per-wheel PyPI digest cross-check.

---

## 4. MariaDB version and configuration verification

| Check | Result |
|---|---|
| Binary | `install\runtime\mariadb\bin\mysqld.exe` present |
| Binary size | `13,312` bytes |
| PE file/product version (read-only, not executed) | `10.11.20.0` |
| Source constant | `EXPECTED_SERVER_VERSION = "10.11.20-MariaDB"` in `runtime-manager/src/mariadb_bootstrap.rs` |
| Contract config path | `appdata\mariadb\my.ini` created from `templates\my.ini.template` |
| Bind address | `127.0.0.1` |
| Port | `3313` (within allocator range `3307..=3317`; outside rejected `3306`/`3307`) |
| Basedir | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb` |
| Datadir | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` |
| Log/pid | `appdata\mariadb\mariadb-error.log`, `appdata\mariadb\mariadb.pid` (not created) |
| XAMPP reference | None |
| Port `3306`/`3307` reference | None |
| Credential/password directive | None |
| Data directory initialized | **No** — see section 14 |
| Database started / readiness checked | **No** |

The documented initializer was deliberately **not** run: it writes outside the R16 isolated root, targets an existing shared tree, uses rejected port `3307`, and only creates system tables rather than provisioning the isolated runtime contract.

---

## 5. PHP version and extension verification

| Check | Result |
|---|---|
| Binary | `install\runtime\php\php.exe` present |
| PE file/product version (read-only, not executed) | `8.4.28` |
| Required extension DLLs | `php_bz2.dll`, `php_fileinfo.dll`, `php_mbstring.dll`, `php_openssl.dll`, `php_pdo_mysql.dll` and others present in `install\runtime\php\ext\` |
| Built-in extensions required by template | `ctype`, `dom`, `filter`, `hash`, `iconv`, `json`, `libxml`, `pcre`, `session`, `tokenizer`, `xml`, `zlib` are compiled-in PHP extensions |
| Generated `config\php.ini` | Lists the full required extension set with `extension_dir` under the isolated PHP runtime |
| Executed `php.exe -m` | **No** — executable version checks are deferred to R21 |
| Credential/API key/password directive | None in generated PHP config |

---

## 6. Python and pinned package verification

| Check | Result |
|---|---|
| Binary | `install\runtime\python\python.exe` present |
| PE file/product version (read-only, not executed) | `3.12.10` |
| `site-packages` files | `1,288` |
| `dist-info` directories | `19` |
| `fastapi` | `fastapi-0.115.0.dist-info` |
| `uvicorn` | `uvicorn-0.30.6.dist-info` |
| `playwright` | `playwright-1.47.0.dist-info` |
| `httpx` | `httpx-0.27.2.dist-info` |
| `pydantic` | `pydantic-2.9.2.dist-info` |
| `python-dotenv` | `python_dotenv-1.0.1.dist-info` |
| Transitive pins | `pydantic_core-2.23.4`, `starlette-0.38.6` present |
| `worker\requirements.txt` in payload | Exact six-pin list confirmed |
| Package installation re-run offline | **No** — source tree copied from approved R11 package set; no `pip` invocation |

---

## 7. Chromium revision verification

| Check | Result |
|---|---|
| Runtime browser | `install\runtime\chromium\chrome.exe` present, `2,583,040` bytes |
| Chrome product/file version | `129.0.6668.29` |
| Pinned Playwright browser manifest | `install\runtime\python\Lib\site-packages\playwright\driver\package\browsers.json` reports `name=chromium`, `revision=1134`, `installByDefault=true` |
| Archive revision marker | `chromium-win64-r1134.zip`, hash matched |
| Browser launched | **No** |

No official Chromium checksum or signature exists; verification is by official CDN path, archive hash, and pinned wheel revision.

---

## 8. Application payload files and build evidence

| Item | Result |
|---|---|
| Laravel backend root | `install\app\backend\` (9,614 files) |
| `artisan`, `composer.json`, `composer.lock`, `vendor\autoload.php`, `config\runtime.php` | Present |
| `public\index.php` | Present |
| Frontend production assets | `install\app\backend\public\build\` — 28 files including `manifest.json` and hashed `assets\*.js` / `*.css`; manifest SHA-256 `CC1E6E6FEE7F6C4B113C5F667C65CEA87FD1E6DB8394E55A55293D4D11F63878`, matching canonical `frontend\dist\manifest.json` and canonical `backend\public\build\manifest.json` |
| Worker payload | `install\app\worker\` — `main.py`, `launcher.py`, `protected_token.py`, `requirements.txt` |
| Excluded from payload | `.env`, `.env.example`, `*.sqlite*`, `*.log`, `node_modules`, `.git`, framework cache/session/view files |
| Plaintext `.env` files in payload | `0` |
| Compiled Laravel config cache | `install\app\backend\bootstrap\cache\config.php` absent |
| Canonical source modified | **No** — all operations on canonical directories were reads/copies only |
| Migrations run / queues processed | **No** |

Backend aggregate SHA-256 over sorted `relative-path|hash` lines: `ba6984c31f338cfd64417890325c231d4277c117f266e9ea78e8c75e238069df`  
Worker aggregate SHA-256 over sorted `relative-path|hash` lines: `089f13968e664b68d77d4778a1e18b8a624a0c75f1c3851d05394dee05cb67b1` (matches the acquisition manifest's canonical worker payload hash)

Note: the earlier staging copies at root-level `app\backend` and `app\worker` have the same content; the values above are computed from the helper-valid `install\app` tree.

---

## 9. `runtime.json` schema validation

**UNVERIFIED.** `state\runtime.json` does not exist. It is generated together with `control.token`, `install.id`, and `helper.log` by `runtime-manager/src/state.rs` when the helper's `provision` command runs. Executing the helper is prohibited by this task, so no schema validation was performed and no runtime.json was hand-authored.

---

## 10. Install identity and resource separation

| Check | Result |
|---|---|
| Install ID | `45f25f78443b8524` (unchanged) |
| ID format | Valid 16-character lowercase hex |
| Config install ID | Matches |
| Control pipe | `\\.\pipe\ApplyMate.RuntimeManager.45f25f78443b8524` (derived; not connected) |
| App Key pipe | `\\.\pipe\ApplyMate.RuntimeManager.AppKey.45f25f78443b8524` (derived; not connected) |
| Singleton mutex | `Local\ApplyMate.RuntimeManager.45f25f78443b8524` (derived; not created) |
| Live isolated pipe objects | `0` |
| R16 helper processes | `0` |
| Isolated services / scheduled tasks | `0` / `0` |
| R11 PID `15988` | Present, unchanged: `ApplyMate.RuntimeManager.R11.exe`, `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| R11 executable SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` (unchanged) |
| R8 executable SHA-256 | `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` (unchanged) |
| Git staged entries | `0` |

No attach, IPC, signal, suspend, restart, or termination was performed against PID `15988`.

---

## 11. Database isolation evidence

| Check | Result |
|---|---|
| Isolated database directory | `appdata\database\` exists, empty |
| Isolated MariaDB config | `appdata\mariadb\my.ini` with loopback `127.0.0.1`, port `3313`, isolated basedir/datadir |
| Production / XAMPP endpoint in config | None |
| Port `3306` / `3307` in config | None |
| Credentials, grants, DPAPI secrets | None created or copied |
| `mariadb-identity.json` | Absent |
| Database connection attempted | **No** |
| MariaDB initialization / start | **No** |
| Production data imported | **No** |
| Queue jobs processed | **No** |

`config\isolated-install.json` still records `provisioned=false`, `endpoint=none`, `port=null`, `credentials=none`, `xampp_connection=false`; it was not edited.

---

## 12. Missing first-run or DPAPI provisioning steps

The following require executing the R16 Runtime Manager and/or hidden stdin input. They were **not** attempted, and no bypass was created:

1. `provision` — creates `control.token`, `runtime.json`, `install.id`, and `helper.log` together. **Install-ID conflict:** because `state\install.id` already contains `45f25f78443b8524`, this command would generate a new ID and overwrite it. No supported command creates only `control.token` while preserving the existing identity.
2. `provision-worker-token`, `provision-runtime-control`, `provision-app-key` — generated CurrentUser DPAPI secrets under `state\secrets\`.
3. `provision-db-probe`, `provision-db-shutdown`, `provision-db-admin`, `provision-app-db`, `bootstrap-mariadb-root` — require hidden passwords/stdin.
4. `provision-mariadb-identity` — writes `mariadb-identity.json` using the isolated config/data paths and exact server identity `10.11.20-MariaDB`.
5. `provision-db-accounts` / `verify-db-grants` — create and verify `applymate_app`, `applymate_probe`, and shutdown accounts with grants.
6. MariaDB data-directory initialization under the isolated user-data root; no supported offline command was found that satisfies the isolation contract.
7. First-run Laravel/Worker process identity registration and runtime configuration dispatch.

All of these must be separately authorized and executed in a later live/first-run task. Secret values are not included in this report.

---

## 13. Canonical source preservation evidence

| Check | Result |
|---|---|
| Canonical directories read | `backend`, `frontend`, `worker`, `runtime-manager`, `src-tauri` |
| Canonical files written | `0` |
| Build commands run in canonical tree | `0` |
| Git staged entries before/after R20 provisioning | `0` / `0` |
| Git commit/reset/stash/push/ref mutation | None |

Read-only `git status --porcelain` shows pre-existing working-tree changes and untracked files from earlier stages; R20 did not create or modify any of them. The only repository file added by R20 is this report.

---

## 14. Exact blockers and unverified checks

| # | Blocker / unverified item | Detail |
|---|---|---|
| 1 | `control.token` and `runtime.json` absent | Creation requires executing the R16 helper; prohibited. |
| 2 | Install-ID conflict | `state.rs` generates `install.id` with `control.token`; `provision` would overwrite the R18-approved `45f25f78443b8524`. Owner decision required. |
| 3 | DPAPI secrets and APP_KEY absent | Supported provisioning requires helper execution and hidden prompts; prohibited. |
| 4 | MariaDB not initialized | No supported offline initialization within the isolated root using an allowed port. |
| 5 | DB identity/accounts/grants absent | Commands require helper execution and protected inputs. |
| 6 | `runtime.json` schema | Unverified — file absent. |
| 7 | PHP extension completeness by execution | Deferred to R21 (no `php.exe` execution). |
| 8 | Python package execution/import smoke test | Deferred to R21. |
| 9 | Chromium launch | Deferred to R21. |
| 10 | Signature verification and per-wheel PyPI digest check | Not performed; checksum/CDN evidence only. |
| 11 | `config\isolated-install.json` path inconsistency | Its `mariadb_runtime` is a `bin` directory rather than a basedir; `mariadb_config` is a directory rather than a `my.ini` file; it was not edited because overwriting existing files is prohibited. |
| 12 | Non-contract staging duplicates | Root-level `runtime\`, `app\`, `cache\`, `database\`, `config\my.ini`, `config\php.ini` remain; deletion is prohibited. They are not helper-authoritative. |

No blind retries were performed. No prohibited action was used to remove a blocker.

---

## 15. Final verdict

**PARTIAL.**

Core offline provisioning completed: verified runtimes, pinned Python packages, frontend production assets, Laravel backend payload, Python Worker payload, helper-valid install-root layout, and a contract-compliant non-secret MariaDB configuration. Identity and resource separation remain intact.

The environment is **not yet lifecycle-ready**: first-run secret/state provisioning, MariaDB initialization, and database identity/accounts require executing the R16 Runtime Manager, and the existing install ID cannot currently be preserved by the supported `provision` command. This task did not execute the helper.

---

## 16. Safety confirmation

| Item | Confirmation |
|---|---|
| R16 Runtime Manager binary | Hash unchanged: `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378`; **not executed** |
| Other helper / Runtime Manager process | None launched |
| PID `15988` | Not touched; read-only process query only |
| Live named pipes | None connected or created |
| Services / scheduled tasks / startup entries | None created or modified |
| XAMPP / production database | Not connected or modified |
| R11/R8 installations | Hashes and files unchanged |
| Credentials / DPAPI / protected configuration | Not accessed, copied, exposed, rotated, or changed |
| Backups / production dumps / queue jobs | Not accessed or processed |
| Files deleted / broad cleanup | None |
| Git state | No stage, commit, reset, stash, push, or ref mutation; staged entries `0` |
| Source code | Not modified |
| Secrets in this report | None |

**End of R20. Do not execute the R16 binary, perform live Start/Stop, run migrations, or begin R21 automatically.**
