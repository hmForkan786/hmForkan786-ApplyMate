# ApplyMate — Remediation Roadmap

**Date:** 2026-12-03  
**Basis:** `ApplyMate-Full-Project-Health-Audit.md` (HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`)  
**Overall verdict:** NEEDS MAJOR REMEDIATION  
**Purpose:** Ordered, evidence-driven remediation from contained risk to a defensible release gate.

> This roadmap is not an implementation record. No remediation was performed during the audit.

---

## 1. Roadmap principles

1. **Contain shared-data integrity and filesystem exposure first.** These are exploitable by an authenticated or admin session and do not require a product redesign.
2. **Then make installation real.** A clean install must be reproducible and reach a healthy application before release claims are meaningful.
3. **Then harden and verify.** Policies, signatures, CI, MySQL parity, and live acceptance should follow the containment and install work.
4. **Do not make live Gmail/browser acceptance a P0 dependency** unless the release explicitly includes those features. If deferred, record an explicit release-scope decision.
5. **Every phase exits on evidence, not intent.** “Code merged” is not an exit gate; a recorded test/build/acceptance result is.

---

## 2. Phase overview

| Phase | Name | Priority | Target window | Exit theme |
|---|---|---|---|---|
| **P0** | Security containment | Immediate | 0–3 days | Close exploitable authorization/filesystem gaps and prove with negative tests. |
| **P1** | Clean install and desktop distribution | Release blocker | 1–2 weeks | Reproducible installer → first-run → migrated runtime → healthy app. |
| **P2** | Security and repository hardening | High | 2–4 weeks | Policies, update trust, privilege and lifecycle hardening, tree cleanup. |
| **P3** | Verification and evidence | High | 2–4 weeks, partly parallel | Current executed tests, MySQL parity, install/E2E, live integration scope. |
| **P4** | Product and operational completeness | Medium | 4–8 weeks | Account lifecycle, observability, accessibility, signing, documentation. |

**Critical path:** P0 → P1 → P3 release gate. P2 can overlap P1 only where it does not touch the install path. P4 must not delay the release gate.

---

## 3. P0 — Security containment

### P0.1 Phase fields

| Field | Detail |
|---|---|
| **Objective** | Remove immediate high-impact authorization and filesystem-boundary defects; add regression tests. |
| **Rationale** | SEC-01 lets any authenticated user corrupt shared job data. SEC-02 gives an admin session arbitrary local path influence. These are small, well-bounded fixes with outsized risk reduction. |
| **Findings addressed** | SEC-01, SEC-02 |
| **Scope** | `backend/routes/api.php`; `JobController`; `BackupController`; `UpdateController`; new path-containment helper/service; targeted tests. |
| **Out of scope** | Installer/runtime provisioning, frontend redesign, update key custody. |
| **Tasks** | 1) Decide catalog model: admin-only writes, or owner-scoped manual jobs. 2) Implement middleware/policy enforcement. 3) Add canonical path allowlist service for backup/update inputs. 4) Prefer opaque IDs/server-generated paths. 5) Add negative tests for non-admin job writes and out-of-root paths. 6) Re-run relevant suites (when authorized). |
| **Deliverables** | Route/controller changes; path policy helper; tests; short migration only if owner-scoped jobs are chosen. |
| **Acceptance criteria** | Non-admin `POST/PUT/DELETE /api/v1/jobs` returns 403 (or owner-only rules are enforced); admin/owner success paths pass. Out-of-root backup/update paths return 422/403; in-root paths pass. No caller-supplied path can escape approved roots. |
| **Evidence required** | Test output; route list; negative/positive cases; code review note. |
| **Dependencies** | Product decision on catalog ownership; SEC-04 policy direction. |
| **Risks** | Admin-only may break a legitimate user-contributed-jobs use case. Owner-scoped jobs require a migration and UI changes. Path allowlists may break acceptance scripts that use arbitrary temp paths; provide an explicit test-only root. |
| **Effort / complexity** | 2–4 engineer-days; M. |
| **Owner** | Backend/security lead. |
| **Exit gate** | P0 tests pass in CI or a recorded local run; no known high-impact bypass remains. |

### P0.2 P0 minimum test set

- `test_non_admin_cannot_create_job`
- `test_non_admin_cannot_update_job`
- `test_non_admin_cannot_delete_job`
- `test_admin_can_manage_job_catalog` (if admin-only)
- `test_owner_can_manage_own_job` / `test_other_user_cannot_manage_job` (if owner-scoped)
- `test_backup_verify_rejects_path_outside_allowed_roots`
- `test_backup_import_rejects_path_outside_allowed_roots`
- `test_update_check_rejects_manifest_path_outside_allowed_roots`
- `test_update_install_rejects_package_path_outside_allowed_roots`
- `test_update_download_rejects_target_directory_outside_allowed_roots`
- Symlink/traversal cases (`..`, junction/symlink escape) where supported.

---

## 4. P1 — Clean install and desktop distribution

### P1.1 Phase fields

| Field | Detail |
|---|---|
| **Objective** | Make a clean install reproducible and capable of reaching a healthy, migrated, authenticated application. |
| **Rationale** | REL-01/REL-02/REL-03 currently prevent a normal-user clean install and a trustworthy desktop claim. This is the largest release blocker. Note: the generic first-run CLI is already implemented and offline-accepted (2026-11-26), so P1 is primarily orchestration, installer wiring, and live end-to-end acceptance — not a rewrite. |
| **Findings addressed** | REL-01, REL-02, REL-03, REL-04; supports REL-06 |
| **Scope** | `installer/ApplyMate.nsi`, `installer/ApplyMate-UserTest.nsi` consolidation, first-run orchestration/UI, Runtime Manager lifecycle, DB provisioning handoff, migration/admin bootstrap, Tauri/Vite distribution, uninstall policy. |
| **Out of scope** | Update signatures (P2), account lifecycle (P4), live Gmail/browser qualification (P3). |
| **Tasks** | 1) Pick one release installer and replace hardcoded `PAYLOADDIR` with a build parameter. 2) Keep the accepted generic `first-run` CLI and add one authority (UI or wrapper) that drives secure DB secret capture. 3) Wire `artisan migrate --force`, admin creation, service start, and health checks after provisioning. 4) Make failure states actionable and secret-free. 5) Add a Tauri-compatible SPA build with `index.html`, or explicitly load a local Laravel URL. 6) Remove/quarantine `ApplyMate.iss` and retire/label the duplicate installer variant. 7) Define uninstall user-data policy. |
| **Deliverables** | Reproducible NSIS release build; first-run orchestration; migration/admin bootstrap; Tauri build target; install/uninstall acceptance script; updated docs. |
| **Acceptance criteria** | From a clean VM/user profile: installer runs; first-run completes without undocumented manual commands; migrations applied; admin created; all five services reach ready; SPA loads; uninstall removes install tree and preserves/removes user data per documented policy. |
| **Evidence required** | Installer hash; build log; first-run log; migration status; service status; health response; SPA screenshot/log; uninstall result; user-data fixture comparison. |
| **Dependencies** | P0 path allowlist for backup/update; DB secret design; payload build; release signing decision (can be P4 for unsigned internal builds); authorization for live isolated acceptance. |
| **Risks** | Secret prompts cannot be fully automated without a secure UI; DB bootstrap may touch protected resources if isolation is weak; migration policy may need backup/recovery; Tauri may be redundant if the product is Laravel-hosted. |
| **Effort / complexity** | 1–2 weeks; L. |
| **Owner** | Runtime/desktop lead + backend lead + release engineer. |
| **Exit gate** | Fresh-install acceptance passes against the exact release candidate, with no manual undocumented step. |

### P1.2 Build contract decision

Choose one and record it:

- **Option A — Tauri hosts the SPA:** add a Tauri-specific Vite build with `index.html` and correct `frontendDist`; load local assets; handle API origin and CSP.
- **Option B — Tauri is only a runtime console:** remove the desktop SPA claim; load the Laravel URL; keep runtime commands; document the local-server dependency.
- **Option C — No Tauri in release:** keep the Runtime Manager + NSIS product path and explicitly remove the shell from release scope.

Do not leave the current ambiguous state.

---

## 5. P2 — Security and repository hardening

### P2.1 Phase fields

| Field | Detail |
|---|---|
| **Objective** | Replace ad hoc authorization and deferred trust with enforceable boundaries; reduce maintainability risk. |
| **Rationale** | SEC-03/04/05/06 and REL-06/07/08 are not all immediate exploits, but they make future regressions likely and weaken release assurance. |
| **Findings addressed** | SEC-03, SEC-04, SEC-05, SEC-06, REL-06, REL-07, REL-08, PROD-01 |
| **Scope** | Policies/gates; update signing; User fillable; environment/release assertions; stale tree cleanup; runtime page guard; docs. |
| **Out of scope** | Installer first-run (P1), broad product features (P4). |
| **Tasks** | 1) Add policies for owned resources and admin-only catalog operations. 2) Provision Ed25519 key and require signatures; fail closed without key. 3) Remove `is_admin` from `$fillable`; use explicit admin command/factory. 4) Add packaged-environment assertion (`APP_ENV != local`). 5) Guard Runtime Status page outside Tauri. 6) Remove/quarantine stale duplicate entries and `.iss`. 7) Move probe scripts out of backend. 8) Correct service-count comments. |
| **Deliverables** | Policy classes; signature config/key runbook; hardened model; build assertions; cleaned tree; docs. |
| **Acceptance criteria** | `authorize`/policy coverage for owned resources; job/admin writes policy-driven; signature-required install rejects missing/bad signature; `is_admin` cannot be mass-assigned; packaged build asserts non-local env; runtime page hidden in browser. |
| **Evidence required** | Policy tests; tamper tests; mass-assignment test; env assertion; build manifest review; tree diff. |
| **Dependencies** | P0 catalog decision; release key custody; P1 packaging. |
| **Risks** | Policy refactor can change 403/404 semantics; signing key loss can block updates; tree removal can break an unnoticed reference. |
| **Effort / complexity** | 1–2 weeks; M/L. |
| **Owner** | Backend/security lead + release engineer. |
| **Exit gate** | Security regression suite passes; no optional-authenticity path in production config; repository has one documented build source. |

---

## 6. P3 — Verification and evidence

### P3.1 Phase fields

| Field | Detail |
|---|---|
| **Objective** | Produce current, reproducible evidence at the release commit. |
| **Rationale** | Tests exist but were not executed in this audit; no CI exists; historical acceptance is not current proof. |
| **Findings addressed** | TST-01, TST-02, TST-03, TST-04, TST-05, REL-05 |
| **Scope** | Backend suite, worker tests, Runtime Manager tests, frontend typecheck/build, MySQL parity, install/E2E, optional live Gmail/browser qualification. |
| **Out of scope** | New feature development. |
| **Tasks** | 1) Add CI workflows and required checks. 2) Run backend tests on SQLite in-memory and MySQL. 3) Run worker and Runtime Manager suites. 4) Add frontend unit/e2e smoke tests. 5) Execute fresh-install/desktop E2E. 6) Qualify Gmail live or record explicit deferral. 7) Qualify browser automation live or record explicit deferral. 8) Publish an evidence manifest with hashes. |
| **Deliverables** | CI config; test reports; MySQL lane; frontend tests; install/E2E evidence; live-qualification decision; evidence manifest. |
| **Acceptance criteria** | Required checks pass; no skipped security tests; install/E2E passes on the release candidate; deferred live features are explicitly out of release scope with rationale. |
| **Evidence required** | CI run URLs/IDs; test counts/results; build logs; installer hash; service health; screenshots/logs; signed evidence index. |
| **Dependencies** | P0/P1/P2 code stable; isolated acceptance environment; owner approval for any live external calls. |
| **Risks** | SQLite/MySQL divergence; flaky lifecycle tests; external API/account dependencies; evidence environment drift. |
| **Effort / complexity** | 1–3 weeks; L. |
| **Owner** | QA/release lead + feature owners. |
| **Exit gate** | Release evidence package is complete and reproducible; no critical/high finding remains unverified or open. |

### P3.2 Minimum release evidence package

- Commit SHA and clean build-source manifest.
- Backend test output (SQLite + MySQL).
- Frontend typecheck/build output.
- Worker and Runtime Manager test output.
- Installer build log and hash.
- Fresh-install first-run log and health output.
- Desktop/SPA smoke evidence (or explicit shell-out-of-scope decision).
- Security negative-test output for SEC-01/SEC-02/SEC-03.
- Live-integration scope decision (Gmail/browser).
- Known-limitations statement.

---

## 7. P4 — Product and operational completeness

### P4.1 Phase fields

| Field | Detail |
|---|---|
| **Objective** | Close non-blocking product and operational gaps after the release gate is defensible. |
| **Rationale** | Account recovery/verification, observability, accessibility, signing, and documentation improve sustainability but should not delay P0–P3. |
| **Findings addressed** | Product gaps from the feature matrix; signing/key custody; operational maturity. |
| **Scope** | Account lifecycle, notifications/observability, accessibility, docs, release signing, dependency maintenance. |
| **Out of scope** | Reopening P0/P1 architecture unless evidence requires it. |
| **Tasks** | 1) Decide whether password reset/email verification are required for the target deployment. 2) Add structured audit/security logs with redaction. 3) Add accessibility checks. 4) Complete code-signing and key-custody runbook. 5) Refresh README/docs to match canonical source. 6) Add dependency update policy. |
| **Deliverables** | Account lifecycle if in scope; observability; accessibility report; signing runbook; updated docs. |
| **Acceptance criteria** | Features match the documented product scope; security events are observable without secrets; signed installer verified; documentation matches source. |
| **Evidence required** | Feature acceptance; log samples; signing verification; accessibility report; docs review. |
| **Dependencies** | P3 release gate. |
| **Risks** | Scope creep; signed-build operational overhead; account features expanding attack surface. |
| **Effort / complexity** | 2–4 weeks; M. |
| **Owner** | Product lead + operations/security. |
| **Exit gate** | Product scope and operations are documented, signed, observable, and maintainable. |

---

## 8. Finding-to-phase map

| Finding | Phase | Notes |
|---|---|---|
| SEC-01 | P0 | Admin/owner gate + tests. |
| SEC-02 | P0 | Path containment + tests. |
| REL-01 | P1 | First-run/migrations/admin bootstrap. |
| REL-02 | P1 | Parameterized installer + provisioning handoff. |
| REL-03 | P1 | Tauri/Vite decision and build. |
| REL-04 | P1 | Remove/quarantine `.iss`. |
| REL-05 | P2/P3 | CI is P3 execution, but CI scaffolding can start in P2. |
| REL-06 | P2 | Tree cleanup. |
| REL-07 | P2 | Comment/docs cleanup. |
| REL-08 | P2 | Probe cleanup. |
| SEC-03 | P2 | Signature enforcement/key custody. |
| SEC-04 | P2 | Policies/gates. |
| SEC-05 | P2 | Fillable fix. |
| SEC-06 | P2 | Environment assertion. |
| PROD-01 | P2 | Tauri guard. |
| TST-01 | P3 | Current execution evidence. |
| TST-02 | P0/P3 | Tests written in P0, enforced in P3. |
| TST-03 | P3 | Frontend tests. |
| TST-04 | P3 | MySQL parity. |
| TST-05 | P3 | Installed-runtime/live acceptance. |

---

## 9. Release gate checklist

The release gate should not open until all are true:

- [ ] No CRITICAL or HIGH finding is open without an explicit, signed risk acceptance.
- [ ] Job catalog writes are admin/owner-gated and tested.
- [ ] Backup/update paths are contained and tested.
- [ ] Update signatures are required in production, or the release explicitly excludes update installation.
- [ ] NSIS payload is parameterized; no build-machine absolute path remains.
- [ ] First-run provisions DB, applies migrations, creates admin, and starts services.
- [ ] Tauri/SPA distribution is either working or explicitly out of release scope.
- [ ] CI required checks pass on the release commit.
- [ ] Backend tests pass on SQLite and MySQL.
- [ ] Frontend typecheck/build passes.
- [ ] Worker and Runtime Manager tests pass.
- [ ] Fresh-install acceptance passes on an isolated machine/profile.
- [ ] Gmail/browser live scope is explicitly qualified or deferred.
- [ ] Evidence manifest includes commit SHA, artifact hashes, test results, logs, and known limitations.
- [ ] No secrets appear in evidence.

---

## 10. Recommended sequencing

**Day 0–3:** P0 containment. Freeze release messaging.

**Week 1–2:** P1 clean-install path. In parallel, start CI scaffolding and tree cleanup that do not destabilize the install path.

**Week 2–4:** P2 policies/signatures/env hardening. Begin P3 test lanes as soon as P0/P1 code stabilizes.

**Week 3–6:** P3 full evidence and fresh-install acceptance. Resolve or defer live integrations explicitly.

**Week 6–10:** P4 only after the release gate is defensible. Do not let P4 delay a security/install release.

---

## 11. Resourcing and governance

| Role | P0 | P1 | P2 | P3 | P4 |
|---|---|---|---|---|---|
| Backend/security lead | Owner | Support | Owner | Support | Support |
| Runtime/desktop lead | Support | Owner | Support | Support | Support |
| Release engineer | Support | Owner | Support | Owner | Support |
| QA/test lead | Support | Support | Support | Owner | Support |
| Product lead | Decision | Support | Support | Scope decisions | Owner |

**Governance rules:**

- Any risk acceptance for a CRITICAL/HIGH finding must name the finding ID, owner, expiry, and compensating control.
- No “PASS” verdict may be transferred from a historical artifact to a new commit/artifact.
- Any new endpoint with a path or ownership parameter requires a negative test in the same change.

---

## 12. Definition of done

Remediation is done when:

1. The six audit reports’ high-risk findings are closed or explicitly accepted.
2. A clean install reaches a healthy application without undocumented manual commands.
3. The desktop distribution contract is unambiguous and verified, or explicitly removed from scope.
4. CI enforces the security and build gates on every change.
5. A current evidence package exists for the exact release commit.
6. The final verdict can move from **NEEDS MAJOR REMEDIATION** to **CONDITIONALLY HEALTHY** or better on evidence, not assertion.
