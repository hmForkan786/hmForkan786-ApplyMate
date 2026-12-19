# ApplyMate Runtime Payload Architecture

**Date:** 2026-11-26  
**Status:** Draft for owner review — preparation only  
**Verdict:** `PARTIAL` (architecture defined; no approved payload exists; no live/installer/release acceptance claimed)  
**Scope:** Windows x64 desktop packaging of Laravel 12, Vue 3 + TypeScript, Tauri 2, Rust Runtime Manager, MariaDB, PHP, Python + Playwright, Laravel Queue Worker, Laravel Scheduler, NSIS.

---

## 1. Purpose and boundary

This document defines the **single authoritative immutable payload layout** that a future NSIS installer must place under the application install root, and the **separate mutable user-data layout** that the Runtime Manager first-run coordinator may create later.

It is a preparation document only:

- No payload was staged, built, copied, downloaded, installed, or verified.
- No runtime process, MariaDB server, Laravel server, worker, queue worker, scheduler, or installer was started.
- No source code, configuration, `.env`, secret, certificate, database, or protected acceptance artifact was modified.
- No `.iss`/`.nsi` installer was implemented; NSIS remains the approved future target.

Earlier acceptance evidence remains separate and is not re-claimed here:

| Prior report | Prior verdict | Relevance |
|---|---|---|
| `ApplyMate-Generic-First-Run-Provisioning-Architecture.md` | `PARTIAL` | Defined generic CLI/layout contract; superseded by implementation acceptance for source state |
| `ApplyMate-Generic-First-Run-Provisioning-Implementation-Acceptance.md` | `PASS` (source/offline) | Generic first-run implementation contract and validation counts |
| `ApplyMate-Isolated-Live-Local-Runtime-Acceptance.md` | `BLOCKED` | Preflight exit `6`, `code=runtime_payload_missing`; no approved payload |
| `ApplyMate-Installer-Final-Readiness-Audit.md` | `BLOCKED` | NSIS approved but not implemented; only a malformed, untracked Inno draft exists |
| `Stage-3D-2-Desktop-Packaging-Architecture-Decisions.md` | `PASS` (decisions) | NSIS, thin shell + separate helper, WebView2 policy, legal-review gate |

---

## 2. Authoritative layout

### 2.1 Immutable install root

Policy default: `C:\Program Files\ApplyMate` (`runtime-manager/src/install_layout.rs:22`). This is a **policy constant only**. The production first-run CLI never silently selects it; `--install-root <absolute-path>` is mandatory (`runtime-manager/src/first_run_cli.rs:145-216`).

All paths below are relative to the install root.

