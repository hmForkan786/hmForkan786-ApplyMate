# ApplyMate Priority 4.1.2 — Final Owner Acceptance Report (D-01 & D-02)

**Research date:** 2026-12-05
**Mode:** Read-only documentation and verification. No implementation, build, download, installation, cleanup or Git modification.
**Scope:** D-01 (source versioning condition) and D-02 (canonical source mapping). D-03…D-12 were not executed.

---

## 1. Reports created (five)

1. `project-management/reports/ApplyMate-Priority-4.1.2-D01-Exact-Source-Inclusion-Manifest.md`
2. `project-management/reports/ApplyMate-Priority-4.1.2-D01-Secret-and-Sensitive-Data-Review.md`
3. `project-management/reports/ApplyMate-Priority-4.1.2-D02-Canonical-Source-Ownership-Matrix.md`
4. `project-management/reports/ApplyMate-Priority-4.1.2-D02-Dependency-and-Legacy-Reference-Map.md`
5. `project-management/reports/ApplyMate-Priority-4.1.2-Final-Owner-Acceptance-Report.md` (this file)

No proposed filename existed beforehand; no report was overwritten.

## 2. Previous evidence reused

- Priority 4 reports 1–6 and Priority 4.1 reports 7–12 (headers, verdicts and relevant sections re-read; no re-audit).
- Owner addendum: 211 + 51 + 18 + 5 + 303 + 176 = 764 non-POC untracked files; 39,072 POC files separately excluded; `runtime-manager/.gitignore` reclassification.
- P4.1.1 blocker matrix, decision register, packaging plan, execution plan and final owner package.
- Prior binary provenance, payload inventory and version/reproducibility reports (not recalculated).

## 3. Exact investigations performed in this phase

1. **Report conflict check** — all five target filenames absent; no overwrite.
2. **Baseline capture** — HEAD, dirty count, staged count, disk.
3. **Targeted canonical/legacy reference scan** of 14 active source/config/installer files for path references; produced AR/HR/AM register.
4. **Targeted high-risk secret-pattern content scan** of 11 high-risk files; all zero hits; only counts printed, no values.
5. **Lockfile state re-check** (within a bulk command whose other sections were corrupted) — legible lines consistent with baseline: backend/root Composer locks tracked; frontend/root npm locks tracked; both Cargo locks untracked; `worker/requirements.txt` tracked.
6. **Final Git status re-capture** (read-only).

### Excluded as evidence
Two bulk verification commands produced **corrupted, interleaved output** (binary bytes and unrelated Python coverage JSON) — the same failure mode documented in the P4.1 Git addendum. Their classification/count sections were discarded; only legible, baseline-consistent lockfile lines were noted as corroboration. No conclusion relies on the corrupted sections.

## 4. Investigations intentionally not repeated

Full Git inventory, source-tree discovery, runtime directory discovery, installer technology comparison, wildcard discovery, dependency inventory, binary hash recalculation, disk investigation, clean checkout, builds, package installs, database/port access.

## 5. D-01 verdict and evidence

**Verdict:** `PARTIAL — condition not fully satisfied.`

- All **280 proposed paths** are accounted for with classification and reason (`D01-Exact-Source-Inclusion-Manifest.md` §2–5).
- Exclusions are explicit: 5 generated, 303 historical, 176 optional, 39,072 POC (`§8`).
- Lockfile relationships documented (`§7`): two Cargo locks untracked; frontend lock modified; Composer roots dual; Python lacks transitive lock.
- Secret review completed for names/structure and targeted high-risk content with **0 high-signal hits** and no value exposure (`D01-Secret-and-Sensitive-Data-Review.md`).
- **Remaining gap:** full 280-file content-level secret scan `NOT VERIFIED` because bulk commands returned corrupted output. No CRITICAL/HIGH inclusion was found, so the gap is procedural, not an identified defect.
- Ambiguous paths recorded: `resources/js/**` (8), `src-tauri/ui/**` (2), corrupted `.iss`, helper rename in staging.

D-01 acceptance criterion "no unresolved critical or high-risk inclusion" is MET; "secret review completed" is substantially met but not fully verified. Owner should either accept the targeted-scan evidence as sufficient or authorize a clean re-scan.

## 6. D-02 verdict and evidence

**Verdict:** `ACCEPTED.`

- All five canonical directories documented with responsibility and authoritative evidence (`D02-Canonical-Source-Ownership-Matrix.md` §1).
- Component ownership clear; dependency map and integration boundaries verified (`§2`; `D02-Dependency-and-Legacy-Reference-Map.md` §1).
- Active packaging references mapped (AR-01…AR-06); historical/ambiguous references identified (HR-01…HR-03, AM-01…AM-03).
- `frontend/vite.config.ts:45-46` `resources/js|css/app.js|css` clarified as **frontend-local inputs**, not legacy root references.
- No source movement, merge, deletion or rename is required; root legacy trees preserved unchanged.

## 7. Unresolved discrepancies

| Item | Status |
|---|---|
| Bulk verification output corruption | Same as P4.1 addendum; excluded as evidence; no silent replacement |
| `runtime-manager/.gitignore` classification | Already reconciled to 211 by owner addendum; no new discrepancy |
| Full 280-file content secret scan | NOT VERIFIED (procedural gap) |
| Lock-to-manifest consistency | NOT VERIFIED (no package manager run) |
| `resources/js/**` authoritative status | AMBIGUOUS — pending D-02-adjacent owner confirmation, but not blocking D-02 acceptance |
| `src-tauri/ui/**` inclusion | AMBIGUOUS — stale; owner decision in later phase |
| P4.1 classification vs current state | No divergence observed in legible evidence |

## 8. Remaining Priority 4.1.1 blockers

From `ApplyMate-Priority-4.1.1-Final-Owner-Decision-Package.md`: D-01 (partial), D-03/D-04/D-05 approved with conditions, D-06/D-07/D-09 blocked, D-08/D-10/D-12 approved, D-11 approved with condition. Payloads, Chromium vendor digest, WebView2 mode, license notices, allowlist implementation, signing and clean-checkout verification remain unresolved. No change to those verdicts is claimed here.

## 9. Priority 4.2 entry criteria status

Unchanged from `ApplyMate-Priority-4.1.1-Execution-Dependency-and-Priority-4.2-Entry-Plan.md` §3: 23 measurable conditions, **0/23 PASS** at this time (D-01 partial, D-02 accepted but most payload/packaging/reproducibility conditions unmet). Priority 4.2 remains `NOT READY`.

## 10. Git state confirmation

| Item | Before | After |
|---|---|---|
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` |
| Dirty entries | 249 | 249 |
| Staged files | 0 | 0 |
| Disk free | ~13.80 GB | ~13.81 GB |

No Git operation modified the working tree; no files were staged, committed, pushed, reset, stashed, cleaned or checked out.

## 11. Completion confirmation

No implementation, installer development, build, download, installation, cleanup, database/port access, protected-runtime change, environment modification or secret exposure occurred. Only the five new documentation reports were created. All historical reports, untracked files, POC material and protected runtime identities remain untouched.

**Final verdict:** D-01 `PARTIAL`; D-02 `ACCEPTED`; Priority 4.2 `NOT READY`. Wait for further owner instructions.
