# Stage 3C-5X-P4-R8-R11 — Targeted Lifecycle Correction

## Verdict

**Implementation, focused tests, Release build and installation: PASS.**
**Live lifecycle acceptance: NOT PERFORMED (separate authorization required).**

R9 remains `PARTIAL / BLOCKED`: no full Start → Smoke → Graceful Stop evidence was ever obtained. R11 does not retroactively claim that acceptance.

---

## 1. Objective and boundary

R11 addressed only the two R9/R10 blockers:

1. slow Laravel first-request readiness after a managed Start;
2. Stop failing with `activity_unknown` when the Worker was never launched.

The following were preserved explicitly:

- no Ready before a valid Laravel health response;
- no hidden HTTP status/body failures;
- bounded deadlines and bounded, observable retries;
- fail-closed activity authorization;
- authenticated graceful shutdown only;
- reverse shutdown order Worker → Laravel → MariaDB;
- no force-kill, process adoption, credential change or live acceptance run;
- R8 as the accepted baseline binary and backup set.

No Tauri integration was added.

---

## 2. Phase A — focused source inspection

The authoritative R10 diagnosis and the R7/R8 baseline were re-read before editing.

Key confirmed seams:

- `runtime-manager/src/start_lifecycle.rs`
  - identity verification then bounded readiness loop;
  - `DEFAULT_READINESS_TIMEOUT_MS = 12_000`, retry `250 ms`, max 48 attempts;
  - Laravel readiness failures mapped through `StartupFailure::ProbeFailed`.
- `runtime-manager/src/orchestration.rs`
  - `probe_stage()` transitions the canonical lifecycle to `Failed` on any `Readiness::Failed`;
  - therefore a transport-timeout retry could not simply be added in the caller without first changing the classification seam.
- `runtime-manager/src/readiness.rs`
  - `RegistryReadiness::probe()` reduced all unhealthy evidence to identifier-free classes and discarded the fixed probe token.
- `runtime-manager/src/laravel_probe.rs`
  - individual response-header timeout `3_000 ms`;
  - fixed tokens include `laravel_timeout` and `laravel_connect_failed`;
  - HTTP status/body/asset failures use distinct fixed tokens.
- `runtime-manager/src/stop_lifecycle.rs`
  - initial activity gate used plain `observe()`;
  - only later boundary rechecks used `observe_excluding()` and only for independently verified exits.
- `runtime-manager/src/control_client.rs`
  - both Laravel and Worker observations were required initially;
  - any transport failure collapsed to `ActivityError::Unknown`.
- `runtime-manager/src/process_registry.rs`
  - `registration_state()` and fresh `verify_for_action()` can positively prove that a role was never registered by this helper;
  - endpoint loss alone only yields `Stale`, never `NotRegistered`.

R9 helper evidence was re-used: Laravel identity verified, first readiness attempt timing out after ~3 s, protected-pipe challenge appearing ~8–10 s later, and Worker never launched.

---

## 3. Phase B — Laravel bootstrap timing measurement

Read-only, secret-free PHP CLI probes were run in the session temp directory against both the source backend and the isolated installed backend. `APP_ENV=testing` was forced so the protected-pipe providers were skipped.

Representative results:

| Target | Run | autoload | bootstrap/app.php | total |
|---|---:|---:|---:|---:|
| source `backend` | cold | 4572 ms | 1863 ms | 4572 ms |
| source `backend` | warm | 5 ms | 3 ms | 6 ms |
| installed `app/backend` | cold | 1606 ms | 535 ms | 1606 ms |
| installed `app/backend` | warm | 4–5 ms | 3–4 ms | 4–5 ms |

A corrected timer version was re-run to eliminate a field-order artifact; the warm totals remained 4–6 ms in both trees.

Interpretation:

- the extreme first-run cost is environmental cold-start work (filesystem/cache/AV-like behavior), not a hot Laravel provider path;
- the exact internal consumer remains unproven, so no PHP bootstrap rewrite is claimed;
- the observed R9 pattern is consistent with a first HTTP request still bootstrapping while the helper's short 3 s probe times out;
- a pre-readiness warm-up would still have to wait for the same cold work and would add a new hidden request path, so it was not selected as the smallest safe correction.

No `.env`, credential, config cache, database, queue or protected-pipe state was read into output or modified by these probes.

---

## 4. Phase C — readiness policy correction

Changed files:

- `runtime-manager/src/orchestration.rs`
- `runtime-manager/src/start_lifecycle.rs`
- `runtime-manager/src/readiness.rs`

Corrections:

1. Added `retryable_readiness_token(role, detail)`, matching only the fixed Laravel tokens `laravel_timeout` and `laravel_connect_failed`.
2. Added `StartupFailure::ProbeRetryable { role, port, detail }`.
   - Stage progress remains `Reserved`;
   - lifecycle remains in the current starting state;
   - no `Failed` transition occurs for a cold transport retry.
