# Prompt 20/20 - Final Release-Readiness Audit (F1 Tauri ACL + F2 Jobs Boolean Serialization)

**Date:** 2026-12-11
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (branch `main`, unchanged throughout; 0 staged entries at every checkpoint)
**Isolated test workspace:** `%TEMP%\opencode\ApplyMate-Prompt20-Final` (program / user-data / user-data-managed / logs / screenshots / evidence)
**Scope:** Close the two Prompt 19 integration defects (P19-F1 Tauri runtime IPC ACL; P19-F2 Jobs boolean query serialization), prove the real desktop application end-to-end in two isolated layouts, audit security posture and production authorization (D-03/D-04/D-05/D-09/D-11), and issue separate technical and production verdicts. Prompt 20 is final; no Prompt 21 is created and no completed phase was restarted.

## Verdicts (issued up front, justified in B and C)

| Verdict | Result |
|---|---|
| **Technical application qualification** | **PARTIAL** - F1 and F2 are fixed and proven live end-to-end; two technical residuals remain (T-1 RustSec patch backlog, T-2 expired-lease stop wedge). Desktop use is not blocked by either residual. |
| **Production release authorization** | **NOT QUALIFIED** - No owner production authorization exists for runtime acquisition (D-03/D-04/D-05), redistribution/licensing (D-09/O-L1), or signing (D-11); no signing certificate, publisher identity, or manifest trust anchor is installed; the production payload gate remains exit 3. |

Neither verdict was derived from mocked services or fake success responses; every functional claim below is backed by an executed run recorded in the Prompt 20 workspace.

---

## A. Integration audit - items 1-26

