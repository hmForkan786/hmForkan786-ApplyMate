# ApplyMate Priority 4.1.1 — Source/Git Approval and Payload Decision Register

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged)
**Mode:** Planning register. No staging, commit, acquisition, install or build.
**Evidence baseline:** Priority 4.1 Git/Payload/Provenance reports; classification 211 source + 51 test + 18 packaging = 280 required untracked files; 39,072 POC files separately excluded.

---

## 1. Exact required packaging paths (18) — all currently untracked

| Path | Purpose | Generated | Secret-bearing | Treatment | Approval |
|---|---|---|---|---|---|
| `installer/ApplyMate.nsi` | NSIS production installer source | No | No | TRACK_IN_GIT (parameterize in 4.2) | Owner (privilege/payload policy) |
| `installer/ApplyMate-UserTest.nsi` | User-level acceptance variant | No | No (hardcoded acceptance path only) | TRACK_IN_GIT or OWNER_DECISION_REQUIRED | Owner |
| `installer/ApplyMate.iss` | Corrupted Inno draft | No | No | QUARANTINE_FOR_REVIEW / retain as historical | D-09 |
| `src-tauri/Cargo.toml` | Tauri shell manifest | No | No | TRACK_IN_GIT | Code owner |
| `src-tauri/Cargo.lock` | Exact Tauri resolution (2.12.6 / 2.7.5) | Yes (must track) | No | TRACK_IN_GIT | Code owner |
| `src-tauri/tauri.conf.json` | Bundle config (`bundle.active=false`) | No | No | TRACK_IN_GIT | Owner (bundle decision) |
| `src-tauri/build.rs` | tauri-build entry | No | No | TRACK_IN_GIT | Code owner |
| `src-tauri/capabilities/default.json` | Permissions (`permissions: []`) | No | No | TRACK_IN_GIT | Code owner |
| `src-tauri/icons/icon.ico` | App icon (285,478 B) | No (source asset) | No | TRACK_IN_GIT | Code owner |
| `src-tauri/src/main.rs` | Rust entry | No | No | TRACK_IN_GIT | Code owner |
| `src-tauri/src/lib.rs` | Shell commands, backend discovery | No | No | TRACK_IN_GIT | Code owner |
| `src-tauri/src/helper_lifecycle.rs` | Helper spawn/verify | No | No | TRACK_IN_GIT | Security owner |
| `src-tauri/ui/index.html`, `src-tauri/ui/styles.css` | Stale skeleton UI | No | No | DO_NOT_INCLUDE or OWNER_DECISION_REQUIRED | Code owner |
| `src-tauri/.gitignore` | Ignore rules | No | No | TRACK_IN_GIT | Code owner |
| `runtime-manager/Cargo.toml` | Helper manifest | No | No | TRACK_IN_GIT | Code owner |
| `runtime-manager/Cargo.lock` | Exact helper deps | Yes (must track) | No | TRACK_IN_GIT | Code owner |
| `scripts/spa-checksum.mjs` | SPA checksum validator | No | No | TRACK_IN_GIT | Code owner |

## 2. Exact required source/config groups (211) — full enumeration in baseline

Full exact paths are recorded in `ApplyMate-Priority-4.1-Source-Tree-and-Git-Provenance-Audit.md` §3.1 and §6. This register records the approval-relevant groups:

| Group (exact directory) | Files | Purpose | Treatment | Approval |
|---|---:|---|---|---|
| `runtime-manager/src/` | 58 | Lifecycle, DPAPI, protected pipes, preflight | TRACK_IN_GIT | Security owner for `app_key*.rs`, `protected_secret.rs`, `runtime_secrets.rs`, `server.rs`, `auth*.rs`, `db_secret_provider.rs`, `worker_secret_provider.rs` |
| `runtime-manager/.gitignore` | 1 | Ignore rules (the reclassified file making 211) | TRACK_IN_GIT | Code owner |
| `backend/app/`, `backend/config/`, `backend/database/migrations/`, `backend/server.php` | 81 | Canonical Laravel app, AI/RBAC/runtime config, 12 migrations | TRACK_IN_GIT | Config owner for `backend/config/{runtime,updates}.php` hash/public-key keys |
| `app/`, `config/runtime.php`, `database/migrations/` | 26 + 1 + 7 | Root Laravel reference files referenced by modified tracked files | TRACK_IN_GIT only if root remains supported; else OWNER_DECISION_REQUIRED | D-02 |
| `frontend/` untracked (`src/config/api.ts`, 12 pages, 8 services, `resources/`) | 24 | Canonical Vue SPA + Tauri integration | TRACK_IN_GIT | Code owner |
| `resources/js/` | 8 | Root duplicate frontend | OWNER_DECISION_REQUIRED (likely DO_NOT_INCLUDE) | D-02 |
| `scripts/{start-dev,status-dev,stop-dev}.ps1` | 3 | Dev orchestration | TRACK_IN_GIT (dev tooling) | Code owner |
| `worker/launcher.py`, `worker/protected_token.py` | 2 | Worker launch and DPAPI token reader | TRACK_IN_GIT | Security owner |

