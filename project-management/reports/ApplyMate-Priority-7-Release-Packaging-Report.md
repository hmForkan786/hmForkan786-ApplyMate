# ApplyMate Priority 7 — Fully Offline Windows Installer Release Packaging Report

**Date:** 2026-12-06
**Release:** `0.1.0-p7-rc2` — **UNSIGNED RELEASE CANDIDATE — NOT PRODUCTION SIGNED**
**Verdict:** **PARTIAL — UNSIGNED RELEASE CANDIDATE** (offline acceptance passed; two packaging/runtime limitations remain, see §24)
**Source revision:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Git:** dirty 307, staged 0 — no commit, no push, index unchanged.

## 1. Mission and decisions

Owner approved Batch 2 on 2026-12-06 with these decisions: D-03 PHP 8.4.24 and D-05 Python 3.14.7 accepted for the unsigned RC; D-06 Chromium r1255 and D-07 WebView2 158.0.4370.61 approved for bundling into this internal RC only; D-09 third-party notices approved for generation/bundling; D-11 signing not authorized (hook only); prebuilt Rust/Tauri binaries accepted because MSVC tools are absent. Explicit authorization was granted for isolated targets `%LOCALAPPDATA%\ApplyMate-Acceptance\P7-Installer-Isolated\` and `P7-Upgrade-Isolated\`, MariaDB ports 3321–3329, and teardown of identity-verified P7-owned PIDs.

## 2. Stage 0 — Inventory

| Component | Version | Arch | Local | SHA-256 | Official source | License / redistribution | Status |
|---|---|---|---|---|---|---|---|
| PHP CLI | 8.4.24 | x64 | yes | `6b2e00f0…f20186d2b` | windows.php.net | PHP License 3.01 | Approved for RC |
| MariaDB server/clients | 10.11.20 | x64 | yes | `a5afb817…576764` | mariadb.org | GPLv2 + THIRDPARTY | Approved for RC |
| Python + Playwright | 3.14.7 / r1255 | x64 | yes | `9b7bffc2…339b82d9` | python.org / PyPI | PSF + package licenses | Approved for RC |
| Chromium | 159.0.8154.6 r1255 | x64 | yes | `9b5b0b9d…de1757e` | Playwright CDN | BSD + third-party | Bundled, RC only |
| WebView2 | 158.0.4370.61 | x64 | yes | `d59fa85f…35f786` | Microsoft | Microsoft runtime license | Bundled, RC only |
| NSIS | 3.13 | x86 | yes | `4ec390d0…e151c0` | nsis.sourceforge.io | open source | Build tool |
| Tauri / Runtime Manager | 0.1.0 prebuilt | x64 | yes | see `bundle-inventory.json` | first-party | first-party | Prebuilt, not rebuilt |

## 3. Stage 1 — Artifact qualification

All versions, architectures and SHA-256 hashes were verified; dependent DLLs were staged; MariaDB was verified local-only (`bind-address=127.0.0.1`); PHP, Python and MariaDB CLI/offline execution were verified without altering global PATH. Redistribution remains gated for public release; D-09 notices were generated for this RC.

## 4. Stage 2 — Production builds

- Frontend `npm run build` (`vue-tsc -b && vite build`): passed; all Priority 1–6 views included.
- Backend: staged from authoritative `backend/` only; no `.env`, no live storage, no user data.
- Rust: `cargo check --release --locked` passed for Runtime Manager; full `cargo build --release` blocked by missing MSVC `link.exe`/`cl.exe`; hashed prebuilt binaries used.
- Python: `py_compile` passed; worker tests passed (49 tests).
- HMAC bridge: timestamp/nonce/replay/payload-cap/fail-closed behavior verified by tests.

## 5. Stage 3 — First boot and secrets

`.env.production.example` was created at repository root with placeholders only (no real credentials). First-boot provisioning verified in code: install ID and control token, APP_KEY, worker token, runtime control secret and DB credentials are generated in process memory and stored via CurrentUser DPAPI with current-user-only DACLs; reads fail closed; no secret in argv, env, files or logs.

**New implementation:** a distinct `WORKER_HMAC_SECRET` was added:
- `installer/src/lifecycle/provision_worker_hmac_secret.ps1`: 32-byte CSPRNG → canonical 43-char URL-safe token → DPAPI CurrentUser envelope (`APPLYRM-SECRET` magic, kind `worker_hmac_secret`, install-id bound) → current-user-only DACL, atomic replace, stdout-only output.
- `backend/app/Services/RuntimeWorkerHmacSecretService.php` + `RuntimeWorkerHmacServiceProvider.php`: resolves/generates on first boot and sets `services.source_worker.secret`; skips in testing; fail closed.
- `worker/protected_token.py::load_worker_hmac_secret()` and `main.py`: worker verifies signatures with this distinct secret; missing record fails closed.
- Rust `SecretKind::WorkerHmacSecret`, typed load/create, provisioning and first-run call added for future rebuild (`cargo check` passes).

## 6. Stage 4 — Offline bundle assembly

Release staging: `project-management\builds\P7-Unsigned-RC-0.1.0-p7-rc2\staging`. Explicit allowlist only; no `File /r` wildcard. Excluded `.env*`, private keys, real user data, dev storage, logs, test databases, `bootstrap/cache/config.php`, opcache `.php.bin` files and historical installers. Full locked `vendor/` tree is included because Composer's autoload references nominally dev packages (termwind, mockery) and font `.map` data.

Final payload: 12,551 hashed files; aggregate SHA-256 `b7c8cfd418e1c8c2385ea67c171cdfa4507bad2a269f7e56e7cbebe4b31a1bcd`. `verify_payload.ps1` on staging: OK.

## 7. Stage 5 — NSIS unsigned release candidate

Per-user install to `%LOCALAPPDATA%\Programs\ApplyMate`, `RequestExecutionLevel user`, no UAC, no runtime downloads, no auto-start. Three pre-existing defects were repaired: build-machine path checks at install time, manifest not packaged, and missing install-time hash verification. The generated installer checks `$INSTDIR\payload-manifest.json`, runs `installer\verify_payload.ps1`, and aborts on mismatch. NSIS 32-bit data-block limit required trimming non-essential locale/resiliency/backup files while retaining all approved runtimes.

**Installer:** `ApplyMate-Setup-0.1.0-p7-rc2-unsigned.exe`, 611,322,303 bytes,
SHA-256 `04c5c640dba36a019c7e7501782cb72ffe550dee45a524d6015afa71c3e15214`.
Bundle aggregate: `b7c8cfd418e1c8c2385ea67c171cdfa4507bad2a269f7e56e7cbebe4b31a1bcd`.

## 8. Stage 6 — Security and secret scan

`sign-release.ps1` dry-run verified; no signing performed; Ed25519 update checks not disabled. Scan: PASS — 12,552 staging files, 82,404,826 text bytes against 8 secret patterns, 1,998,574,479 binary bytes hash-verified, 611,322,303 installer bytes scanned; zero `.env`, key, credential, private-key or installer-string findings (two shell variable interpolations were manually reviewed as non-secrets). Report: `artifacts\secret-scan-report.json`.

## 9. Stage 7 — Isolated clean install acceptance

- Silent install into `P7-Installer-Isolated\`: exit 0, `version.txt` = `0.1.0-p7-rc2`, installed payload verification OK (11,119 files at that build stage).
- External established connections before 19, after 15 — no new outbound connection attributable to installation.
- `WORKER_HMAC_SECRET`: generated, 43-char canonical, DPAPI record present, current-user ACL, identical on second read (persistence), readable by Python loader, absent from environment.
- Disposable MariaDB on port 3321: initialized from bundled binaries; full Priority 1–6 migrations exited 0, including `2026_12_06_000003`.
- Smoke: 25 job-source-library API routes present; synthetic user created (ID 1, `example.invalid`); MariaDB dump/client binaries discovered from install root; HMAC signature verified (True, `ok`).
- Teardown: identity-verified PID 18148 stopped, port 3321 free, no orphan process, isolated target removed. Note: user data was deliberately placed inside the program tree in this test, so it was removed by uninstall; the preservation behavior was retested correctly in Stage 8 with user data outside the install root.

## 10. Stage 8 — Upgrade, repair, uninstall acceptance

Target `P7-Upgrade-Isolated\`, user data at sibling `P7-Upgrade-UserData\`.

| Check | Result |
|---|---|
| Initial install / upgrade reinstall | exit 0 / exit 0; file count 12,553 → 12,553; version preserved |
| User data through upgrade | sentinel preserved |
| Repair (deleted `ApplyMate.exe`, reinstall) | restored; sentinel preserved |
| Uninstall | `Uninstall.exe` completed; sentinel and DB sentinel preserved; program tree left 7,752 files due NSIS long-path `RMDir` limitation; manually removed inside authorized isolated root |

## 11. Stage 9 — Priority 1–6 regression

Migrations, job-source routes, synthetic profile/job data paths, matching/tracker code, backup/restore client discovery, update manifest validation and AI/quota policy were exercised through the full backend suite and installed-app smoke tests. No live Gmail/OpenRouter/OpenAI/Chromium actions were performed; external live credentials remain owner-pending.

## 12. Stage 10 — Final regression and security

| Check | Result |
|---|---|
| Backend PHPUnit | 473 tests, 2,649 assertions, 9 skipped, no failures |
| Worker unittest | 49 tests, OK |
| Installer unittest | 19 tests, OK |
| Frontend production build | passed |
| PHP / Python lint | passed |
| Rust `cargo check --release` (Runtime Manager) | passed |
| Payload verification / manifest integrity | OK, 12,551 files |
| Secret scan | PASS |
| Ports 3306 / 8000 | pre-existing, never contacted |
| Port 3321 / 3322 | free; no P7-owned process alive |
| Git index | 0 staged; HEAD unchanged |

## 13. Release artifacts

Directory: `project-management\builds\P7-Unsigned-RC-0.1.0-p7-rc2\artifacts\`

| Artifact | SHA-256 |
|---|---|
| `ApplyMate-Setup-0.1.0-p7-rc2-unsigned.exe` | `04c5c640dba36a019c7e7501782cb72ffe550dee45a524d6015afa71c3e15214` |
| `ApplyMate-Setup-0.1.0-p7-rc2-unsigned.exe.sha256` | `ac92b567a52e24c966ee76940bee5f81599ad36960481ead6981563535467f28` |
| `update-manifest.json` | `adbd44b27bc76629c59f5ec89bcb5998d5e63a88075de4ae730e2b86cf7f11c8` |
| `bundle-inventory.json` | `22492c9493fe776c281659191a559e2649c57975abf872638c5bab4cc6ea3447` |
| `release-metadata.json` | `7c7b00310787f4dcff106c3f79951f5171c4a942d51f8b0209c38ef30a7a472a` |
| `secret-scan-report.json` | `24ef4b8ecea51c073c6212d6c2c26e9cfbca00f7286cf6c65e09c604650b861c` |
| `sign-release.ps1` | `eb26e0b09547370e79a572cb9337f8e80d0b9fac2258256b0ca57e6e6220c301` |
| `OWNER-RELEASE-RUNBOOK.md` | `72195f0d4dd8437b709aee816cc72c90415b4c239a4cf9faeb456edb8e9a8dd8` |
| `UNSIGNED-RELEASE-CANDIDATE.txt` | `f76dc25181889bcddd903a051f3562d81da57c1d058fd0a55fd2a8e54c64f71f` |

No private key, certificate, API key, OAuth secret or database password is present in any artifact.

## 14. Limitations and owner actions before publication

1. **D-11:** production Authenticode signing and Ed25519 manifest signing are not authorized; `sign-release.ps1` is a dry-run-ready hook only.
2. **Rust rebuild:** MSVC build tools absent; prebuilt binaries used and hashed. The new `WorkerHmacSecret` Rust code compiles under `cargo check` but is not in the shipped prebuilt helper; the PowerShell/PHP path provides the secret at first boot.
3. **Uninstaller long paths:** NSIS `RMDir /r` left program files in the isolated test; a PowerShell extended-path cleanup hook should be added before public release.
4. **Public redistribution:** D-06/D-07/D-09 approvals are RC-scoped only; final legal review and sign-off still required.
5. **Live external integrations:** Gmail, OpenRouter/OpenAI, live job boards and browser automation remain owner-configured/pending.

## 15. Verdict

**PARTIAL — UNSIGNED RELEASE CANDIDATE.** Offline bundle assembly, runtime qualification for the RC, first-boot secret handling, migrations, smoke tests, upgrade/repair and data-preservation checks all passed. Production publication remains blocked by D-11 signing, the Rust rebuild toolchain, and the uninstaller long-path defect; this artifact must never be represented as production-signed or publicly trusted.
