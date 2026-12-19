# Phase 6.15 — Master Acceptance Matrix

| Component | Implementation | Automated | Live | Acceptance | Evidence | Known limitation | Next action |
|---|---|---|---|---|---|---|---|
| Backend (Laravel) | IMPLEMENTED | 305 tests / 1770 assertions PASS | PASS (health, DB, queue) | ACCEPTED | Stage 0 baseline, `live-api-journey.json` | — | — |
| Frontend (Vue) | IMPLEMENTED | Build PASS | N/A (build served) | ACCEPTED | `npm run build` | No unit runner configured | Add Vitest if desired |
| Database (SQLite/MariaDB) | IMPLEMENTED | Migrations PASS | PASS (disposable SQLite) | ACCEPTED | migrate log | MariaDB live not rerun (6.14 closed) | — |
| Runtime Manager (Rust) | IMPLEMENTED | 822 tests PASS | NOT TESTED live | ACCEPTED (automated) | `cargo test` log | Full orchestration not live | First-run provisioning on payload host |
| Python Worker | IMPLEMENTED | 41 tests PASS | NOT TESTED live | ACCEPTED (automated) | unittest log | Token provisioning requires RM | — |
| Queue | IMPLEMENTED | Backend tests | PASS (sync job ran) | ACCEPTED | execution confirm | Async worker not live | — |
| Scheduler | IMPLEMENTED | Backend tests | NOT TESTED | ACCEPTED (automated) | — | Not exercised live | — |
| Tauri Desktop | IMPLEMENTED | Rust tests | PASS (launch + shutdown) | ACCEPTED WITH LIMITATIONS | Stage 6.15A | Rebuild blocked (no cl.exe) | Install VS Build Tools |
| Browser (Playwright) | IMPLEMENTED | Worker tests | PARTIAL (unconfigured failure) | ACCEPTED WITH LIMITATIONS | browser-task.json | Live extraction not run | Provisioned worker run |
| Job Discovery | IMPLEMENTED | Backend tests | PASS (Greenhouse 767, Ashby 183) | ACCEPTED WITH LIMITATIONS | import-*.json | Lever not live; Workable empty | Valid Lever slug |
| AI Providers | IMPLEMENTED | Backend tests | PARTIAL (stub) | ACCEPTED WITH LIMITATIONS | ai-test.json | Real providers blocked | Provision credentials |
| Resume Analysis | IMPLEMENTED | Backend tests | PASS (201) | ACCEPTED WITH LIMITATIONS | resume-analysis.json | Empty skills from stub | Real provider |
| Cover Letter / Docs | IMPLEMENTED | Backend tests | PASS (DOCX 7,508 B) | ACCEPTED | preparation.json, cover.docx | — | — |
| Application Management | IMPLEMENTED | Backend tests | PASS | ACCEPTED | application.json, status.json | — | — |
| Execution Assistant | IMPLEMENTED | Backend tests | PASS (confirm) | ACCEPTED | ex-confirm.json | — | — |
| Backup / Restore | IMPLEMENTED | 7 tests / 43 assertions | PASS (create+verify) | ACCEPTED | backup.json | Restore not rerun live | — |
| Update / Rollback | IMPLEMENTED | 11 tests | NOT TESTED (6.14 closed) | ACCEPTED | 6.14 evidence | — | — |
| Installer (NSIS) | IMPLEMENTED | Compile pending | In progress | PENDING | nsis-compile.log | — | Complete compile/install |
| Security | IMPLEMENTED | Backend tests | PASS (403 isolation) | ACCEPTED | cross-*.json | Upload not rerun live | — |
| Performance | IMPLEMENTED | N/A | Measured (see Stage G) | ACCEPTED | Stage 6.15G | No baseline comparison | — |
| Production Release Gates | TRACKED | N/A | N/A | BLOCKED (6 gates) | Phase-6.15-Production-Release-Gates.md | Owner actions pending | Owner |
