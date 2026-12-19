# ApplyMate Priority 4.1.1 — Blocker Reconciliation Matrix

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged from baseline)
**Mode:** Evidence reconciliation and remediation planning only. No implementation.
**Evidence baseline:** Priority 4 reports 1–6 and Priority 4.1 reports 7–12, plus the owner-supplied Git-provenance addendum (corrupted background-shell output excluded as evidence).

---

## 1. Label legend

`VERIFIED FROM PRIOR AUDIT` · `NEWLY VERIFIED` · `INFERRED` · `ESTIMATED` · `NOT VERIFIED` · `OWNER DECISION REQUIRED` · `BLOCKED`

---

## 2. Reconciled blocker matrix

| ID | Blocker (source) | Root cause | Remaining uncertainty | Severity | Remediation | Depends on | Acceptance criteria | Owner approval |
|---|---|---|---|---|---|---|---|---|
| B-01 | Required source untracked (G-01, Gate 2) | `installer/`, `runtime-manager/`, `src-tauri/`, worker helpers and 211 source/51 test/18 packaging files never committed; 370 tracked files only | None — classification reconciles 764 non-POC untracked files | CRITICAL | Approve minimal Git source set (excl. 5 generated, 303 historical, 176 optional, 39,072 POC); commit in groups | D-01, D-02 | `git ls-files` contains every path in baseline §6; clean checkout contains all required source | YES — Git versioning |
| B-02 | Rust lockfiles untracked (Gate 7) | `src-tauri/Cargo.lock`, `runtime-manager/Cargo.lock` exist on disk but never tracked | Lock-to-manifest consistency not rechecked (no Cargo command run) | CRITICAL | Track both lockfiles; verify `cargo metadata --locked` in future authorized phase | B-01 | Both locks tracked; future build resolves with `--locked` without changes | YES |
| B-03 | Frontend lockfile dirty (Gate 7) | `frontend/package-lock.json` modified adds `@tauri-apps/api` 2.12.5; HEAD version lacks it | Whether clean HEAD lock can build the Tauri SPA — baseline says no | HIGH | Approve modified lock into Git; pin Node/npm version | B-01 | Lock tracked and clean; `npm ci` reproducible in authorized build | YES |
| B-04 | Production runtime payloads absent (G-04, Gate 3) | `runtime/php`, `runtime/mariadb`, `runtime/python`, `runtime/chromium`, `payload-manifest.json` absent; only POC/dev copies present | Exact acquisition source for Chromium; WebView2 mode | CRITICAL | Owner approves exact versions and official sources; acquire in separate phase | D-03…D-08 | All four directories present with pinned versions and hashes | YES |
| B-05 | Chromium vendor digest absent (Gate 4/6) | Local archive hash `df4985…` recorded but no vendor-published checksum; `source_evidence` gate FAIL | How to obtain an authoritative vendor digest | CRITICAL | Require official vendor checksum (or signed release manifest) before payload approval | D-06 | Vendor digest recorded and matches acquired archive | YES |
| B-06 | WebView2 decision open (G-14, Gate 3/6) | O-B2 (online/offline) and O-B3 (minimum build) unresolved; `dependencies` gate FAIL | Target Windows baseline not approved (dev is Win10 26H2) | CRITICAL | Choose offlineInstaller (~127 MB) vs fixedVersion (~180 MB) vs bootstrapper | D-07 | Selected mode encoded in installer config; validated on target Windows | YES |
| B-07 | Wildcard packaging (G-03, Gate 5) | `File /r *.*` in both NSIS scripts; `.iss` recursive sources; no executable exclusion rules | None — packaging audit enumerated all exclusion gaps | CRITICAL | Explicit allowlist + manifest gate; reject unexpected files | D-10 | Staging contains only allowlisted files; secret/user-data scan clean | YES |
| B-08 | Corrupted `ApplyMate.iss` (G-05) | Lines 56–62 contain foreign assistant analysis text | **NEWLY VERIFIED:** repo-wide search found only self-references in the `.iss` itself — no active build references it | HIGH | Retain as historical evidence; do not repair; future installer must not use Inno path | D-09 | No build script references `.iss`; file untouched | NO (retain as-is) |
| B-09 | Stale/unsigned binaries (G-11, G-15, Gate 4) | Setup EXEs dated 2026-11-27; helper binary 2026-12-02 predates source edits 12-03/04; no code signing | Whether any signed certificate exists — none in repo | HIGH | Rebuild from current source; sign with owner certificate | D-11, B-01…B-04 | Hashes match fresh build; signature valid | YES |
| B-10 | Python/dev version drift (G-16, Gate 6) | `worker/.venv` 3.14.7 + Playwright 1.65.2 vs pins 3.12/1.47.0; no transitive lock | No Python lock/hash manifest in source | HIGH | Stage pinned 3.12.10 + six exact pins + r1134; add transitive pin manifest | D-05, D-08 | `all_pins_present()` passes on staged payload | YES |
| B-11 | Dual source roots (G-20, NEW-3) | Root vs `backend/` Composer (78 vs 86 prod) and npm (vue-router 4.6.4 vs 4.6.5) diverge | Which root is canonical for dependencies — authoritative tree is `backend/`/`frontend/` | MEDIUM | Adopt `backend/` + `frontend/` as canonical; reconcile root or mark legacy | D-02 | Single canonical lock set documented | YES |
| B-12 | Port allocation stub (G-08) | `SystemPortInspector::listeners()` returns empty; real inspector in `port.rs` unused | Whether MariaDB 3313 is free on target PC | HIGH | Use real listener inspection in production allocation | Code-owner change (future phase) | Collision test on isolated Windows passes | NO (implementation phase) |
| B-13 | No repair CLI / no auto-start (G-09/G-10) | Library-only `recovery.rs`/`adoption.rs`; no service/schtasks/Run key by design | Owner policy on auto-start and repair scope | MEDIUM | Decide keep explicit-start model; define repair boundaries | D-12 | Policy documented; installer does not claim auto-start | YES |
| B-14 | Backup binary wiring (G-17) | No `dump_path`/`mysql_path` config; relies on PATH; PDO fallback | Whether packaged `mysqldump.exe` will be staged | MEDIUM | Inject packaged paths during payload prep | B-04 | Logical backup succeeds from packaged runtime | NO (config change in 4.2) |
| B-15 | License/redistribution notices (Gate 4) | License texts present but no assembled `legal/` notices; O-L1 open | Legal review outcome | HIGH | Legal review and notice assembly before redistribution | D-09 | Notice bundle included in payload | YES |
| B-16 | Disk discrepancy (Workstream F) | Baseline 12.55 → 10.68 GB, then **NEWLY VERIFIED** 13.65 GB; only 46.5 MB `laravel.log` and 1.16 MB `stop-test.log` recent; directory sizes unchanged | Cause of transient drop | LOW | No remediation; adopt disk budget with reserve | — | `CAUSE NOT VERIFIED` recorded; budget ≥8 GB headroom | NO |
| B-17 | Addendum classification discrepancy | Earlier 210 vs final 211 required source; one file `runtime-manager/.gitignore` reclassified | None — totals reconcile 764 | LOW | No action; use final classification | — | 211+51+18+5+303+176 = 764 | NO |

