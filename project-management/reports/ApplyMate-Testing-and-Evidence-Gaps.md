# ApplyMate — Testing and Evidence Gaps

**Date:** 2026-12-03  
**Commit:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`  
**Method:** Read-only inventory and source inspection. No test suite, build, installer, service, database, or live integration was executed.

---

## 1. Executive finding

ApplyMate does **not** lack tests. It lacks **CI-enforced evidence tied to the audited commit**.

| Asset | Count | Status in this audit |
|---|---:|---|
| Backend PHP test files | **52** | Inventoried; not run |
| Backend test markers | **359** | Inventoried; not run |
| Worker Python test functions | **41** | Inventoried; not run |
| Runtime Manager `#[test]` markers | **606** | Inventoried; not run |
| Tauri shell tests | **1** | Inventoried; not run |
| Frontend test files/scripts/dependencies | **0** | Not implemented |
| CI workflows | **0** | Not implemented |

Recorded execution does exist, but it is not a release gate: the 2026-11-26 generic first-run implementation acceptance reports **822 Runtime Manager tests**, **287 backend PHPUnit tests**, **60 root Laravel tests**, **1 Tauri test**, TypeScript checking, and a frontend build passing, plus a separate 14-scenario isolated acceptance. That run predates the audit by a week, ran against a dirty working tree, is not tied to `a5c885b`, and excludes MySQL parity, frontend unit tests, and installer/runtime E2E.

This is a **HIGH** evidence gap because the project is preparing for release and the most important security regression — cross-user job-catalog writes — has no test. Acceptance reports are useful corroboration but do not prove the current HEAD.

---

## 2. What was reviewed

- `backend/tests/` directory tree and test sources.
- `backend/phpunit.xml`.
- `backend/composer.json` scripts.
- `frontend/package.json` scripts/dependencies.
- `worker/tests/` and worker test functions.
- `runtime-manager/src/*.rs` test markers.
- `src-tauri/src/lib.rs` test marker.
- Existing acceptance reports under `project-management/reports/`.
- Build/test-related configuration and repository automation.

No test command was executed, per the read-only audit constraint.

---

## 3. Test asset inventory

### 3.1 Backend

- **52 PHP test files**, **359 test markers**.
- Feature tests: 47 files.
- Unit tests: 3 files.
- Fixtures: 1 file.
- Security tests: 4 files (`SecurityTestCase.php`, `StatefulSessionTest.php`, `TransportSurfaceTest.php`, `TrustedHostTest.php`).

Feature test distribution:

| Area | Files |
|---|---:|
| Ai | 2 |
| Api | 4 |
| ApplicationLifecycle | 1 |
| ApplicationPreparation | 1 |
| Applications | 5 |
| Auth | 1 |
| BackupRestore | 1 |
| BrowserAutomation | 2 |
| Documents | 1 |
| EmailMonitoring | 1 |
| JobImport | 4 |
| JobPreferences | 1 |
| Jobs | 9 |
| Notifications | 2 |
| Profile | 2 |
| ResumeAnalysis | 1 |
| SavedSearch | 3 |
| Security | 4 |
| UpdateManager | 1 |

**Assessment:** broad feature coverage, including many ownership-negative tests (applications, preparation, execution, readiness, workflow, exports). The notable exception is the global job catalog write path.

### 3.2 Worker

- 41 test functions across health/readiness, launcher, protected token, and an E2E probe.
- Tests cover token rejection, loopback/URL safety, health/ready behavior, and launcher behavior.
- They are Python tests, not part of the backend PHP suite.

### 3.3 Runtime Manager

- 606 `#[test]` markers in `runtime-manager/src/*.rs`.
- Rich unit coverage of lifecycle, provisioning, path/service validation, database configuration, process identity, and first-run state.
- Tests do not constitute a clean-install acceptance run.

### 3.4 Tauri

