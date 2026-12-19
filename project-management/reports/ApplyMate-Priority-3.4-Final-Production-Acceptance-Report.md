# ApplyMate Priority 3.4 — Final Production Acceptance Report

**Date:** 2026-12-05
**Mode:** Security audit, regression, dashboard verification and deployment preparation. No deployment.
**Final verdict:** `PARTIAL`

---

## 1. Security audit

Inspected: API authentication, permissions, model eligibility, provider dispatch authorization, quota bypass, idempotency abuse, replay, HMAC protection, secret exposure, result-envelope protection, error leakage, logging, rate limiting, validation, mass assignment, raw SQL, concurrency.

| ID | Severity | Finding | Evidence | Action |
|---|---|---|---|---|
| S-01 | HIGH | No atomic quota reservation; concurrent bypass possible | `AiQuotaService::check()/evaluate()` | Gate A/B required |
| S-02 | HIGH | Actual cost not persisted | `AiService::logAttempt()` | Gate A required |
| S-03 | HIGH | Settlement gap after provider billing | `AiService::chat()` logging after response | Gate A required |
| S-04 | MEDIUM | No idempotency storage/replay | `AiRequest.idempotencyKey` unused | Gate A required |
| S-05 | MEDIUM | Fail-closed policy dormant (`enforce=false`) | `config/ai_safety.php` | Enable only after live catalog approval |
| S-06 | **RESOLVED** | Unknown cost displayed as zero | `AiController::usageSummary()` + `AiSettings.vue` | Fixed this phase; test added |
| S-07 | MEDIUM | No prompt-injection boundary | AI services | Separate hardening phase |
| S-08 | LOW | Global quota mutex | `Cache::lock('ai-quota-check',5)` | Scope after migration |
| S-09 | LOW | No frontend unit-test framework | `frontend/package.json` | Later phase |
| S-10 | INFO | Global 50-row usage log to `ai.usage.view` holders | `AiController::usage()` | Confirm owner-only role assignment |
| S-11 | MEDIUM | No HTTP rate limiter on AI routes | `routes/api.php` — 0 `throttle` matches on AI routes | Add per-user throttling after migration approval |

**No CRITICAL findings.** Mass assignment is limited by explicit `$fillable` on `AiSetting`/`AiUsageLog`; no raw SQL fragments in AI path; generic API error responses; typed exceptions carry fixed messages only; no credential in logs, reports or bundles (scan = 0 hits).

---

## 2. Regression results

- Focused AI configuration, eligibility, quota, idempotency-preparation, provider, fallback and security tests: PASS.
- **Full backend suite: `431 tests, 2512 assertions, 2 skipped — OK`.** Skips are fixed-reason approval gates, not failures.
- Frontend `vue-tsc -b && vite build`: PASS (bundle secret scan 0 hits).
- PHP lint on changed PHP files: PASS.
- Static analysis: `NOT VERIFIED` — no PHPStan/Larastan installed; nothing installed.
- Environment: PHPUnit SQLite `:memory:`, array cache, sync queue. No protected DB/port used.

---

## 3. Dashboard verification

Verified from source and API tests (no live runtime access):

- Active provider/model, model status, pricing classification, blocked reasons, last catalog refresh — present in `/ai/settings` and `/ai/models`.
- Today/month usage, blocked count, last error — present.
- **Estimated cost:** now `null` + `estimated_cost_known=false` when unknown; Vue shows "Unknown (no estimate recorded)" — fixed this phase.
- **Actual reported cost:** `null` + "Unknown (schema approval pending)" — never shown as zero.
- Token usage, request status, provider attempt info, reserved/settled state — **not available** (requires migration).
- Search/filters on model list — present (`search` query plus client-side filter).
- Owner-only access enforced by `permission:ai.*` and `EnsurePermission` deny-by-default; tests PASS.
- No API key, HMAC secret or encrypted result data exposed by any endpoint.

---

## 4. Production readiness checklist

| # | Area | Status |
|---|---|---|
| 1 | Database compatibility | `BLOCKED` — no approved MariaDB verification; port 3306 excluded |
| 2 | Migration safety | `BLOCKED` — REV2 design approved? No; no DDL applied |
| 3 | Quota integrity | `PARTIAL` — read-based only |
| 4 | Cost integrity | `PARTIAL` — classifier prepared; no persistence |
| 5 | Idempotency | `PARTIAL` — hashing prepared; no storage/replay |
| 6 | Provider availability | `BLOCKED` — no live catalog/inference |
| 7 | Local fallback | `BLOCKED` — no installed model/endpoint; Gate E |
| 8 | Secret handling | `PASS` |
| 9 | Authentication and authorization | `PASS` |
| 10 | Frontend build | `PASS` |
| 11 | Regression tests | `PASS` (2 deliberate skips) |
| 12 | Runtime compatibility | `NOT VERIFIED` — protected runtime untouched |
| 13 | Rollback plan | `PARTIAL` — documented in REV2; not exercised |
| 14 | Monitoring and reconciliation | `PARTIAL` — design only |
| 15 | Known limitations | `PARTIAL` — documented in final owner report |

No average score is used; blockers remain visible.

---

## 5. Deployment preparation (Gate F — NOT APPROVED, NOT EXECUTED)

Target: runtime `37c32b63fcab9f08`, `http://127.0.0.1:8080`. No contact was made with this runtime. Other protected runtimes `7a7879e878ad1934`, `f1a264d1ab7a2293` untouched.

