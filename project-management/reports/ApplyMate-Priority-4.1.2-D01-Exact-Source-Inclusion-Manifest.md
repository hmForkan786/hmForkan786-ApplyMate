# ApplyMate Priority 4.1.2 — D-01 Exact Source Inclusion Manifest

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged)
**Repository state:** 249 dirty entries (88 modified tracked, 161 collapsed untracked), 0 staged; 764 individual non-POC untracked files; 39,072 POC files separately excluded.
**Mode:** Read-only documentation. No staging, `.gitignore` change, lockfile change, add/remove/rename/overwrite.

---

## 1. Evidence reused

- `ApplyMate-Priority-4.1-Source-Tree-and-Git-Provenance-Audit.md` §3.1–3.2 and §6 (exact path enumeration and approval list).
- `ApplyMate-Priority-4.1.1-Source-Git-Approval-and-Payload-Decision-Register.md` §1–§4.
- Owner addendum: 211 + 51 + 18 + 5 + 303 + 176 = 764; `runtime-manager/.gitignore` reclassified to reach 211.
- No full Git inventory was repeated. One targeted bulk verification command produced **corrupted, interleaved output** and is **excluded as evidence**; a smaller targeted high-risk content scan was clean (`D01-Secret-and-Sensitive-Data-Review.md`).

---

## 2. Inclusion scope summary

| Category | Files | Treatment |
|---|---:|---|
| Required source/config | 211 | TRACK_IN_GIT (except ambiguous root duplicates — see §6) |
| Required tests | 51 | TRACK_IN_GIT |
| Required packaging | 18 | TRACK_IN_GIT except `ApplyMate.iss` (QUARANTINE_FOR_REVIEW) and stale `src-tauri/ui` (OWNER_DECISION_REQUIRED) |
| **Proposed inclusion total** | **280** | — |
| Generated artifacts | 5 | DO_NOT_INCLUDE |
| Historical evidence | 303 | DO_NOT_INCLUDE (preserve locally) |
| Optional | 176 | DO_NOT_INCLUDE |
| POC runtime (separate) | 39,072 | DO_NOT_INCLUDE (never clean) |

---

## 3. Exact inclusion paths — SOURCE (211)

**`app/` (26):** `app/Http/Controllers/Api/V1/ApplicationController.php`, `EducationController.php`, `ExperienceController.php`, `JobController.php`, `ProfileController.php`, `ResumeController.php`, `RuntimeControlController.php`; `app/Http/Middleware/TrackRuntimeActivity.php`; `app/Models/Application.php`, `ApplicationStatusHistory.php`, `Education.php`, `Experience.php`, `JobListing.php`, `JobSource.php`, `Profile.php`, `Resume.php`, `SavedJob.php`; `app/Providers/RuntimeAppKeyServiceProvider.php`, `RuntimeDatabaseConfigServiceProvider.php`; `app/Services/AppKeyFormat.php`, `JobMatchingService.php`, `PipeRuntimeAppKeyClient.php`, `RuntimeAppKeyClient.php`, `RuntimeConfigClient.php`; `app/Support/PhpSelfExit.php`, `RuntimeActivity.php`.

**`backend/app/` (64):** `backend/app/Http/Controllers/Api/V1/{BackupController,EligibilityAssessmentController,EmailMonitoringController,RbacController,RuntimeControlController,UpdateController,UserManagementController}.php`; `backend/app/Http/Middleware/{EnsurePermission,TrackRuntimeActivity}.php`; `backend/app/Http/Requests/{AssignUserRoleRequest,StoreUserRequest,UpdateUserRequest}.php`; `backend/app/Http/Resources/UserResource.php`; `backend/app/Models/{BackupRecord,EligibilityAssessment,EmailAccountConnection,EmailMessage,EmailSyncState,Permission,Role,UpdateState}.php`; `backend/app/Policies/UserPolicy.php`; `backend/app/Providers/{AiSafetyServiceProvider,RuntimeAppKeyServiceProvider,RuntimeDatabaseConfigServiceProvider}.php`; `backend/app/Services/Ai/Concerns/HandlesProviderErrors.php`; `backend/app/Services/Ai/Exceptions/{AiAllProvidersFailedException,AiModelPolicyException,AiParameterException,AiProviderException,ModelCatalogException}.php`; `backend/app/Services/Ai/ModelCatalog/{AiParameterNormalizer,AiQuotaService,ModelCatalogClient,ModelCatalogService,ModelEligibilityService,ModelMetadata,ProviderCapabilities,ProviderCapabilityRegistry}.php`; `backend/app/Services/Ai/Usage/{AiCostRecord,AiIdempotency,AiRequestState}.php`; `backend/app/Services/{AppKeyFormat,BackupService,EligibilityAssessmentService,PipeRuntimeAppKeyClient,RestoreService,RuntimeAppKeyClient,RuntimeConfigClient,UpdateService,UpdateTrustService,UserManagementService}.php`; `backend/app/Services/Email/Contracts/{GmailApiClient,GmailApiClientFactory}.php`; `backend/app/Services/Email/{EmailAssociationService,EmailClassificationService,EmailFollowUpService,EmailSyncService,GmailApiClient,GmailApiClientFactory,GmailApiException,GmailOAuthService}.php`; `backend/app/Support/{PhpSelfExit,RuntimeActivity}.php`.