- 1 test in `src-tauri/src/lib.rs:204` for serialization of helper JSON.

### 3.5 Frontend

- No `test` script in `frontend/package.json`.
- No Vitest/Jest/Playwright/Cypress dependency.
- No frontend test files found.
- No component, router, store, or API-client tests.

### 3.6 CI

- No `.github/workflows` directory.
- No GitLab/CircleCI equivalent.
- No required status checks.
- No artifact build pipeline.

---

## 4. Backend test configuration

`backend/phpunit.xml`:

- `APP_ENV=testing`
- `CACHE_STORE=array`
- `DB_CONNECTION=sqlite`
- `DB_DATABASE=:memory:`
- `MAIL_MAILER=array`
- `QUEUE_CONNECTION=sync`
- `SESSION_DRIVER=array`
- `BCRYPT_ROUNDS=4`

**Implication:** the suite is fast and isolated, but it does **not** exercise the production database engine (MariaDB/MySQL), real queue workers, real sessions, or real mail. SQLite/MySQL behavioral differences remain untested, especially around indexes, JSON, collations, and concurrency.

**Positive:** in-memory SQLite and sync queue are appropriate for unit/feature regression speed. They should be paired with a MySQL lane, not replaced.

---

## 5. Test coverage by feature

This table summarizes current **test-source coverage**, not executed results.

| Feature | Existing coverage | Assessment |
|---|---|---|
| Auth/session/CSRF | `AuthTest`, `Security/*` | Strong source coverage; not run. |
| Trusted host/security headers | `Security/*` | Strong source coverage; not run. |
| Profile/education/experience/skills | `ProfileTest` | Strong. |
| Resume upload/analysis | `ResumeAnalysisTest`, profile tests | Strong, mock AI. |
| Job discovery/filter/pagination | `JobDiscoveryTest`, `JobTest` | Strong. |
| Job CRUD | `JobTest` | Functional only; **no cross-user authz**. |
| Job catalog authorization | None | **HIGH gap.** |
| Saved jobs | `JobTest` | Strong. |
| Preferences | `JobPreferences` | Strong. |
| Saved searches | `SavedSearch` tests | Strong. |
| Job imports/adapters | `JobImport` tests | Strong with fixtures/mocks; no live boards. |
| Applications CRUD/status | `ApplicationTest` | Strong, including ownership. |
| Application lifecycle | `ApplicationLifecycleTest` | Strong. |
| Preparation/interview/follow-up | Dedicated tests | Strong. |
| Eligibility | Eligibility tests + UI source | Source coverage; not run. |
| Readiness/workflow/execution | Dedicated tests | Strong, including ownership. |
| Analytics | `ApplicationAnalyticsTest` | Strong. |
| Notifications | Notification tests | Strong. |
| Document export | `DocumentExportTest` | Strong. |
| AI providers/settings | `AiTest`, `AiProviderFailureTest` | Strong with mock/failure cases. |
| Gmail | `EmailMonitoringTest` | Mock/fake only; live blocked. |
| Browser worker | Worker tests + BrowserTask tests | Strong for narrow read-only code; live blocked. |
| Backup/restore | `BackupRestoreTest` | Admin/list/import/export; destructive restore and arbitrary paths not covered enough. |
| Updates | `UpdateLifecycleTest` | Lifecycle coverage; signature-required and path-boundary gaps. |
| Runtime control | Runtime Manager tests + API tests | Strong source; installed E2E absent. |
| Desktop/Tauri | 1 serialization test | Build/distribution untested. |
| Installer/first-run | Generic first-run offline tests + 2026-12-03 Stage H install/uninstall | Source and offline coverage strong; live first-run/startup blocked at datadir gate. |
| Frontend | None | **Gap.** |
| CI | None | **Gap.** |

---

## 6. Findings

### TST-01 — No CI-enforced or commit-tied test evidence

