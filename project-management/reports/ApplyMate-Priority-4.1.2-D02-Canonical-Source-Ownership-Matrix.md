# ApplyMate Priority 4.1.2 — D-02 Canonical Source Ownership Matrix

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Owner decision:** D-02 APPROVED — canonical directories `backend/`, `frontend/`, `src-tauri/`, `runtime-manager/`, `worker/`; root-level legacy trees preserved.
**Mode:** Read-only documentation. No tree moved, merged, deleted, renamed or modified.

---

## 1. Ownership matrix

| Canonical directory | Component owner | Responsibility | Authoritative evidence | Legacy counterpart (preserved) |
|---|---|---|---|---|
| `backend/` | Laravel API + runtime bootstrap | Laravel 12 application: 41 migrations, 4 providers, 31 API controllers, AI/RBAC/backup/update services, `public/build` SPA host | `frontend/vite.config.ts:38`, `src-tauri/tauri.conf.json:7`, `runtime-manager/src/install_layout.rs:45`, migration/provider counts | root `app/`, `config/`, `routes/`, `database/` (12 migrations, 3 providers, 9 controllers) |
| `frontend/` | Vue 3 SPA | Canonical SPA source, Tauri API integration, build to `backend/public/build` | `frontend/package.json` (`@tauri-apps/api`), `frontend/vite.config.ts`, `frontend/package-lock.json` | root `resources/js/`, `public/build/` (stale, no `index.html`), root `package.json` |
| `src-tauri/` | Desktop shell | Tauri 2 launcher, 7 IPC commands, helper lifecycle, webview URL discovery | `src-tauri/{Cargo.toml,Cargo.lock,tauri.conf.json,src/*.rs,capabilities/default.json,icons/icon.ico}` | `src-tauri/ui/` stale skeleton contradicting current config |
| `runtime-manager/` | Rust Runtime Manager | Five-service supervision, protected pipes, DPAPI secrets, first-run provisioning, migrations, install layout | `runtime-manager/src/*.rs` (58), tests (14), `Cargo.lock` | none |
| `worker/` | Python browser worker | FastAPI worker, Playwright tasks, DPAPI token reader, launcher | `worker/{main.py,launcher.py,protected_token.py,requirements.txt}` | `worker/.venv` (dev drift), `worker/tests`, `worker/docs` |

## 2. Component dependency map

```mermaid
flowchart LR
  FE[frontend/] -->|build output| BE[backend/public/build]
  BE -->|frontendDist| TA[src-tauri/]
  TA -->|named pipe + spawn| RM[runtime-manager/]
  RM -->|php -S + artisan| BE
  RM -->|launcher.py| WK[worker/]
  WK -->|HTTP /tasks + token| BE
  BE -->|migrations| DB[(MariaDB via protected pipe)]
  RM -->|APP_KEY + DB config pipe| BE
```

Integration boundaries:
- `frontend/` → `backend/`: Vite `outDir=../backend/public/build`, `manifest.json` consumed by Laravel `@vite()`.
- `src-tauri/` → `backend/`: helper `status` yields Laravel port 8080–8090; webview loads `http://127.0.0.1:<port>/`.
- `src-tauri/` → `runtime-manager/`: `ApplyMate.RuntimeManager.exe` expected directly in install root; APPLYRM2 framed pipe.
- `runtime-manager/` → `worker/`: `<install>\runtime\python\python.exe app\worker\launcher.py`.
- `worker/` → `backend/`: HTTP POST to `/tasks` with `X-WORKER-TOKEN`.

## 3. Active references (NEWLY VERIFIED targeted scan)

| File:line | Reference | Interpretation |
|---|---|---|
| `frontend/vite.config.ts:38` | `outDir: '../backend/public/build'` | ACTIVE — canonical backend |
| `src-tauri/tauri.conf.json:7` | `frontendDist: "../backend/public/build"` | ACTIVE — canonical backend |
| `runtime-manager/src/service_spec.rs:516-527` | `runtime/mariadb/bin`, `runtime/php`, `runtime/python`, `app/backend`, `app/worker` | ACTIVE — canonical install layout |
| `runtime-manager/src/php_config.rs:795` | "bundle backend/public/build" | ACTIVE remediation text |
| `scripts/spa-checksum.mjs:7` | `../backend/public/build` | ACTIVE — canonical SPA |
| `frontend/vite.config.ts:45-46` | `resources/js/app.js`, `resources/css/app.css` | ACTIVE — these are **frontend-local** inputs (`frontend/resources/...`), not root legacy |
| `scripts/spa-checksum.mjs:43` | `resources/css/app.css`, `resources/js/app.js` | ACTIVE — frontend-local manifest keys |

## 4. Historical / ambiguous references

| Reference | Location | Assessment |
|---|---|---|
| `..\src-tauri\target\release\applymate-shell.exe`, `..\backend\*` | `installer/ApplyMate.iss:34-35` | HISTORICAL — points to canonical dirs but script is corrupted/superseded |
| `..\runtime\php|mariadb|python\*` | `installer/ApplyMate.iss:36-38` | AMBIGUOUS — references absent `runtime/` tree; not an active build |
| `src-tauri/ui/index.html` claims "Not integrated" | `src-tauri/ui/` | AMBIGUOUS — stale, not referenced by current config |
| root `public/build`, `resources/js`, root Laravel `app/` | reports and root `vite.config.js` | HISTORICAL — preserved, not packaged |
| `installer/ApplyMate-UserTest.nsi:13-15` | hardcoded acceptance payload path | AMBIGUOUS — test-only; no protected path accessed |

No active reference requires a legacy tree for a production build.

## 5. Legacy-tree preservation statement

Root-level `app/`, `bootstrap/`, `config/`, `database/`, `routes/`, `resources/`, `public/`, `vendor/`, `artisan`, `composer.*`, `package.*`, `vite.config.js`, `tsconfig.json` and `src-tauri/ui/` are historical/reference material. They are **preserved unchanged** in this phase. No move, merge, delete or rename was performed or recommended as required for D-02 validity.

## 6. D-02 acceptance assessment

| Criterion | Result |
|---|---|
| All five canonical directories documented | PASS |
| Component ownership clear | PASS |
| Active packaging references mapped | PASS |
| Legacy references identified | PASS |
| No source movement/deletion required | PASS |

**D-02 verdict:** `ACCEPTED` — canonical mapping is valid against current source and active references; ambiguous/historical references are recorded without modification.