**`backend/config/` (4):** `ai_safety.php`, `rbac.php`, `runtime.php`, `updates.php`.
**`backend/database/migrations/` (12):** `2026_11_28_100000_create_backup_records_table.php`, `2026_11_28_100001_create_update_states_table.php`, `2026_11_29_100000_create_email_account_connections_table.php`, `2026_11_29_100001_create_email_messages_table.php`, `2026_11_29_100002_create_email_sync_states_table.php`, `2026_11_29_100100_add_job_listing_id_to_notifications.php`, `2026_11_30_070000_add_provenance_to_resume_analyses.php`, `2026_11_30_070100_create_eligibility_assessments_table.php`, `2026_12_04_000001_add_fallback_provider_to_ai_settings_table.php`, `2026_12_04_100000_create_rbac_tables.php`, `2026_12_04_100001_seed_rbac_defaults.php`, `2026_12_04_100002_add_suspended_at_to_users.php`.
**Other backend/server:** `backend/server.php`, `config/runtime.php`.

**`database/migrations/` (7):** `2026_11_16_100000_create_profiles_table.php`, `100001_create_educations_table.php`, `100002_create_experiences_table.php`, `100003_create_resumes_table.php`, `110944_create_saved_searches_table.php`, `200000_create_job_tables.php`, `300000_create_applications_table.php`.

**`frontend/` (24):** `frontend/resources/css/app.css`, `frontend/resources/js/app.js`, `frontend/src/config/api.ts`; pages `{AdminDashboard,AdminRoles,BackupRestore,EmailMonitoring,Forbidden,JobDetails,NotFound,Notifications,RuntimeStatus,SavedJobs,Updates,UserManagement}.vue`; services `{backup,eligibility,email,notification,runtime,runtimeLease,updates,users}.ts`; `frontend/src/types/eligibility.ts`.

**`resources/js/` (8):** `resources/js/pages/Recommended.vue`; services `{application,job,profile,runtimeLease}.ts`; types `{application,job,profile}.ts`. *(Ambiguous — see §6.)*

**`scripts/` (3):** `start-dev.ps1`, `status-dev.ps1`, `stop-dev.ps1`.

**`runtime-manager/` (59):** `.gitignore`; `src/{activity,adoption,app_key,app_key_auth,auth,command_supervision,control_client,control_pipe_auth,db_accounts,db_probe,db_secret_provider,db_shutdown,diagnostics,first_run,first_run_cli,first_run_complete,identity,inspect,install_layout,job_object,laravel_probe,lib,lifecycle,logging,main,mariadb_bootstrap,mariadb_config,mariadb_identity,mariadb_init,migration_caller,operation_guard,orchestration,php_config,pipe_control,port,port_alloc,preflight,process_registry,protected_secret,protocol,provisioning,python_config,quarantine,readiness,recovery,replay,runtime_preflight,runtime_secrets,runtime_state,server,service_spec,start_lifecycle,startup_plan,state,stop_lifecycle,win,worker_probe,worker_secret_provider}.rs`.

**`worker/` (2):** `worker/launcher.py`, `worker/protected_token.py`.

---

## 4. Exact inclusion paths — TEST (51)

- **backend/tests (26):** `backend/tests/Feature/Ai/{AiParameterCompatibilityTest,AiProviderFailureTest,AiProviderIntegrationTest,AiQuotaSafetyTest,AiSafetyApiTest,AiWorkflowContentTest,ModelCatalogSafetyTest,UsageIntegrityPreparationTest}.php`; `backend/tests/Feature/Api/V1/{RuntimeActivityGenerationTest,RuntimeControlExitTest,RuntimeLeaseTest}.php`; `Feature/BackupRestore/BackupRestoreTest.php`; `Feature/EmailMonitoring/EmailMonitoringTest.php`; `Feature/Jobs/{CoreJourneyAcceptanceTest,ExplicitStoredEligibilityEvidenceCreationTest,SavedJobsPageContractTest}.php`; `Feature/Notifications/NotificationInboxContractTest.php`; `Feature/Profile/ProfileResumeEligibilityEvidenceTest.php`; `Feature/Rbac/RbacTest.php`; `Feature/SavedSearch/{SavedSearchAlertFollowupTest,SavedSearchManualAlertCheckTest}.php`; `Feature/UpdateManager/UpdateLifecycleTest.php`; `Feature/UserManagementTest.php`; `Fixtures/RuntimeConcurrentBootstrap.php`; `Unit/{RuntimeAppKeyTest,RuntimeDatabaseConfigTest}.php`.
- **runtime-manager/tests (14):** `first_run.rs`, `generic_first_run.rs`, `identity.rs`, `install_layout.rs`, `ipc.rs`, `mariadb_config.rs`, `mariadb_init.rs`, `php_config.rs`, `pipe_control_live.rs`, `protected_secret_e2e.rs`, `python_config.rs`, `recovery.rs`, `runtime_preflight.rs`, `state_provisioning.rs`.
- **worker (5):** `worker/test_control.py`, `worker/tests/{e2e_probe,test_health_ready,test_launcher,test_protected_token}.py`.
- **root tests (6):** `tests/Feature/Api/V1/RuntimeControlExitTest.php`, `tests/Feature/Applications/ApplicationTest.php`, `tests/Feature/Jobs/{JobMatchingTest,JobTest}.php`, `tests/Feature/Profile/ProfileTest.php`, `tests/Unit/RuntimeAppKeyTest.php`.