| # | Item | Result | Basis |
|---|---|---|---|
| 1 | Payload verifier fail-closed integrity (hash/size/aggregate) | **PASS** | P02 (30 tests); verifier unchanged in P20 |
| 2 | Uninstaller safety: root boundaries, junction/reparse refusal, inventory refusal, unknown-content preservation, user-data preservation, wait + exit-code propagation | **PASS** | P03 (53 pass / 1 skip); NSIS runtime compile then unavailable, later covered by P16 test builds (item 15) |
| 3 | Runtime-data separation (install tree vs user-data root) | **PASS** | P04 (`cargo check` PASS; backend 481 + worker 74 + installer 64 PASS at the time) |
| 4 | Upgrade transaction + idempotent rollback, user-data preserved | **PASS** | P05 (78 installer tests / 1 skip; NSIS compile blocked at P05, superseded by item 15) |
| 5 | Unified build pipeline; production gate refuses blocked payloads | **PASS** (mechanism) / production gate **BLOCKED** | P06: production qualification exit 3, isolated test build exit 0 |
| 6 | Backend payload allowlist reconciliation; secrets/user-data excluded; unexpected paths rejected | **PASS** | P07 (104 tests / 1 skip; real-source test build exit 0; production gate exit 3) |
| 7 | Runtime candidate qualification framework (PHP/MariaDB/Python/Chromium/WebView2) | **PASS** (framework) / all five **BLOCKED** for production | P08 (114 tests / 1 skip; gate exit 3, `eligible=false`) |
| 8 | Release trust implementation: Ed25519 manifest signing + Authenticode gate (fail-closed) | **PASS** (implementation) / production trust absent | P09; see section C for certificate/trust-anchor status |
| 9 | Runtime artifact authenticity + license package inventory | **PARTIAL** | P10: hashes/versions verified, legal review OPEN (D-09), redistribution not approved |
| 10 | MariaDB 10.11.20 technical runtime | **PASS** technical / **PARTIAL** overall | P11 (147 installer tests / 1 skip at the time); GPG signatures present but **not verified** (no GPG), binaries `NotSigned` |
| 11 | Python 3.12.10 embeddable + FastAPI worker technical runtime | **PASS** technical / **PARTIAL** overall | P12 (153 installer + 74 worker tests); no detached archive signature verified |
| 12 | PHP 8.4.28 + Laravel backend technical runtime | **PASS** technical / **PARTIAL** overall | P13 (156 installer tests; backend 481 tests / 2,692 assertions / 9 skipped at the time) |
| 13 | Rust Runtime Manager: process ownership/lifecycle, DPAPI secrets, IPC | **PASS** | P14 (872 linked tests passed at the time; live `first-run-complete` + concurrent PHP/Python management) |
| 14 | APPLYRM2 named-pipe stop client + clean-sequence managed shutdown | **PASS** (clean sequence) | P15 (`STOP_OK`, all PIDs exited, ports released); P20 wedge observation recorded as T-2 (item 26) |
| 15 | NSIS installer test builds | **PASS as TEST artifacts only** | P16: multiple unsigned test setup EXEs (~197 MB) incl. root8/root9 variants; none is a production release |
| 16 | First-run layout transcript + APPDATA before/after evidence | **PASS** (evidence preserved) | P17/P18 evidence trees; re-verified byte-identical in P20 (section D) |
| 17 | Desktop shell loads managed loopback origin; Vue mounts; no fatal startup failure | **PASS** | P19 (PARTIAL solely due to F1/F2) + P20 live retest in both layouts (item 22-24) |
| 18 | WebView2 (Evergreen 158.0.4370.61) window lifecycle, routes, resize, responsiveness | **PASS** | P20 live: `/profile`, `/jobs`, `/` SPA routes OK; resize 1280x749 -> 900x620 OK; 30 rAF frames in 499 ms; single page target |
| 19 | Real authentication (register/login via Sanctum same-origin cookies/CSRF) | **PASS** | P20 live in both layouts: fresh registration through the real Vue forms reached Dashboard; returning to the approved origin kept the session (`backAuth=True`) |
| 20 | F1 capability permission scope: `main` window only, exactly seven `allow-runtime-*`, no filesystem/shell/process/credential/dialog permissions | **PASS** | `src-tauri/capabilities/default.json` + generated `permissions/autogenerated/runtime_*.toml` (7 files); unit tests 9/9 |
| 21 | F1 remote-origin exactness: explicit `http://127.0.0.1:8080`-`8090`, no wildcards/hosts/ports; other port/host/external denied | **PASS** | Unit tests via real `RemoteUrlPattern` matching + live denial from `127.0.0.1:8091` and `localhost:8091` (`Command runtime_status not allowed by ACL`) |
| 22 | F1 seven commands return real results (no ACL denial) | **PASS** | Live in managed layout: status/preflight/health/logs/`first_run_complete` OK with real ready-state data; `start`/`stop` correctly fail-closed (section B) |
| 23 | F2 boolean serialization: `true`->`"1"`, `false`->`"0"`, omitted stays omitted | **PASS** | Node suite 5/5 + live network captures `include_expired=0&use_preferences=1` and `...&use_preferences=0` (both layouts) |
| 24 | F2 strict backend validation preserved (`use_preferences` not weakened); real endpoint returns jobs; `Jobs.vue` renders actual data | **PASS** | PHPUnit 16 tests / 97 assertions OK; live: literal `true`/`false` still 422, real API-created jobs render in DOM (both layouts) |
| 25 | Dependency vulnerability audit (no blind upgrades) | **PARTIAL** | `npm audit --omit=dev`: 0 vulnerabilities (exit 0). `cargo audit`: **5 RustSec findings** in transitive `serde_json`/`url`/`cookie` (T-1); patches identified, no upgrade performed without approval |
| 26 | Graceful shutdown + fail-closed lifecycle behavior | **PARTIAL** | Clean-sequence `STOP_OK` proven at P15; P20 proved correct `STOP_BLOCKED` (active dashboard) and `START_BLOCKED` (already ready), but found the expired-lease wedge T-2 after abrupt window kill |

---

## B. Application qualification

### B.1 Baseline

