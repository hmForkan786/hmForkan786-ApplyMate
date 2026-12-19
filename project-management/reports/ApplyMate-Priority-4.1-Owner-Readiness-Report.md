# ApplyMate Priority 4.1 — Owner Readiness Report

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Repository state:** branch `main`; 249 dirty entries (88 modified tracked, 161 untracked collapsed; 764 individual non-POC untracked files; 39,072 POC files); 0 staged; ~12.55 GB free; no LFS/submodules.
**Mode:** Read-only audit. No implementation, build, download, install, Git change, database/port or protected-runtime access.
**Final verdict:** `NOT READY`

---

## 1. Reports produced

1. `ApplyMate-Priority-4.1-Source-Tree-and-Git-Provenance-Audit.md`
2. `ApplyMate-Priority-4.1-Runtime-Payload-Inventory.md`
3. `ApplyMate-Priority-4.1-External-Binary-Provenance-and-Integrity.md`
4. `ApplyMate-Priority-4.1-Packaging-Safety-and-Exclusion-Audit.md`
5. `ApplyMate-Priority-4.1-Version-and-Reproducibility-Matrix.md`
6. `ApplyMate-Priority-4.1-Owner-Readiness-Report.md` (this file)

## 2. Files inspected (cross-report summary)

`installer/*.nsi|iss|exe`; `src-tauri/{Cargo.toml,Cargo.lock,tauri.conf.json,src/*.rs,capabilities/default.json,icons/icon.ico}`; `runtime-manager/{Cargo.toml,Cargo.lock,src/*.rs,tests/*.rs}`; `worker/{main.py,launcher.py,protected_token.py,requirements.txt,.venv}`; `backend/{composer.json,composer.lock,app/**,config/**,database/migrations/**,public/build/**,storage/**}`; `frontend/{package.json,package-lock.json,vite.config.ts,src/**}`; root Laravel/npm duplicates; `scripts/*.ps1|mjs`; POC runtime binaries and licenses; 279 historical reports. No secret values were read or printed.

---

## 3. Key findings with evidence

- **Authoritative trees confirmed:** `backend/` (41 migrations, 4 providers, 31 API controllers), `frontend/` (Tauri API, build to `backend/public/build`), `src-tauri/`, `runtime-manager/`, `worker/`. Root trees stale. Evidence: `frontend/vite.config.ts:38`, `src-tauri/tauri.conf.json:7`, `runtime-manager/src/install_layout.rs:45`, file counts.
- **Clean checkout cannot reproduce installer:** `installer/`, `runtime-manager/`, `src-tauri/` have never been committed; `worker/launcher.py`/`protected_token.py` untracked; both Rust lockfiles untracked; `frontend/package-lock.json` modified. Evidence: `git status --porcelain`, `git ls-files`, `git log` path history.
- **Untracked required files:** 211 REQUIRED_SOURCE, 51 REQUIRED_TEST, 18 REQUIRED_PACKAGING (plus 5 generated untracked and 39,072 POC files).
- **Runtime payload missing:** `runtime/php`, `runtime/mariadb`, `runtime/python`, `runtime/chromium` and `payload-manifest.json` all absent. Source pins PHP 8.4.x, MariaDB 10.11.20, Python 3.12.10, Chromium r1134; WebView2 decisions open.
- **Binary provenance partial:** hashes of shell `D9070304…`, helper `40E86698…`, MariaDB initializer `736EF1E3…`, both setup EXEs match repo records; PHP/Python/Playwright/MariaDB 10.4.32 binaries have no recorded hash; Chromium has no vendor digest; no code signing.
- **Packaging unsafe:** `ApplyMate.nsi:52` and `UserTest.nsi:39` use `File /r *.*`; `.iss:35-38` recursive whole-tree sources; `.iss:56-62` corrupted; only source maps have an executable exclusion rule (SPA only).
- **Version drift:** dev Python 3.14.7 / Playwright 1.65.2 vs pins 3.12 / 1.47.0; dual Composer/npm roots with divergent versions; Node unpinned.

---

## 4. Readiness gates

| Gate | Requirement | Verdict | Evidence |
|---|---|---|---|
| 1 — Authoritative source | Every component has identified authoritative tree | `PASS` | Tree counts, vite/tauri/install_layout paths |
| 2 — Git provenance | Required sources in approved control plan | `FAIL` | 280 required untracked files; no commit history for installer/shell/helper |
| 3 — Runtime payload inventory | All runtimes verified or approved acquisition plan | `FAIL` | four root runtime dirs missing; WebView2 open |
| 4 — Binary provenance | Source/hash/signature/license evidence sufficient | `FAIL` | several hashes absent; unsigned artifacts; Chromium vendor digest absent; legal review open |
| 5 — Packaging safety | Explicit allowlist + exclusions | `FAIL` | wildcard packaging; no exclusion rules |
| 6 — Version compatibility | Required versions documented | `PARTIAL` | source constants and reports document most versions; Chromium evidence and WebView2 min open |
| 7 — Reproducibility | Clean-checkout rebuild possible | `FAIL` | untracked sources/locks; external generator; dirty lock |
| 8 — Disk/build feasibility | Sufficient space for future staging | `PASS` | ~12.55 GB free (research only; no build performed) |

**Overall:** 2 PASS, 1 PARTIAL, 5 FAIL.

