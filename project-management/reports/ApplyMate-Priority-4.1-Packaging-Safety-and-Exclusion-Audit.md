# ApplyMate Priority 4.1 — Packaging Safety and Exclusion Audit

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Repository state:** 249 dirty entries, 0 staged, ~12.55 GB free.
**Mode:** Read-only. No installer script edited, no build, no deletion.

---

## 1. Files inspected

`installer/ApplyMate.nsi`, `installer/ApplyMate-UserTest.nsi`, `installer/ApplyMate.iss`, `runtime-manager/src/{install_layout.rs,first_run_complete.rs,first_run_cli.rs,python_config.rs,php_config.rs}`, `scripts/{start-dev.ps1,status-dev.ps1,stop-dev.ps1,spa-checksum.mjs}`, `backend/composer.json`, `frontend/package.json`, `frontend/vite.config.ts`, `src-tauri/tauri.conf.json`, plus design reports `Stage-3D-1/2`, `Stage-H-Phase-0-Read-only-Preflight.md`, `ApplyMate-Runtime-Payload-Manifest-Specification.md`.

---

## 2. Installer script findings

| Script | Finding | Evidence |
|---|---|---|
| `ApplyMate.nsi` | Parameterized payload path (good), but `File /r "${PAYLOADDIR}\*.*"` copies everything | lines 16-18, 52 |
| | Per-machine admin default and `RequestExecutionLevel admin` | 20-22, 31 |
| | Uninstall uses `RMDir /r "$INSTDIR"`; comment preserves `%APPDATA%` but no helper stop/activity gate, no manifest-driven removal | 56-61 |
| | No hash/signature/version verification | entire file |
| `ApplyMate-UserTest.nsi` | Hardcoded machine-specific `PAYLOADDIR` under acceptance path and `$LOCALAPPDATA` install dir | 13-19 |
| | Same unbounded `File /r *.*`; writes unverified literal `version.txt` | 39, 41-45 |
| | User-level elevation; uninstall does not document data preservation | 28, 50-53 |
| `ApplyMate.iss` | Superseded draft; admin; references `..\backend\*` and nonexistent `..\runtime\php|mariadb|python\*` with `recursesubdirs` | 1-2, 24, 35-38 |
| | **Corrupted tail:** lines 56-62 contain embedded assistant reasoning/analysis text and a report path — not valid Inno source | 56-62 |
| | Uninstall deletes only logs/cache, not manifest-driven | 47-49 |

No script performs DB provisioning, migrations or service start — those are deliberately delegated to Runtime Manager first-run.

---

## 3. Wildcard rule risk analysis

| Rule | Location | Dangerous classes potentially included (local examples, names only) |
|---|---|---|
| `File /r "${PAYLOADDIR}\*.*"` | `ApplyMate.nsi:52` | `.env` files (root/backend/frontend/worker), `database.sqlite`, `laravel.log`, `bootstrap/cache/packages.php`, `.phpunit.result.cache`, `node_modules/`, historical setup EXEs, `project-management/reports/*.md`, `.git/` |
| `File /r "${PAYLOADDIR}\*.*"` | `ApplyMate-UserTest.nsi:39` | Same; default staging is stale historical payload, so stale/foreign content is already baked in |
| `Source: "..\backend\*" recursesubdirs` | `ApplyMate.iss:35` | `backend/.env`, `backend/database/database.sqlite`, logs, caches, dev vendor (PHPUnit/Pint), tests |
| `Source: "..\runtime\mariadb\*" recursesubdirs` | `ApplyMate.iss:37` | datadir `*.ibd`, backups `data_backup_*`, `my.ini`, logs — user data that must never ship |
| `Source: "..\runtime\python\*" recursesubdirs` | `ApplyMate.iss:38` | `.venv`, `__pycache__`, `*.pyc`, browser profiles, AI models |

`runtime-manager/src/install_layout.rs::validate_payload()` (618-668) is a **minimum-existence check only**: it verifies eight required directories and three executables, rejects traversal/reparse points, but does not reject extra files. A staging tree containing secrets or user data passes validation.

---

## 4. Exclusion coverage audit

