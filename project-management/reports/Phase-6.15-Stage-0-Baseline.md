# Phase 6.15 — Stage 0 Baseline

## Objective

Record the actual repository, test and environment baseline before any Phase 6.15
change, so later acceptance claims can be compared against measured evidence.

## Repository identity

| Item | Value |
|---|---|
| Project root | `C:\xampp\htdocs\Laravel\ApplyMate` |
| Branch | `main` |
| HEAD commit | `a5c885b` |
| Working tree entries | 145 (93 untracked, 52 modified) |
| Phase 6.14 remediation | present, uncommitted |
| Protected resources touched | none |

The 145 working-tree entries are pre-existing Phase 6.12–6.14 work plus user
files. No reset, clean, checkout or history rewrite was performed.

## Environment baseline

| Component | Version / State |
|---|---|
| OS | Microsoft Windows 11 Pro |
| PHP | 8.4.24 (CLI, ZTS, VC++ 2022 x64) |
| Node.js / npm | v24.19.0 / 11.17.0 |
| Rust / Cargo | 1.100.0 / 1.100.0 |
| Python (worker venv) | 3.14.7 |
| GPU reported by Windows | Intel(R) UHD Graphics 630 |
| MariaDB port 3306 | listening (protected — not used) |
| Port 8000 | in use by a pre-existing process (not used for acceptance) |
| Ports 8100 / 8137 / 8138 / 3313 | free before acceptance |
| Ollama port 11434 | not listening |
| OpenRouter / OpenAI keys in `backend/.env` | absent |

## Baseline test results (executed)

### Backend (Laravel)

Command (from `backend/`, disposable local fallback enabled):

```powershell
$env:APPLYMATE_ALLOW_LOCAL_DATABASE_FALLBACK='true'
php -d opcache.enable_cli=0 artisan test
```

Result: **305 passed, 1770 assertions, 58.91 s, exit 0.**

### Python worker

Command (from `worker/`):

```powershell
.\.venv\Scripts\python.exe -u -m unittest discover -s tests
```

Result after the Stage 0 defect fix: **41 tests, OK, 0.534 s.**

Before the fix the suite hung and leaked a live Uvicorn server on port 8100.
Root cause: `worker/tests/test_launcher.py` patched `uvicorn.run`, but the
launcher now builds `uvicorn.Config` + `uvicorn.Server` itself (to keep a
graceful-control handle). The tests therefore executed a real server. The test
file was rewritten to patch the actual launch surface (`uvicorn.Config`,
`uvicorn.Server`, `set_control_server`) and to assert loopback enforcement,
argv handling and exact call kwargs. No production worker code changed.

### Rust / Runtime Manager

Command (from `runtime-manager/`):

```powershell
cargo test --offline --no-fail-fast
```

Result: **822 tests passed across 16 test binaries, 0 failed, exit 0.**
Two non-fatal `unused variable` warnings were observed (`status`, `keys`).

### Tauri desktop shell

- `src-tauri/target/release/applymate-shell.exe` exists: 8,958,464 bytes,
  built 2026-11-27 12:37:32.
- Command inventory is exactly six custom commands:
  `runtime_status`, `runtime_preflight`, `runtime_health`, `runtime_logs`,
  `runtime_start`, `runtime_stop`.
- `src-tauri/capabilities/default.json` grants no plugin/window permissions.
- `src-tauri/tauri.conf.json`: `bundle.active = false`, `icon = []`,
  `frontendDist = ../backend/public/build`.

### Frontend

Command (from `frontend/`):

```powershell
npm run build
```

Result: **PASS, built in 4.78 s**, output `backend/public/build/`.

No frontend unit/component test runner is configured (no `*.spec.ts` /
`*.test.ts`; no Vitest dependency). Frontend verification is therefore
production build plus live API/UI checks.

### Installer

- `installer/ApplyMate-UserTest.nsi` is parameterised (`APPVERSION`, `OUTFILE`,
  `INSTALLDIR`, `PAYLOADDIR`) with original defaults preserved.
- Phase 6.14 disposable hashes remain valid and are not rebuilt in Stage 0.

### Job source connectivity probe (read-only)

| Endpoint | HTTP |
|---|---|
| `boards-api.greenhouse.io/v1/boards/stripe/jobs?content=false` | 200 |
| `api.ashbyhq.com/posting-api/job-board/ramp` | 200 |
| `apply.workable.com/api/v1/widget/accounts/stripe?details=true` | 200 |
| `api.lever.co/v0/postings/netflix?mode=json` (sample) | 404 |
| `https://example.com` | 200 |

A 404 on one sample Lever company only proves that company slug is invalid; it
does not prove the Lever adapter is broken.

## Existing implementation inventory

- Backend services: 21 (job import, matching, readiness, preparation, execution,
  workflow, analytics, resume analysis, notifications, backup/restore, update,
  trust, app-key/config clients).
- AI providers: `mock`, `openai`, `openrouter`, `ollama` behind one
  `AiProvider` contract and one factory.
- Job adapters: RSS, JSON API, Greenhouse, Lever, Ashby, Workable behind one
  `JobSourceAdapter` contract.
- Controllers: 20+ under `Api/V1`, all API routes Sanctum-authenticated;
  admin-only routes use the `admin` middleware.
- Vue pages: 15; Pinia store: auth only; services: 12.
- Migrations, models and feature suites for every domain listed above.
- Runtime Manager: 822 tests, named-pipe protocol with 10 allowed commands.

## Baseline limitations carried into Phase 6.15

1. Production Ed25519 trust not provisioned; signature enforcement disabled.
2. NSIS code signing absent; elevated/admin install not accepted.
3. WebView2 minimum runtime version undefined.
4. Chromium vendor SHA-256 provenance unresolved.
5. Full real Tauri desktop E2E not previously executed.
6. Real AI provider credentials absent; local AI runtime absent.
7. Real job-site browser workflow not previously accepted.

## Decision

Baseline recorded. No Phase 6.15 acceptance claim is made in this document.