- Git HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, branch `main`; 315 status entries / 96 files changed (5033 insertions, 366 deletions) at Prompt 20 start; **0 staged** throughout; no reset/clean/stash/checkout/commit performed.
- Tauri stack (from `src-tauri/Cargo.lock`): `tauri 2.12.6`, `tauri-build 2.7.5`, `wry 0.57.2`, `tao 0.37.2`. RustSec package pages for `tauri` list only 2022 advisories (RUSTSEC-2022-0088/0091, predating Tauri 2); `wry`/`tao` have no RustSec package pages. No dependency was upgraded in this prompt.
- Prompt 19 verdict **PARTIAL** (18-item report, SHA-256 `4823F3AF...CC32881B97F986CA`) and its evidence were treated as established input, not re-litigated.

### B.2 P19-F1 fix (Tauri runtime IPC ACL) - implemented narrowest-scope

Root cause (confirmed): the shell loads the SPA from `WebviewUrl::External(http://127.0.0.1:<port>/)` while the capability had no `remote` block and no app ACL manifest existed, so Tauri 2.12.6 rejected every app command from that origin.

Fix (same-origin loopback loading preserved; no bundled-local-origin rewrite):

- `src-tauri/build.rs` now calls `tauri_build::try_build` with an `AppManifest` declaring exactly the seven commands (`runtime_status`, `runtime_preflight`, `runtime_health`, `runtime_logs`, `runtime_start`, `runtime_stop`, `runtime_first_run_complete`), generating the `allow-<command>` permissions.
- `src-tauri/capabilities/default.json`: `"local": true`, `"windows": ["main"]`, explicit `remote.urls` = `http://127.0.0.1:8080` ... `http://127.0.0.1:8090` (11 exact entries, no wildcards), `"permissions"` = exactly the seven `allow-runtime-*`. No filesystem, shell, process, credential, dialog, HTTP, or plugin permissions were added. No other capability file exists in `src-tauri/capabilities/`.
- The backend must (and does) bind loopback only: live sockets in both P20 layouts were `127.0.0.1:3313` (MariaDB), `127.0.0.1:8080` (Laravel PHP), `127.0.0.1:8100` (Python worker). Port selection stays Runtime-Manager-owned (8080-8090 for Laravel, validated in `src-tauri/src/lib.rs:371-395`); 8090 was externally occupied by an unrelated `WsToastNotification` process (PID 3080, untouched), so the runtime correctly chose 8080.

Regression tests (`src-tauri/src/lib.rs`, `acl_capability_tests`, using real `tauri::utils::acl::RemoteUrlPattern` matching): capability scoped to `main` + seven commands; exact loopback ports with no wildcards; intended origins (incl. routes/query/hash) allowed; unexpected hosts/ports/scheme/external sites denied. **9/9 passed.**

Live proof: from the intended origin all seven commands executed (B.4); from `http://127.0.0.1:8091` and `http://localhost:8091` (static alt-origin server inside the workspace) `runtime_status` was denied with `Command runtime_status not allowed by ACL` even though `window.__TAURI_INTERNALS__` was present - i.e. the ACL, not injection, gates access. Other windows hold no capability (single `main`-only capability file).

### B.3 P19-F2 fix (Jobs boolean serialization) - client-side only

Root cause (confirmed): `Jobs.vue` sent JS booleans that serialize to literal `true`/`false`, which the strict Laravel `boolean` validation rejects with 422.

Fix (backend validation **not** weakened; `use_preferences` retained):

- New pure serializer `frontend/src/services/jobFilters.ts`: boolean `true`->`"1"`, `false`->`"0"`, `null`/`undefined` omitted (backend default applies), all other values passed through unchanged.
- `frontend/src/services/job.ts`: `listJobs` and `listRecommendedJobs` both use the serializer.
- `frontend/src/pages/Jobs.vue`: `buildFilters` now always includes `include_expired` and `use_preferences`, so an unchecked preference explicitly sends `false`->`"0"` instead of silently omitting.

Regression tests: Node `--test` suite `frontend/tests/jobFilters.test.mts` **5/5 pass** (enabled=1, disabled=0, omitted omitted, mixed passthrough, literal strings never produced); PHP `backend/tests/Feature/Jobs/JobBooleanQueryTest.php` (qualified PHP 8.4.28 + Prompt 13 `php.ini`) **6 tests OK**, covering accepted `1`/`0`, defaults when omitted, recommended endpoint, and literal `true`/`false` still rejected 422.

