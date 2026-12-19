# Phase 6.15 — Execution Plan

## Principle

Execute the eight stages in order. Every stage must produce executed evidence.
Blocked dependencies are recorded and independent work continues. No stage is
marked accepted because another stage passed.

## Environment plan

| Item | Plan |
|---|---|
| Project root | `C:\xampp\htdocs\Laravel\ApplyMate` (fixed) |
| Acceptance root | `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase615-20261127-01` (created once, never overwritten) |
| Database | disposable SQLite file inside the acceptance root (no MariaDB required for API journey); live MariaDB 3313 only if a fresh instance is needed |
| Backend port | first free port at or above 8137 (verified unused) |
| AI stub port | first free port at or above 8138 (verified unused) |
| Worker port | first free port at or above 8110 (verified unused) |
| Protected resources | 3306, `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate`, R16/R11/R8 — never touched |
| Secrets | synthetic only; no values printed; AI stub key is a throwaway string |

## Stage plans and acceptance thresholds

### Stage 6.15A — Windows Desktop E2E

1. Attempt `cargo build --release --locked` in `src-tauri`.
2. If the toolchain is unavailable, record the exact blocker and use the
   existing release binary only as a launch-identity smoke test.
3. Launch the shell with a disposable `APPLYMATE_STATE_DIR`; verify process
   identity, path, window presence, and graceful termination.
4. Verify helper-unavailable error path is reported by the shell command.
5. Threshold: launch identity + clean shutdown + accurate failure reporting.

### Stage 6.15B — Local Runtime Integration

1. Reuse the 822 Rust tests as automated evidence (no rerun without cause).
2. Start the Laravel backend from a disposable SQLite DB on an unused port and
   verify health, DB readiness, queue dispatch, and scheduler registration.
3. Start the Python worker on an unused port with a disposable state dir and
   verify `/health` + authenticated `/ready`.
4. Exercise failure surfaces that are safe: unavailable worker, unavailable DB.
5. Threshold: each live service proven independently and failure reported.

### Stage 6.15C — Real Job Website Integration

1. Create real `JobSource` rows for Greenhouse, Ashby and Workable public boards.
2. Run the existing `JobImportService` (real HTTP).
3. Re-run to prove idempotent dedup/update.
4. Verify persisted rows, required fields, provenance, source health.
5. Verify retrieval through the authenticated jobs API.
6. Verify URL safety rejection for SSRF-style sources.
7. Threshold: ≥1 real job persisted per reachable source, honest counts.

### Stage 6.15D — AI Provider Integration

1. Audit the single provider contract and usage logging (already implemented).
2. Exercise the real OpenAI adapter over HTTP against a local
   OpenAI-compatible stub (no paid request, synthetic key).
3. Verify success, non-2xx failure, malformed response, and usage logging.
4. Mark real OpenRouter/OpenAI/Ollama live acceptance BLOCKED with reasons.
5. Threshold: adapter HTTP path proven, failure observable, no secret leakage.

### Stage 6.15E — AI Job Application Workflow

1. Synthetic profile, education, experience, resume (disposable).
2. Resume text extraction + analysis.
3. Match/eligibility + readiness on a real imported job.
4. Preparation generation via the HTTP stub, including cover letter.
5. Document export (DOCX/PDF) and reopening integrity.
6. Application creation, review/confirm gate, status transition.
7. Threshold: full journey with persisted artifacts and no fabricated data.

### Stage 6.15F — Application Management & Automation

1. Application CRUD + status history + analytics counts.
2. Execution assistant: prepare → review → confirm (explicit token), and prove
   no submission occurs without confirmation.
3. Browser task: start worker, submit a permitted public page extraction, verify
   result/cleanup; do not bypass any access control.
4. Threshold: lifecycle + confirmation gate + worker task proven.

### Stage 6.15G — Security, Reliability & Performance

1. Cross-user isolation: user B must receive 403/404 for user A's application,
   resume and preparation.
2. Admin-only routes reject non-admin.
3. Upload validation rejects unsupported/oversized files.
4. Timings for health, import, AI stub request, workflow summary, export.
5. Backup/restore/update regression: focused automated suites only (no rebuild).
6. Threshold: isolation proven, timings recorded with environment/dataset.

### Stage 6.15H — Final Desktop Product Acceptance

1. Compile the parameterised NSIS installer into the acceptance root (do not
   overwrite historical installers).
2. Fresh user-level install into the acceptance root; verify version marker,
   payload integrity, desktop exe identity.
3. Launch the installed exe (identity only; blocked UI automation noted).
4. Execute the backend product journey against the disposable DB.
5. Use the Phase 6.14 signed-test-package machinery for update/rollback
   regression only if a disposable package can be produced without touching
   production trust.
6. Uninstall; verify no user-data deletion outside the install dir.
7. Produce the master matrix, master report and closure report.

## Evidence layout

```
%LOCALAPPDATA%\ApplyMate-Acceptance\Phase615-20261127-01\
  evidence\   JSON results per stage
  logs\       process logs (no secrets)
  stage-*\    per-stage scratch, DB, install target
```

## Stop conditions applied

- Missing MSVC toolchain → stop desktop *build*, not launch testing.
- No AI credentials → stop real provider calls; use local stub.
- Chrome provenance unavailable → keep BLOCKED; never invent a hash.
- Elevation unavailable → skip elevated install acceptance.
- Any protected path/port detected as target → abandon that operation.

## Report deliverables

`Phase-6.15-Stage-0-Baseline.md`, `Phase-6.15-Gap-Analysis.md`,
`Phase-6.15-Execution-Plan.md`, `Phase-6.15A…H` stage reports,
`Phase-6.15-Production-Release-Gates.md`,
`Phase-6.15-Master-Acceptance-Matrix.md`,
`Phase-6.15-Master-Execution-Report.md`,
`Phase-6.15-Final-Closure-Report.md`.
