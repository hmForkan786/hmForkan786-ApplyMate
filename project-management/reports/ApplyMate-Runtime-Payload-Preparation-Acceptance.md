# ApplyMate Runtime Payload Preparation Acceptance

**Date:** 2026-11-26  
**Phase:** Runtime payload architecture / manifest / build-and-verification preparation  
**Verdict:** `PARTIAL` — documentation preparation `PASS`; payload, live-runtime, installer, and release acceptance `BLOCKED`  
**Scope:** Read-only repository inspection, official-source verification, and four preparation reports only.

---

## 1. Acceptance statement

The four required preparation deliverables were created:

| Deliverable | Purpose | Status |
|---|---|---|
| `ApplyMate-Runtime-Payload-Architecture.md` | Authoritative layout, mismatch register, version candidates, official sources, integration seam | Complete draft |
| `ApplyMate-Runtime-Payload-Manifest-Specification.md` | Secret-free schema `1.0`, field contract, fail-closed validation rules | Complete draft |
| `ApplyMate-Runtime-Payload-Build-and-Verification-Plan.md` | Repeatable build workflow, exclusion gate, approvals, stages A–H | Complete draft |
| `ApplyMate-Runtime-Payload-Preparation-Acceptance.md` | This report | Complete |

No approved runtime payload exists. Therefore this is **not** acceptance of payload integrity, live runtime behavior, installer behavior, or release readiness.

---

## 2. Evidence inspected

### 2.1 Prior reports (read-only)

- `project-management/reports/ApplyMate-Generic-First-Run-Provisioning-Architecture.md`
- `project-management/reports/ApplyMate-Generic-First-Run-Provisioning-Implementation-Acceptance.md`
- `project-management/reports/ApplyMate-Generic-First-Run-Isolated-Acceptance.md`
- `project-management/reports/ApplyMate-Isolated-Live-Local-Runtime-Acceptance.md`
- `project-management/reports/ApplyMate-Installer-Final-Readiness-Audit.md`
- `project-management/reports/Stage-3D-1-Desktop-Packaging-Architecture-Audit.md`
- `project-management/reports/Stage-3D-2-Desktop-Packaging-Architecture-Decisions.md`
- `project-management/reports/Stage-3D-3-Canonical-Backend-Reconciliation.md`
- `project-management/reports/Stage-3C-5N-Environment-Preparation.md`
- `project-management/reports/Stage-3C-5O-Runtime-Package-Acquisition.md`
- `project-management/reports/Stage-3C-5W-R1-Isolated-Payload-Refresh-and-APP-KEY-Provisioning.md`
- `project-management/reports/Stage-3C-5X-P4-R8-R17-Release-Artifact-Isolation-Readiness.md`
- `project-management/reports/Stage-3C-5X-P4-R5-MariaDB-Version-Detection.md`
- `project-management/reports/Stage-3C-5X-P4-R6-PHP-Python-Preflight-Completion.md`

### 2.2 Runtime Manager source (read-only)

- `runtime-manager/src/install_layout.rs` — required directories/executables, path validation, override seam.
- `runtime-manager/src/first_run_cli.rs` — generic CLI, exit codes, user-data containment, fail-closed mapping.
- `runtime-manager/src/first_run.rs` — stages/states/request validation and install-vs-user-data separation.
- `runtime-manager/src/mariadb_init.rs` — port `3313`, initializer hash, PE/version verification.
- `runtime-manager/src/php_config.rs` — PHP 8.4 target and fixed 16-extension allowlist.
- `runtime-manager/src/python_config.rs` — mirrored worker pins.
- `runtime-manager/src/port_alloc.rs`, `worker_probe.rs`, `laravel_probe.rs`, `server.rs` — port ranges and probe contracts.
- A separate read-only Runtime Manager source inspection additionally covered `main.rs`, `state.rs`, `runtime_state.rs`, `recovery.rs`, `protocol.rs`, `lifecycle.rs`, `startup_plan.rs`, `service_spec.rs`, `start_lifecycle.rs`, `stop_lifecycle.rs`, `command_supervision.rs`, `identity.rs`, `process_registry.rs`, `readiness.rs`, `mariadb_identity.rs`, `mariadb_config.rs`, `preflight.rs`, and `runtime_preflight.rs`. No source was changed by that inspection.

### 2.3 Application and packaging source (read-only)