### B.4 Real desktop runs (no mocks, no fake success)

Workspace `%TEMP%\opencode\ApplyMate-Prompt20-Final` was populated fresh (robocopy of the Prompt 19 program tree, 901,077,122 bytes; new release shell copied in; fresh frontend build copied in). Every writable path was fail-closed verified to resolve inside the workspace and never inside the real `%APPDATA%\ApplyMate` (`launch-exe.ps1`, `launch-exe-managed.ps1`). PHP 8.4.28, Python 3.12.10, MariaDB 10.11.20, Runtime Manager were the previously qualified binaries. No NSIS installer was built or run; no production shortcut was launched; CDP was used only to drive/observe the real WebView2 UI.

**Run 1 - orchestrator-isolated services** (`start-services.ps1` + `acceptance-launch.ps1 -AcceptanceMode -NoShell`, CDP 9229, screenshots 01-08):

- Shell loaded `http://127.0.0.1:8080/login?redirect=/`; Vue mounted; fresh registration through the real form reached Dashboard.
- Direct IPC from the intended origin: `runtime_status`/`runtime_preflight`/`runtime_health`/`runtime_logs` returned real helper JSON (lifecycle `failed`/`not_registered` in this layout because services were orchestrator-started, not helper-managed - truthful state, not a mock); `runtime_start` correctly `START_BLOCKED` (`mariadb.protected_credential` missing in the orchestrator layout); `runtime_first_run_complete` correctly reported `mariadb_port_occupied` (3313 already bound by the isolated MariaDB) instead of a false success.
- Jobs: 3 jobs created through the real `POST /api/v1/jobs` (201 x3); `GET /api/v1/jobs?...&include_expired=0&use_preferences=1` returned 200 and all three companies rendered; toggling preferences off produced `use_preferences=0` (200, still renders); literal `?use_preferences=true` and `?include_expired=false` still 422. This is the exact Prompt 19 failure, now closed.
- Runtime page buttons executed over IPC (no ACL-denied errors; blocked states surfaced truthfully with the underlying codes above).
- Alt-origin denials (item 21), routes `/profile` `/jobs` `/`, resize and responsiveness all passed. Console: 0 uncaught exceptions; errors were pre-authentication `401 /notifications/unread-count` (expected before login) plus two CSP `connect-src` log entries for `http://ipc.localhost/runtime_status` - the fetch fallback form of Tauri invoke; the postMessage channel delivered all results, so this is recorded as a benign observation, not a failure.
- Shutdown: window closed cleanly; orchestrator stop `{stopped:[worker,php,mariadb,helper], failed:[]}` exit 0; all isolated ports released.

**Run 2 - fully Runtime-Manager-managed layout** (CDP 9231, screenshots 10-14): a fresh `user-data-managed` was provisioned by the helper itself:

- `ApplyMate.RuntimeManager.exe first-run-complete --execute` exit 0: `result=completed steps=config_ready,first_run_ready,secrets_generated,identity_recorded,database_ready,helper_ready,migrations_applied,runtime_started,healthy,completion_marked port=3313`. DB accounts provisioned with least-privilege grants (passwords `<redacted>` in logs); DPAPI secrets generated under the isolated state dir; migrations applied; MariaDB/Laravel/Worker/queue/scheduler all started and healthy (`registered:true, verification:verified, health:healthy`, preflight `overall:"ready"`, `mariadb.protected_credential: ready`).
- Real registration, real job creation (201), Jobs page renders `Managed Runtime Labs`; default query `use_preferences=1` 200, preference-off `use_preferences=0` 200.
- Runtime page (real buttons) + direct sequential IPC: `runtime_status` OK (ready), `runtime_preflight` OK (ready, 0 blocked), `runtime_health` OK (`lifecycle_state:"ready"`), `runtime_logs` OK, `runtime_first_run_complete` OK (`already_provisioned ... runtime_started,healthy`), `runtime_start` -> `START_BLOCKED` (lifecycle already `ready`; correct fail-closed, not a false success), `runtime_stop` -> `STOP_BLOCKED` reason `dashboard_sessions_active` (correct: a dashboard lease was active; the gate refused rather than killing in-use services).
- Shutdown: shell window closed cleanly (3x, `HasExited=True`); real UI logout completed (route `/login`); subsequent pipe stop still `STOP_BLOCKED` (`activity_not_clear`) - see T-2. Teardown then used supported channels: MariaDB graceful shutdown via RM `shutdown-mariadb` CLI (`ok`, exit 0), then exact test-owned PIDs for the remaining PHP/Worker processes and the helper last (identity re-verified by command line immediately before each stop). Final state: **no** ApplyMate/PHP/Python/MySQL/WebView2 processes from this workspace; ports 3313/8080/8100/9229/9231 free.

