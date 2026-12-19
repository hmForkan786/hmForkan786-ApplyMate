# ApplyMate — Executive Health Summary

**Date:** 2026-12-03  
**Audit:** Read-only full project health audit  
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`  
**Working tree:** pre-existing dirty state, **197** paths, preserved  
**Overall verdict:** **NEEDS MAJOR REMEDIATION**  
**Release posture:** not release-ready; clean-install/runtime acceptance is blocked

---

## 1. Executive answer

ApplyMate is **not a shallow prototype**. It has a real Laravel API, a broad Vue SPA, a Python browser worker, a Rust Runtime Manager, five managed runtime services, a Tauri shell, database migrations, encrypted external credentials, and a large body of automated tests.

It is also **not safe to call release-ready**. The audit found:

- a **CRITICAL clean-install gap**: generic first-run is implemented and offline-accepted (2026-11-26), but the current Stage H live revalidation (2026-12-03) shows `first-run --execute` blocked at the datadir gate; the DB secret chain still needs hidden prompts and `artisan migrate` is not wired into first-run;
- a **HIGH authorization defect**: any authenticated user can create, update, or delete shared job listings;
- a **HIGH filesystem-boundary defect**: admin backup/update APIs accept arbitrary local paths;
- a **HIGH desktop-distribution mismatch**: Tauri's committed `frontendDist` has no `index.html`, and shell UI load was never verified;
- a **HIGH packaging-source defect**: the release NSIS script hardcodes a build-machine payload path, does not provision, and is not the variant that was actually validated;
- a **MEDIUM update-integrity gap**: publisher signatures are optional by default;
- **no CI** and **no test evidence tied to the audited commit** (the most recent recorded run is 2026-11-26).

The single authoritative verdict is **NEEDS MAJOR REMEDIATION**.

---

## 2. Health at a glance

| Area | Health | Why |
|---|---|---|
| Product breadth | **Strong** | Most personal job-assistant journeys are implemented end to end. |
| API authorization | **Mixed** | Most owned resources are checked; global job catalog writes are not. |
| Secret handling | **Strong** | Gmail/AI secrets encrypted; worker token DPAPI-protected; runtime pipe protected. |
| Transport/session security | **Strong** | Sanctum SPA auth, CSRF, trusted hosts, security headers, rate limits. |
| Admin operations | **At risk** | Arbitrary filesystem paths and optional update signatures. |
| Clean install | **Blocked end to end** | First-run source is offline-accepted, but live `--execute` stops at the datadir gate; DB secrets need hidden prompts; migrations are not wired. |
| Desktop distribution | **Incomplete** | Tauri/Vite contract has no `index.html`; shell UI load unverified. |
| Build reproducibility | **Weak** | Build-machine payload path; validated variant is acceptance-only; stale/divergent trees; corrupt `.iss`. |
| Test assets | **Broad** | 52 backend files / 359 markers; 41 worker tests; 606 Runtime Manager tests; 1 Tauri test. |
| Test execution evidence | **Partial but not gated** | No CI; 2026-11-26 recorded run exists but is not tied to the audited commit; no test run in this audit. |
| Frontend testing | **Absent** | No test script, dependencies, or test files. |
| Release readiness | **Not achieved** | Security + install + verification blockers remain. |

---

## 3. Top findings for decision-makers

### 3.1 A user can corrupt the shared job catalog

`POST/PUT/DELETE /api/v1/jobs` are protected only by `auth:sanctum`. The controller creates, updates, or deletes a global `JobListing` without an admin check or ownership column.

- Paths: `backend/routes/api.php:88-95`; `backend/app/Http/Controllers/Api/V1/JobController.php:96-157,159-201,245-250`.
- Impact: any registered account can alter or erase shared jobs and poison recommendations.
- Fix: admin-gate catalog writes, or add owner columns and policies.
- Complexity: medium.

### 3.2 Admin backup/update endpoints can touch arbitrary local paths

The admin-only backup and update APIs accept caller-supplied `path`, `archive_path`, `manifest_path`, `package_path`, and `target_directory` values without a canonical allowed-root policy.

- Paths: `BackupController.php:50-54,74-103`; `UpdateController.php:19-23,26-33,49-58,61-68`.
- Impact: a compromised admin session can read/copy/restore/install from arbitrary locations.
- Fix: allowlisted roots, `realpath` containment, opaque IDs, negative tests.
- Complexity: medium.

### 3.3 Fresh install cannot reach a working application

Generic first-run is not vapourware: the 2026-11-26 implementation acceptance (PASS) records 822 Runtime Manager tests, 287 backend tests, 60 root tests, a Tauri test, TypeScript checking, and a frontend build, and an isolated acceptance passed 14 fixture/mock scenarios. But that is offline evidence. Current-day Stage H revalidation shows the packaged flow still stops: `first-run --execute` exits 6 (`mariadb_init_datadir_unavailable`), the DB secret chain still expects the hidden-prompt `bootstrap-mariadb-root` / `provision-db-admin` commands, and `artisan migrate` is not wired into first-run (the only `Artisan::call('migrate')` is post-update in `UpdateService.php:379`).

- Paths: `runtime-manager/src/main.rs:72-95,152,273-332`; `Stage-H-Final-Installer-Revalidation-Acceptance.md:76-99`.
- Impact: no normal-user clean install; runtime release acceptance blocked.
- Fix: build the missing orchestration/handoff — secure secret capture, DB provision, `artisan migrate --force`, admin creation, service start, health reporting — and live-accept it.
- Complexity: large.

### 3.4 The installer source is not reproducible, and the validated variant is acceptance-shaped

`installer/ApplyMate.nsi` hardcodes `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03\staging`, targets `$PROGRAMFILES64`, requests admin, copies files, and writes an uninstaller. The only live-validated Stage H artifact is built from `ApplyMate-UserTest.nsi`, which installs into `$LOCALAPPDATA\ApplyMate-Acceptance\Phase613Install-UserTest` as a user. Neither script invokes first-run, services, migration, or admin provisioning.

- Paths: `installer/ApplyMate.nsi:8,11,17,27-28`; `installer/ApplyMate-UserTest.nsi:13-14,18,28`.
- Impact: no reproducible product installer; the tested path is not the release path; an admin-elevated install may not start.
- Fix: one parameterized release installer with provisioning handoff, validated from a clean build.
- Complexity: medium.

### 3.5 The Tauri distribution contract is incomplete

`src-tauri/tauri.conf.json:7` points `frontendDist` at `../backend/public/build`, which now holds 38 Vite files but **no `index.html`**; no window URL is configured, and `bundle.active` is false. Stage H installed an `ApplyMate.exe` shell but never loaded the SPA (H3 blocked).

- Impact: the Tauri shell cannot be shown to render the SPA; desktop acceptance is unsupported.
- Fix: real Tauri SPA target with `index.html`, or an explicit local-server URL load contract.
- Complexity: medium.

### 3.6 Update authenticity is optional

`config/updates.php:97-107` defaults signature requirement to false; `UpdateTrustService.php:58-63` returns verified when no signature is supplied.

- Impact: a compromised manifest channel can deliver a package with an attacker-matching checksum.
- Fix: provision a key, require signatures, fail closed, add tamper tests.
- Complexity: medium plus key custody.

### 3.7 Tests exist, but commit-tied proof does not

- 52 backend test files / 359 test markers.
- 41 worker test functions.
- 606 Runtime Manager test markers in source.
- 1 Tauri test.
- 0 frontend tests.
- 0 CI workflows.

The most recent recorded execution is the 2026-11-26 implementation acceptance: 822 Runtime Manager tests, 287 backend tests, 60 root Laravel tests, 1 Tauri test, TypeScript checking, and a frontend build — plus a 14-scenario isolated first-run acceptance. That is real but offline/isolated, a week old, and not tied to `a5c885b`. No suite was run during this audit, and no CI enforces any of it at a release commit.

---

## 4. What is working well

These are material strengths, not consolation prizes:

1. **Broad product implementation.** Discovery, saved jobs/searches, applications, preparation, interview, follow-up, eligibility, readiness, workflow, execution assistance, analytics, notifications, imports, AI, backups, updates, and runtime controls all have real code.
2. **Ownership discipline on most user data.** Applications, resumes, analyses, eligibility, saved searches, profiles, education, experience, notifications, preparation, interview, follow-up, readiness, workflow, analytics, exports, execution, email, browser tasks, and preferences are owner-scoped.
3. **Secret handling.** Gmail tokens and AI keys use encrypted casts and masked responses. The worker token is DPAPI-protected. Runtime control uses a protected named pipe with install identity and challenge/token.
4. **Web hardening.** Sanctum SPA session auth, CSRF, rate limits, trusted-host middleware, CSP and security headers, generic API error responses.
5. **Network safety.** Job-import URL safety and redirect checks; worker blocks localhost/private/reserved addresses; loopback-only worker.
6. **Desktop capability restraint.** Tauri capabilities grant no plugin/window permissions; only six compiled Runtime Manager commands are exposed.
7. **Eligibility handoff closed.** The previously reported missing “create stored evidence” UI now exists in `frontend/src/pages/JobDetails.vue` and calls the owner-scoped endpoint.
8. **No obvious injection sinks.** No `v-html`/`innerHTML`/`eval` in inspected frontend; no request-data raw SQL pattern found.

---

## 5. Evidence and audit limits

This was a **static, read-only audit**. The following were not performed:

- no test suite, installer, service, migration, database, HTTP, AI, Gmail, or browser execution;
- no protected resource access;
- no source/config/`.env`/migration/installer changes;
- no Git mutations.

Therefore:

- Security findings are code-confirmed.
- Build/runtime findings are marked **Likely** where a build was not executed.
- Stage H (2026-12-03) is current contextual evidence but was not re-executed and its H3 runtime phase is BLOCKED. Stage G and earlier acceptance remain historical. The 2026-11-26 first-run acceptances are offline/isolated, not release acceptance.

---

## 6. Recommended decision

### Do now (P0, days)

1. Admin-gate job catalog writes or add ownership.
2. Canonicalize and allowlist all backup/update filesystem paths.
3. Add negative authorization/path tests.
4. Freeze release claims until these pass.

### Do next (P1, 1–2 weeks)

1. Build one supported clean-install path: installer → first-run → DB → migrate → admin → services → health.
2. Parameterize NSIS payload and remove build-machine constants.
3. Fix the Tauri/Vite distribution contract or explicitly remove the shell from the release.
4. Add CI for backend, frontend, worker, Runtime Manager, and packaging smoke checks.

### Then (P2–P3, 2–6 weeks)

1. Policies/gates, update-signature enforcement, `is_admin` fillable removal.
2. Execute the full test matrix, including MySQL parity and cross-user authorization.
3. Refresh installed-runtime acceptance at the exact release commit.
4. Qualify or explicitly defer Gmail live and browser live features.

### Later (P4)

Account recovery/verification if multi-user, observability, accessibility, signing/key custody, documentation cleanup.

---

## 7. Bottom line

ApplyMate’s product surface is credible; its **release engineering and two authorization boundaries are not**. The project should be treated as **feature-complete in many areas but release-blocked**. Closing P0 and P1 is the difference between “a promising system with strong manual evidence” and “a product that can safely be installed, verified, and shipped.”

**Overall verdict: NEEDS MAJOR REMEDIATION.**