- `backend/composer.json`, `backend/composer.lock` — PHP/Laravel requirements and locked versions.
- `backend/config/database.php`, `backend/app/Providers/RuntimeDatabaseConfigServiceProvider.php`, `backend/app/Services/RuntimeConfigClient.php` — named-pipe DB config, fail-closed behavior, port policy.
- `backend/app/Providers/RuntimeAppKeyServiceProvider.php`, `backend/app/Services/PipeRuntimeAppKeyClient.php`, `backend/app/Services/AppKeyFormat.php` — AppKey pipe contract.
- `worker/requirements.txt`, `worker/main.py`, `worker/launcher.py`, `worker/protected_token.py`, `worker/docs/health-ready-token.md` — worker pins, loopback contract, DPAPI token contract.
- `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/capabilities/default.json` — Tauri bundle state, invoke commands, stale capability metadata.
- `frontend/package.json`, `frontend/vite.config.ts` — SPA build and output path.
- `installer/ApplyMate.iss` — identified only as the superseded, malformed Inno draft; not used, repaired, or followed.
- `project-management/documentation/system-requirements-and-diagnostics.md` and related docs — recorded PHP/Python/WebView2 expectations.

### 2.4 Official sources queried

MariaDB downloads/licensing/release notes, PHP supported versions/license/manual Windows install, Laravel 12 deployment/license, Python Windows downloads/license docs, Playwright releases/browser docs/LICENSE, NSIS download/license appendix, Tauri distribution docs, WebView2 runtime/EULA search results. Exact URLs, verified facts, and limitations are recorded in architecture report §7.

Not fully verified and still pending: WebView2 redistribution/bootstrap terms and minimum build; full PHP extension proof from the final candidate binary; complete transitive license-notice texts; signature verification for acquired vendor artifacts.

---

## 3. Key findings

