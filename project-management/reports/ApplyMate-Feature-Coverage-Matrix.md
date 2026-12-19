# ApplyMate — Feature Coverage Matrix

**Date:** 2026-12-03  
**Commit audited:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`  
**Method:** Read-only source inspection; no feature was executed during this audit.

## Status legend

| Status | Meaning in this matrix |
|---|---|
| **IMPLEMENTED AND VERIFIED** | Source wiring exists and one or more automated test sources directly cover the feature. Verification is source/test-presence verification, not live execution in this audit. |
| **IMPLEMENTED BUT NOT VERIFIED** | Source wiring exists, but no direct current test/acceptance evidence was identified. |
| **PARTIALLY IMPLEMENTED** | Main path exists, but an important safety, integration, or scope condition remains. |
| **UI ONLY** | Presentation exists without a working backend/action path. |
| **MOCK/PLACEHOLDER** | Intentionally synthetic implementation, not a production integration. |
| **BROKEN** | Current source/artifact cannot perform the claimed function. |
| **NOT IMPLEMENTED** | No implementation found. |
| **BLOCKED BY DEPENDENCY** | Implementation exists but acceptance/use depends on an external or unresolved prerequisite. |

> “Verified” here means **static source plus paired test source**, not a test run. The testing evidence gap is documented separately in `ApplyMate-Testing-and-Evidence-Gaps.md`.

---

## 1. Coverage summary

| Domain | Implemented and verified | Implemented, not verified | Partially implemented | Mock / broken / blocked | Not implemented | Rows |
|---|---:|---:|---:|---:|---:|---:|
| Identity and access | 4 | 0 | 0 | 0 | 2 | 6 |
| Profile and resumes | 6 | 0 | 0 | 0 | 0 | 6 |
| Jobs and discovery | 8 | 1 | 1 | 0 | 0 | 10 |
| Applications | 12 | 0 | 0 | 0 | 0 | 12 |
| AI, email, browser | 2 | 0 | 1 | 3 | 0 | 6 |
| Operations and release | 0 | 5 | 8 | 1 | 4 | 18 |
| **Total** | **32** | **6** | **10** | **4** | **6** | **58** |

The matrix below is authoritative if the summary and rows disagree.

---

## 2. Identity and access

| # | Feature | User path / API | Status | Evidence | Gap / next |
|---|---|---|---|---|---|
| 1 | Register, login, logout, current user | `/api/v1/auth/*`; `AuthController` | **IMPLEMENTED AND VERIFIED** | `backend/tests/Feature/Auth/AuthTest.php`; Security tests | No live run in audit. |
| 2 | SPA session, CSRF, JSON 401/419 behavior | Sanctum stateful API; `bootstrap/app.php` | **IMPLEMENTED AND VERIFIED** | `Security/StatefulSessionTest.php`, `TransportSurfaceTest.php` | No live run. |
| 3 | Admin-only middleware | `admin` alias; AI/job-source/backup/update routes | **IMPLEMENTED AND VERIFIED** | `EnsureUserIsAdmin`; `AiTest`, `JobImportTest`, `BackupRestoreTest` | Catalog writes are not admin-gated (see #16). |
| 4 | Trusted-host and security headers | `EnforceTrustedHost`; `SecurityHeaders`; CSP | **IMPLEMENTED AND VERIFIED** | `Security/TrustedHostTest.php`; bootstrap source | Host enforcement depends on non-local `APP_ENV`. |
| 5 | Password reset | — | **NOT IMPLEMENTED** | No route/controller/page found | Add only if target deployment requires account recovery. |
| 6 | Email verification | — | **NOT IMPLEMENTED** | `MustVerifyEmail` disabled; no verification flow | Add only if multi-user/public registration is in scope. |

---

## 3. Profile and resumes

| # | Feature | User path / API | Status | Evidence | Gap / next |
|---|---|---|---|---|---|
| 7 | Profile view/update | `/api/v1/profile`; Profile page | **IMPLEMENTED AND VERIFIED** | `Profile/ProfileTest.php`; `ProfileController` | — |
| 8 | Education CRUD | `/api/v1/profile/educations` | **IMPLEMENTED AND VERIFIED** | `ProfileTest`; ownership checks | — |
| 9 | Experience CRUD | `/api/v1/profile/experiences` | **IMPLEMENTED AND VERIFIED** | `ProfileTest`; ownership checks | — |
| 10 | Skills | `/api/v1/profile/skills` | **IMPLEMENTED AND VERIFIED** | `ProfileTest`; controller | — |
| 11 | Resume upload/download/delete | `/api/v1/profile/resumes` | **IMPLEMENTED AND VERIFIED** | Resume/Profile tests; owner-scoped controller | File-type/size validation should remain covered. |
| 12 | Resume AI analysis, history, apply suggestions | `/api/v1/profile/resume-analysis/*` | **IMPLEMENTED AND VERIFIED** | `ResumeAnalysis/ResumeAnalysisTest.php`; AI tests | Live provider calls not tested. |

---

## 4. Jobs and discovery

| # | Feature | User path / API | Status | Evidence | Gap / next |
|---|---|---|---|---|---|
| 13 | Job discovery/search/filter/pagination | `/api/v1/jobs` | **IMPLEMENTED AND VERIFIED** | `Jobs/JobDiscoveryTest.php`, `JobTest.php` | — |
| 14 | Job detail and match/eligibility view | `/api/v1/jobs/{job}` | **IMPLEMENTED AND VERIFIED** | `Jobs/JobTest.php`; `JobDetails.vue` | — |
| 15 | Recommended jobs | `/api/v1/jobs/recommended` | **IMPLEMENTED AND VERIFIED** | `JobDiscoveryTest`; recommendation logic | — |
| 16 | Manual job create/update/delete | `POST/PUT/DELETE /api/v1/jobs` | **PARTIALLY IMPLEMENTED** | `JobController.php:96-250`; `JobTest.php` | **SEC-01:** no admin/owner check. Fix before release. |
| 17 | Saved jobs | `/api/v1/jobs/{job}/save`; saved list | **IMPLEMENTED AND VERIFIED** | `JobTest`; owner-scoped queries | — |
| 18 | Job preferences | `/api/v1/job-preferences` | **IMPLEMENTED AND VERIFIED** | `JobPreferences` tests; controller | — |
| 19 | Saved searches and alerts | `/api/v1/saved-searches/*` | **IMPLEMENTED AND VERIFIED** | `SavedSearch` tests; notification generation | Live scheduled alerts not verified. |
| 20 | Job-source import adapters | `/api/v1/job-sources/*/import` | **IMPLEMENTED AND VERIFIED** | Adapter tests with fixtures/mocks | No live external board call. |
| 21 | Scheduled imports and queue jobs | Scheduler + `RunJobSourceImport` | **IMPLEMENTED BUT NOT VERIFIED** | `routes/console.php`; queue tests | Runtime scheduler/queue live acceptance historical only. |
| 22 | Admin job-source management/history | `/api/v1/job-sources`; `/api/v1/job-imports` | **IMPLEMENTED AND VERIFIED** | `JobImportTest`, admin tests | — |

---

## 5. Applications

| # | Feature | User path / API | Status | Evidence | Gap / next |
|---|---|---|---|---|---|
| 23 | Application CRUD and status | `/api/v1/applications/*` | **IMPLEMENTED AND VERIFIED** | `Applications/ApplicationTest.php` | — |
| 24 | Lifecycle and status history | Application lifecycle routes/model | **IMPLEMENTED AND VERIFIED** | `ApplicationLifecycleTest.php` | — |
| 25 | Preparation and cover letter | `/applications/{id}/preparation` | **IMPLEMENTED AND VERIFIED** | `ApplicationPreparationTest.php` | AI live provider not tested. |
| 26 | Interview preparation | `/applications/{id}/interview-preparation` | **IMPLEMENTED AND VERIFIED** | `ApplicationLifecycleTest.php`; controller | — |
| 27 | Follow-up drafts | `/applications/{id}/follow-up` | **IMPLEMENTED AND VERIFIED** | `ApplicationLifecycleTest.php` | — |
| 28 | Eligibility evidence | `/jobs/{job}/eligibility`; `/eligibility-assessments/{id}` | **IMPLEMENTED AND VERIFIED** | `EligibilityAssessmentController`; `JobDetails.vue` create/read UI; tests | Historical missing UI handoff is now closed. |
| 29 | Application readiness | `/jobs/{job}/readiness`; `/applications/{id}/readiness` | **IMPLEMENTED AND VERIFIED** | `ApplicationReadinessTest.php` | — |
| 30 | Application workflow | `/jobs/{job}/workflow`; `/applications/{id}/workflow` | **IMPLEMENTED AND VERIFIED** | `ApplicationWorkflowTest.php` | — |
| 31 | Execution assistant | `/applications/{id}/execution/*` | **IMPLEMENTED AND VERIFIED** | `ApplicationExecutionAssistantTest.php` | Browser form analysis live path not accepted. |
| 32 | Analytics | `/api/v1/analytics/applications` | **IMPLEMENTED AND VERIFIED** | `ApplicationAnalyticsTest.php` | — |
| 33 | Notifications | `/api/v1/notifications/*` | **IMPLEMENTED AND VERIFIED** | `Notifications` tests; generation service | Daily scheduler live not verified. |
| 34 | Document export PDF/DOCX | `/applications/{id}/export/*` | **IMPLEMENTED AND VERIFIED** | `Documents/DocumentExportTest.php` | Generated-file visual fidelity not audited. |

---

## 6. AI, email, and browser automation

| # | Feature | User path / API | Status | Evidence | Gap / next |
|---|---|---|---|---|---|
| 35 | AI providers, settings, usage | `/api/v1/ai/*`; AI Settings page | **IMPLEMENTED AND VERIFIED** | `Ai/AiTest.php`, `AiProviderFailureTest.php` | Live paid provider not called. |
| 36 | Mock AI provider | Provider `mock` | **MOCK/PLACEHOLDER** | `AiProviderFactory.php` | Intentional test/fallback provider; must not be mistaken for live AI. |
| 37 | Gmail OAuth, token storage, sync, classification | `/api/v1/email/*` | **PARTIALLY IMPLEMENTED** | Email service/controller; mock tests | Code complete, but owner Google Cloud config absent. |
| 38 | Gmail live acceptance | Real Google OAuth/mailbox | **BLOCKED BY DEPENDENCY** | `Gmail-OAuth-Owner-Setup-Readiness.md` | Needs owner client, redirect URI, test account, approval. |
| 39 | Browser worker task code | `/api/v1/browser-tasks`; worker | **IMPLEMENTED AND VERIFIED** | Worker tests; BrowserTask tests | Read-only extraction/form analysis only. |
| 40 | Browser live qualification | Real job-site automation | **BLOCKED BY DEPENDENCY** | Worker design/acceptance evidence | Anti-bot/qualification and live site acceptance not established. |

---

## 7. Operations, desktop, and release

| # | Feature | User path / API | Status | Evidence | Gap / next |
|---|---|---|---|---|---|
| 41 | Backup, verify, restore, import/export | `/api/v1/backups/*` | **IMPLEMENTED BUT NOT VERIFIED** | Backup/Restore services; admin tests | Destructive restore not live-tested; paths unrestricted (SEC-02). |
| 42 | Update check, verify, download, install, rollback, recover | `/api/v1/updates/*` | **PARTIALLY IMPLEMENTED** | Update service; `UpdateLifecycleTest` | Signature optional (SEC-03); arbitrary paths (SEC-02). |
| 43 | Runtime status/control APIs | `/api/v1/runtime/*` | **PARTIALLY IMPLEMENTED** | Runtime controller; protected pipe; tests | First-run/provisioning dependency; live startup historical. |
| 44 | Five-service managed lifecycle | MariaDB, Laravel, Python, queue, scheduler | **PARTIALLY IMPLEMENTED** | `service_spec.rs`; Runtime Manager tests/reports | Current clean-install start blocked; stale “three” docs. |
| 45 | Runtime status UI | `/runtime`; Tauri commands | **PARTIALLY IMPLEMENTED** | `RuntimeStatus.vue`, `runtime.ts` | Not guarded outside Tauri; shell distribution incomplete. |
| 46 | Tauri desktop shell | `src-tauri/` six commands | **PARTIALLY IMPLEMENTED** | `lib.rs`; capabilities; `tauri.conf.json` | `frontendDist` has no `index.html`; `bundle.active=false`. |
| 47 | Installer source | `installer/ApplyMate.nsi` | **BROKEN** | Hardcoded payload path; no provisioning | REL-02; not reproducible. |
| 48 | Fresh install and first-run | Installer → Runtime Manager | **PARTIALLY IMPLEMENTED** | Generic first-run source + 2026-11-26 offline/isolated acceptances; 2026-12-03 Stage H revalidation | First-run `--execute` blocked at datadir gate; DB secret chain still operator/hidden-prompt; `artisan migrate` not wired; installer does not hand off. |
| 49 | Frontend build | `npm run build` → `backend/public/build` | **IMPLEMENTED BUT NOT VERIFIED** | Vite config; manifest present | No index; not built in audit; Tauri mismatch. |
| 50 | Uninstall and user-data policy | NSIS uninstall | **PARTIALLY IMPLEMENTED** | `ApplyMate.nsi:32-34`; UserTest variant | No documented install-wide user-data removal/retention policy. |
| 51 | CI pipeline | `.github/workflows` | **NOT IMPLEMENTED** | No workflow directory found | Add required checks. |
| 52 | Backend automated tests | `backend/tests` | **IMPLEMENTED BUT NOT VERIFIED** | 52 files / 359 markers | Not executed in audit; no CI. |
| 53 | Frontend automated tests | `frontend` | **NOT IMPLEMENTED** | No test script/deps/files | Add unit + e2e smoke. |
| 54 | Worker automated tests | `worker/tests` | **IMPLEMENTED BUT NOT VERIFIED** | 41 test functions | Not executed in audit. |
| 55 | Runtime Manager automated tests | `runtime-manager/src/*.rs` | **IMPLEMENTED BUT NOT VERIFIED** | 606 `#[test]` markers | Not executed in audit. |
| 56 | Installed-runtime / desktop E2E | Installer + services + SPA | **PARTIALLY IMPLEMENTED** | 2026-12-03 Stage H: artifact install/uninstall PASS, user data preserved | Runtime startup, first-run, and SPA load were BLOCKED/NOT TESTED (H3). |
| 57 | Code signing | Installer/artifacts | **NOT IMPLEMENTED** | Historical artifacts unsigned | Add signing/key custody. |
| 58 | Accessibility validation | Frontend | **NOT IMPLEMENTED** | No audit/test evidence | Add automated and manual checks. |

---

## 8. Status totals

Counted from the 58 rows above:

| Status | Count |
|---|---:|
| IMPLEMENTED AND VERIFIED | 32 |
| IMPLEMENTED BUT NOT VERIFIED | 6 |
| PARTIALLY IMPLEMENTED | 10 |
| UI ONLY | 0 |
| MOCK/PLACEHOLDER | 1 |
| BROKEN | 1 |
| NOT IMPLEMENTED | 6 |
| BLOCKED BY DEPENDENCY | 2 |

**Total:** 58.

Interpretation:

- The product’s core journeys are strongly represented.
- The **partial/broken/blocked** cluster is concentrated in release engineering, external live integrations, and runtime/desktop operation.
- The **not implemented** cluster is mostly account-lifecycle and quality/release automation, not missing core job-assistant workflows.

---

## 9. Highest-value coverage improvements

1. **Job catalog authorization** — convert #16 from partial to verified with negative tests.
2. **Clean install/first-run** — convert #47/#48 from broken/partial to verified with a live end-to-end acceptance.
3. **Tauri/Vite contract** — decide and verify #46/#49.
4. **Current test execution** — convert #52/#54/#55 from “implemented but not verified.”
5. **Frontend tests** — move #53 from not implemented.
6. **Gmail/browser scope** — explicitly qualify or defer #38/#40.
7. **Signing** — move #57 into release operations.