### 5.1 File manifest with SHA-256 hashes (full)
```
084d8f876f4e9da3b40e092578b8930cd9abfe57c681209289de571a475a246d  backend/config/ai_safety.php
43824c3abc2c17a36afd15582a532b28f90e17f56f3773778d433f5e52d9d026  backend/app/Providers/AiSafetyServiceProvider.php
53d65805eec4e66ef14741ae72e4be87404a7fa7c20caf050a9fe73cb12e0acd  backend/bootstrap/providers.php
4d17e8611bf7ab546e8070201a7e0e3fa12904e3d1e337690a25941acb15d0ce  backend/bootstrap/app.php
2eb886b67fd650591a0aa5a00bc9fc19fb389a9da73de22b1fbcbb8e1c613b2a  backend/routes/api.php
e3643c309a838c8505c9a9e1c726fc4a49232fdd997cdc3f351775ec42c5842e  backend/app/Models/AiSetting.php
49c5f71bd4bf7b1ad0fa0734fa716d6ffd847b44b133a192c40108c1aa508553  backend/app/Services/Ai/AiService.php
0a44d8663c5845e6fed072ad0c99b254331f5dbf15654160e958d011f5059c1a  backend/app/Services/Ai/DTOs/AiRequest.php
3a5ad1387bb6198c413ee1db768375406e00635d0513821910d5f96af4f4ad77  backend/app/Services/Ai/DTOs/AiResponse.php
76e49d81d2575793057053411222f3e9f497b3edfe7cba4ad3544b31af9e8102  backend/app/Services/Ai/Providers/OpenRouterProvider.php
af139ba807b3ff358161951f6c6ca5e16029fe08ae3fcb2688e7864f720635c3  backend/app/Services/Ai/Providers/OpenAiProvider.php
5c555b6cc28966015b38f887dfb53190904c97c7b962af392f5e5d4abf310c33  backend/app/Services/Ai/Providers/OllamaProvider.php
3aa7006b1a1191d6925f50f793c4c79115b5442a1fe220ff3b723a41404c61b3  backend/app/Services/Ai/Exceptions/ModelCatalogException.php
8fbfc0d9b5c6ec3aed9694e4f0fbd68960c039533d7a26fc529f29d494755d7f  backend/app/Services/Ai/Exceptions/AiModelPolicyException.php
07726b7af1d8034b5172cab0f1e282e1e64dfccc2dabb2c815ddcfaf6ade0c01  backend/app/Services/Ai/Exceptions/AiParameterException.php
f6856128f4a3f79fdafd397e43fac555c7482ef237ae84d42d3c4ffb14826759  backend/app/Services/Ai/Usage/AiRequestState.php
ae292e3db39ed3d84886480f69d9370a53d93fbfc6cf6b6802573095469c81af  backend/app/Services/Ai/Usage/AiCostRecord.php
29be9daea1888f86c10d2a38b80af7bd33d25972b519a4f8b9bc296cf14e5304  backend/app/Services/Ai/Usage/AiIdempotency.php
bec7abcea17579e22ac671a61709d8859ee4423ff8d71227e8a5bfe0dafea39b  backend/app/Http/Controllers/Api/V1/AiController.php
9d8340232c470f9cc1f9f202ca31acb7bdeb1ef4558f66e391062854b587ad8e  frontend/src/pages/AiSettings.vue
9cdd9ed122aaa4a75f0861b4a70194d709e260502184332a6678d4873bf0b3f9  backend/app/Services/Ai/ModelCatalog/AiParameterNormalizer.php
3108d0382538d7cf8b93efdd03f2196ab6666a07518b645adcc51e94435c11cf  backend/app/Services/Ai/ModelCatalog/AiQuotaService.php
8a95b34db8442c1272e153a7e8bf288f5fda7f5084b20258941b2285c9ec3ee5  backend/app/Services/Ai/ModelCatalog/ModelCatalogClient.php
18c0de5b7a097da1812554beb75dd56bc8a6fe1c579f50fe177b8bb56415418b  backend/app/Services/Ai/ModelCatalog/ModelCatalogService.php
cf9cfbc3c38c086ea4370404385613ec30f09a953b5e36043cff2a6172fbbfd2  backend/app/Services/Ai/ModelCatalog/ModelEligibilityService.php
94535f862ad05f0e4f0579c5d79e1ece7e8adf3bb9bb9a9eadf981a21c1e6f84  backend/app/Services/Ai/ModelCatalog/ModelMetadata.php
9aefa6548a1e942e3cb523867684f03020c9bb09d746d8e1a0aaa2cbbf913ad9  backend/app/Services/Ai/ModelCatalog/ProviderCapabilities.php
d4a3a33770c74586aa9bd154d5be9e32f8cc8914aff87247a84b08b4985742d2  backend/app/Services/Ai/ModelCatalog/ProviderCapabilityRegistry.php
```
Plus regenerated `backend/public/build/*` assets from the successful production build.

### 5.2 Exclusions
`.env`, `backend/.env`, encryption keys/secrets, `vendor/`, `node_modules/`, test artifacts/database files, protected runtime directories, reports not in scope, and any file outside the approved project scope.

### 5.3 Other deployment prerequisites
- Database migration status: no migration created/applied; REV2 blocked.
- Backup/rollback location: **owner-supplied**; no backup created.
- Runtime compatibility and health baseline: `NOT VERIFIED` (runtime protected; not contacted).
- Disk space: 12.56 GB free on C: (checked before build/tests).
- Queue workers: no AI job; no worker restart required or performed.
- Steps: verify hashes → create owner backup → deploy manifest → run focused/full tests → frontend build → verify admin AI endpoints → no live inference until separately approved.
- Risks/expected downtime: no expected downtime for file-only deployment; migration would require a maintenance window.
- Rollback: file-level restore from a verified snapshot; **never** `git checkout`, `git reset`, `git clean` or wildcard deletion (the worktree has hundreds of pre-existing changes).

**Final verdict:** `PARTIAL` — acceptance evidence and deployment package are prepared; live verification, migration and deployment remain blocked.
