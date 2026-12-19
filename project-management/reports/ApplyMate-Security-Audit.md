# ApplyMate — Security Audit

**Date:** 2026-12-03  
**Commit:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`  
**Method:** Read-only static security review; no live exploitation, service start, credential use, or external call.  
**Overall project verdict:** NEEDS MAJOR REMEDIATION (see full audit)

---

## 1. Security verdict

ApplyMate has a **credible security baseline**: Sanctum SPA authentication, CSRF, trusted hosts, security headers, rate limits, encrypted external credentials, owner-scoped user data, URL safety controls, a loopback-only worker, and protected runtime IPC.

It also has **two high-impact authorization boundaries that are not enforced**, an **optional update-authenticity control**, and a **filesystem-path trust problem in admin-only APIs**. These are not theoretical style issues; they are concrete code paths.

| Risk area | Rating | Reason |
|---|---|---|
| Shared job-catalog integrity | **HIGH** | Any authenticated user can write/delete global jobs. |
| Admin filesystem boundary | **HIGH** | Backup/update APIs accept arbitrary caller paths. |
| Update publisher authenticity | **MEDIUM** | Signature requirement defaults off. |
| Authorization consistency | **MEDIUM** | No policies/gates; ad hoc checks. |
| Privilege mass assignment | **LOW** | `is_admin` is fillable but not currently exposed. |
| Host-header enforcement | **LOW** | Disabled under sample `APP_ENV=local`. |
| Secret storage/exposure | **Strong** | Encrypted casts, masked responses, DPAPI, protected pipe. |
| Browser/worker network safety | **Strong** | Loopback bind, token auth, private-address blocking. |
| Frontend injection surface | **Strong** | No `v-html`/`innerHTML`/`eval` found. |

---

## 2. Scope and method

### 2.1 Reviewed

- Route/middleware map in `backend/routes/api.php` and `backend/bootstrap/app.php`.
- Authentication, session, CSRF, admin middleware, trusted host, security headers, error handling.
- All API controllers for ownership and admin enforcement.
- Models for mass assignment, hidden fields, and casts.
- Backup/restore and update services for path handling, archive safety, and trust.
- AI and Gmail secret storage and response masking.
- Job-import adapters and URL safety.
- Browser worker token, bind, URL safety, and task surface.
- Runtime Manager IPC/auth primitives and Tauri capabilities.
- Frontend API client, auth store, router guards, and render sinks.
- Existing security tests.

### 2.2 Not performed

- No live authentication, authorization bypass, path traversal, SSRF, update tamper, or token theft test.
- No service, database, installer, Gmail, AI, browser, or network execution.
- No secret value inspection beyond key names and code behavior.

### 2.3 Evidence classes

| Class | Meaning |
|---|---|
| **Confirmed** | Source and/or artifact directly supports the finding. |
| **Likely** | Source strongly indicates behavior; no runtime reproduction. |
| **Potential** | Current code does not exploit it, but a realistic change/configuration could. |
| **Not Verified** | Evidence insufficient without prohibited execution. |

---

## 3. Threat model

### 3.1 Assets

- User profile, resumes, education, experience, applications, notes, interview/follow-up content.
- Gmail OAuth tokens, mailbox metadata, classifications.
- AI provider API keys and usage records.
- Local database credentials and application key.
- Backup archives and update packages.
- Local filesystem paths reachable by the Laravel process.
- Shared job catalog and recommendations.
- Runtime control channel and worker token.

### 3.2 Actors

- Unauthenticated local process/user able to reach the loopback service.
- Authenticated ordinary user.
- Admin user or a compromised admin session.
- Malicious or compromised job source / imported content.
- Malicious website visited by the browser worker.
- Compromised update manifest/package channel.
- Compromised dependency or build artifact.
- Local attacker with filesystem access.

### 3.3 Trust boundaries

1. Browser SPA ↔ Laravel API (session/CSRF/host/origin).
2. Laravel ↔ MariaDB (protected runtime config).
3. Laravel ↔ Python worker (loopback + token).
4. Laravel ↔ Runtime Manager (protected named pipe).
5. Tauri shell ↔ Runtime Manager (install ID + control token + challenge).
6. Laravel ↔ external AI/Gmail/job boards (HTTPS, URL safety, encrypted secrets).
7. Admin API ↔ local filesystem (backup/update paths) — **weakest boundary**.
8. Update channel ↔ installed application (checksum, optional signature).

---

## 4. Findings

### SEC-01 — Any authenticated user can write or delete global job listings

| Field | Detail |
|---|---|
| **ID / title** | SEC-01 — Any authenticated user can write or delete global job listings |
| **Severity** | HIGH |
| **Classification** | Confirmed |
| **Component** | Jobs API / authorization |
| **Exact paths** | `backend/routes/api.php`; `backend/app/Http/Controllers/Api/V1/JobController.php`; `backend/app/Models/JobListing.php` |
| **Symbols / routes** | `Route::prefix('v1/jobs')`; `JobController@store`, `@update`, `@destroy`; `JobListing::create`, `$job->update`, `$job->delete` |
| **Lines** | `api.php:88-95`; `JobController.php:96-157`, `159-201`, `245-250` |
| **Observed** | The jobs group applies only `auth:sanctum`. `store()` creates a global listing; `update()` mutates any route-bound listing; `destroy()` deletes any listing. No admin middleware, policy, `created_by_user_id`, or ownership condition exists in these methods. |
| **Expected** | Catalog writes should be admin-only, or job records should be user-owned and protected by owner-or-admin authorization. |
| **Evidence source** | Current routes, controller, model; `JobTest` confirms auth but has no cross-user write assertion. |
| **Reproduction status** | Static confirmed. Not executed. |
| **Root cause** | The shared catalog was placed in the ordinary authenticated group, and authorization was never added when other resources received ownership checks. |
| **Impact** | Any registered account can alter titles, companies, descriptions, URLs, sponsorship data, salaries, or delete records. This corrupts discovery, recommendations, analytics, and user trust. |
| **Correction** | Add `admin` middleware to `POST/PUT/DELETE /api/v1/jobs`; or add `created_by_user_id`, owner scoping, and policies. Add negative tests for non-admin/non-owner 403. |
| **Dependencies** | Product decision on catalog ownership (SEC-04). |
| **Complexity** | M |

### SEC-02 — Admin backup/update APIs accept arbitrary filesystem paths

| Field | Detail |
|---|---|
| **ID / title** | SEC-02 — Admin backup/update APIs accept arbitrary filesystem paths |
| **Severity** | HIGH |
| **Classification** | Confirmed |
| **Component** | Backup/Update APIs |
| **Exact paths** | `backend/app/Http/Controllers/Api/V1/BackupController.php`; `backend/app/Http/Controllers/Api/V1/UpdateController.php`; `backend/app/Services/BackupService.php`; `backend/app/Services/RestoreService.php`; `backend/app/Services/UpdateService.php` |
| **Symbols / routes** | `POST /api/v1/backups/verify`, `/restore`, `/import`; `POST /api/v1/updates/check`, `/verify`, `/preflight`, `/download`, `/install`; caller inputs `path`, `manifest_path`, `package_path`, `target_directory` (`archive_path` is a stored DB field; `/export` takes a `backupId`) |
| **Lines** | `api.php:183-201`; `BackupController.php:50-54`, `74-103`, `121-152`; `UpdateController.php:19-23`, `26-33`, `49-58`, `61-68` |
| **Observed** | Admin-only routes pass caller strings into file verification, copy, restore, manifest read, package verification, download target, and installation. No canonical allowed-root check is enforced at the controller boundary. |
| **Expected** | Caller paths should be constrained to approved backup/update/staging roots using `realpath` containment, symlink rejection, and server-generated identifiers. |
| **Evidence source** | Current controllers/services; route middleware inventory |
| **Reproduction status** | Static confirmed. No path was exercised. |
| **Root cause** | Admin convenience was treated as sufficient trust; no filesystem capability boundary was defined. |
| **Impact** | A compromised admin session or malicious admin can read/copy/verify/restore/install from arbitrary local locations. This is a defense-in-depth failure with potential data exposure and local code execution through package install. |
| **Correction** | Implement a `PathPolicy` service with approved roots; reject symlink/junction escapes; prefer opaque IDs; add negative tests for `..`, absolute paths, and symlinks. |
| **Dependencies** | SEC-04; backup/update design. |
| **Complexity** | M |

### SEC-03 — Update publisher signature verification is optional by default

| Field | Detail |
|---|---|
| **ID / title** | SEC-03 — Update publisher signature verification is optional by default |
| **Severity** | MEDIUM |
| **Classification** | Confirmed |
| **Component** | Update trust |
| **Exact paths** | `backend/config/updates.php`; `backend/app/Services/UpdateTrustService.php`; `backend/app/Services/UpdateService.php` |
| **Symbols / keys** | `updates.signature.required`; `APPLYMATE_UPDATE_SIGNATURE_REQUIRED`; `UpdateTrustService::required()`, `verify()`; `UpdateService::verifyPackage()`, `installUpdate()` |
| **Lines** | `config/updates.php:97-107`; `UpdateTrustService.php:19-21`, `50-63`; `UpdateService.php:152-204`, `318-327` |
| **Observed** | SHA-256 is checked, but if no signature is supplied and `required=false`, `verify()` returns `verified=true` with `signature_not_required`. The default config is false. |
| **Expected** | Production updates should require a valid publisher signature and fail closed when trust/key material is absent. |
| **Evidence source** | Current config/service source |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Signing/key custody was deferred; the implementation was built to allow optional verification during acceptance. |
| **Impact** | An attacker who controls the manifest/package channel can supply a package and matching checksum. Checksums prove integrity, not publisher identity. |
| **Correction** | Provision an Ed25519 public key; set signature required; reject unsigned production updates; add tamper/missing-key tests; document key rotation. |
| **Dependencies** | Release signing/key custody; CI. |
| **Complexity** | M |

### SEC-04 — Authorization is ad hoc controller logic; no policies or gates

| Field | Detail |
|---|---|
| **ID / title** | SEC-04 — Authorization is ad hoc controller logic; no policies or gates |
| **Severity** | MEDIUM |
| **Classification** | Confirmed |
| **Component** | Authorization architecture |
| **Exact paths** | `backend/app/`; `backend/app/Http/Controllers/Api/V1/` |
| **Symbols / keys** | `app/Policies` absent; no `authorize()`, `Gate`, or policy registration found |
| **Lines** | N/A — architectural absence verified by directory/source inventory |
| **Observed** | Many controllers perform manual `abort(403)` or owner-scoped queries. There is no central policy layer for owned resources or admin-only catalog mutations. |
| **Expected** | Policies/gates or a consistent authorization scope should centralize owner/admin rules and make omissions visible. |
| **Evidence source** | Current controller/model inventory |
| **Reproduction status** | Static confirmed. |
| **Root cause** | Incremental delivery added checks per controller. |
| **Impact** | Missing checks are easy to introduce; SEC-01 is the concrete example. Security review cannot rely on a single enforcement layer. |
| **Correction** | Add policies for user resources and admin-only operations; use `authorize()` consistently; add authorization matrix tests. |
| **Dependencies** | SEC-01. |
| **Complexity** | M |

### SEC-05 — `User::$fillable` includes `is_admin`

| Field | Detail |
|---|---|
| **ID / title** | SEC-05 — `User::$fillable` includes `is_admin` |
| **Severity** | LOW |
| **Classification** | Potential |
| **Component** | User model / mass assignment |
| **Exact path** | `backend/app/Models/User.php` |
| **Symbols / keys** | `$fillable`; `is_admin` |
| **Lines** | `User.php:21-26` |
| **Observed** | `is_admin` is mass-assignable. Registration validates name/email/password and does not currently pass `is_admin`; no current endpoint mass-assigns the field. |
| **Expected** | Privilege flags should not be mass-assignable from request data. |
| **Evidence source** | Current model/controller source |
| **Reproduction status** | Static confirmed; exploitation not observed. |
| **Root cause** | Factory/seeder convenience. |
| **Impact** | A future controller using `create($request->validated())` or `update($request->all())` could allow privilege escalation. |
| **Correction** | Remove from `$fillable`; set explicitly in admin command/factory; add a mass-assignment regression test. |
| **Dependencies** | None. |
| **Complexity** | S |

### SEC-06 — Trusted-host enforcement is disabled under `APP_ENV=local`

| Field | Detail |
|---|---|
| **ID / title** | SEC-06 — Trusted-host enforcement is disabled under `APP_ENV=local` |
| **Severity** | LOW |
| **Classification** | Potential |
| **Component** | Host-header protection |
| **Exact paths** | `backend/bootstrap/app.php`; `backend/.env.example`; `backend/app/Http/Middleware/EnforceTrustedHost.php` |
| **Symbols / keys** | `trustHosts`; `EnforceTrustedHost`; `APP_ENV`; `APP_TRUSTED_HOSTS` |
| **Lines** | `bootstrap/app.php:36-45`; `.env.example:2` |
| **Observed** | Laravel TrustHosts is intentionally inactive when `APP_ENV=local`. The sample environment is `local`. The explicit `EnforceTrustedHost` middleware is appended, but framework host validation is configuration-dependent. |
| **Expected** | Packaged/external deployments must run non-local and set exact trusted hosts. |
| **Evidence source** | Current bootstrap/config |
| **Reproduction status** | Static confirmed; runtime not tested. |
| **Root cause** | Developer-friendly local configuration plus framework behavior. |
| **Impact** | A packaging mistake could weaken Host-header defenses. |
| **Correction** | Assert non-local `APP_ENV` in packaged builds; document host allowlist; keep rejected-host tests. |
| **Dependencies** | Packaging (P1). |
| **Complexity** | S |

---

## 5. Positive security controls

These controls were confirmed in source and should be preserved during remediation.

### 5.1 Authentication and session

- Sanctum stateful SPA authentication; `withCredentials` cookie flow.
- Login/register rate-limited at 5 requests/minute.
- CSRF protection; 419 handling tested.
- Session regeneration on login/register; invalidation on logout.
- JSON 401 for unauthenticated API requests.

### 5.2 Transport and response hardening

- `EnforceTrustedHost` before routing.
- CSP: `script-src 'self'`, `object-src 'none'`, `frame-ancestors 'none'`.
- `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY`.
- Generic API 500 responses; no stack trace/path/SQL leakage.
- CORS restricted to explicit localhost origins with credentials.

### 5.3 Data authorization

- Ownership checks confirmed for applications, resumes, resume analyses, eligibility assessments, saved searches, profiles, education, experience, notifications, preparation, interview, follow-up, readiness, workflow, analytics, document export, execution, email, browser tasks, and job preferences.
- Admin middleware on AI mutation, job-source, backup, and update routes.
- Eligibility/resume analysis creation verifies resume ownership.

### 5.4 Secrets

- Gmail OAuth tokens: `encrypted:array`, hidden from serialization.
- AI keys: `encrypted:array`, masked API responses.
- Worker token: DPAPI protected; no env fallback; placeholder denylist.
- Runtime control: install ID, control token, challenge, protected named pipe.
- Tauri capabilities: no plugin/window permissions; six compiled commands only.

### 5.5 Network and browser safety

- Worker binds loopback only.
- Worker requires token for task/control endpoints.
- Worker rejects localhost/private/reserved URLs and revalidates redirects/subresources.
- Job import adapters use fixed hosts or `UrlSafety` checks; JSON API uses no redirects.
- No `v-html`, `innerHTML`, `eval`, or `new Function` found in inspected frontend.

### 5.6 Archive safety

- Backup/update archive entries are checked for unsafe paths before extraction.
- Restore uses a temporary extraction directory and a pre-restore safety copy.
- Update activation uses a version pointer rather than half-written in-place activation.

> Archive-entry safety does **not** close SEC-02: the caller-supplied archive/manifest/package path itself is still unrestricted.

---

## 6. Security test coverage

| Area | Existing coverage | Gap |
|---|---|---|
| Session/CSRF/401/419 | `Security/StatefulSessionTest.php`, `TransportSurfaceTest.php` | No live browser run. |
| Trusted host | `Security/TrustedHostTest.php` | No packaged `APP_ENV` assertion. |
| Admin middleware | AI/job-source/backup tests | No job-catalog admin test. |
| Ownership | Many controller tests assert 403 for other users | Job writes missing; no catalog ownership test. |
| Backup/update paths | Admin-only route test | No arbitrary/escaping path tests. |
| Update signature | Lifecycle tests exist | No required-signature tamper test in current evidence. |
| Gmail tokens | Mock tests assert encryption/masking | No live OAuth/log pipeline test. |
| Worker safety | Worker tests | No live Playwright/SSRF qualification. |
| Runtime IPC | Runtime Manager tests | No current installed E2E. |

---

## 7. Risk treatment plan

### Immediate (P0)

1. Enforce admin or owner authorization on job catalog writes.
2. Add a canonical path policy for backup/update inputs.
3. Add negative tests before any release candidate.

### Near term (P1–P2)

1. Require update signatures in production.
2. Introduce policies/gates.
3. Remove `is_admin` from `$fillable`.
4. Assert non-local packaged environment.
5. Add security event logging with redaction.

### Verification (P3)

1. Run the full security test set in CI.
2. Add tamper/path/privilege regression tests.
3. Re-run installed-runtime and external-integration acceptance only with owner approval and synthetic data.

---

## 8. Residual risk statement

No live penetration test was performed. The absence of a finding in an unreviewed runtime path is not proof of safety. The controls listed as strong are source-confirmed, but deployment configuration, dependency compromise, OS-level access, and live external behavior remain outside this audit.

The two HIGH findings are sufficiently clear and bounded that they should be fixed before any release decision, regardless of additional testing.