| Class to exclude | Coverage | Evidence / local examples |
|---|---|---|
| `.env`, `.env.*` | NOT COVERED (design only) | `Stage-3D-2…:133,195,198`; `.gitignore:9-11`; local root/backend/frontend/worker `.env` + `.env.example` |
| API keys / OAuth tokens | NOT COVERED | `status-dev.ps1:69-75` masks display only; no packaging rule |
| Encryption keys | NOT COVERED | Generated into DPAPI at `first_run_complete.rs:653-659`; no packaging rule |
| Private certs/keys | NOT COVERED | Wildcards would include `*.pem`/`*.key`; POC has `cacert.pem` (public CA bundle, name only) |
| Database files | NOT COVERED | `database/database.sqlite`, POC `mariadb/data/*.ibd` |
| User data / DPAPI records | DESIGN ONLY | `install_layout.rs:10-12,51-56`; `ApplyMate.nsi:57-58`; no allowlist gate |
| Logs | NOT COVERED (uninstall-only rule) | `backend/storage/logs/laravel.log`, `runtime-manager/stop-test.log` |
| Backups | NOT COVERED | POC `data_backup_*`, SQL dumps |
| Temp files | NOT COVERED | first-run temp files removed by code, not by packaging |
| Caches | NOT COVERED (uninstall-only) | `bootstrap/cache/packages.php`, `.phpunit.result.cache`, POC opcache dumps |
| Test DBs | NOT COVERED | `backend/database/database.sqlite` |
| Dev dependencies | NOT COVERED | `composer.json:17-25`, `frontend/package.json:17-23`; no `--no-dev` packaging script |
| `node_modules` | NOT COVERED | `.gitignore:2` only |
| Source maps | PARTIALLY COVERED (SPA only) | `spa-checksum.mjs:29` rejects `*.map`; `vite.config.ts:41 sourcemap:false` |
| PHPUnit artifacts / coverage | NOT COVERED | `.phpunit.result.cache`, `phpunit.xml` |
| Browser profiles | NOT COVERED | Chromium payload approved but no profile exclusion |
| AI models | NOT COVERED | none found locally, but no rule |
| Local runtime state | DESIGN ONLY | POC `mariadb/data/`, `%APPDATA%` outside payload by design |
| Historical evidence | NOT COVERED | 279 reports; `.iss:19` even outputs into `project-management/builds` |
| `.git` metadata | NOT COVERED | `.git/` would be swept by wildcard staging |

Only source maps have an executable content rule, and only for SPA output.

---

## 5. Component → source → staging → destination mapping

| Component | Authoritative source | Build output | Staging | Install destination | Exclusions |
|---|---|---|---|---|---|
| Desktop shell | `src-tauri/` | `target/release/appmate-shell.exe` | external staged payload | `ApplyMate.exe` | `.pdb`, `.d`, `.rlib`, `target/` |
| Helper | `runtime-manager/` | `target/release/appmate-runtime-manager.exe` renamed | staging root | `ApplyMate.RuntimeManager.exe` | tests, `target/`, acceptance paths |
| Laravel backend | `backend/` | none (`composer --no-dev`) | `app/backend` | `$INSTDIR\app\backend` | `.env*`, sqlite, logs, cache, tests, dev vendor |
| SPA | `frontend/` | `backend/public/build` | `app/backend/public/build` | same | `*.map`, empty assets |
| Python worker | `worker/` | source | `app/worker` | same | `.env*`, `.venv`, `__pycache__`, tests |
| PHP/MariaDB/Python/Chromium runtimes | external | acquired | `runtime/...` | `$INSTDIR\runtime\...` | data dirs, logs, my.ini, caches |
| User data | **not packaged** | `%APPDATA%\ApplyMate` | none | preserved on uninstall | never appear in staging |

---

## 6. Proposed allowlist structure (not implemented)

1. Build staging from scratch in a new unique directory; never copy the repository root.
2. Generate `allowlist.json` with relative path, source path, SHA-256, classification and destination; reject unexplained files.
3. Positive allowlist scoped to: root EXEs + manifest/version; `app/backend` explicit dirs with production-only vendor; `app/worker` 4 files; `runtime/php|mariadb|python` explicit binaries/libraries (MariaDB `bin/**`, `share/**` only).
4. Defense-in-depth denylist regexes for `.env`, `*.key|pem|crt|pfx`, `*.sqlite|db|ibd|log|bak|tmp|map|pdb|rlib|gguf|onnx`, and directories `.git|node_modules|.venv|__pycache__|tests|coverage|project-management|installer|storage/logs|bootstrap/cache`.
5. Required-file gate mirroring `install_layout.rs:58-72` plus `python_config.rs:445-479` and `php_config.rs:708-739`.
6. Manifest gate: SHA-256 per file, exact file count, no extras.
7. Replace NSIS `File /r` with generated explicit `File` directives; verify installed hashes before finish page.
8. Uninstall: manifest-driven removal, helper stop with activity gates, explicit preservation of `%APPDATA%`, no blanket `RMDir /r` on user-influenced paths.
9. Version/signing metadata and code signing.
10. Quarantine corrupted `ApplyMate.iss:56-62` before any build.

---

## 7. Risk assessment

- CRITICAL: wildcard packaging can include secrets/user data; no executable exclusion rules.
- HIGH: corrupted Inno source; hardcoded paths; no hash/signature gate; uninstall lacks drain.
- MEDIUM: `validate_payload()` minimum-only check gives false assurance.

## 8. Unverified items

No installer compiled; no payload staging created; no protected path accessed; no secret values read.

## 9. Recommended action

Implement allowlist-based staging with manifest and hash gates; repair/quarantine installer scripts; preserve current data-preservation behavior.

**Gate verdict:** `FAIL` — packaging cannot currently exclude secrets/user data reliably.
