# Jobs Eligibility Evidence Review Acceptance (2026-11-30)

## Verdict

**ACCEPTED (credential-free mock path), with documented limitations.**

The persisted eligibility assessment produced by the previously accepted
Profile → Resume → Eligibility journey is now rendered inside `Jobs.vue`.
The panel reads only `GET /api/v1/jobs/{job}/eligibility`; it never creates or
recomputes an assessment. It distinguishes Matched, Missing and Unverified
requirements, shows the overall result, evidence source/supporting details,
associated job/resume/analysis metadata, recorded status and timestamps, and
explicitly labels mock-generated evidence.

Real AI, Gmail OAuth, browser DOM automation, desktop/runtime infrastructure,
automatic sending and application submission were **not** exercised and remain
outside this acceptance.

## Implemented

| File | Change | Reason |
|---|---|---|
| `frontend/src/types/eligibility.ts` | New read-only type shape for stored assessments, provenance, resume/analysis summaries and API response | Gives the UI an explicit contract for the already-persisted backend evidence |
| `frontend/src/services/eligibility.ts` | New `getLatestEligibilityEvidence(jobId)` GET-only service | Prevents any UI path from POSTing a new assessment just to render evidence |
| `frontend/src/pages/Jobs.vue` | Adds “Review stored evidence” action and a responsive, accessible evidence panel in expanded job details | Closes the documented gap that job detail only showed freshly computed match data |

Panel behaviour:

- Opens from the relevant job card; expands job details if needed.
- Shows loading, empty (404), forbidden/inaccessible (403), session-expired
  (401/419) and generic failure states without exposing private CV content.
- Displays the recorded overall status/score, `eligibility_summary.reason`,
  matched skills/requirements, missing skills/requirements, unverified
  (`unknown`) requirements and any per-requirement supporting evidence/notes.
- Displays associated job, resume name/id, analysis id/status, provider/model,
  provenance policy, unverified-handling policy, analysis mode and created/
  updated timestamps.
- Shows the exact label **Mock-generated assessment** when the stored
  provenance or analysis indicates mock generation.
- Keeps inferred sources visibly marked as inferred; missing and unverified
  items are never presented as confirmed.

No backend source was changed.

## Automated tested