| Field | Detail |
|---|---|
| **ID / title** | TST-01 — No CI-enforced or commit-tied test evidence |
| **Severity** | HIGH |
| **Classification** | Confirmed |
| **Component** | Verification/release evidence |
| **Exact paths** | `backend/tests/`; `worker/tests/`; `runtime-manager/src/`; `src-tauri/src/lib.rs`; `project-management/reports/ApplyMate-Generic-First-Run-Provisioning-Implementation-Acceptance.md` |
| **Symbols / keys** | PHPUnit, Python tests, Rust `#[test]`, Tauri test, recorded 822/287/60/1 counts |
| **Lines** | N/A — absence of CI and commit-tied results is an audit fact |
| **Observed** | 52 backend files / 359 markers, 41 worker test functions, 606 Runtime Manager markers, and 1 Tauri test exist. The 2026-11-26 implementation acceptance records a passing run (822 Runtime Manager, 287 backend, 60 root Laravel, 1 Tauri, plus TypeScript and build). No suite was run during this audit, and no CI run or artifact ties any result to `a5c885b`. |
| **Expected** | A release candidate should have an automated, reproducible run at its exact commit, with logs, pass/fail counts, and a required status check. |
| **Evidence source** | Repository inventory; absence of CI; 2026-11-26 acceptance report; audit constraint |
| **Reproduction status** | Not tested in this audit; prior recorded run is unverified here. |
| **Root cause** | Manual acceptance model; no CI; tests not coupled to the release gate. |
| **Impact** | A green suite is assumed from a week-old dirty-tree run, not demonstrated at the release commit. Regressions can ship. |
| **Correction** | Add CI; execute backend/worker/runtime/frontend/build/install lanes at the release commit; publish evidence. |
| **Dependencies** | REL-05 roadmap. |
| **Complexity** | M |

### TST-02 — No cross-user authorization tests for job catalog writes

| Field | Detail |
|---|---|
| **ID / title** | TST-02 — No cross-user authorization tests for job catalog writes |
| **Severity** | HIGH |
| **Classification** | Confirmed |
| **Component** | Backend authorization tests |
| **Exact paths** | `backend/tests/Feature/Jobs/JobTest.php`; `backend/routes/api.php`; `backend/app/Http/Controllers/Api/V1/JobController.php` |
| **Symbols / routes** | `test_jobs_require_authentication`, `test_job_crud`; `POST/PUT/DELETE /api/v1/jobs` |
| **Lines** | `JobTest.php:45-68`; `api.php:88-95`; `JobController.php:96-250` |
| **Observed** | `JobTest` verifies authentication and CRUD by one user. It does not create a second user, attempt to update/delete the first user's/global job, or assert 403. |
| **Expected** | If catalog writes are admin-only, non-admins must be denied. If owner-scoped, non-owners must be denied. Tests should cover both. |
| **Evidence source** | Current test source/controller |
| **Reproduction status** | Static confirmed. |
| **Root cause** | The test suite mirrored the implementation’s assumption that all authenticated users may write jobs. |
| **Impact** | SEC-01 can be fixed or reintroduced without a test failure. |
| **Correction** | Add the P0 negative/positive tests listed in the roadmap. |
| **Dependencies** | SEC-01 product decision. |
| **Complexity** | S |

### TST-03 — No frontend automated tests

| Field | Detail |
|---|---|
| **ID / title** | TST-03 — No frontend automated tests |
| **Severity** | MEDIUM |
| **Classification** | Confirmed |
| **Component** | Frontend quality |
| **Exact path** | `frontend/package.json` |
| **Symbols / keys** | `scripts`, `devDependencies` |
| **Lines** | `package.json:4-8` has dev/build/preview; no test dependency exists |
| **Observed** | Router guards, auth store, API client, pages, and services have no unit/component/E2E tests. |
| **Expected** | At minimum: auth guard tests, API 401/419 handling, form validation, critical journeys, and a build smoke test. |
| **Evidence source** | Current package manifest; file inventory |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Frontend was validated through manual builds/acceptance. |
| **Impact** | UI regressions and route-guard mistakes are unguarded. |
| **Correction** | Add Vitest + Vue Test Utils and a Playwright smoke suite for login, jobs, application, and admin guard. |
| **Dependencies** | P3. |
| **Complexity** | M |

