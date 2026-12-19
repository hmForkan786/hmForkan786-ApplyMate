# ApplyMate Priority 4.1 — Source Tree and Git Provenance Audit

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Repository state:** branch `main`; 249 porcelain entries (88 modified tracked, 161 untracked collapsed); 0 staged; 370 tracked files; ~12.55 GB free; no LFS/submodules.
**Mode:** Read-only audit. No file modified, staged, committed, cleaned, reset or removed.

---

## 1. Baseline evidence (captured at audit start)

| Item | Value |
|---|---|
| Repository root | `C:\xampp\htdocs\Laravel\ApplyMate` |
| Branch / HEAD | `main` / `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` |
| Tracked files (`git ls-files`) | 370 |
| Porcelain entries | 249 (88 modified tracked + 161 untracked collapsed) |
| `-uall` untracked excluding POC tree | 764 individual files |
| `project-management/poc/runtime/**` untracked | 39,072 files (generated POC/opcache/data; long-path warnings) |
| Staged | 0 |
| Disk | ~12.55 GB free |
| `.gitmodules` / LFS / submodules | absent |
| Git config local | no submodule/LFS entries |

No attempt was made to clean the tree.

---

## 2. Authoritative source trees (revalidated)

| Component | Authoritative tree | Evidence | Status |
|---|---|---|---|
| Laravel backend | `backend/` | 41 migrations vs 12 at root; 4 providers vs 3; 31 API controllers vs 9; `frontend/vite.config.ts:38` → `backend/public/build`; `src-tauri/tauri.conf.json:7` → same; `runtime-manager/src/install_layout.rs:45` → `app\backend` | IMPLEMENTED |
| Vue frontend | `frontend/` | `frontend/package.json` includes `@tauri-apps/api`; `frontend/vite.config.ts` builds to `backend/public/build`; root `package.json` lacks Tauri API | IMPLEMENTED |
| Desktop shell | `src-tauri/` | `src-tauri/src/lib.rs`, `helper_lifecycle.rs`, `tauri.conf.json` | IMPLEMENTED in source, UNTRACKED |
| Runtime Manager | `runtime-manager/` | 58 source files, 14 tests, `Cargo.toml`/`Cargo.lock` | IMPLEMENTED, UNTRACKED |
| Python worker | `worker/` | `main.py` tracked/modified; `launcher.py`, `protected_token.py` untracked | PARTIAL, UNTRACKED |
| Installer | `installer/` | NSIS + Inno sources, two setup EXEs | PARTIAL, UNTRACKED |

Root Laravel/frontend trees are stale duplicates and must not be packaged. `backend/public/build` (44 files, 570,626 B, has `index.html`) is the shipping SPA; `public/build` (14 files, 339,447 B, no `index.html`) and `frontend/dist` (28 files, no `index.html`) are stale.

---

## 3. Untracked source inventory (classification)

Counts cover 764 non-POC untracked files.

| Class | Count | Grouping |
|---|---:|---|
| REQUIRED_SOURCE | 211 | `runtime-manager` 59, `backend` 81, `app` 26, `frontend` 24, `resources` 8, `database` 7, `config` 1, `scripts` 3, `worker` 2 |
| REQUIRED_TEST | 51 | `backend/tests` 26, `runtime-manager/tests` 14, `worker/tests` 4 + `test_control.py`, root `tests` 6 |
| REQUIRED_PACKAGING | 18 | `src-tauri` 12, `installer` 3, `runtime-manager` 2 (`Cargo.toml`, `Cargo.lock`), `scripts/spa-checksum.mjs` |
| GENERATED_ARTIFACT | 5 + 39,072 POC | 2 setup EXEs, `tsconfig.tsbuildinfo`, `skills-lock.json`, `stop-test.log`; POC runtime tree |
| HISTORICAL_EVIDENCE | 303 | 279 reports, 12 docs, 7 inventory, 3 backups, 1 baseline, `worker/docs/health-ready-token.md` |
| OPTIONAL | 176 | `.opencode/skills` 172, `.agents/skills` 4 |
| UNKNOWN | 0 | after classification |