| Relative path | Kind | Required now by `install_layout.rs` | Required by payload design | Notes |
|---|---|---:|---:|---|
| `ApplyMate.exe` | Tauri shell executable | No | Yes (installer contract) | Release artifact currently absent from tracked source; `bundle.active=false` in `src-tauri/tauri.conf.json:27-31` |
| `ApplyMate.RuntimeManager.exe` | Runtime Manager helper | No | Yes | Helper must sit directly in install root because `install_root_from_executable()` uses its parent (`install_layout.rs:138-162`) |
| `app\backend\` | Laravel 12 app, `vendor/`, built SPA | Yes (directory only) | Yes | Needs file-level checks for `artisan`, `vendor/autoload.php`, `public/index.php`, `public/build/manifest.json` |
| `app\worker\` | Python worker source | Yes (directory only) | Yes | Needs file-level checks for `main.py`, `launcher.py`, `requirements.txt` |
| `runtime\php\php.exe` | PHP CLI binary | Yes (file) | Yes | Extension directory `runtime\php\ext\` is not currently required |
| `runtime\php\ext\` | PHP extensions | No | Yes | Required for Laravel; exact extension set still pending runtime proof |
| `runtime\mariadb\` | MariaDB workdir | Yes (directory) | Yes | Also used as MariaDB process working directory by default (`install_layout.rs:508-523`) |
| `runtime\mariadb\bin\mysqld.exe` | MariaDB server | Yes (file) | Yes | Version pinned by Runtime Manager to 10.11.20-compatible artifact identity |
| `runtime\mariadb\bin\mariadb-install-db.exe` | Datadir initializer | No | Yes | Hash-pinned in `mariadb_init.rs:28-33`; required for Stage D |
| `runtime\mariadb\bin\mysql_config.pl` | Version metadata | No | Yes | Read by `PackagedArtifactVerifier` (`mariadb_init.rs:286-289`) |
| `runtime\python\python.exe` | Python runtime | Yes (file) | Yes | Embeddable candidate pending approval |
| `runtime\python\Lib\site-packages\` | Worker wheels/site packages | No | Yes | Must be built from locked wheels; no generated user data |
| `runtime\chromium\` | Playwright Chromium | No | Yes | Approved in Stage 3D-2 (O-E2); absent from current required list |
| `config\` | Non-secret templates only | No | Yes | Must contain no `.env`, credentials, tokens, or certificates |
| `legal\` | License/notice texts | No | Yes | Stage 3D-2 D5 / O-L1 requires legal review before release |
| `payload-manifest.json` | Proposed payload manifest | No | Yes (future integration) | Distinct from the existing SPA `app\backend\public\build\manifest.json`; see `ApplyMate-Runtime-Payload-Manifest-Specification.md` |

### 2.2 Mutable user-data root

Default: `%APPDATA%\ApplyMate` (`install_layout.rs:24`, `169-189`). `APPDATA` is authoritative; `USERPROFILE\AppData\Roaming` is only a portable fallback. The first-run CLI accepts an explicit absolute `--user-data-root`, but state/config/data overrides must remain inside it (`first_run_cli.rs:293-342`).

| Relative path under user-data root | Purpose | Payload? |
|---|---|---|
| `runtime-state\` | `install.id`, control token, AppKey record, DPAPI records, MariaDB identity | **Never** |
| `mariadb\my.ini` | Runtime-managed MariaDB defaults file | **Never** |
| `database\` | Generated MariaDB datadir | **Never** |
| `php\php.ini` | Runtime-managed PHP configuration | **Never** |
| `logs\`, `backups\` | Generated operational data | **Never** |

### 2.3 Separation invariant

| Plane | Owned by | Contents | Rule |
|---|---|---|---|
| Immutable install payload | NSIS installer / build pipeline | Executables, locked source, vendor runtimes, license notices, manifest | Read-only policy; no secrets; no generated user data; no database contents |
| Mutable user state | Runtime Manager first-run coordinator | Identity records, datadir, config files, logs | Created only under an approved user-data root; never inside install root |
| Runtime-managed config/identity | Runtime Manager at `--execute` time | `install.id`, control token, AppKey, DPAPI records, MariaDB identity | Generated locally; never shipped; never accepted on argv |

`reject_overlap()` rejects install/user-data overlap (`install_layout.rs:590-598`), and `validate_user_data_request()` repeats the separation check (`first_run.rs:716-726`). This separation must not be weakened by installer or manifest integration.

---

## 3. Current source contract

### 3.1 `install_layout.rs` — authoritative path resolution

Current required directories (`install_layout.rs:58-67`):

```text
runtime
runtime\mariadb
runtime\mariadb\bin
runtime\php
runtime\python
app
app\backend
app\worker
```

Current required executables (`install_layout.rs:68-72`):

```text
runtime\mariadb\bin\mysqld.exe
runtime\php\php.exe
runtime\python\python.exe
```

Validation behavior:

- Absolute path, no `..`, no UNC/prefixed root (`normalize_absolute()`, lines `568-588`).
- Install root must be a real directory and not a reparse point; canonicalized without the extended-length prefix (`canonicalize_install_root()`, lines `600-622`).
- Each required directory/file must exist and not be a reparse point; path containment is checked before access (`validate_payload()`, lines `624-670`).
- User-data root must not overlap install root and must not be a reparse point (lines `363-379`).
- Overrides are currently allowed beneath the install root's **parent** (legacy staged/v2 layouts) or beneath the user-data root (lines `381-410`). The production CLI adds a stricter user-data containment check (`first_run_cli.rs:293-306`), so this broader internal seam must not be exposed as production behavior.
- `--mariadb-runtime` remains an internal `InstallLayout` seam (`install_layout.rs:31-32`, `233-236`, `416-429`) but is **not** a first-run CLI argument (`first_run_cli.rs:145-216`).

### 3.2 `first_run_cli.rs` — generic CLI contract

```text
ApplyMate.RuntimeManager.exe first-run --install-root <absolute-path>
    [--user-data-root <path>] [--state-dir <path>]
    [--mariadb-config <file>] [--mariadb-data <dir>] [--execute]