**Do not track:** 5 generated untracked artifacts (2 setup EXEs, `tsconfig.tsbuildinfo`, `skills-lock.json`, `stop-test.log`); 39,072 POC files; `target/`, `node_modules`, `vendor`, `.venv`.

## 3. Exact required test paths (51)

Full enumeration in baseline §3.2: `backend/tests/**` (26), `runtime-manager/tests/*.rs` (14), `worker/test_control.py` + `worker/tests/*.py` (5), root `tests/**` (6). All TRACK_IN_GIT; `worker/test_control.py` contains a synthetic token literal only (name checked, no value printed). No owner decision beyond code owner.

## 4. Lockfile decisions

| Lockfile | State | Decision | Treatment |
|---|---|---|---|
| `backend/composer.lock` | tracked, clean (86 prod / 35 dev) | authoritative | KEEP_TRACKED |
| `composer.lock` (root) | tracked, clean (78 prod / 35 dev) | legacy/duplicate | OWNER_DECISION_REQUIRED — reconcile or keep legacy |
| `frontend/package-lock.json` | tracked, MODIFIED (adds `@tauri-apps/api` 2.12.5) | required for Tauri SPA | APPROVE_MODIFIED_LOCK |
| `package-lock.json` (root) | tracked, clean | legacy | OWNER_DECISION_REQUIRED |
| `src-tauri/Cargo.lock` | untracked | required | TRACK_IN_GIT |
| `runtime-manager/Cargo.lock` | untracked | required | TRACK_IN_GIT |
| `worker/requirements.txt` | tracked, clean | 6 direct pins | KEEP_TRACKED; ADD transitive pin manifest later |
| Python transitive lock / hashes | absent | required for exact reproducibility | OWNER_DECISION_REQUIRED — define manifest format |

Lock-to-manifest consistency was **NOT VERIFIED** (no Composer/Cargo/npm command run in this planning phase).

## 5. Runtime payload decisions

| ID | Component | Required version (source) | Options | Recommended | Blocks 4.2 |
|---|---|---|---|---|---|
| D-03 | PHP | 8.4.x (min 8.2; locked Symfony needs ≥8.4.1), 16 extensions, x64 TS VS17 | official 8.4.28 portable / other | official 8.4.28 portable, PHP License 3.01 notice | YES |
| D-04 | MariaDB | exact `10.11.20-MariaDB`, x64, port 3313, pinned initializer hash | official 10.11.20 winx64 / other | official 10.11.20 winx64, GPLv2 + THIRDPARTY | YES |
| D-05 | Python | 3.12 embeddable x64 + six exact pins | 3.12.10 embeddable / other | 3.12.10 + pinned wheels + transitive manifest | YES |
| D-06 | Chromium | Playwright 1.47.0 → r1134 / 129.0.6668.29; ffmpeg r1010 | bundle r1134 with vendor digest / separate install | bundle r1134 **after** vendor checksum obtained | YES |
| D-07 | WebView2 | Evergreen; min build O-B3 / mode O-B2 open | downloadBootstrapper / embedBootstrapper / offlineInstaller / fixedVersion | offlineInstaller (~127 MB) for offline reliability | YES |
| D-08 | Payload acquisition | official vendor only | in-repo reproducible script / external manual | in-repo script + manifest | YES |

## 6. Binary provenance and license decisions

| Binary class | Evidence | Missing | Treatment | Approval |
|---|---|---|---|---|
| Shell `D9070304…`, helper `40E86698…`, MariaDB initializer `736EF1E3…`, both setup EXEs | Hashes match repo records | Signature/code-signing, freshness for shell/helper/EXEs | Rebuild from current source; source files first | D-11 |
| PHP/Python/Playwright POC binaries, MariaDB 10.4.32, 10.11.20 `mysqldump.exe` | Versions + sizes measured | Recorded hashes, vendor source, license notices | STORE_AS_EXTERNAL_PAYLOAD after approval | D-03…D-05, D-09 |
| Chromium r1134 | Local archive hash `df4985…` | Vendor-published digest | REQUIRES_REPLACEMENT evidence | D-06 |
| WebView2 | none | all | external prerequisite | D-07 |
| License texts (PHP/MariaDB/Python/Playwright) | present in POC trees | assembled `legal/` notices, O-L1 legal review | assemble before packaging | D-09 |

## 7. Owner approval fields (summary)

All decisions D-01…D-12 are consolidated in `ApplyMate-Priority-4.1.1-Final-Owner-Decision-Package.md` §4. No approval was assumed or performed here.

**Status:** `BLOCKED` — exact paths and decisions defined; owner authorization still required.
