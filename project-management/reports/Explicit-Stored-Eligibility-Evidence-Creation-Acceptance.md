# Explicit Stored Eligibility Evidence Creation — Acceptance (2026-11-30)

## Verdict

**PASS.** The approved credential-free milestone is implemented and accepted at
the web/mock + live HTTP SQLite scope.

A signed-in user can now create stored eligibility evidence from an expanded
job card by explicitly selecting one of their own resumes that has a completed
analysis. Creation uses the existing owner-scoped backend endpoint
`POST /api/v1/jobs/{job}/eligibility`. The existing read-only evidence panel
still uses GET only; opening or reviewing it never creates a record.

No backend authorization, Gmail, browser automation, desktop infrastructure,
auto-send, auto-submit or email sending was changed or exercised.

## Implemented change

### Frontend

- `frontend/src/services/eligibility.ts`
  - `getLatestEligibilityEvidence()` remains strictly GET-only and is still the
    only service used by the review panel.
  - Added `createEligibilityEvidence(jobId, resumeId)` using the existing
    `POST /jobs/{jobId}/eligibility` contract with `{ resume_id }`.
- `frontend/src/pages/Jobs.vue`
  - Expanding a job performs a silent GET presence check so the creation action
    appears only when no stored evidence exists.
  - `Create stored evidence` opens a dedicated inline card in the job detail UI.
  - The card loads `listResumes()` and `fetchAnalysisHistory()` and offers only
    resumes whose latest history row has `status === 'completed'`; if none
    exists, it links to Profile.
  - A single in-flight guard and disabled button prevent accidental duplicate
    clicks. A fresh GET immediately before POST also stops a stale card from
    creating a duplicate when evidence appeared in another session.
  - On 201, the SPA forces a fresh GET through the existing review service and
    opens the read-only panel with the persisted record.
  - Errors are handled for 422 (analysis not ready), 401/419 (session expired),
    403/404 (access), and generic failures.
  - Backend duplicate policy is unchanged: explicit repeated POSTs append and
    `latest()` wins; this UI never auto-retries and never creates on GET.

### Backend

No production backend source was changed. The existing controller and service
already enforce resume ownership, require a completed analysis for that exact
resume, exclude AI suggestions from evidence, and persist provenance.

### Focused regression test

Added `backend/tests/Feature/Jobs/ExplicitStoredEligibilityEvidenceCreationTest.php`
with two tests covering:

1. the UI's exact data source — owner resume list plus completed analysis
   history — followed by one explicit creation, 201 linkage, two read-only GETs,
   422 for an unanalyzed resume, 403 for a foreign resume, and 404 isolation for
   the other user;
2. a second explicit POST after a newer analysis, proving the unchanged
   append/latest-wins backend policy.

## Automated verification

### Backend

`php artisan test` from `backend` was attempted first and failed before PHPUnit
started with `runtime_database_config_unavailable`. This is the known offline
runtime-configuration guard, not a product regression; no protected runtime
database configuration was supplied or read.

Authoritative affected-suite command:

```powershell
php -d opcache.enable_cli=0 vendor/bin/phpunit --no-coverage `
  --filter='ExplicitStoredEligibilityEvidenceCreationTest|ProfileResumeEligibilityEvidenceTest|JobEligibilityAssessmentTest|CoreJourneyAcceptanceTest'
