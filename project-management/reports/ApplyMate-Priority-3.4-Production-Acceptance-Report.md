# ApplyMate Priority 3.4 — Production Acceptance Report

**Date:** 2026-12-05
**Mode:** Read-only security/regression acceptance and deployment preparation. No deployment or live verification.
**Final verdict:** `PARTIAL`

---

## 1. Architecture review

Reviewed against source (not prior claims):

- Provider contract, four adapters, factory, fallback orchestration, typed exceptions, encrypted `AiSetting.api_keys`, usage logging and AI settings UI are intact.
- Priority 3.1 additions (model catalog, eligibility, parameter normalizer, read-based quota, owner dashboard, configuration version) are intact and covered by tests.
- Priority 3.2 preparation adds only three standalone classes (`AiRequestState`, `AiCostRecord`, `AiIdempotency`) and one test file; none are wired into live dispatch.

**No second AI provider architecture was introduced. No existing AI responsibility was duplicated.**

---

## 2. Security findings register

| ID | Finding | Severity | Evidence | Required action |
|---|---|---|---|---|
| S-01 | No atomic quota reservation; concurrent requests can exceed limits | HIGH | `AiQuotaService::check()/evaluate()` read-then-count; global `Cache::lock('ai-quota-check',5)` | Approve and implement 3.2 migration + reservation |
| S-02 | Actual provider cost not persisted; `estimated_cost` never populated | HIGH | `AiService::logAttempt()` writes only `estimated_cost`; adapters set `actualCost` but it is logged observably only | Approve migration; wire `AiCostRecord` |
| S-03 | Settlement gap: provider may bill before local log insert; failure loses usage | HIGH | `AiService::chat()` logs after adapter return, outside any transaction | Durable reservation + settlement transaction |
| S-04 | No stored idempotency; retries can double-count | MEDIUM | `AiRequest.idempotencyKey` unused; no unique constraint | Add hashed idempotency column + unique index |
| S-05 | Fail-closed policy dormant (`enforce=false`) in production defaults | MEDIUM | `config/ai_safety.php::policy.enforce` default false | Enable only after approved live catalog verification |
| S-06 | Dashboard shows estimated cost as `0` when no estimates exist (unknown displayed as zero) | MEDIUM | `AiController::usageSummary()` casts `sum('estimated_cost')` null → 0.0; `AiSettings.vue` prints it | Display `Unknown` when no estimator/cost source is recorded |
| S-07 | No prompt-injection boundary for CV / job-description / web text | MEDIUM | No delimiter/sanitization layer found in AI services | Separate hardening phase; do not treat model output as trusted |
| S-08 | Global quota mutex serializes unrelated users | LOW | `Cache::lock('ai-quota-check', 5)` single key | Scope locks per user/period after migration |
| S-09 | Frontend has no unit-test framework; verification is build-only | LOW/INFO | No frontend test script/config found | Add framework in a later phase |
| S-10 | Global usage log list exposed to holders of `ai.usage.view` | INFO | `AiController::usage()` returns latest 50 rows; `EnsurePermission` deny-by-default | Confirm role assignment remains owner-only (no code change here) |

**No CRITICAL findings.** Credential storage, masking, redaction and bundle exposure were verified clean (see §3).

---

## 3. Credential and privacy verification

- Key status: `PRESENT`, encrypted `AiSetting.api_keys`, backend-only via `AiProviderFactory::fromSettings()` and `AiSafetyServiceProvider`; value never read or printed.
- API responses expose `masked_api_key` only; new dashboard endpoints return no key material.
- `AiProviderException` and `AiModelPolicyException` messages contain fixed identifiers only; no credential, response body or prompt text.
- Production bundle secret-pattern scan: **0 hits** (`sk-or-v1`, `sk-proj-`, `AI_OPENROUTER_KEY`).
- No `.env`, encryption key, global environment variable or config cache was modified.
- Usage logs contain user ID, provider, model, operation, tokens, duration, success, error message and policy decision — **no prompt, CV, cover letter or Gmail content**.
- Queue payloads: no AI job exists; no credential in queue payloads.