Artifacts: shell `program\ApplyMate.exe` 10,886,656 bytes, SHA-256 `D1BC024420AE191D9D30151216A4EC6FC0CF5ECFB8F93ABBC5EED8992DA2FC23`, `NotSigned` (test build); Runtime Manager SHA-256 `0603391A002A4D9B170F34E20CFC4A82B3DD438F396E6B24592B8EA1890B5388`, `NotSigned`; frontend `manifest.json` SHA-256 `54F39A5D6152DA9C0D19C7FC0E17F21B8024797134F89CD278D64A406D288F2F`, `Jobs-ktGQ17Yr.js` present.

### B.5 Regression results (exact, this prompt)

| Suite | Result | Exit |
|---|---|---|
| `cargo test` (`src-tauri`, MSVC env) | 9 passed / 0 failed | 0 |
| `cargo build --release` (`src-tauri`) | produced `applymate-shell.exe` 10,886,656 bytes | 0 |
| `node --test tests/jobFilters.test.mts` | 5 passed / 0 failed | 0 |
| PHPUnit `--filter JobBooleanQueryTest\|JobDiscoveryTest` (PHP 8.4.28) | OK - 16 tests, 97 assertions | 0 |
| `python -m unittest discover -p test_runtime_pipe_client.py` | 6 tests OK (22.9 s) | 0 |
| `npm run build` (`vue-tsc -b && vite build`) | built in 6.26 s; only the pre-existing dynamic-import advisory warning | 0 |
| `npm audit --omit=dev --json` | 0 vulnerabilities (info/low/moderate/high/critical all 0) | 0 |
| `cargo audit --json` (cargo-audit 0.23.0, installed `--locked` for this audit) | **5 findings** (T-1) | 1 |

The 872-test Runtime Manager suite and the full installer suite were **not** re-run (no technical reason; those areas were unchanged by F1/F2 - Prompt 14/15 results stand, and the focused pipe-client suite above is green).

### B.6 Technical findings

**T-1 - RustSec patch backlog in the shell's transitive dependencies (open).** `cargo audit` reports 5 findings against locked versions pulled in by Tauri 2.12.6: `serde_json 1.0.154` - RUSTSEC-2026-0649 (RawValue deserialization skips validation), RUSTSEC-2026-0650 (stack overflow parsing untrusted input), RUSTSEC-2026-0659 (bool map-key error message) - patched in `>=1.0.157`/`>=1.0.156`; `url 2.5.8` - RUSTSEC-2026-0592 (stack overflow in `Url::origin()` on nested `blob:` URLs) - patched `>=2.5.9`; `cookie 0.18.2` - RUSTSEC-2026-0594 (private cookie nonces can repeat in forking processes) - patched `>=0.18.3`. Contextual exploitability in this app is low (the shell parses only its own capability JSON and trusted local helper JSON, loads only loopback HTTP, and Windows has no `fork()`), but the patches are minor-version-locked updates that **must** be applied, rebuilt, and retested as part of any production build. No upgrade was performed in P20 (unapproved upgrades were out of scope); this is recorded, not hidden.

