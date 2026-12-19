# Phase 6.16 — Stage 0 Baseline

## Objective

Record the repository and environment state at the start of Phase 6.16, building on
the closed Phase 6.15 scope (PASS WITH ACCEPTED LIMITATIONS).

## Repository identity

| Item | Value |
|---|---|
| Project root | `C:\xampp\htdocs\Laravel\ApplyMate` |
| Branch | `main` |
| Phase 6.15 status | Closed — PASS WITH ACCEPTED LIMITATIONS |
| Phase 6.14 status | Closed — PASS WITH ACCEPTED LIMITATIONS |

## Environment baseline

| Component | State |
|---|---|
| PHP | 8.4.24 |
| Node.js / npm | v24.19.0 / 11.17.0 |
| Rust / Cargo | 1.100.0 |
| Python (worker venv) | 3.14.7 |
| MSVC `cl.exe` | NOT FOUND (Phase 6.15A blocker) |
| WebView2 runtime | 158.0.4370.33 |
| GPU | Intel UHD 630 (no NVIDIA GPU present) |
| MariaDB port 3306 | protected, untouched |
| Port 8000 | in use (pre-existing) |
| Ollama port 11434 | not listening |
| OpenRouter / OpenAI keys | absent |
| Gmail OAuth configuration | absent |

## Baseline test results (carried from Phase 6.15)

- Backend: 305 tests / 1770 assertions PASS.
- Worker: 41 tests PASS.
- Rust Runtime Manager: 822 tests PASS.
- Frontend: production build PASS.

## Existing capability inventory (relevant to 6.16)

- AI providers: mock, openai, openrouter, ollama (no real credentials).
- Job adapters: RSS, JSON, Greenhouse, Lever, Ashby, Workable.
- Application workflow, resume analysis, preparation, cover letter export.
- Execution assistant with explicit confirmation gate.
- Browser task API (worker unconfigured in tests).
- Backup/restore, update/rollback (Phase 6.14 closed).
- NSIS parameterised installer.
- Tauri shell (6 IPC commands).
- **Email/Gmail/OAuth integration: NOT PRESENT** (no controller, model, service,
  route or frontend page).

## Phase 6.16 new requirements not yet satisfied

- MSVC build environment (blocked).
- Real AI provider credentials (blocked).
- Email monitoring / employer communication (missing).
- Playwright live extraction (not proven).
- Lever live (not proven).
- Full interactive Desktop E2E (not proven).
- Production signing, code signing, elevated install, WebView2 minimum,
  Chromium provenance (blocked/owner).

## Decision

Stage 0 baseline recorded. Phase 6.16 execution proceeds stage by stage;
owner-controlled blockers are documented and independent work continues.