---

## 4. Authorization verification

- All `/api/v1/ai/*` routes require `auth:sanctum`; mutations require `ai.settings.update` / `ai.providers.manage`; reads require `ai.settings.view` / `ai.usage.view`.
- `EnsurePermission` is deny-by-default.
- Tests: `AiTest::test_non_admin_cannot_update_settings`, `test_non_admin_cannot_test_connection`, `AiSafetyApiTest::test_models_endpoint_requires_admin` — PASS.
- No frontend-only enforcement: settings save re-validates via `ModelEligibilityService` when enforcement is active.

---

## 5. Regression results (Priority 3.4B)

- AI-focused suites: PASS.
- **Full backend suite: `430 tests, 2500 assertions, 2 skipped — OK`.** The 2 skips are deliberate, fixed-reason approval gates (atomic reservation and MariaDB concurrency), not failures or flaky tests.
- Repeated focused runs were stable; no test passed only in isolation.
- Frontend `npm run build` (`vue-tsc -b && vite build`): PASS (188 modules transformed); bundle secret scan: 0 hits.
- PHP lint on all changed/new PHP files: PASS.
- Test isolation: PHPUnit `phpunit.xml` uses SQLite `:memory:`, array cache and sync queue. No connection to port 3306, port 8000, protected runtimes, `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate` or R11/R8 resources.

---

## 6. Owner AI dashboard verification (Priority 3.4C)

Source-verified fields in `AiController::settings()/models()/usage()` and `AiSettings.vue`:

| Field | Current behavior |
|---|---|
| Active provider / model | Verified from `AiSetting` |
| Model availability / pricing / verification | From catalog metadata when available; otherwise `UNKNOWN` |
| Last catalog refresh | Exposed (`last_refresh`) |
| Usage today / month | Exposed from `AiQuotaService::snapshot()` |
| Estimated cost | **Displays 0 when unknown — finding S-06** |
| Actual reported cost | `null` with explicit "schema approval pending" UI label; not shown as zero |
| Blocked requests | Counted from `policy_block` rows |
| Last provider error | Exposed from latest failed log |
| Remaining quota | Not yet displayed (requires reservation counters) |
| Reserved / settled / unknown outcome | Not displayed (requires migration) |
| API keys / encryption keys / tokens | Never displayed |

Permission enforcement on every AI endpoint: PASS (tests in §4). Live dashboard verification against the Owner Runtime was **not** performed (protected).

---

## 7. Cost and quota integrity

- Per-request token caps, global/user daily and monthly checks: implemented and tested.
- Atomic reservation, idempotency storage, duplicate-settlement prevention, actual-cost persistence: **BLOCKED** by migration approval.
- Unknown cost remains `null` in code; no fabricated zero in accounting.
- Paid models disabled; unknown pricing blocked; no silent paid fallback.

---

## 8. Runtime, database and compatibility

- Runtime: no deployment, no change to `37c32b63fcab9f08`, `7a7879e878ad1934` or `f1a264d1ab7a2293`; no runtime identity, DB, key, control token or recovery metadata touched.
- Services: XAMPP Apache/MySQL untouched; port 3306 and port 8000 untouched.
- Database compatibility: MariaDB required for row-lock reservation; proposal documented. No MariaDB concurrency test was executed.
- Queue: no AI job; `RunBrowserTask` and `RunJobSourceImport` unchanged.

---

## 9. Deployment proposal (NOT EXECUTED)