---

## 3. Newly verified facts (this phase only)

1. **`.iss` has no active build references** — repo-wide search of `.nsi`, `.ps1`, `.mjs`, `.json`, `.toml`, `.php`, `.rs`, `.js`, `.ts` found only two matches, both inside `installer/ApplyMate.iss` itself (line 2 comment and line 58 corrupted text). Conclusion: retain as historical evidence; no build remediation needed beyond excluding it.
2. **Disk fluctuation** — free space returned to 13.65 GB; no large project file growth (only 46.53 MB log and 1.16 MB test log recently modified; directory totals unchanged). `CAUSE NOT VERIFIED`; no project-side cleanup needed.

---

## 4. Investigations intentionally not repeated

Full Git inventory, source-tree mapping, runtime directory discovery, installer technology comparison, wildcard discovery, dependency inventory, hash recalculation, clean checkout creation, builds, database/port access. All reused from Priority 4/4.1 reports under unchanged HEAD.

---

## 5. Recommended action

Resolve B-01…B-11 through the owner decision package (`ApplyMate-Priority-4.1.1-Final-Owner-Decision-Package.md`), then execute the dependency-ordered plan in `ApplyMate-Priority-4.1.1-Execution-Dependency-and-Priority-4.2-Entry-Plan.md`.

**Status:** `BLOCKED — owner decisions required; no technical blocker was silently resolved.`