---

## 5. Source and payload risk register (condensed)

| ID | Component | Finding | Risk |
|---|---|---|---|
| R-01 | Git | installer/shell/helper/worker helpers untracked | CRITICAL |
| R-02 | Payload | four runtime directories absent | CRITICAL |
| R-03 | Packaging | wildcard `File /r *.*` can ship secrets/user data | CRITICAL |
| R-04 | Provenance | Chromium no vendor digest, WebView2 absent | HIGH |
| R-05 | Provenance | PHP/Python/Playwright hashes unrecorded; unsigned installers | HIGH |
| R-06 | Installer | `.iss` corrupted tail | HIGH |
| R-07 | Reproducibility | both Cargo locks untracked; frontend lock dirty | HIGH |
| R-08 | Versions | Python/dev drift; dual-root divergence | HIGH |
| R-09 | Licensing | notices not assembled; O-L1 open | MEDIUM |
| R-10 | Runtime | stale installers/shell/helper vs current source | HIGH |

Full register fields (evidence, required action, owner approval) are in the supporting reports.

---

## 6. Owner decision register

| # | Decision | Options | Recommended | Security / storage / licensing | Blocks 4.2? |
|---|---|---|---|---|---|
| 1 | Include untracked source in Git | approve versioning / keep working-tree-only | Approve versioning (no secrets/binaries) | Improves traceability; no secret data | YES |
| 2 | Authoritative backend/frontend mapping | `backend/`+`frontend/` / root trees | `backend/`+`frontend/` | Avoids missing AI/RBAC features | YES |
| 3 | PHP distribution | official PHP 8.4.28 TS x64 portable / other | official 8.4.28 | Unsigned; PHP License 3.01 notice | YES |
| 4 | MariaDB distribution | official 10.11.20 winx64 / other | official 10.11.20 | Valid signature on official archive; GPLv2 + THIRDPARTY | YES |
| 5 | Python distribution | 3.12.10 embeddable / other | 3.12.10 embeddable | PSF license; pinned wheels | YES |
| 6 | Playwright/Chromium | bundle r1134 with vendor digest / separate install | bundle r1134 | **No vendor digest** — must obtain before approval | YES |
| 7 | WebView2 offline mode | downloadBootstrapper / offlineInstaller / fixedVersion | offlineInstaller (≈127 MB) | Offline reliability; ~127 MB extra | YES |
| 8 | External binary sources | official vendor only / mirrors | official vendor only | Hash + signature verification | YES |
| 9 | Redistribution licenses | assemble notices now / defer | Assemble notices before release | GPLv2/PSF/Apache/PHP notice obligations | YES |
| 10 | Payload acquisition process | in-repo reproducible build script / external manual | in-repo script with manifest | Prevents stale payloads | YES |
| 11 | Packaging allowlist | explicit allowlist / wildcard copy | explicit allowlist | Prevents secret leakage | YES |
| 12 | Reproducible installer builds | approve build pipeline + signing / defer | approve after gates 1–11 | Code signing (O-J1), updater (NEW-1) | YES |

No decision was made on the owner's behalf.

---

## 7. Unverified items

No installer build/compile, no binary execution, no DPAPI decryption, no WebView2 test, no Windows target test, no external acquisition directory access, no protected runtime/database/port access, no Git operation beyond read-only inspection.

## 8. Final consolidated status

1. **Six report paths:** listed in §1.
2. **Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
3. **Working tree:** 249 dirty (88 modified tracked, 161 untracked collapsed), 0 staged — unchanged by this audit.
4. **Authoritative source verdict:** `backend/` + `frontend/` + `src-tauri/` + `runtime-manager/` + `worker/`.
5. **Required untracked source count:** 211 REQUIRED_SOURCE + 51 REQUIRED_TEST + 18 REQUIRED_PACKAGING.
6. **Runtime payload availability:** none of the four production runtime directories present.
7. **External binary provenance:** partial — some hashes match records; several unverified; unsigned first-party artifacts; Chromium vendor digest absent.
8. **Packaging exclusion status:** FAIL — wildcard inclusion, no executable exclusion rules.
9. **Version compatibility:** PARTIAL — mostly documented, WebView2/Chromium gaps open.
10. **Reproducibility:** FAIL — clean checkout cannot rebuild installer inputs.
11. **Gate verdicts:** Gate1 PASS, Gate2 FAIL, Gate3 FAIL, Gate4 FAIL, Gate5 FAIL, Gate6 PARTIAL, Gate7 FAIL, Gate8 PASS.
12. **Critical/high risks:** R-01 through R-10 above.
13. **Owner decisions required:** all 12 in §6.
14. **Final Priority 4.1 verdict:** `NOT READY`.
15. **Exact prerequisites for 4.2:** owner approvals 1–12; versioning of required source and lockfiles; acquisition of approved PHP 8.4.28/MariaDB 10.11.20/Python 3.12.10/Chromium r1134 payloads with vendor digests and licenses; WebView2 mode decision; repair/quarantine of installer scripts; explicit allowlist and hash manifest pipeline; code-signing certificate; then a fresh build and payload verification.

## 9. Final stop statement

This was an audit only. No installer was written or built; no source, script, configuration, database, port, protected runtime, Git index or history was changed. All historical evidence remains intact.

**Final verdict:** `NOT READY` for Priority 4.2.