### Files to deploy (explicit manifest)
Backend:
`config/ai_safety.php`; `app/Providers/AiSafetyServiceProvider.php`; `bootstrap/providers.php`; `bootstrap/app.php`; `routes/api.php`; `app/Models/AiSetting.php`; `app/Services/Ai/AiService.php`; `app/Services/Ai/DTOs/AiRequest.php`; `app/Services/Ai/DTOs/AiResponse.php`; `app/Services/Ai/Providers/{OpenRouterProvider,OpenAiProvider,OllamaProvider}.php`; `app/Services/Ai/ModelCatalog/{ModelMetadata,ModelCatalogClient,ModelCatalogService,ProviderCapabilities,ProviderCapabilityRegistry,AiParameterNormalizer,AiQuotaService,ModelEligibilityService}.php`; `app/Services/Ai/Exceptions/{ModelCatalogException,AiModelPolicyException,AiParameterException}.php`; `app/Services/Ai/Usage/{AiRequestState,AiCostRecord,AiIdempotency}.php`; `app/Http/Controllers/Api/V1/AiController.php`.
Frontend: `frontend/src/pages/AiSettings.vue` and regenerated `backend/public/build/*` assets.

### Files to exclude
`.env`, `backend/.env`, application/encryption keys, any secret value, `vendor/`, `node_modules/`, test databases, log files, protected runtime directories, untracked reports not in the manifest, and any file outside the approved project scope.

### Database migration requirements
The `ApplyMate-Priority-3.2-Database-Migration-Proposal.md` changes are required before cost/reservation guarantees can be claimed. They are **not approved and not applied**.

### Backup plan
Owner-controlled snapshot of runtime database and runtime directory before deployment. No backup was created in this phase.

### Rollback plan
Because the worktree has many pre-existing uncommitted changes, rollback must use a verified file-level snapshot of the manifest above, **never** a broad `git checkout`, `git reset`, `git clean` or wildcard deletion. Preserve all untracked files and historical reports.

### Queue workers
No AI queue job exists, so no queue schema or worker change is required for this phase. Any worker restart needs explicit approval.

### Configuration changes
None by this task. Enabling `AI_CATALOG_LIVE_ENABLED` / `AI_SAFETY_ENFORCE` must wait for verified live catalog results and owner approval. No `.env` edit.

### Verification steps after approval
Focused AI tests → full backend suite → frontend build → health check → admin-only AI settings/models/usage endpoints → confirm no key material in responses → **no live inference until separately approved**.

### Risks / expected downtime
File-level deployment with no migration: no expected downtime. With migration: short maintenance window and rollback rehearsal required.

---

## 10. Production readiness assessment (20 criteria)

| # | Area | Status |
|---|---|---|
| 1 | Architecture | PASS |
| 2 | Provider reliability | PARTIAL (mock-only verification) |
| 3 | Model availability | BLOCKED |
| 4 | Pricing safety | PARTIAL (implemented, dormant) |
| 5 | Quota enforcement | PARTIAL (read-based) |
| 6 | Cost accounting | BLOCKED |
| 7 | Idempotency | PARTIAL (prepared only) |
| 8 | Request lifecycle | PARTIAL (prepared only) |
| 9 | Timeout recovery | PARTIAL |
| 10 | Fallback behavior | PARTIAL (mocked) |
| 11 | Queue reliability | PARTIAL (no AI job) |
| 12 | Security | PARTIAL |
| 13 | Privacy | PASS |
| 14 | Dashboard correctness | PARTIAL (S-06) |
| 15 | Automated test stability | PASS |
| 16 | Runtime compatibility | BLOCKED (not deployed) |
| 17 | Database compatibility | BLOCKED (migration unapproved) |
| 18 | Rollback readiness | PARTIAL (proposal only) |
| 19 | Backup readiness | BLOCKED (owner action) |
| 20 | Operational monitoring | PARTIAL |

No average percentage is used to conceal blockers.

---

## 11. Remaining risks and approvals

Risks: concurrent quota bypass until S-01 is fixed; unrecorded provider cost until S-02/S-03 fixed; unknown displayed as zero (S-06); unverified model; no prompt-injection boundary (S-07).

Owner approvals required: Priority 3.2 migration · live OpenRouter catalog request · live inference · local AI verification (with installed model) · deployment to `37c32b63fcab9f08` · any queue worker restart.

**Final verdict:** `PARTIAL` — audit, security review, regression and deployment preparation are complete; live verification, migrations and deployment remain approval-gated and were not performed.