```

- Preflight is the default and read-only; `--execute` is the only mutation opt-in (`first_run_cli.rs:1-6`, `374-399`).
- Exit codes: `0` ok, `2` invalid arguments, `3` invalid identity, `4` unsafe path, `5` state conflict, `6` preflight blocked, `7` execution failed (`first_run_cli.rs:16-22`).
- Missing payload maps to `stage=runtime_config code=runtime_payload_missing` (`first_run_cli.rs:275-284`).
- The CLI reuses `FirstRunCoordinator`; no second provisioning system is introduced (`first_run_cli.rs:344-362`).
- Status mapping: execute `InitializationCompleted` → `0`, conflict states → `5`, other → `7`; preflight `InitializationEligible` → `0`, conflicts → `5`, other → `6` (`first_run_cli.rs:420-487`).
- Failure classification: `RuntimeConfig`/`ArtifactIdentity`/`DataDirEligibility` → preflight blocked; `DatadirInitialization`/`PostInitializationVerification` → execution failed (`first_run_cli.rs:555-574`).
- No process operation emits `diag_present=false diag_missing_reason=no_process_operation`; pre-launch failures emit `diag_present=false diag_missing_reason=pre_launch_or_non_process_failure` (`first_run.rs:239-263`, `first_run_cli.rs:521-553`).
- `main.rs:34-66` dispatches only `serve`, `provision`, and `first-run`. There are **no** CLI `start`, `stop`, `retry`, or `adopt` commands; lifecycle actions exist only as authenticated IPC commands (`protocol.rs:32-47`, `server.rs:741-767`). This report does not propose adding one.

### 3.3 State and pipe identity contract

- State files under `runtime-state\`: `control.token`, `install.id`, `runtime.json`, `helper.log` (`state.rs:11-14`).
- `install.id` is a 16-character hex-compatible value (`state.rs:233-243`, `406-418`).
- Control pipe: `\\.\pipe\ApplyMate.RuntimeManager.<install_id>`; AppKey/config pipe: `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>` (`state.rs:420-426`, `server.rs:266`).
- Recovery classification reads token presence/length only, never contents; eligible results are `Conditional` or `NotEligible`, with no default strategy and no process launch (`recovery.rs:1-11`, `26-45`, `293-346`).
- MariaDB identity binding expects schema `1`, port `3313`, server identity `10.11.20-MariaDB`, matching install/user-data/config paths, and a non-empty shutdown username (`first_run.rs:812-853`, `mariadb_bootstrap.rs:20-23`).
- Port nuance: allocator and `from_layout` allow `3307..=3317`; explicit identity excludes `3307`; first-run fixes `3313`; `3306` is always forbidden (`port_alloc.rs:10-15`, `mariadb_identity.rs:73-75,120-123`, `mariadb_init.rs:23-24`).

### 3.4 Existing SPA manifest (name collision)

`runtime-manager/src/laravel_probe.rs:206-228` already reads `app\backend\public\build\manifest.json`. It requires `resources/js/app.js` and `resources/css/app.css` entries with `file`, `isEntry: true`, and validated relative paths (`laravel_probe.rs:27-31`, `600-651`); the SPA shell must contain `<div id="app">` and exactly those asset paths (`laravel_probe.rs:307-339`). The proposed payload manifest is a **separate** file at the install root; the two must never be confused or merged.

### 3.5 `mariadb_init.rs` — version/artifact gate

- Approved port: `3313` only; `3306` is rejected elsewhere by ApplyMate policy (`mariadb_init.rs:24`).
- Initializer: `runtime/mariadb/bin/mariadb-install-db.exe`, hash `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4` for the x64 10.11.20 artifact (`mariadb_init.rs:28-35`).
- Verifier checks SHA-256, PE machine `0x8664`, and packaged version metadata before any process start (`mariadb_init.rs:256-291`).
- Any MariaDB version change requires coordinated source constant/hash updates and new evidence; it is not a payload-only decision.

---

## 4. Exact mismatches and proposed corrections

No path in the table below was changed. These are the exact differences between current source and the authoritative design.

| # | Current state | Required design | Proposed correction (future, approval-gated) |
|---|---|---|---|
| M1 | `ApplyMate.exe` and `ApplyMate.RuntimeManager.exe` are not in `REQUIRED_DIRECTORIES`/`REQUIRED_EXECUTABLES` | Both must exist at install root | Add file-level requirements in `install_layout.rs` for packaged mode only; keep fixture seam intact |
| M2 | `runtime\chromium\` absent | Stage 3D-2 O-E2 requires pinned Chromium r1134 | Add directory + browser executable entries to manifest and packaged validation |
| M3 | `runtime\php\ext\`, `runtime\python\Lib\site-packages\`, `config\`, `legal\` absent | Required for Laravel, worker wheels, templates, notices | Add as required directories in packaged mode |
| M4 | `mariadb-install-db.exe` and `mysql_config.pl` absent from payload requirement | Required by `mariadb_init.rs` | Add file-level manifest entries; ensure hash/version metadata present |
| M5 | `app\backend\` and `app\worker\` checked as directories only | Must contain exact locked file sets | File inventory + SHA-256 in manifest; no directory-only trust |
| M6 | `InstallLayout` override allowance includes install-root parent | Production overrides must stay inside user-data root | Narrow to user-data root in packaged mode; preserve legacy seam for offline tests |
| M7 | `--mariadb-runtime` exists internally | CLI contract removed it | Keep internal seam only; never accept it on production first-run argv |
| M8 | Tauri `bundle.active=false`, `icon: []` | NSIS artifact required | Future owner-approved Tauri/NSIS change; not in this preparation phase |
| M9 | Only malformed Inno draft exists (`installer/ApplyMate.iss`) | NSIS is approved | Do not repair/use `.iss`; implement NSIS later or replace draft with approved `.nsi` |
| M10 | No payload manifest exists | Manifest required for build/install/first-run integrity | Add `payload-manifest.json` and validation module |
| M11 | Acquired artifacts live in protected/test trees and POC trees, not an approved repo payload | Approved immutable payload required | Build a new run-specific payload workspace under owner approval; do not reuse zero-byte stubs |
| M12 | WebView2 minimum build unresolved (O-B3), bootstrap strategy unresolved (O-B2) | Detect/bootstrap-or-block with approved minimum | Owner decision before Stage H |
| M13 | License notices not assembled | `legal\` notices required | Assemble from verified vendor license texts; legal review O-L1 |

---

## 5. Provisional version matrix

These are **candidates**, not an approved payload. "Verified" means an official source or prior accepted report was read; it does not mean the binary is staged or accepted.

| Component | Provisional candidate | Evidence | Current official observation | Constraint / status |
|---|---|---|---|---|
| MariaDB | `10.11.20` x64 (identity string `10.11.20-MariaDB`) | Stage 3C-5O records `mariadb-10.11.20-winx64.zip`, official `sha256sums.txt` match; `mariadb_init.rs` pins initializer hash and `mariadb_bootstrap.rs` pins expected identity | `mariadb.com/downloads` lists newer GA lines including `11.8.10-GA` and `13.1.2-GA`; 11.8 LTS supported to June 2028 | Candidate remains 10.11.20 because of hard-coded initializer hash/identity; newer line requires source change + tests |
| PHP | `8.4.28` TS VS17 x64 | Stage 3C-5O records `php-8.4.28-Win32-vs17-x64.zip` with official hash match | `php.net/supported-versions.php` lists branches 8.2–8.6; Laravel 12 requires PHP `>=8.2` | Candidate; extension set still needs runtime proof (`php -m`) |
| Python | `3.12.10` embeddable x64 | Stage 3C-5O records official embeddable archive hash match | `python.org/downloads/windows/` lists `3.15.2` latest and stable `3.14.10`, `3.13.17`; `3.13.17` superseded by `3.13.18` | Candidate because worker wheels are `cp312/win_amd64`; changing Python requires new wheels |
| Playwright / Chromium | `1.47.0` / `r1134` (`129.0.6668.29`) | Worker `requirements.txt`; Stage 3C-5O `browsers.json` + CDN archive hash | `playwright-python` releases list `v1.65.2` latest with Chromium `159.0.8154.6` | Candidate pinned by worker; upgrade requires requirements + browser cache + new hashes |
| Worker packages | `fastapi==0.115.0`, `uvicorn==0.30.6`, `playwright==1.47.0`, `httpx==0.27.2`, `pydantic==2.9.2`, `python-dotenv==1.0.1` | `worker/requirements.txt:1-6` | Newer upstream releases exist | Locked candidate; wheelhouse aggregate evidence in Stage 3C-5O |
| Laravel / Sanctum | `12.72.0` / `4.4.0` | `backend/composer.lock` recorded in Stage 3D-1/3D-3 | Laravel 12 docs active | Candidate; use locked production `vendor/` only |
| Tauri | `2.12` runtime, `tauri-build 2.7`, Rust `1.90` baseline | `src-tauri/Cargo.toml` recorded in Stage 3D-1 | `cargo tauri` observed as CLI `2.12.5` | Candidate; release shell not built in this phase |
| NSIS | `3.13` | `nsis.sourceforge.io/Download` lists 3.13, released 27 Sep 2026 | Official download page | Approved future installer technology; not implemented |
| WebView2 | **Pending** | Stage 3D-2 D3 says Evergreen detect/bootstrap-or-block | Official runtime page observed; distribution/EULA terms not fully verified | O-B2/O-B3 must be decided before Stage H |

### 5.1 Application-derived requirements confirmed by source inspection

- `backend/composer.json:9-15` requires PHP `^8.2`, `laravel/framework ^12.0`, `laravel/sanctum ^4.0`, `dompdf/dompdf ^3.1`, `phpoffice/phpword ^1.1`, `smalot/pdfparser ^2.13`.
- `backend/composer.lock` locks `laravel/framework v12.72.0`, `laravel/sanctum v4.4.0`, `dompdf/dompdf v3.1.6`, `phpoffice/phpword 1.1.0`, `smalot/pdfparser v2.13.1`.
- Composer hard requirements include `ext-ctype`, `ext-filter`, `ext-hash`, `ext-mbstring`, `ext-openssl`, `ext-session`, `ext-tokenizer`; Dompdf adds `ext-dom`; PhpWord adds `ext-json`, `ext-xml`; PDF parser adds `ext-iconv`, `ext-zlib`. `ext-pdo` is suggested; `ext-gd`, `ext-zip` are suggestions only.
- `runtime-manager/src/php_config.rs:18-42` approves PHP 8.4 target and a fixed **16-extension** allowlist: `ctype, dom, fileinfo, filter, hash, iconv, json, libxml, mbstring, openssl, pcre, session, tokenizer, xml, zlib, pdo_mysql`. `pdo_mysql` is mandatory for MariaDB (`php_config.rs:367-369`, `447-459`; `backend/config/database.php:60,80`).
- Representative POC `php.ini` files enable a broader set (`curl`, `gd`, `intl`, `mysqli`, `soap`, `sqlite3`, `xsl`, `zip`, etc.) and point `extension_dir` at a stale POC2 path. The packaged candidate must use the confined generated config, not a raw POC ini. This is a mismatch to resolve in Stage A/B, not a payload to copy.
- `worker/requirements.txt:1-6` pins the six worker packages; `runtime-manager/src/python_config.rs:21-28` mirrors the same pins.
- `worker/launcher.py:32-62` requires `--state-dir`, allows loopback only, and launches Uvicorn programmatically with `main:app`. Worker ports are `8100-8110` in both PHP (`RuntimeConfigClient.php:23-24,100`) and helper (`port_alloc.rs:15`).
- `src-tauri/Cargo.toml` records `rust-version = "1.90"`, `tauri = "2.12"`, `tauri-build = "2.7"`. `src-tauri/src/lib.rs:13-47,88-197` implements six invoke commands, while `src-tauri/capabilities/default.json:4-6` still describes the R3C-1 empty-permission shell; capability metadata must be reconciled in the later Tauri/NSIS task.

---

## 6. Dependency and compatibility rules

1. **MariaDB ↔ Runtime Manager:** version metadata and initializer hash are source constants; payload and source must be upgraded together.
2. **PHP ↔ Laravel:** PHP `>=8.2`, target 8.4; the 16-extension allowlist in `php_config.rs:25-42` includes every hard Composer requirement plus `pdo_mysql`. Required extensions must be demonstrated by candidate `php.exe -m`, not inferred from archive contents or POC ini files. `gd` is a Composer suggestion only and remains open.
3. **Python ↔ Worker wheels:** wheels are `cp312/win_amd64`; keep Python `3.12.x` unless the locked wheelhouse is regenerated and re-verified.
4. **Playwright ↔ Chromium:** revision comes from the installed Playwright version; do not mix `1.47.0` with `r1134` unless `browsers.json` confirms it.
5. **Tauri ↔ WebView2:** minimum build is unresolved; "WebView2 present" is not sufficient until O-B3 is decided.
6. **NSIS ↔ manifest:** installer must verify the manifest before writing files; it must not trust an unverified payload or fall back to a development tree.
7. **No XAMPP substitution:** no XAMPP binary, config, port 3306 database, or Apache/PHP setting may be used as payload or compatibility shortcut.

---

## 7. Verified official sources

| Source | URL | Verified fact | Limitation |
|---|---|---|---|
| MariaDB downloads | `https://mariadb.com/downloads` | Windows x64 GA options include 13.1.2, 12.3.4, 11.8.10, 11.4.14, 10.11.20 | Version selection still owner-gated |
| MariaDB 11.8 notes | `https://mariadb.com/docs/release-notes/community-server/11.8/what-is-mariadb-118` | 11.8.10 Stable (GA), released 16 Nov 2026, LTS maintained to June 2028 | Does not override Runtime Manager 10.11 pin |
| MariaDB licensing | `https://mariadb.com/docs/general-resources/community/community/faq/licensing-questions/mariadb-licenses` | Server GPLv2; full license text reproduced | Notice assembly/legal review pending |
| PHP supported versions | `https://www.php.net/supported-versions.php` | Branches 8.2–8.6 with support windows | Exact candidate extension list not extracted |
| Laravel deployment | `https://laravel.com/docs/12.x/deployment` | PHP `>=8.2`; visible extensions include Ctype, cURL, DOM, Fileinfo | Full extension set pending runtime proof |
| PHP license/manual install | `https://www.php.net/license/`, `https://www.php.net/manual/en/install.windows.manual.php` | Official license and Windows manual-install pages exist | License notice text must be assembled from official source |
| Python downloads | `https://www.python.org/downloads/windows/` | Official Windows releases listed; 3.15.2 latest Python 3 release | Candidate 3.12.10 from earlier acquisition evidence, not from this page snapshot |
| Python license | `https://docs.python.org/3/license.html` | PSF License Version 2 and incorporated-software licenses | `https://www.python.org/license/` returned 404; do not cite it |
| Playwright releases | `https://github.com/microsoft/playwright-python/releases` | v1.65.2 latest; Chromium `159.0.8154.6` observed | Candidate remains locked 1.47.0/r1134 |
| Playwright browsers | `https://playwright.dev/python/docs/browsers` | `playwright install` documented | Browser cache must be pinned and hashed |
| Playwright license | `https://raw.githubusercontent.com/microsoft/playwright-python/main/LICENSE` | Apache License 2.0 | Notice file still to be assembled |
| Laravel license | `https://raw.githubusercontent.com/laravel/framework/12.x/LICENSE.md` | MIT | Composer transitive notices pending |
| NSIS download | `https://nsis.sourceforge.io/Download` | NSIS 3.13 released 27 Sep 2026 | Compiler not installed in this environment |
| NSIS license | `https://nsis.sourceforge.io/Docs/AppendixI.html` | zlib/libpng base; bzip2 and LZMA/CPL exceptions | Legal review O-L1 pending |
| WebView2 runtime | `https://developer.microsoft.com/en-us/microsoft-edge/webview2/consumer/` | Official runtime source observed | Exact redistribution/bootstrap terms pending; distribution URL fetch returned 404 in this phase |
| Tauri distribution | `https://v2.tauri.app/distribute/`, `https://v2.tauri.app/distribute/windows-installer/` | Official Windows installer documentation exists | Full details truncated in capture; NSIS decision comes from Stage 3D-2 |

