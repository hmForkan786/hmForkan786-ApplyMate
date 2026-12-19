# ApplyMate Priority 4.1.1 — Final Owner Decision Package

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged; 249 dirty entries, 0 staged)
**Mode:** Planning and approval package only. No implementation, build, download, installation, cleanup or Git modification.
**Final verdict:** `NOT READY — BLOCKERS REMAIN`

---

## 1. Executive verdict

Priority 4.1.1 converted the Priority 4.1 audit into an executable remediation plan. All 17 baseline blockers now have root cause, remediation, dependency, acceptance criteria and approval requirement (`ApplyMate-Priority-4.1.1-Blocker-Reconciliation-Matrix.md`). Two targeted new investigations closed the last factual gaps. However, **no owner decision has been made and no prerequisite has been executed**, so Priority 4.2 entry criteria (23 conditions) are 0/23 PASS.

---

## 2. What is already verified (reused, not repeated)

- Authoritative source trees: `backend/`, `frontend/`, `src-tauri/`, `runtime-manager/`, `worker/` — G1 PASS.
- Git: 370 tracked files; 249 collapsed status entries = 88 modified tracked + 161 untracked; 764 individual non-POC untracked files classified 211 source/51 test/18 packaging/5 generated/303 historical/176 optional; 39,072 POC files separately excluded; no LFS/submodules/history for installer paths. Addendum reconciled 211 via `runtime-manager/.gitignore`.
- Runtime payload directories and `payload-manifest.json` absent; exact required versions documented in source.
- Binary provenance partially verified; several hashes match records; Chromium vendor digest absent; WebView2 open; first-party artifacts unsigned.
- Packaging: wildcard inclusion, no exclusion rules, corrupted `.iss`; P4.1 gates G1 PASS, G6 PARTIAL, G8 PASS, G2/G3/G4/G5/G7 FAIL.

## 3. Newly verified in this phase (only two targeted investigations)

1. **`ApplyMate.iss` is not referenced by any active build.** Repo-wide search of installer/script/config/source extensions found only two matches, both inside the `.iss` itself (line 2 comment, line 58 corrupted text). Treatment: retain as historical evidence; do not repair or use — **no owner decision required**.
2. **Disk figure is transient.** Free space measured 13.65 GB at this phase (baseline 12.55 GB; P4.1 final 10.68 GB). Only recently modified large project files: `storage/logs/laravel.log` 46.53 MB and `runtime-manager/stop-test.log` 1.16 MB; directory totals unchanged. `CAUSE NOT VERIFIED`; no project cleanup needed.

Investigations intentionally not repeated: full Git inventory, source-tree mapping, runtime discovery, technology comparison, wildcard discovery, dependency inventory, hash recalculation, builds, clean checkout, database/port access.

---

## 4. Exact decisions required

| ID | Question | Options | Recommended | Technical evidence | Security / storage / licensing | Blocks 4.2 / release |
|---|---|---|---|---|---|---|
| D-01 | Approve versioning of 280 required untracked files (211 source, 51 tests, 18 packaging) and both Rust lockfiles + modified frontend lock? | approve / defer | **Approve**, exclude 5 generated, 303 historical, 176 optional, 39,072 POC | Git baseline + classification | Improves traceability; no secrets; minimal storage | YES / YES |
| D-02 | Confirm authoritative source mapping and dual-root handling? | `backend/`+`frontend/` canonical / root trees | **Confirm** canonical; root legacy | migration/provider/controller counts; vite/tauri paths | Avoids missing AI/RBAC features | YES / YES |
| D-03 | PHP distribution? | official 8.4.28 portable / other | **Official 8.4.28 x64 TS VS17** | `composer.json ^8.2`, locked deps ≥8.4.1, `php_config.rs` 16 extensions | Unsigned binary; PHP License 3.01 notice; ~100–200 MB | YES / YES |
| D-04 | MariaDB distribution? | official 10.11.20 winx64 / other | **Official 10.11.20** | `mariadb_bootstrap.rs` exact version, initializer SHA pinned | GPLv2 + THIRDPARTY; ~250–400 MB | YES / YES |
| D-05 | Python distribution and dependency lock? | 3.12.10 embeddable + pins / other | **3.12.10 embeddable + six exact pins + transitive manifest** | `python_config.rs`, `requirements.txt`, dev drift | PSF license; ~60–120 MB | YES / YES |
| D-06 | Chromium / Playwright distribution and digest? | bundle r1134 after vendor digest / separate install | **Bundle r1134; obtain vendor-published checksum first** | Playwright 1.47.0 → r1134; local hash `df4985…` only | No current vendor digest — trust gap; ~350–450 MB | YES / YES |
| D-07 | WebView2 deployment mode? | download / embedBootstrapper / offlineInstaller / fixedVersion | **offlineInstaller (~127 MB)** | Tauri official docs sizes 2026-12-05; target baseline open | Offline reliability; extra 127–180 MB | YES / YES |
| D-08 | External binary acquisition and verification policy? | official vendor only / mirrors | **Official vendor only + recorded source** | external provenance report | Hash+signature+license evidence | YES / YES |
| D-09 | License notices and redistribution approval (O-L1)? | assemble now / defer | **Assemble and approve before packaging** | license texts in POC; O-L1 open | GPLv2/PSF/Apache/PHP obligations | YES / YES |
| D-10 | Explicit packaging allowlist and fail-closed validation? | allowlist / wildcard | **Allowlist + hash manifest** | packaging audit §6 | Prevents secret/user-data leakage | YES / YES |
| D-11 | Code signing approach and key custody? | sign installer+EXEs / unsigned | **Sign with owner certificate** | unsigned artifacts; no cert in repo | SmartScreen/Defender trust; signing key custody | YES / YES |
| D-12 | Auto-start and repair policy? | explicit start / supervised auto-start; repair scope | **Keep explicit start; define bounded repair** | no service/schtasks by design | Avoids elevated services and unsafe adoption | NO / YES |