Critical exact paths (representative, all verified untracked):
- `installer/ApplyMate.nsi`, `installer/ApplyMate-UserTest.nsi`, `installer/ApplyMate.iss`
- `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, `src-tauri/build.rs`, `src-tauri/src/{lib.rs,helper_lifecycle.rs,main.rs}`, `src-tauri/capabilities/default.json`, `src-tauri/icons/icon.ico`
- `runtime-manager/Cargo.toml`, `runtime-manager/Cargo.lock`, `runtime-manager/src/*.rs` (58 files including `install_layout.rs`, `server.rs`, `first_run_complete.rs`, `protected_secret.rs`, `app_key_auth.rs`, `php_config.rs`, `python_config.rs`, `mariadb_init.rs`)
- `worker/launcher.py`, `worker/protected_token.py`, `worker/test_control.py`, `worker/tests/*.py`
- `backend/config/{ai_safety,rbac,runtime,updates}.php`, `backend/server.php`, 12 untracked backend migrations, untracked backend AI/email/RBAC services and controllers
- `frontend/src/config/api.ts`, 12 untracked frontend pages, 8 untracked services
- `scripts/{start-dev,status-dev,stop-dev}.ps1`
- Lockfiles `src-tauri/Cargo.lock` and `runtime-manager/Cargo.lock` (exact resolutions, untracked)

---

## 4. Modified tracked files (88)

All 88 categories appear **required for current application behavior**; reverting would break references to untracked classes/config:

- **Build/install-critical (22):** `.env.example` files, `frontend/package.json`, `frontend/package-lock.json` (adds `@tauri-apps/api` 2.12.5), `frontend/vite.config.ts`, `tsconfig.json`, root/backend `bootstrap/{app,providers}.php`, `backend/config/{ai,app,services}.php`, root/backend `routes/api.php`, `backend/resources/views/app.blade.php`, `frontend/index.html`, `frontend/src/bootstrap.ts`, `worker/main.py`, `README.md`.
- **Test alignment (4):** AI/BrowserAutomation/TransportSurface tests.
- **Application/runtime consistency (62):** controllers, models, providers, services, AI adapters, frontend pages/services/router/stores, root `resources/js` duplicates.

No secret values were printed; `.env.example` files contain key names/placeholders only.

---

## 5. Git reproducibility assessment

| Component | Classification | Reason |
|---|---|---|
| Backend Laravel | REQUIRES_UNTRACKED_SOURCE | HEAD lacks controllers/models/providers/migrations referenced by modified tracked files |
| Vue SPA | REQUIRES_UNTRACKED_SOURCE + REQUIRES_APPROVED_EXTERNAL_INPUT | 24 untracked sources, modified lock; npm external |
| Python worker | REQUIRES_UNTRACKED_SOURCE + REQUIRES_LOCAL_ENVIRONMENT | `launcher.py`/`protected_token.py` untracked; DPAPI token not in Git |
| Runtime Manager | REQUIRES_UNTRACKED_SOURCE + REQUIRES_APPROVED_EXTERNAL_INPUT | 58 sources + lock untracked; accepted binary in ignored `target/` |
| Tauri shell | REQUIRES_UNTRACKED_SOURCE | whole `src-tauri/` untracked |
| Installer scripts | REQUIRES_UNTRACKED_SOURCE + REQUIRES_APPROVED_EXTERNAL_INPUT | payload path external; compiler/signing open |
| Setup EXEs | NOT_REPRODUCIBLE | stale payload, unsigned, no manifest |
| Lockfiles | mixed | root `composer.lock`, `backend/composer.lock`, root `package-lock.json`, `worker/requirements.txt` tracked; `frontend/package-lock.json` modified; both `Cargo.lock` untracked |
| Payload binaries / secrets | REQUIRES_APPROVED_EXTERNAL_INPUT | PHP/MariaDB/Python/Chromium/WebView2, APP_KEY, DPAPI records, OAuth/AI keys |

**Clean checkout verdict:** a fresh `main@a5c885b` checkout **cannot** reproduce the installer inputs. No LFS/submodule fallback exists. Even after versioning all source, an approved external payload build and protected secrets are still required.

---

## 6. Source files that should eventually become tracked (approval list)

| Group | Exact paths / pattern | Purpose | Secret names | Generated | Git-suitable | Approval |
|---|---|---|---|---|---|---|
| Packaging (18) | `installer/ApplyMate.nsi`, `installer/ApplyMate-UserTest.nsi`, `installer/ApplyMate.iss`, `src-tauri/{Cargo.toml,Cargo.lock,build.rs,tauri.conf.json,capabilities/default.json,icons/icon.ico,src/main.rs,src/lib.rs,src/helper_lifecycle.rs,ui/index.html,ui/styles.css,.gitignore}`, `runtime-manager/{Cargo.toml,Cargo.lock}`, `scripts/spa-checksum.mjs` | Installer/shell/helper build | none | Cargo.lock yes (must track) | yes after `.iss` repair | Owner (privilege/payload/signing policy) |
| Runtime Manager source (58) | `runtime-manager/src/*.rs` | Lifecycle, DPAPI, pipes, preflight | `APP_KEY`, `TOKEN`, `SECRET` names only | no | yes | Explicit security/owner approval for `app_key*.rs`, `protected_secret.rs`, `runtime_secrets.rs`, `server.rs`, `auth*.rs`, `db_secret_provider.rs`, `worker_secret_provider.rs` |
| Worker helpers | `worker/launcher.py`, `worker/protected_token.py`, `worker/test_control.py`, `worker/tests/*.py` | Launcher + DPAPI token reader | synthetic test token only | no | yes | Code owner |
| Backend/runtime source | `backend/app/**`, `backend/config/{ai_safety,rbac,runtime,updates}.php`, `backend/database/migrations/*`, `backend/server.php`, `frontend/src/**`, `resources/js/**`, `scripts/*.ps1`, root `config/runtime.php`, root `app/**`, root `database/migrations/**` | Current app behavior | key names only | no | yes | Code owner; config owner for hash/public-key config keys |
| Tests (51) | `backend/tests/**`, `runtime-manager/tests/*.rs`, `worker/tests/*.py`, root `tests/**` | Evidence | none real | no | yes | Code owner |
| Modified tracked (88) | all listed in §4 | Current app/build | placeholders only | one lock generated-but-required | yes | Code/config owner |

**Do not track:** installer `*.exe`, `src-tauri/target/**`, `runtime-manager/target/**`, `worker/.venv/**`, `backend/vendor/**`, `node_modules/**`, `project-management/poc/runtime/**`, `tsconfig.tsbuildinfo`, `skills-lock.json`, `stop-test.log`.

---

## 7. Risk assessment

- CRITICAL: clean checkout cannot reproduce installer; required sources never committed.
- HIGH: two Rust lockfiles untracked; frontend lock modified; dual Composer/npm roots.
- HIGH: `.iss` corrupted tail; installers stale/unsigned.
- MEDIUM: 39,072 POC files inflate traceability and cause long-path warnings.

## 8. Unverified items

No clean clone was created; no commit history reconstruction beyond read-only `git log`/`ls-files`; no secret values read; no binary execution.

## 9. Recommended action

Owner approves versioning of the listed sources, then commits them in logical groups without secrets or generated artifacts. No staging was performed in this audit.

**Gate verdict:** `FAIL` — Git provenance does not support reproducible installer builds.