### TST-04 — Test configuration is SQLite-only; no MySQL parity lane

| Field | Detail |
|---|---|
| **ID / title** | TST-04 — Test configuration is SQLite-only; no MySQL parity lane |
| **Severity** | MEDIUM |
| **Classification** | Confirmed |
| **Component** | Database test coverage |
| **Exact path** | `backend/phpunit.xml` |
| **Symbols / keys** | `DB_CONNECTION=sqlite`, `DB_DATABASE=:memory:` |
| **Lines** | `phpunit.xml:27-28` |
| **Observed** | The only configured test database is in-memory SQLite. Production uses MariaDB/MySQL. |
| **Expected** | A MySQL/MariaDB lane should run migrations and core feature/security tests. |
| **Evidence source** | Current PHPUnit config; database config |
| **Reproduction status** | Static confirmed. |
| **Root cause** | SQLite chosen for speed and isolation. |
| **Impact** | DB-specific failures, index/FK behavior, JSON queries, and locking issues can escape. |
| **Correction** | Add a CI service container for MariaDB/MySQL and run migrations plus core tests. |
| **Dependencies** | CI. |
| **Complexity** | M |

### TST-05 — Installed-runtime and live-integration acceptance remain incomplete

| Field | Detail |
|---|---|
| **ID / title** | TST-05 — Installed-runtime and live-integration acceptance remain incomplete |
| **Severity** | MEDIUM |
| **Classification** | Confirmed |
| **Component** | Release acceptance |
| **Exact paths** | `project-management/reports/Stage-H-Final-Installer-Revalidation-Acceptance.md`; `installer/`; `runtime-manager/`; `worker/` |
| **Symbols / keys** | Stage H H1–H5; `mariadb_init_datadir_unavailable`; Runtime Manager Phase 2; Gmail owner gate |
| **Lines** | Stage H: H1 PASS, H2 install PASS / first-run BLOCKED, H3 BLOCKED/NOT TESTED, H4 uninstall PASS, H5 data preserved; no current runtime/SPA acceptance artifact |
| **Observed** | The 2026-12-03 Stage H revalidation gives strong current evidence for artifact identity, install, uninstall, and user-data preservation. It does not give runtime evidence: first-run `--execute` stops at the datadir gate, full startup is BLOCKED/NOT TESTED, and the SPA was never loaded. Gmail live is blocked by owner configuration; browser live qualification is not established. |
| **Expected** | A release candidate should have fresh install, first-run, service health, SPA load, shutdown/uninstall, and scoped live-integration evidence at the exact release artifact. |
| **Evidence source** | Current Stage H report; report inventory |
| **Reproduction status** | Stage H install/uninstall recorded; runtime and live integration NOT TESTED. |
| **Root cause** | Acceptance is manual, expensive, and partly gated on owner authorization and interactive secrets. |
| **Impact** | Install-path claims are supported, but runtime/desktop and live-integration claims remain unproven. |
| **Correction** | Complete H3 (and SPA load) at the release commit; record artifact hashes and limits; qualify or explicitly defer Gmail/browser live behavior. |
| **Dependencies** | P1/P3; owner approval for live calls. |
| **Complexity** | L |

---

## 7. Missing high-value tests

### 7.1 Security

- Non-admin job create/update/delete → 403.
- Owner/non-owner job write behavior (if owner-scoped).
- Backup/update path escaping via `..`, absolute paths, symlinks/junctions.
- Required-signature rejection for missing/invalid signature.
- Mass-assignment of `is_admin` rejected.
- Packaged `APP_ENV != local` assertion.
- Security headers on error responses and downloads.
- Host rejection on non-local environment.
- Worker token placeholder rejection and URL private-range blocking (already partially covered).