**T-2 - Expired dashboard lease wedges Stop until the next start generation (open, fail-closed).** In Run 2, after the window was closed abruptly, the SPA's `pagehide` lease release did not complete; the lease entry expired into `unknown` state (`RuntimeActivity::snapshot()`), which the helper correctly treats as not-clear, so pipe `stop` returns `STOP_BLOCKED/activity_not_clear` even after a later proper logout (the stale entry belongs to the killed window's client id and is only cleared by `refreshStartGeneration()` on a new start). No false success is ever produced, and full runtime restart is the recovery path, but the clean logout-then-stop sequence with a stale predecessor lease was not completable. Recommended follow-up (separate change, security-sensitive): bounded expiry semantics for abandoned leases or generation refresh on helper restart, with regression tests. Clean-sequence stop remains proven (P15 `STOP_OK`).

Observations (non-blocking): two CSP `connect-src 'self'` log entries for the `ipc.localhost` fetch form of invoke (postMessage delivery unaffected, all commands returned real results); pre-authentication `401 /notifications/unread-count` console errors before login (expected).

### B.7 Technical verdict justification

**PARTIAL.** Everything Prompt 19 found broken (F1 ACL denial, F2 boolean 422) is fixed with the narrowest changes and proven live in two independent real layouts, including the fully helper-managed production-analogous layout. The PARTIAL (rather than PASS) is solely for T-1 and T-2: known dependency advisories awaiting an approved patch rebuild, and a fail-closed lifecycle wedge after abrupt window termination. Neither blocks desktop installation or use, and neither was papered over.

---

## C. Production release gate

### C.1 Authorization audit (D-03 / D-04 / D-05 / D-09 / D-11)

Source of truth: `ApplyMate-Priority-4.1.1-Final-Owner-Decision-Package.md` (2026-12-05, verdict `NOT READY - BLOCKERS REMAIN`, "no owner decision has been made"), corroborated by P09/P10/P11/P12/P13. **No approval record for any item below was found anywhere in the repository.** Recommended values in the decision package are recommendations, not authorizations; nothing below fabricates an approval.

| ID | Subject | Actual status | Evidence |
|---|---|---|---|
| D-03 | PHP 8.4.28 distribution acquisition | **NOT AUTHORIZED** | Binary technically qualified (P13) but `NotSigned`, no publisher signature verification; acquisition authorization absent; redistribution BLOCKED |
| D-04 | MariaDB 10.11.20 distribution acquisition | **NOT AUTHORIZED** | Technically qualified (P11); official `.asc` signatures downloaded but **GPG verification never performed** (no GPG installed); ZIP binaries `NotSigned`; GPL corresponding-source review OPEN |
| D-05 | Python 3.12.10 embeddable + dependency pins | **NOT AUTHORIZED** | Technically qualified (P12); no detached archive signature verified; acquisition authorization absent |
| D-09 | License notices + redistribution approval (O-L1) | **OPEN / NOT APPROVED** | License texts inventoried (P10) but no assembled, legally approved notice package; MariaDB GPLv2 corresponding-source obligation unresolved; `qualification: BLOCKED`, `REDISTRIBUTION_NOT_APPROVED` |
| D-11 | Code signing (certificate, publisher, key custody) | **NOT AUTHORIZED / ABSENT** | P09: **0** code-signing certificates in `CurrentUser\My` and `LocalMachine\My`; signtool present but unused; signer/publisher/thumbprint `NOT_PROVIDED`; every artifact checked in P20 is `NotSigned`; `UNSIGNED-RELEASE-CANDIDATE.txt`: "NOT PRODUCTION SIGNED - NOT PUBLICLY TRUSTED" |

Related still-blocked decisions (for completeness): D-06 Chromium r1134 (no vendor-published digest/signature; bundling prohibited), D-07 WebView2 deployment mode (no offline/fixed bundle approved; Evergreen runtime observed only).

### C.2 Manifest trust anchor

