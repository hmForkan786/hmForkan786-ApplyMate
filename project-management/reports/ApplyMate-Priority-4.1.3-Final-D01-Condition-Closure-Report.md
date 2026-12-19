# ApplyMate Priority 4.1.3 — Final D-01 Condition Closure Report

**Research date:** 2026-12-05
**Git HEAD before:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Git HEAD after:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only verification and documentation. No implementation, build, download, install, cleanup or Git modification.
**Final D-01 verdict:** `SATISFIED`

---

## 1. Previous evidence reused

- P4.1.1: blocker matrix, source/Git decision register, final owner decision package.
- P4.1.2: exact 280-path inclusion manifest, secret review, D-02 ownership matrix, dependency/legacy reference map, final owner acceptance report.
- Original P4/P4.1 reports only for specific discrepancies (none required beyond the already-reused material).
- All eight required baseline reports were confirmed present before work began. The five new target filenames did not exist; no overwrite occurred.

## 2. Exact new investigations performed

1. **Reliable 280-file secret review** — explicit deterministic path sets (211 source + 69 test/packaging), batch size 20, 11 + 4 batches, output limited to path + match count, hit context redacted.
2. **Lockfile-to-manifest consistency** — read-only inspection of 7 manifest/lockfile pairs, lock formats, declared vs locked versions, Python lock candidates.
3. **`resources/js/**` decision** — Vite inputs, Blade `@vite`, manifest keys, canonical vs legacy trees.
4. **`src-tauri/ui/**` decision** — Tauri `frontendDist`, Rust webview/fallback paths, reference scan, asset content/size/date.
5. **Git before/after capture** (read-only).

Git-based bulk enumeration was intentionally not repeated: earlier attempts produced corrupted/interleaved output and long-path warnings. Those attempts remain excluded as evidence; no conclusion here relies on them.

## 3. Condition matrix

| Condition | Required evidence | Result | Verdict |
|---|---|---|---|
| 280-file secret review | Complete path coverage and reliable scan records | 279 text files scanned, 1 binary skipped with reason, 0 batches corrupted, HIGH-signal secret hits 0; 23 expected code/checksum hits classified | `PASS` |
| Lockfile consistency | Manifest and lockfile mapping | 7 pairs mapped; declared versions agree with lock entries; 2 Rust locks in 280; Python has no transitive lock; dual roots recorded | `PASS` (mapping resolved; residual issues are separate blockers) |
| `resources/js/**` | Active source and packaging dependency evidence | Canonical input is `frontend/resources/js/app.js`; root copy referenced only by legacy root config/Blade | `PASS` — decision `EXCLUDE` |
| `src-tauri/ui/**` | Active runtime and build dependency evidence | `frontendDist=../backend/public/build`; fallback `index.html` resolves there; zero `ui/` references | `PASS` — decision `EXCLUDE` |

## 4. Secret review summary (no values)

- Manifest paths reviewed: **280**. Successfully scanned: **279**. Skipped: **1** (`src-tauri/icons/icon.ico`, binary). Failed/inaccessible: **0**.
- Severity: CRITICAL 0 · HIGH 0 · MEDIUM 0 · LOW/INFO 23 hit paths.
- Hits were protocol constants, synthetic test values, redaction key names, `password: <variable>` code, and Cargo integrity checksums.
- Detection limitation recorded: pattern scanning cannot prove absence of novel or prose-encoded secrets; binary asset not text-scanned.

## 5. Lockfile results

- Manifest↔lock mapping documented for `backend/composer`, root `composer`, `frontend/npm`, root `npm`, `src-tauri/Cargo`, `runtime-manager/Cargo`, `worker/requirements`.
- Both Cargo manifests and locks are in the 280-file set; Composer/npm locks are tracked outside the 280 set; `worker/requirements.txt` is tracked with no lock.
- Orphan locks: none. Competing roots: two Composer and two npm (backend/frontend authoritative per D-02).
- No lockfile was regenerated; content hashes were read but not recomputed.

## 6. Inclusion decisions

- `resources/js/**`: `EXCLUDE` (legacy duplicate; not a build input for the canonical frontend).
- `src-tauri/ui/**`: `EXCLUDE` (obsolete skeleton; no config or Rust reference).
- Files remain preserved on disk; future manifest revision (not this phase) should reclassify 10 paths as DO_NOT_INCLUDE/HISTORICAL.

## 7. Final D-01 verdict

`SATISFIED` — every D-01 condition from P4.1.2 is now supported by reliable, bounded, read-only evidence. The owner's original "APPROVE WITH CONDITION" decision history is unchanged; this report records condition closure only.

### Remaining limitations (not D-01 conditions)
- Python transitive dependency lock absent (D-05 scope).
- Dual Composer/npm roots with divergent pins (D-02-adjacent).
- `frontend/package-lock.json` modified in working tree and still needs versioning.
- Node/npm unpinned at source.
- Cargo locks still untracked (versioning requires owner-approved Git change).
- Full cryptographic lock-to-manifest recomputation not performed (package managers not authorized).

## 8. Effect on Priority 4.2 readiness

No change. The previous P4.1.1 record of **0/23 entry criteria PASS** stands; D-01 closure alone does not authorize Priority 4.2. Payload, Chromium digest, WebView2, license, allowlist, signing and clean-checkout criteria remain blocked.

## 9. Git and modification confirmation

| Item | Before | After |
|---|---|---|
| HEAD | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` | same |
| Dirty entries | 249 | 249 |
| Staged files | 0 | 0 |

Only the five new reports were created. No source file, dependency manifest, lockfile, `.env`, `.gitignore` or protected resource was modified. No implementation, download, build, installation, cleanup, database/port access or Git operation occurred.

**Stop condition observed:** no D-03/D-04/D-05 acquisition, no installer implementation, no Priority 4.2 start.