### 7.2 Runtime/install

- Parameterized installer build from clean source.
- Fresh install → first-run → migrations → admin → five services ready → SPA load.
- First-run failure modes: missing DB, bad secret, port conflict, migration failure.
- Uninstall with user-data preservation/removal policy.
- Runtime Manager start/stop/restart limits/recovery at the release artifact.
- Tauri build and SPA load (or explicit shell-out-of-scope test).

### 7.3 Frontend

- Auth guard redirect and admin guard.
- 401/419 interceptor behavior.
- Critical form validation and error states.
- Eligibility evidence create/read UI.
- Runtime page behavior outside Tauri.
- Production build manifest/entry resolution.

### 7.4 Data/behavior

- MySQL migration parity.
- Queue worker + scheduler real execution.
- Backup restore round-trip on disposable data.
- Update rollback/recovery with a signed package.
- Cross-user access matrix for every owned resource.

---

## 8. Evidence quality assessment

| Evidence source | Quality | Why |
|---|---|---|
| Current source/controller inspection | **Strong** | Exact code paths and lines. |
| Backend test source inventory | **Strong for coverage presence** | Does not prove pass. |
| Stage H (2026-12-03) install/uninstall report | **Moderate–strong for install** | Real current live evidence for artifact identity/install/uninstall; runtime phase BLOCKED. |
| Gmail mock tests | **Moderate** | Confirms code design; not live provider behavior. |
| Frontend build artifacts | **Weak** | Manifest exists, but no index; not built in audit. |
| No CI output | **Absent** | No enforced current signal. |
| No current installed E2E | **Absent** | Release claims are unsupported. |

---

## 9. Recommended verification plan

### 9.1 P0 (security)

Run/write:

```text
backend: php artisan test --testsuite=Feature --filter=Job
backend: php artisan test --filter=Backup
backend: php artisan test --filter=Update
```

Add the missing negative tests before treating any result as meaningful.

### 9.2 P1 (install)

- Build installer from a parameterized payload path on a clean build host.
- Run fresh install in an isolated VM/profile.
- Verify first-run, migrations, admin creation, five services, health, SPA.
- Verify uninstall and user-data policy.

### 9.3 P2 (hardening)

- Add CI required checks.
- Add signature-required test and key-provisioning runbook.
- Add policy/authorization matrix tests.
- Add MySQL service lane.

### 9.4 P3 (release evidence)

- Backend suite on SQLite and MySQL.
- Worker suite.
- Runtime Manager suite.
- Frontend typecheck/build and smoke tests.
- Installer/desktop E2E.
- Optional Gmail/browser live qualification with owner approval and synthetic data.

---

## 10. Test evidence acceptance criteria

A release evidence package is acceptable only when it includes:

1. Exact commit SHA.
2. Exact artifact hashes.
3. Test command lines and pass/fail counts.
4. CI run IDs or signed local logs.
5. Backend SQLite + MySQL results.
6. Frontend build/typecheck result.
7. Worker and Runtime Manager results.
8. Fresh-install and first-run logs.
9. Service health and SPA load evidence.
10. Security negative-test results.
11. Explicit live-integration scope decision.
12. Known limitations and unexecuted areas.

---

## 11. Bottom line

The project has invested in tests, but the **release gate is currently evidence-blind**. The fastest path to credibility is not “write more tests everywhere”; it is:

1. fix the two high-risk security boundaries with tests;
2. add CI and run the existing suites at the current commit;
3. add MySQL parity;
4. produce fresh install/runtime evidence;
5. explicitly qualify or defer Gmail/browser live behavior.

Until then, any statement that ApplyMate "passes" should be treated as offline/acceptance-level or source-level, not current release proof.