---

## 8. Security invariants

- Payload contains **no** `.env`, token, password, certificate, private key, DPAPI record, database file, log, cache, user file, or test database.
- Install root and user-data root remain distinct and non-overlapping; reparse points are rejected.
- Named pipes remain authenticated and install-id scoped:
  - control: `\\.\pipe\ApplyMate.RuntimeManager.<install_id>`
  - AppKey: `\\.\pipe\ApplyMate.RuntimeManager.AppKey.<install_id>`
- Laravel `runtime.local_fallback` stays disabled; `bootstrap/cache/config.php` stays absent.
- MariaDB remains loopback-only; `3313` is the narrow initializer port; `3306` and XAMPP are never used.
- Validation fails closed: no fallback to unverified paths, zero-byte stubs, development roots, or acquired protected artifacts.
- Lifecycle actions remain authenticated IPC commands only; no CLI `start`/`stop`/`retry`/`adopt` is added by payload integration.
- Installer may place immutable files only; it must not create, read, or overwrite user identity/state.

---

## 9. Future Runtime Manager integration seam

Integration is proposed only; no code was changed.

1. Add a dedicated `payload_manifest` module that parses/validates `payload-manifest.json` with schema `1.0`.
2. Extend packaged-mode `validate_payload()` to verify the manifest after path/reparse checks and before first-run state checks.
3. Preserve the existing legacy isolated fixture seam so offline tests continue to exercise path/lifecycle behavior without a full payload.
4. Map failures to existing secret-free first-run stages/codes; never fall back to a directory-only pass when a manifest is present but invalid.
5. Do not alter lifecycle behavior, process ownership, activity gates, AppKey channel, shutdown policy, or fail-closed rules.

Manifest requirements are specified in `ApplyMate-Runtime-Payload-Manifest-Specification.md`; build/verification workflow in `ApplyMate-Runtime-Payload-Build-and-Verification-Plan.md`.

---

## 10. Open decisions

- Owner approval of exact versions/hashes in §5.
- PHP extension set proof on the final candidate binary.
- WebView2 minimum build (O-B3) and offline bootstrap strategy (O-B2).
- License-notice authority and evidence (O-L1), including transitive Composer/npm/Python notices.
- Signing/certificate owner and workflow (O-J1); updater policy (NEW-1).
- Whether to replace the untracked Inno draft with an approved NSIS script in the later installer task.
- Final decision on manifest filename/location and packaged-mode enforcement point.

---

## 11. Conclusion

The authoritative layout, mismatch register, source contract, version candidates, official sources, and integration seam are now documented. An approved immutable payload still does not exist; therefore Stages A–H remain unexecuted and no live, installer, or release acceptance is claimed.