1. **No approved payload exists.** The isolated live acceptance preflight ended with `exit=6`, `stage=runtime_config`, `code=runtime_payload_missing`; only zero-byte synthetic stubs were observed.
2. **Authoritative layout is source-defined but incomplete.** `install_layout.rs` requires 8 directories and 3 executables; it does not require the shell/helper, Chromium, `config\`, `legal\`, PHP extensions, Python site-packages, MariaDB initializer/version metadata, or a manifest.
3. **Draft installer conflicts with approved design.** The untracked Inno draft uses `{app}\backend`, omits the helper and worker, and has malformed trailing text. NSIS is approved but unimplemented; Tauri bundling is inactive.
4. **Acquired artifacts are not a production payload.** Prior acquisition evidence lives in protected/test and POC trees; it is not a repository payload, has no approved manifest, and was not reused.
5. **Runtime version changes are coupled to source.** MariaDB version/initializer hash and worker/Python/Playwright pins are hard-coded or locked; version upgrades require coordinated source, wheel, browser-cache, and evidence updates.
6. **Fail-closed contracts exist and must be preserved.** Install/user-data separation, reparse rejection, authenticated pipes, loopback-only ports, no `.env`, no `local_fallback`, and no config cache remain required.
7. **Manifest is the missing integrity control.** A schema `1.0` manifest is now specified, but no generator, validator, or payload consumes it yet.
8. **Lifecycle is IPC-only.** `main.rs` dispatches only `serve`, `provision`, and `first-run`; no CLI `start`/`stop`/`retry`/`adopt` exists, and payload preparation does not propose adding one.
9. **Two manifests must stay distinct.** The proposed root `payload-manifest.json` is separate from the existing SPA `backend/public/build/manifest.json` that `laravel_probe.rs` already validates. SPA entry requirements are recorded in the manifest specification and build plan.
10. **Identity and port contracts are narrower than generic ranges.** First-run fixes MariaDB at `3313` with identity `10.11.20-MariaDB`, while allocator ranges are broader; no payload step may relax this.

---

## 4. Mismatch register (summary)

Full detail is in architecture report §4. No mismatch was corrected in this phase.

| ID | Mismatch | Proposed future correction |
|---|---|---|
| M1 | Shell/helper not payload-required | Add packaged-mode file requirements |
| M2 | Chromium absent | Add pinned r1134 requirement |
| M3 | `ext\`, `site-packages\`, `config\`, `legal\` absent | Add packaged-mode directory requirements |
| M4 | MariaDB initializer/version metadata absent | Add manifest file entries |
| M5 | Backend/worker checked as directories only | Add full file inventory + hashes |
| M6 | Internal override allowance includes install parent | Narrow in packaged mode; keep fixture seam |
| M7 | `--mariadb-runtime` internal seam exists | Keep internal only; never on first-run argv |
| M8 | Tauri bundle inactive, icon empty | Owner-approved NSIS/Tauri change later |
| M9 | Only malformed Inno draft exists | Do not use; implement NSIS later |
| M10 | No manifest | Add/consume `payload-manifest.json` |
| M11 | Protected/POC artifacts only | Build new approved run-specific payload |
| M12 | WebView2 O-B2/O-B3 open | Decide before Stage H |
| M13 | Legal notices not assembled | Assemble and review before release |

---

## 5. Decisions resolved vs pending

### Resolved in this preparation phase

- One authoritative install layout is documented (architecture report §2).
- Manifest schema `1.0` field contract and fail-closed rules are documented.
- Build workflow, exclusion gate, approval gates, and stages A–H are documented.
- NSIS-only relationship is restated; Inno draft is explicitly excluded.
- Runtime Manager integration is scoped as a future seam; no lifecycle/security weakening is proposed.

### Still pending owner decision

- G0: exact versions/hashes (MariaDB 10.11.20, PHP 8.4.28, Python 3.12.10, Playwright 1.47.0/r1134, locked packages) and any upgrade away from them.
- G1: WebView2 O-B2 (offline/online bootstrap) and O-B3 (minimum build).
- G2: license notices and O-L1 legal-review authority/evidence.
- G3: signing/certificate O-J1 and updater NEW-1.
- G4/G5: build workspace/run ID and published payload acceptance.
- PHP `gd` ambiguity (suggestion only; docs say not required; POC ini enables it).
- POC PHP ini drift, including stale `extension_dir` pointing into a POC2 path.
- Manifest filename/location and precise packaged-mode enforcement point.
- Whether the untracked Inno draft is replaced or removed in the later NSIS task (removal requires explicit approval).

---

## 6. Validation performed in this phase

| Activity | Result |
|---|---|
| Read-only inspection of reports/source | Completed across three independent inspection passes; no protected resources accessed |
| Official vendor page fetches | Completed where available; limitations recorded |
| Source code changes | None |
| Build / download / install | None |
| Runtime processes started | None |
| Test suites rerun | None in this phase |
| Payload staged / manifest generated | None |
| Installer compiled / installed | None |

Prior validation counts are carried forward only as historical evidence and are **not** re-claimed as current results: Runtime Manager `822 passed, 0 failed`; focused generic first-run `17 passed`; Tauri `1 passed`; backend PHPUnit `OK (287 tests, 1669 assertions)`; root PHPUnit `OK (60 tests, 249 assertions)`; focused Laravel `OK (16 tests, 43 assertions)`; `vue-tsc` clean; `npm run build` exit `0`.

---

## 7. Safety confirmation

Confirmed for this phase:

- No `C:\ApplyMate-Integration-Test\R16-Isolated`, R11, or R8 access.
- No port `3306`, XAMPP database, XAMPP binary substitution, or Apache/PHP config change.
- No `.env`, token, password, certificate, key, DPAPI record, or secret read or written.
- No production install root or real `%APPDATA%\ApplyMate` state access.
- No downloads, installs, builds, runtime processes, migrations, seeders, or services.
- No cleanup, deletion, move, rename, overwrite, staging, commit, or push.
- No protected acceptance artifact modified; existing artifacts preserved.
- No Apache `applymate.local` retest; it remains `PARTIAL` with `runtime_database_config_unavailable`.
- `git status --short` was read only. It showed many pre-existing modified/untracked entries; the only files created in this phase are the four reports listed in §1. No pre-existing entry was changed by this phase.

---

## 8. Blockers to Stage A

1. No approved payload produced from official artifacts and canonical source.
2. No generated manifest with verified per-file and aggregate SHA-256.
3. No owner approval of versions/hashes, PHP extension proof, license notices, WebView2 policy, or signing.
4. No manifest-aware Runtime Manager packaged-mode validation code.
5. No NSIS artifact or compiler workflow; Tauri bundling remains inactive.

---

## 9. Recommended next implementation task

After owner approval of G0–G4, implement a **manifest generation and validation module** in the Runtime Manager, plus tests:

- parse/validate schema `1.0` with fail-closed codes from the manifest specification;
- generate a manifest from a supplied staging root (canonical relative paths, sizes, SHA-256, aggregate digest, components/dependencies/licenses/exclusions);
- enforce missing file, checksum mismatch, path escape, unsupported schema/architecture/version, missing dependency, undeclared file, and forbidden-content failures;
- expose a read-only packaged-mode validation seam used by first-run preflight before any mutation or process start;
- preserve the legacy isolated fixture seam for offline tests;
- keep the new payload manifest distinct from the existing SPA build manifest;
- make no lifecycle, pipe, DPAPI, port, installer, or secret-handling changes, and add no CLI lifecycle commands.

That implementation, once tested, enables **Stage A — Static Payload Validation**. Stages B–H remain gated and unexecuted.

---

## 10. Conclusion

Preparation is complete at the documentation level. The payload itself is not built, approved, or tested; live MariaDB, Laravel, worker, queue/scheduler, shutdown, and clean-installer acceptance remain blocked. No production, release, or installer acceptance is claimed.