- `npm run build` in `frontend\` passed with exit 0:
  - `vue-tsc -b` strict type check passed.
  - `vite build` produced `backend/public/build/assets/Jobs-DjLUQTIh.js`
    (48.93 kB; gzip 12.81 kB).
- The built Jobs bundle was fetched over live HTTP and asserted to contain all
  ten new labels/messages, including `Stored eligibility evidence`,
  `Review stored evidence`, `Mock-generated assessment`, `Matched`, `Missing`,
  `Unverified`, `Evidence source`, the 404 message, the 403 message and the
  `/eligibility` API path.
- No frontend unit-test runner is configured in `frontend/package.json`; no
  unit test file was added. Verification is therefore type-check/build plus
  served-bundle assertions, not a DOM component test. This is recorded in
  **Not Tested** below.

## Live tested

Evidence root:
`%LOCALAPPDATA%\ApplyMate-Acceptance\JobsEligibilityPanel-20261130-131040-31502a77f209`

Evidence file:
`evidence\jobs-eligibility-panel-evidence.json`

### Environment and isolation

- The accepted root was confirmed not to exist before creation.
- Disposable SQLite database: `database.sqlite` inside the acceptance root.
- Env-only overrides were used (`APP_ENV=testing`, generated `APP_KEY`,
  `APP_DEBUG=false`, `AI_DEFAULT_PROVIDER=mock`, `DB_CONNECTION=sqlite`,
  `DB_FOREIGN_KEYS=true`, `CACHE_STORE=array`, `SESSION_DRIVER=database`,
  `QUEUE_CONNECTION=sync`, `MAIL_MAILER=log`, acceptance-only `LOG_PATH`).
  No `.env`, XAMPP or global configuration was changed.
- Product backend was served with
  `php -S 127.0.0.1:8093 -t backend\public backend\server.php`.
  Port 8093 was verified free before use.
- Acceptance server PID 18324 was identity-verified by command line, used, and
  then stopped. Port 8093 was free again afterwards.
- Port 8000 remained PID 18580 (`php.exe`, existing Runtime Manager/SPA
  server) and was inspected only. It was never used for product API calls and
  was not stopped or restarted.
- Port 3306 remained PID 3936 (`mysqld.exe`) listening. It was never contacted,
  modified, migrated or seeded.
- XAMPP Apache on ports 80/443 was inspected only.

### Verified steps

28 captured steps; 10/10 acceptance checks passed.

- Sanctum CSRF cookie, synthetic owner registration/logout/login, token refresh
  after session regeneration, and synthetic second-user registration.
- Profile update, education, experience and synthetic DOCX upload/analysis.
- Synthetic job creation and discovery through the Jobs list API.
- Empty-state `GET /api/v1/jobs/1/eligibility` returned the expected 404.
- One one-time setup POST created the stored evidence (assessment #1, status
  `likely_ineligible`, score 84). This is setup only; it is not performed by
  the panel.
- Three subsequent panel-style GETs returned 200 and the same assessment:
  matched skills `PHP`, `Laravel`, `Docker`; missing required skill `AWS`;
  required-skills status `missing`; language status `unknown`; resume
  `synthetic-cv.docx`; analysis #1; populated `created_at`/`updated_at`.
- Read-only proof: exactly one setup POST and three panel GETs; the final DB
  query showed exactly 1 user-owned assessment, 2 users, 1 resume and 1 resume
  analysis. Repeated GETs created no new evidence.
- Anonymous eligibility GET returned 401 `{"message":"Unauthenticated."}`.
- Cross-user latest GET returned 404; cross-user by-id GET returned 403.
- Served Jobs bundle returned 200 and contained all new panel labels/messages.
- No mail transport attempt and no send/deliver/email endpoint was invoked. No
  application submission endpoint was invoked.

## Status matrix

| Capability / requirement | Implemented | Automated Tested | Live Tested | Accepted | Blocked | Not Tested |
|---|---|---|---|---|---|---|
| Read-only stored evidence service/types | Yes | Yes — strict build | Yes — GET contract | Yes | — | Unit runner absent |
| Jobs panel rendering of overall result/score/reason | Yes | Yes — build + bundle label | Yes — API fields | Yes | — | Browser DOM interaction |
| Matched / Missing / Unverified distinction | Yes | Yes — build + bundle labels | Yes — PHP/Laravel/Docker, AWS, language unknown | Yes | — | Human review of synthetic claims |
| Supporting evidence and source/provenance | Yes | Yes — build + bundle labels | Yes — categories, notes, mock policy | Yes | — | Real provider provenance |
| Job/resume/analysis association and timestamps | Yes | Yes — strict build | Yes — resume name, analysis id, timestamps | Yes | — | Other resume formats |
| Mock-generated labelling | Yes | Yes — bundle label assertion | Yes — API `is_mock=true` | Yes | — | Real AI output |
| Loading / empty / 403 / 404 / session states | Yes | Yes — bundle message assertions | Yes — 404, 401, 403 API states | Yes | — | Browser DOM rendering of each state |
| No assessment creation from the UI | Yes | Yes — GET-only service | Yes — one setup POST only | Yes | — | Manual clicking in a browser |
| Cross-user isolation | Existing backend unchanged | Prior evidence | Yes — 401/403/404 | Yes | — | Admin bypass paths |
| Real AI, Gmail, browser automation, desktop, sending/submission | No change | Prior evidence only | No | No | Existing owner/gate blockers | All live paths |

## Limitations

1. No browser DOM interaction was used. The served production bundle was
   fetched over HTTP and checked for the new labels/messages; actual clicking,
   layout and screen-reader behaviour were not exercised.
2. `frontend/package.json` has no unit-test runner, so no focused component
   test exists. Strict `vue-tsc`/build and served-bundle assertions are the
   automated evidence for this milestone.
3. `MockProvider` is deterministic and credential-free. It proves wiring and
   honest labelling, not real AI assessment quality.
4. One one-time POST was required to create the stored evidence for the live
   check. All panel verification after setup used GET only.
5. The panel calls the stored “latest” endpoint, which returns 404 across
   users. The UI also handles 403 safely, but a panel-triggered 403 is not
   reachable through that endpoint; API 403 was verified separately.
6. Three earlier diagnostic roots were preserved, not reused or overwritten:
   - `JobsEligibilityPanel-20261130-130801-edb7e06549cc` — evidence
     serialization failed after the workflow completed; server was stopped.
   - `JobsEligibilityPanel-20261130-130847-d9e3c70febff` — port-map key bug
     aborted before any server started.
   - `JobsEligibilityPanel-20261130-130911-ae8561224290` — an optional
     anonymous-access assertion recorded 500 instead of 401 and stopped that
     run early; server was stopped. The accepted rerun returned the expected
     401. This was treated as diagnostic, not accepted evidence.
7. No real CV, real job board, Gmail OAuth, real email, application submission,
   auto-send, Runtime Manager, installer, Stage G or browser automation was
   used.

## Next milestone recommendation

All credential-free product gaps in the current 12-capability roadmap are now
closed for the accepted web/mock scope. The next product milestone should be an
**owner-gate decision**, not more unblocked feature work:

1. If Gmail OAuth owner approval (test account, scopes, OAuth app) is granted,
   run the employer-communication classification/follow-up acceptance in live
   web scope, still with no automatic send.
2. If Chromium/WebView2 provenance and Stage G gates are reopened, qualify
   browser automation before any desktop journey acceptance.
3. Keep Runtime Manager/installer/Stage G, auto-send and submission automation
   closed until explicitly approved. The stale installer evidence remains a
   release-blocker to be regenerated only after the SPA is frozen.