```

Result: **OK — 13 tests, 238 assertions, 0 failures.**

### Frontend

```powershell
npm run build
```

Result: **PASS** (`vue-tsc -b && vite build`). No type errors. Relevant built
assets include `assets/Jobs-wLKxOVpI.js` (54.29 kB; gzip 14.16 kB),
`assets/app-BELH1p7t.js`, and a refreshed `manifest.json` in
`backend/public/build`.

## Live HTTP acceptance

Evidence root:

`%LOCALAPPDATA%\ApplyMate-Acceptance\ExplicitStoredEvidenceCreation-20261130-140336-1559b17ac107`

Evidence files:

- `evidence\explicit-stored-evidence-creation-evidence.json` — 21 steps,
  **31/31 checks passed**
- `environment.json` — port ownership, server identity, exit codes, database
  verification
- `harness.log`, `migrate.log`, `server-stdout.log`, `server-stderr.log`,
  `database-check.json`, `synthetic-cv.docx` and the two preserved diagnostic
  directories

Two earlier diagnostic directories were preserved, not overwritten:

- `diagnostic-01-relative-path` — temporary DOCX helper autoload path failed
  before any server started.
- `diagnostic-02-profile-method` — harness sent POST to a PUT endpoint; the
  isolated server was stopped cleanly.

### Environment and isolation

- Dedicated server: `php -S 127.0.0.1:8096 -t backend\public backend\server.php`.
- Port 8096 was verified free before use. Server PID 10452 was identity-verified
  by command line, used, stopped, and port 8096 was free again afterwards.
- Disposable SQLite database: `database.sqlite` inside the acceptance root;
  migration exited 0.
- Env-only overrides: `APP_ENV=testing`, generated disposable `APP_KEY`,
  `APP_DEBUG=false`, `AI_DEFAULT_PROVIDER=mock`, `DB_CONNECTION=sqlite`,
  `DB_DATABASE=<acceptance root>\database.sqlite`, `DB_FOREIGN_KEYS=true`,
  `CACHE_STORE=array`, `SESSION_DRIVER=database`, `QUEUE_CONNECTION=sync`,
  `MAIL_MAILER=log`, acceptance-only `LOG_PATH`. No `.env` or global config was
  changed.
- Apache ports 80/443 remained PID 7672; port 8000 remained PID 18580; MySQL
  port 3306 remained PID 3936. All were inspected only. No server was
  started/stopped/restarted on those ports, and port 3306 was never contacted.
- No real credential, Gmail OAuth, mailbox, browser worker, installer or
  protected acceptance root was used.

### Verified journey

- Sanctum CSRF cookie, synthetic owner registration, CSRF refresh after session
  regeneration, profile, education, experience, synthetic DOCX upload and mock
  analysis.
- `/profile/resume-analysis/history` returned the analyzed resume with
  `status=completed`, exactly the data the UI filters for selection.
- Synthetic job creation and discovery through `GET /jobs?q=...`.
- Empty-state `GET /jobs/1/eligibility` returned 404 before creation.
- One successful owner `POST /jobs/1/eligibility { resume_id: 1 }` returned 201
  with assessment #1, resume #1 and analysis #1 linked.
- The created record kept mock provenance
  (`is_mock=true`, `generated_by_provider=mock`, `analysis_mode=mock`) and the
  evidence policy excluding suggestions.
- Two subsequent read-only GETs returned the same assessment #1. The final
  database query showed exactly 1 user-owned assessment.
- A second synthetic user received 404 on the latest GET and 403 when posting
  the owner's resume. An anonymous GET received 401.
- The served SPA root and `/build/manifest.json` returned 200. The served Jobs
  bundle contained `Create stored evidence`,
  `Create stored eligibility evidence`, `Analyzed resume`,
  `No resume with a completed analysis is available`,
  `The review panel stays read-only`, and `Manage resumes in Profile`.
- Source assertions confirmed: review function GET-only; creation function
  POST-only; creation button visible only when absent; in-flight guard and
  disabled button; completed-analysis filter from the current user's history;
  forced GET reload after creation; no POST call inside the review panel.
- API call inventory: 22 calls total. The two `/eligibility` POSTs were one
  successful owner creation and one rejected cross-user attempt. The five
  `/eligibility` GETs were empty-state, two post-creation reads, cross-user and
  anonymous checks. No email, send, submission or export endpoint was invoked.

Final SQLite counts: 2 users, 1 resume, 1 resume analysis, 1 eligibility
assessment. Latest record: ID 1, status `confirmed_eligible`, score 93, mock
provenance.

## Status matrix

| Requirement | Implemented | Automated Tested | Live Tested | Accepted | Not Tested |
|---|---|---|---|---|---|
| Explicit creation action in job detail | Yes | Build + served bundle | API POST 201 | Yes | Browser DOM clicking |
| Only authenticated user's completed analysis | Yes | Focused backend test | History filter + 422/403 | Yes | Real AI provider |
| Existing backend POST reused | Yes | Source assertion | 201 with linkage | Yes | Backend mutation (intentionally unchanged) |
| Accidental duplicate prevention | Yes | Source assertion + build | One successful POST in journey | Yes | Actual rapid double-click in a browser |
| Existing append/latest-wins duplicate policy | Unchanged | Focused backend test | Not re-invoked live | Yes | Concurrent distributed POSTs |
| Review panel strictly GET-only | Yes | Source + build assertions | Three owner GETs, no panel POST | Yes | Screen-reader rendering |
| Reload and display persisted evidence | Yes | Source assertion | Two GETs returned assessment #1 | Yes | Browser visual confirmation |
| Ownership and session failures | Unchanged backend | Focused backend test | 401/403/404 live | Yes | Admin bypass paths |
| Gmail / browser automation / desktop / send / submit | No change | Prior gates only | Not invoked | No | All live gated paths |

## Limitations

1. No browser DOM interaction was used. Verification is built-bundle label
   checks, source assertions and live HTTP API behaviour.
2. `MockProvider` is deterministic and credential-free; this proves wiring and
   honest provenance, not real AI assessment quality.
3. Live acceptance used disposable SQLite and synthetic data only. No real CV,
   real job board, Gmail token, mailbox or external application was used.
4. `php artisan test` from `backend` remains unavailable offline because the
   protected runtime database config is intentionally unavailable; PHPUnit with
   `phpunit.xml` is the authoritative backend evidence here.

## Next milestone recommendation

**No further credential-free product milestone is justified.** The repository
evidence now closes the single gap identified by the ten-journey audit, and the
audit's acceptance criteria are met.

The next decision is owner-gated, not product work:

1. Supply all seven Gmail inputs and explicitly authorize live acceptance before
   any live OAuth or read-only mailbox work.
2. Approve Chromium/WebView2 provenance and reopen the Stage G gates before
   browser automation qualification.
3. Keep Runtime Manager/installer/Stage G, auto-send, auto-submit, Gmail live
   OAuth and browser automation closed until explicitly reopened.