The Ed25519 manifest-signing implementation exists and fail-closes (P09: valid/tampered-signature/tamper-rejection tests PASS; canonical JSON, `ed25519` only), and the Authenticode gate refuses `PRODUCTION` labelling without verified signature + publisher + hashes. However, **no production release public key/key-id is installed outside Git and no trust anchor is configured**, so no production manifest can be authenticated today. This is an unmet production precondition, not a code defect.

### C.3 Payload qualification + installer integrity

- Production payload qualification gate: **exit 3, `eligible=false`** (P06/P07/P08) - all five runtime payloads BLOCKED. No production payload has ever been qualified.
- Installer artifacts that exist (P16, ~197 MB setups) are unsigned **TEST** builds; P20 built no installer and modified none. Upgrade/rollback (P05) and uninstaller refusal/retry behaviour (P03) are implemented and source/unit proven, but there is no signed production installer to upgrade from or uninstall.
- Dependency patching (T-1) is also a production precondition: a production build must move `serde_json`/`url`/`cookie` to patched versions and re-run the desktop + audit suites.

### C.4 Production verdict justification

**NOT QUALIFIED.** Desktop tests passing (B.4) does not authorize production distribution: acquisition (D-03/D-04/D-05), redistribution/licensing (D-09/O-L1), and signing identity/custody (D-11) are all unapproved and unimplemented; publisher authenticity for the three runtimes is checksum-only (GPG/Sigstore/Authenticode verification outstanding); the payload gate is exit 3; and the shell carries 5 unpatched RustSec findings. Required before any production release: (1) owner authorization for D-03/D-04/D-05 acquisitions from official sources; (2) D-09 legal approval incl. GPL corresponding-source disposition and an assembled notice package; (3) D-11 owner certificate + publisher identity + timestamping, installed release trust anchor; (4) vendor signature verification evidence per artifact; (5) T-1 patch updates + rebuild + retest; (6) T-2 lifecycle follow-up or documented operator recovery; (7) production payload qualification exit 0 followed by a signed production build.

---

## D. Preservation