**Can be approved now:** D-01, D-02, D-08, D-10, D-11, D-12 (design/policy decisions with evidence in hand).
**Should wait for more evidence:** D-06 (vendor digest), D-07 (target Windows baseline), D-09 (legal review), D-03/D-04/D-05 (exact vendor artifacts once acquisition is authorized).

## 5. Recommended remediation sequence

D-01/D-02 → version source and locks → D-03…D-07 → acquire payloads (separate authorization) → D-08/D-09 verification → D-10 allowlist + manifest → reproducible pipeline → clean-checkout test → D-11 signing → D-12 policy → Priority 4.2 entry. D-12 and operational fixes (port stub, backup paths) can run in parallel. Full graph in `ApplyMate-Priority-4.1.1-Execution-Dependency-and-Priority-4.2-Entry-Plan.md`.

## 6. Estimated disk requirements (confidence: MEDIUM)

| Item | Basis | Estimate |
|---|---|---|
| Current free space | NEWLY VERIFIED | 13.65 GB (fluctuated 10.68–13.65 GB; cause NOT VERIFIED) |
| Source + build staging | reports (~900 MB staging trees) + estimates | 1–2 GB |
| Runtime payloads (PHP, MariaDB, Python, Chromium, WebView2) | measured POC cache + official WebView2 sizes | 0.9–1.3 GB |
| NSIS staging + final EXE | historical 196.6 MiB EXE, compression estimate | 1–2 GB |
| Temporary working space + safety reserve | planning | ≥4 GB |
| **Required headroom** | planning | **≥8 GB** |

Measured artifacts: Chromium-1134 cache 344.5 MiB; WebView2 offline +127 MB (official); historical setup EXE 206,111,016 B; POC runtime tree 3,398.2 MiB (excluded from payload). No downloads or builds were performed to refine estimates.

## 7. Risks and trade-offs

- Per-user vs per-machine install: per-user avoids elevation but limits machine-wide deployment (earlier open decision).
- Bundle Chromium vs separate install: bundling ensures offline/revision match but adds ~350–450 MB and requires vendor digest.
- WebView2 offline vs fixed: offline smaller (~127 MB) but relies on system security updates; fixed (~180 MB) pins security updates to ApplyMate.
- Versioning 280 files increases repo size moderately but removes the clean-checkout blocker; excluding POC files avoids 39,072 artifacts and long-path issues.
- Signing improves trust but requires certificate custody and ongoing renewal.

## 8. Priority 4.2 entry criteria

23 measurable conditions defined in `ApplyMate-Priority-4.1.1-Execution-Dependency-and-Priority-4.2-Entry-Plan.md` §3. Current: 0/23 PASS; all blocked by D-01…D-12 or unexecuted prerequisite work. No exception has been approved.

## 9. Items explicitly excluded from this approval request

- All installer implementation, script repair/replacement, allowlist implementation, manifest generation.
- All payload acquisition, downloads, package installs, builds, clean checkout creation.
- All Git staging, committing, pushing, branch changes, stashing, resets or cleanups.
- All database, port 3306/8000, protected runtime, XAMPP, registry, environment or process changes.
- No deletion or modification of POC files, historical reports, installer artifacts or untracked files.

## 10. Final readiness verdict

`NOT READY — BLOCKERS REMAIN`

The plan is complete and actionable; readiness requires the owner decisions in §4 and execution of the gated sequence in §5. Do not begin Priority 4.2 on the basis of this package alone.

---

## 11. Final completion confirmation

- Five new reports created; no original Priority 4/4.1 report overwritten.
- Addendum incorporated; 764-file classification reconciles; 39,072 POC files remain excluded.
- No implementation, build, download, installation, cleanup, database/port access, protected-runtime change or Git modification occurred. Final Git state: HEAD unchanged, 249 dirty entries, 0 staged.