---

## 5. Exact inclusion paths — PACKAGING (18)

`installer/ApplyMate.nsi`, `installer/ApplyMate-UserTest.nsi`, `installer/ApplyMate.iss`; `src-tauri/{.gitignore,Cargo.toml,Cargo.lock,build.rs,tauri.conf.json,capabilities/default.json,icons/icon.ico,src/main.rs,src/lib.rs,src/helper_lifecycle.rs,ui/index.html,ui/styles.css}`; `runtime-manager/Cargo.toml`, `runtime-manager/Cargo.lock`; `scripts/spa-checksum.mjs`.

---

## 6. Missing, renamed, duplicated or ambiguous paths

| Finding | Path | Status |
|---|---|---|
| Ambiguous legacy duplicate | `resources/js/**` (8 files) | Named like root legacy tree but referenced by modified root `vite.config.js`; D-02 marks root legacy — OWNER_DECISION_REQUIRED before tracking |
| Stale UI contradicting config | `src-tauri/ui/index.html`, `ui/styles.css` | Included in packaging scope but not referenced by current `tauri.conf.json` (`frontendDist=../backend/public/build`) — OWNER_DECISION_REQUIRED |
| Corrupted historical source | `installer/ApplyMate.iss` | QUARANTINE_FOR_REVIEW; no active build references (newly verified) |
| Renamed artifact risk | `runtime-manager/target/release/appmate-runtime-manager.exe` → staged as `ApplyMate.RuntimeManager.exe` | Build-output naming handled in staging manifest, not source tracking |
| No missing paths identified | — | All 280 paths from prior enumeration exist per baseline; no new full inventory performed |

---

## 7. Lockfile relationships

| Lockfile | Tracked (targeted re-check, consistent with baseline) | Related manifest |
|---|---|---|
| `backend/composer.lock` | yes | `backend/composer.json` (86 prod / 35 dev) — authoritative |
| `composer.lock` | yes | root `composer.json` (78 prod / 35 dev) — legacy |
| `frontend/package-lock.json` | yes (modified in working tree) | `frontend/package.json` (+`@tauri-apps/api` 2.12.5) |
| `package-lock.json` | yes | root `package.json` — legacy |
| `src-tauri/Cargo.lock` | no | `src-tauri/Cargo.toml` (tauri 2.12, rust 1.90) |
| `runtime-manager/Cargo.lock` | no | `runtime-manager/Cargo.toml` (mysql =28.0.4, ureq =3.1.4) |
| `worker/requirements.txt` | yes | six direct `==` pins; no transitive lock |

Lock-to-manifest consistency was **NOT VERIFIED** (no package-manager command run).

---

## 8. Explicit exclusion rules

- **DO_NOT_INCLUDE:** 5 generated (`installer/*.exe` ×2, `tsconfig.tsbuildinfo`, `skills-lock.json`, `runtime-manager/stop-test.log`); all `target/**`, `node_modules/**`, `vendor/**`, `.venv/**`, `dist/**`, `src-tauri/gen/**`.
- **HISTORICAL (preserve, do not track):** 303 files under `project-management/`, `worker/docs/`.
- **OPTIONAL (do not track):** 176 files under `.opencode/`, `.agents/`.
- **POC (never clean, never track):** 39,072 files under `project-management/poc/runtime/**`.
- **Secret exclusions:** `.env`, `.env.*`, `*.key`, `*.pem`, `*.pfx`, `*.sqlite`, `*.db`, `*.ibd`, user data, backups, logs.

---

## 9. D-01 condition assessment

`PARTIAL` — all 280 proposed paths are accounted for with classifications, exclusions are explicit, and lockfile relationships are documented; no critical/high-risk inclusion was found in the targeted high-risk content scan. However, two bulk verification attempts produced corrupted/interleaved output and were excluded, so a full 280-file content-level secret scan remains `NOT VERIFIED`. See `ApplyMate-Priority-4.1.2-D01-Secret-and-Sensitive-Data-Review.md`.

**No file was staged or modified.**