- **Git:** HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` unchanged; branch `main`; **0 staged** at the final check. Status entries 315 -> 319 (the final count includes this report as an untracked file) and diffstat 96 files/5033+/366- -> 97 files/5040+/369- reflect only the F1/F2 source edits and new test files listed in section E. No stage/commit/reset/clean/stash/checkout was performed.
- **Real `%APPDATA%\ApplyMate`:** never accessed for writing (all runs used isolated APPDATA/LOCALAPPDATA/WebView2 roots, fail-closed verified). Re-manifested at the end against the Prompt 19 baseline: **320 files before / 320 after, 0 added, 0 removed, 0 modified**; `runtime-state\helper.log` unchanged at 2,401,562 bytes, mtime `2026-12-11T06:04:59.0735220Z`. Four protected files whose hashes were intentionally withheld in the P19 baseline (`control.token`, `helper.log`, `app_key.v1.bin`, `worker_hmac_secret.v1.bin`) match on size and mtime. Evidence: `evidence/real-appdata-diff-p20.json`.
- **Prompt 11-18 evidence:** re-hashed against the Prompt 19 manifests - **59/59 unchanged** (P16/P17 trees) and **5/5 unchanged** (P11-P15 reports). Evidence: `evidence/preservation-prompt11-18-evidence-p20.json`, `evidence/preservation-prompt11-15-reports-p20.json`.
- **Runtime archives:** MariaDB `mariadb-10.11.20-winx64.zip` (94,138,206 bytes, SHA-256 `AAD30008FD9CE30C12366EDC6414920D8596E69D7DB94DE50C63642A6E2982C3`, mtime 2026-12-09) and PHP `php-8.4.28-Win32-vs17-x64.zip` (35,555,433 bytes, SHA-256 `59CCAA095D0F0C3FBB9F7E2BFD86713EBAC032D5783CC22BC8934E2285629999`, mtime 2026-11-20) are present and predate the Prompt 20 window; hashes recorded in `evidence/runtime-archives-p20.json`.
- **Processes/ports:** final state has **no** ApplyMate/RM/PHP/Python/MySQL/WebView2 processes from the Prompt 20 workspace and ports 3313/8080/8100/9229/9231 free. No unrelated process was stopped (e.g. the pre-existing `WsToastNotification` listener on 8090 is untouched; PID 10852, flagged do-not-touch in earlier prompts, was simply absent at final check - it was not stopped by P20). The temporary alt-origin static server (PID 4456) was stopped with its exact PID.
- **Prohibited actions:** none performed - no production shortcut launch, no production DB/API access, no NSIS build, no dependency lockfile regeneration, no production `%APPDATA%` interaction, no broad process termination, no cleanup/deletion of test data or acceptance evidence.

## E. Changed files (F1/F2 only, with SHA-256)

| File | Bytes | SHA-256 |
|---|---|---|
| `src-tauri/build.rs` (modified) | 824 | `6C397F80B08267895E53B8A133467D8E4F2494C0580E4977AFBBAE1B427ECB5C` |
| `src-tauri/capabilities/default.json` (modified) | 1,051 | `DB7CD00ACCCF5941395007009FA2D2B1C51E1C016E3E96A15D95CC90815162E3` |
| `src-tauri/src/lib.rs` (modified: ACL tests; commands unchanged) | - | `659B222F7A1153526DEBC135406962426E2648C2F35A837B43193B5599BD0998` |
| `frontend/src/services/jobFilters.ts` (new) | 1,013 | `6D45BEE223A709134C50C552939FF61073A3B02608E9DCFD5BA8C229070B6F88` |
| `frontend/src/services/job.ts` (modified) | 3,700 | `D89333E8954DAA29E7A0F81834D693F62A31BDA181527F6B945D20DE7A408679` |
| `frontend/src/pages/Jobs.vue` (modified: always send both booleans) | 85,020 | `4A58E011D38B933AF86BBCE44B863F6EC220A3FA0A1F8D52C1EE56A5E19DCA47` |
| `frontend/tests/jobFilters.test.mts` (new) | - | recorded in workspace logs |
| `backend/tests/Feature/Jobs/JobBooleanQueryTest.php` (new) | - | recorded in workspace logs |

Unchanged at their Prompt 19 baseline hashes (re-verified): `src-tauri/src/helper_lifecycle.rs`, `src-tauri/tauri.conf.json`, `frontend/src/services/api.ts`, `backend/app/Http/Controllers/Api/V1/JobController.php` - i.e. no backend validation, CSP, or IPC-server change was needed or made.

## F. Evidence inventory (preserved, not auto-deleted)

Workspace `%TEMP%\opencode\ApplyMate-Prompt20-Final\`: `logs/` (flow scripts + outputs, cargo/npm audit JSON, phpunit/node/unittest logs, launch records, both shutdown logs), `screenshots/` (01-08 orchestrator layout, 10-14 managed layout, `p20-final-summary.json`, `p20-managed-summary.json`, `p20-managed-commands.json`; hashes in `evidence/screenshot-manifest-p20.json`), `evidence/` (`git-baseline-p20.json`, `artifact-identity-p20.json`, `listening-sockets-p20.txt`, `owned-processes-p20.txt`, `real-appdata-diff-p20.json`, `preservation-*.json`, `runtime-archives-p20.json`; this report is also copied here hash-identically).

---

## Final verdicts

- **Technical application qualification: PARTIAL** - Prompt 19's two integration defects are closed and proven in the real desktop app in two isolated layouts (including the fully helper-managed layout with DPAPI-provisioned secrets, migrations, and all five managed services healthy). Residuals T-1 (5 RustSec findings awaiting an approved patch rebuild) and T-2 (expired-lease Stop wedge after abrupt window kill; fail-closed, restart-recoverable) prevent an unqualified PASS and are recorded with evidence above.
- **Production release status: NOT QUALIFIED** - D-03, D-04, D-05 (acquisition), D-09/O-L1 (redistribution/licensing), and D-11 (signing certificate/publisher/trust anchor) are all unapproved/absent; publisher authenticity is checksum-only; the production payload gate stands at exit 3; all binaries are unsigned test artifacts. No production authorization is claimed or implied by the desktop results.
