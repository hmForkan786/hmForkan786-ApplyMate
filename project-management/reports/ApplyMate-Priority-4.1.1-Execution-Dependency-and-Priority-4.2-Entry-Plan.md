# ApplyMate Priority 4.1.1 — Execution Dependency and Priority 4.2 Entry Plan

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Planning only. No execution.
**Evidence baseline:** all Priority 4/4.1 reports and the three new remediation registers.

---

## 1. Remediation dependency graph (proposed)

```mermaid
flowchart TD
  A[D1-D2 Source & version policy] --> B[Version 280 required untracked files + locks]
  B --> C[Resolve dual-root / Node pin]
  D[D3-D8 Payload versions & sources] --> E[Acquire official payloads in authorized phase]
  E --> F[Hash / signature / license verification policy]
  F --> G[D9-D10 Allowlist + packaging redesign]
  B --> G
  G --> H[Reproducible build pipeline]
  C --> H
  E --> H
  H --> I[Clean-checkout acceptance]
  I --> J[D11-D12 Signing + auto-start/repair policy]
  J --> K[Priority 4.2 entry]
  L[B12 port stub / B14 backup wiring] --> K
  M[B8 .iss retained as evidence] -.no build reference.-> G
  N[B16 disk cause NOT VERIFIED] -.budget only.-> H
```

### Independent workstreams
- **WS-A Git source versioning:** depends only on D-01/D-02; can start immediately after approval.
- **WS-B Payload decisions/acquisition:** depends on D-03…D-08; independent of WS-A until staging.
- **WS-C Packaging redesign:** depends on WS-A source manifest and allowlist approval (D-10), but design can proceed in parallel.
- **WS-D Operational fixes (port stub, backup paths):** independent code-owner work in a later authorized phase.
- **WS-E Disk budget:** informational only; no blocking dependency.

### Critical single points
D-01 (Git versioning), D-06 (Chromium vendor digest), D-07 (WebView2 mode), D-10 (allowlist) block multiple downstream tasks.

---

## 2. Execution sequence (proposed, gated)

1. Owner confirms D-01…D-12 (§4 of final package).
2. Version 211 source + 51 tests + 18 packaging files; track both Cargo locks; approve modified frontend lock.
3. Reconcile dual roots; pin Node/npm.
4. Approve exact PHP 8.4.28 / MariaDB 10.11.20 / Python 3.12.10 / Chromium r1134 / WebView2 mode and official sources.
5. Assemble license notices (O-L1).
6. Acquire payloads in a **separately authorized** phase; verify hashes/signatures/vendor digests.
7. Redesign installer packaging (explicit allowlist + manifest gate); leave `.iss` untouched.
8. Implement reproducible build pipeline.
9. Perform clean-checkout verification.
10. Sign final artifacts; confirm trust model and user-data policy.
11. Fix port-allocation stub and backup binary wiring (can run in parallel with 7–10).
12. **Then** Priority 4.2 implementation begins.

The owner-provided sequence in the prompt is technically sound with these adjustments: steps 3 and 11 can run in parallel; step 5 (licenses) must precede acquisition packaging, not follow it; step 7 design can start before acquisition completes but staging validation cannot.

---

## 3. Priority 4.2 entry criteria (measurable)

| # | Condition | PASS definition | Evidence required | Approval | Blocking |
|---|---|---|---|---|---|
| 1 | Authoritative mapping approved | D-02 signed; root trees marked legacy | decision record | YES | YES |
| 2 | Source manifest reconciled | all 280 required paths tracked; 5 generated + 303 historical + 176 optional + 39,072 POC excluded | `git ls-files` diff vs baseline | D-01 | YES |
| 3 | Tests identified | 51 required tests tracked | Git listing | NO | YES |
| 4 | Packaging files identified | 18 required packaging paths tracked; `.iss` retained but excluded from build | Git listing + `.iss` reference scan | D-01 | YES |
| 5 | Lockfiles accounted | both Cargo locks tracked; frontend lock clean; Composer locks authoritative; Python transitive manifest defined | lock inventory | D-01 | YES |
| 6 | No unexplained local-only source | zero required files exist only in working tree | clean-checkout diff | D-01 | YES |
| 7 | Payload versions selected | exact versions in §5 of decision register | decision record | D-03…D-07 | YES |
| 8 | Official source identified | vendor URLs + acquisition records in manifest | manifest entries | D-08 | YES |
| 9 | License requirements known | notices assembled; O-L1 closed | legal file | D-09 | YES |
| 10 | Redistribution approved | owner sign-off per component | decision record | D-09 | YES |
| 11 | Hash/signature strategy defined | trust policy adopted; Chromium vendor digest obtained | policy + digest | D-06 | YES |
| 12 | Acquisition plan approved | staged acquisition procedure authorized | decision record | D-08 | YES |
| 13 | Wildcard rejected | no `File /r *.*` in any accepted installer source | script review | D-10 | YES |
| 14 | Allowlist approved | allowlist/denylist design signed | design doc | D-10 | YES |
| 15 | Secret/userdata/DB/history exclusions defined | deny-list regexes cover all classes | packaging plan | D-10 | YES |
| 16 | Unexpected files fail closed | staging validation test rejects injected files | test evidence | D-10 | YES |
| 17 | Reproducible source baseline | clean checkout reproduces inputs | clean-checkout test | D-01 | YES |
| 18 | External inputs pinned | payload manifest with versions/hashes | manifest | D-08 | YES |
| 19 | Build tools versioned | PHP/Node/Rust/NSIS versions recorded | build manifest | C-03 | YES |
| 20 | Manifest format defined | `payload-manifest.json` schema approved | spec | D-10 | YES |
| 21 | Signing approach selected | certificate + custody defined | D-11 record | D-11 | YES |
| 22 | Trust model documented | vendor source/hash/signature/license policy | final package | D-11 | YES |
| 23 | User-data preservation policy | upgrade/repair/uninstall boundaries approved | decision record | D-12 | YES |

**Current status:** 0 of 23 PASS (all blocked by owner decisions or unexecuted work). Bounded exceptions may be approved explicitly by the owner; none exist today.

---

## 4. Evidence requirements for entry

- Git: HEAD + `git ls-files` diff + clean-checkout test result.
- Payload: per-component version, vendor source, SHA-256, signature status, license file.
- Packaging: allowlist file, manifest generator, injected-file rejection test log.
- Security: signing certificate identity, trust policy, secret-scan log.
- Disk: ≥8 GB headroom before staging (current ~13.65 GB — pass).

---

## 5. Risk of premature entry

Starting Priority 4.2 now would require wildcard packaging, stale binaries, unverifiable Chromium/WebView2, and untracked source — each a CRITICAL/HIGH blocker. No entry exception should be granted without explicit written owner acceptance of the specific risk.

**Status:** `BLOCKED — entry criteria not met.`