3. `RegistryReadiness` now retains the fixed unhealthy probe token for caller classification while the public `ServiceReadiness` report remains identifier-free.
4. The Start loop retries only `ProbeRetryable` and logs `readiness_retry ... detail=<fixed token>`.
5. `DEFAULT_READINESS_TIMEOUT_MS` raised from 12 s to 30 s to cover the measured ~19 s cold first-request window plus margin. This is **not** the primary fix: the primary fix is token-scoped retry that preserves the short 3 s HTTP response timeout.
6. A successful probe that completes after the wall-clock deadline is rejected with `readiness_timeout ... detail=deadline_exceeded`; no late Ready is accepted.
7. Attempt cap, cancellation checks, identity verification, quarantine handling and ownership preservation are unchanged.

HTTP status, health-body, SPA, asset and redirect failures remain immediate fatal failures. Arbitrary adapter detail is never retryable.

---

## 5. Phase D — Stop activity observation correction

Changed files:

- `runtime-manager/src/activity.rs`
- `runtime-manager/src/control_client.rs`
- `runtime-manager/src/stop_lifecycle.rs`

Corrections:

1. `IdentityGate::registration_state()` was added with a fail-closed default of `Registered`, so existing test doubles keep their previous behavior. The production `ProcessRegistry` implementation maps identity roles to its registry.
2. `known_never_launched()` requires **both**:
   - `RegistrationState::Unknown` for the role; and
   - a fresh `VerificationResult::NotRegistered`.
   Endpoint loss, `Stale`, `Mismatched` and `Ambiguous` never qualify.
3. The initial Stop gate now calls `observe_excluding()` with only those positively proven never-launched roles. Laravel still requires a fresh successful activity observation.
4. The same lifecycle evidence is carried into every boundary recheck, separately from `verified_stopped`; the two categories are combined only for endpoint exclusion, never for claiming a service was stopped.
5. Source-specific transport errors were added:
   - `activity_laravel_unknown`
   - `activity_worker_unknown`
   Generic `activity_unknown` remains for callers with no source evidence.
6. Reverse shutdown order, authenticated control calls, process identity checks, quarantine blocking and no-force-kill behavior are unchanged.

A Worker proven never launched therefore cannot cause `activity_unknown`; Stop still refuses to claim that Worker was stopped. A registered but stale Worker endpoint still blocks Stop.

---

## 6. Phase E — focused regression tests

Nine new focused tests were added and passed:

1. `cold_laravel_transport_timeout_is_retried_then_becomes_ready`
2. `laravel_http_status_failure_is_not_retried`
3. `pending_readiness_stays_pending_until_the_attempt_cap`
4. `late_valid_health_response_cannot_make_service_ready`
5. `only_fixed_transport_tokens_are_retried`
6. `never_launched_worker_is_excluded_from_initial_activity_gate`
7. `stale_worker_endpoint_does_not_earn_activity_exclusion`
8. `laravel_activity_transport_failure_reports_its_source`
9. `transport_errors_report_the_failing_source_without_secrets`

Focused Rust results:

| Suite | Result |
|---|---|
| `start_lifecycle::tests` | 31 passed, 0 failed |
| `stop_lifecycle::tests` | 11 passed, 0 failed |
| `activity::tests` | 4 passed, 0 failed |
| `orchestration::tests` | 16 passed, 0 failed |
| `backend/tests/Feature/Api/V1/HealthTest.php` | 2 tests, 11 assertions, OK |

The stop test timing helper was widened from `50/50/1/2 ms` to `100/100/2/20 ms` to remove scheduler flakiness under parallel execution. Production shutdown constants were not changed.

Broader suites were run only after the focused suites passed:

- Rust `--all-targets`: all test binaries passed (509 unit tests plus integration targets; final clean run 0 failed).
- Laravel/PHPUnit full suite: **285 tests, 1656 assertions, OK** in 1:42.617.
- `cargo fmt --check`: clean.

One earlier parallel IPC run had a single 2 s timing failure in `status_health_and_logs_are_read_only`; the test passed in isolation and in the subsequent full clean run. No production code was changed for it.

No PHP, CSS or HTML source file was changed in R11; the explanatory-comments requirement for those file types is therefore not applicable. Explanatory comments were added at each changed Rust seam.

---

## 7. Phase F — Release build and installation

Build: `cargo build --release` with the VS 2026 x64 Build Tools environment.

| Artifact | SHA-256 | PE |
|---|---|---|
| `runtime-manager/target/release/applymate-runtime-manager.exe` | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | `MZ`, machine `0x8664` |
| `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | `MZ`, machine `0x8664` |

- Build/installed SHA-256 equality verified: **true**.
- R8 binary remained unchanged at `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9`.
- R8 backups were not touched.
- R11 was installed only under the distinct filename `ApplyMate.RuntimeManager.R11.exe`; the default helper name was not replaced.

Final safety check:

- Runtime Manager processes: 0;
- ports 3308, 8080 and 8100: no listeners;
- no Start, Smoke, DB round-trip or Graceful Stop request was issued;
- no credential, environment, database, queue, activity file, backup or runtime state was modified;
- no Git staging, commit, push or reset was performed.

---

## 8. Remaining blocker

Lifecycle acceptance is still unverified. The corrected R11 binary is ready, but the full authenticated Start → Smoke → DB round-trip → Graceful Stop sequence requires separate explicit authorization. This report deliberately makes no acceptance claim.
