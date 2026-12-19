# Stage H Phase 0 — Read-only Preflight

**Date:** 2026-12-03 (local)  
**Mode:** Read-only inspection and evidence review only  
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate`  
**HEAD observed:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`  
**Working-tree entries observed:** 197 (read-only `git status --porcelain` count; no Git mutation performed)  
**Deliverable status:** Phase 0 complete; Stage H execution **not started**

---

## 1. Executive verdict

> ## **BLOCKED**

Stage H must **not** be executed against either installer currently present in `installer/`.

The blocking condition is concrete, not merely an evidence gap:

1. Both repository installer candidates were built on **2026-11-27** from the `Run-20261126-Payload-03` staging tree.
2. That payload contains Runtime Manager **`68482D2F31B67EEB25EE0CC30E64490CEEF583E5B177958430E9C58FC590EE8C`**.
3. The Runtime Manager accepted at the end of Phase 2 is **`40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E`**, built **2026-12-02 18:16:47**.
4. The historical Stage H PASS was recorded against a **different** installer, `ApplyMate-0.1.0-Setup-MSVCFresh-02.exe` (`746C5899…F1039`), whose payload also contained a different RM (`c97b4437…645e`).

Therefore, running Stage H now would either:

- validate an installer that does not contain the Phase 2 accepted Runtime Manager, or
- claim historical Stage H coverage for an artifact that was never the subject of that test.

Both outcomes are unacceptable for a release gate.

**Required before any Stage H execution:** rebuild the payload and a new installer from the Phase 2 accepted RM, independently verify the packaged bytes, and obtain explicit owner authorization for the new candidate and the isolated test procedure.

**Phase 2 acceptance does not authorize Stage H.** The Phase 2 acceptance record explicitly states that it “does not authorize Stage H or any later release gate.”

---

## 2. Phase 2 acceptance reference

| Item | Value |
|---|---|
| Acceptance report | `project-management/reports/Runtime-Manager-Phase-2-Final-Acceptance-Review.md` |
| Technical review verdict | **CONDITIONALLY READY** |
| Owner decision | **ACCEPT** |
| Decision date | **2026-12-03** |
| Phase 2 overall status | **ACCEPTED** |
| Accepted Runtime Manager binary | `runtime-manager\target\release\applymate-runtime-manager.exe` |
| Accepted RM SHA-256 | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` |
| Accepted RM size / timestamp | 4,300,800 bytes / 2026-12-02 18:16:47 |
| Scope limitation | Acceptance applies to the documented Phase 2 scenarios and retained limitations; it does not convert untested capability into PASS and does not authorize Stage H, signing, WebView2, elevated installation, desktop E2E, or later gates. |

The acceptance remains the governing reference for Stage H compatibility. Any installer used for Stage H must be shown to contain this exact RM binary, or a later explicitly accepted replacement.

---

## 3. Installer inventory

### 3.1 Repository candidates

| Artifact | Size (bytes) | Last write (local) | SHA-256 | Signature | Version metadata |
|---|---:|---|---|---|---|
| `installer\ApplyMate-0.1.0-Setup.exe` | 206,111,016 | 2026-11-27 13:07:37 | `7287A2A5FF36E3A68796A1363A280BF6ACFAA798CDA6F413752E28CA6C4FAB17` | **NotSigned** | None |
| `installer\ApplyMate-0.1.0-Setup-UserTest.exe` | 206,148,058 | 2026-11-27 13:21:07 | `8360E725FE16A32D410D0A4AC45F30A17534CC7008D854A5DB6F622E88747BA9` | Not checked in this pass; identical build family | None observed |

`ApplyMate-0.1.0-Setup.exe` is the artifact named in `Desktop-Release-Completion-Baseline.md` as the current-workstream baseline (`7287A2…FAB17`). The baseline explicitly notes that it differs from the historical installer hash and that the historical hash is retained only as historical evidence.

### 3.2 Build provenance (repository candidates)

| Item | Evidence |
|---|---|
| Admin installer script | `installer\ApplyMate.nsi`; `RequestExecutionLevel admin`; `$PROGRAMFILES64\ApplyMate`; payload `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03\staging` |
| User-test script | `installer\ApplyMate-UserTest.nsi`; `RequestExecutionLevel user`; parameterized `APPVERSION`/`OUTFILE`/`INSTALLDIR`/`PAYLOADDIR`; same default staging payload |
| Phase 6.13C record | `project-management/reports/Phase-6.13C-NSIS-Installer-Acceptance.md` — installer built from `ApplyMate.nsi` against `Run-20261126-Payload-03\staging`; size 206,111,016 bytes; result “PASS WITH ACCEPTED LIMITATIONS” |
| Key limitation recorded | The admin installer was **not** executed in Phase 6.13C because elevation was unavailable; acceptance used the user-level variant in a disposable directory |
| Tauri bundler | `src-tauri\tauri.conf.json` has `bundle.active: false`; the release path is the custom NSIS payload pipeline, not Tauri bundling |

### 3.3 Historical Stage H installer

| Artifact | Size (bytes) | Last write (local) | SHA-256 | Signature |
|---|---:|---|---|---|
| `%LOCALAPPDATA%\ApplyMate-Acceptance\ReleaseQual-MSVC-20261127-01\stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-02.exe` | 205,051,885 | 2026-11-29 15:31:40 | `746C58997350CB48296B16B2D48A089B700C2FC87C97E4D6C29096E9807F1039` | NotSigned |

This is the installer actually used for the MSVCFresh-02 Stage H addendum. It was compiled by `makensis-msvc-02.log` from:

- script: `installer\ApplyMate-UserTest.nsi`
- payload: `ReleaseQual-MSVC-20261127-01\payload\qualified`
- output: `ReleaseQual-MSVC-20261127-01\stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-02.exe`

**Hash-transcription note:** the prompt’s historical hash `746C58997350CB48296B16D6C29096E9807F1039` has 40 hex characters and is not a valid SHA-256. The actual 64-character SHA-256 of MSVCFresh-02 is `746C58997350CB48296B16B2D48A089B700C2FC87C97E4D6C29096E9807F1039`. The recorded 40-character value should be treated as a corrupted/truncated transcription of that SHA-256, not as a separate artifact.

### 3.4 Other installer source artifacts (not release candidates)

- `installer\ApplyMate.iss` — Inno Setup draft (`PrivilegesRequired=admin`); not the pipeline used for the current artifacts.
- `installer\ApplyMate.nsi` and `ApplyMate-UserTest.nsi` — NSIS sources used for the 2026-11-27 artifacts.

---

## 4. SHA-256 comparison

### 4.1 Installer hashes

| Comparison | Expected / historical | Observed | Result |
|---|---|---|---|
| Repository admin installer vs current-workstream baseline | `7287A2…FAB17` | `7287A2…FAB17` | **MATCH** (baseline artifact is the same file) |
| Repository admin installer vs historical Stage H installer | `746C5899…F1039` | `7287A2A5…FAB17` | **MISMATCH** |
| Repository user-test installer vs historical Stage H installer | `746C5899…F1039` | `8360E725…7BA9` | **MISMATCH** |
| Prompt historical hash vs actual historical SHA-256 | 40-character value | 64-character `746C5899…F1039` | **INVALID / CORRUPTED TRANSCRIPTION** |

### 4.2 Payload and binary hashes

| Artifact | Repository / current payload | Historical Stage H payload | Phase 2 accepted RM | Result |
|---|---|---|---|---|
| Runtime Manager | `68482D2F31B67EEB25EE0CC30E64490CEEF583E5B177958430E9C58FC590EE8C` | `c97b4437db6ffcfb1728d32060a69a2264ea16b5b75309c5939eb8456241645e` | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` | **ALL THREE DIFFER** |
| Desktop shell | `49859462083E7B7A94436DBFA4D1EC6E3B3868B9DD7A09C5FBC7FB8740E16BB1` | `d907030410c6fa7a90cec469baf46b257307b908ff0fb03f8ead915fcac1c474` | Not part of Phase 2 RM acceptance | **DIFFERS** |
| Payload aggregate | `373526ccbade10be008a1609ff9a2358b9a6816c77fdb3404b54a9472933d789` (8,973 files) | `93356dbadaae10168e1fdc7bd407c9a6ac08f16dfe27ec8342c1b9c2acae8e50` (8,973 files) | n/a | **DIFFERS** |

### 4.3 Direct installed-artifact confirmation

The Phase 6.13C user-test installation at `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase613Install-UserTest\` contains:

- `ApplyMate.RuntimeManager.exe` — 4,228,096 bytes, 2026-11-26 08:18:40, SHA-256 `68482D2F…EE8C`
- `ApplyMate.exe` — SHA-256 `49859462083E7B7A94436DBFA4D1EC6E3B3868B9DD7A09C5FBC7FB8740E16BB1`
- `payload-manifest.json` aggregate — `373526ccbade10be008a1609ff9a2358b9a6816c77fdb3404b54a9472933d789`

This confirms that the current installer family delivers the same stale payload recorded in the NSIS source, not the Phase 2 accepted RM.

---

## 5. Runtime Manager binary compatibility evidence

| Requirement | Evidence | Status |
|---|---|---|
| Phase 2 accepted RM exists and is identifiable | `runtime-manager\target\release\applymate-runtime-manager.exe`, SHA-256 `40E866…CE0E`, 4,300,800 bytes, 2026-12-02 18:16:47 | **PRESENT** |
| Current repository installer contains that RM | Payload staging RM is `68482D…EE8C`; installed Phase 6.13C artifact is also `68482D…EE8C` | **NO** |
| Historical Stage H installer contains that RM | Qualified payload RM is `c97b4437…645e` | **NO** |
| Installer can be shown to contain the accepted RM without executing it | No installer extraction tool (`7z`) is available; direct byte-string inspection is inconclusive because NSIS uses solid LZMA compression. Path inference from NSIS scripts/build logs is clear for build provenance, but byte-level extraction of the `.exe` was not performed in this read-only pass. | **NOT PROVEN FOR THE .EXE ITSELF; PROVEN FOR SOURCE PAYLOAD** |
| RM binary is signed / versioned | Accepted RM has no file version metadata; installer candidates are NotSigned | **NO** |

**Compatibility conclusion:** the Phase 2 accepted RM and both available installer payloads are mutually incompatible by hash. Stage H cannot establish compatibility with the Phase 2 acceptance using either current candidate. A new installer built from the accepted RM is mandatory.

---

## 6. Historical Stage H review

### 6.1 Where the evidence lives

No report named `Stage-H*.md` exists in `project-management/reports/`. Historical Stage H evidence is distributed across:

- `project-management/reports/Production-Uninstall-User-Data-Preservation-Acceptance.md` — Stage F record plus the **dated 2026-11-29 MSVCFresh-02 addendum** that contains the Stage H execution and preservation results.
- `project-management/reports/Production-Windows-Desktop-Release-Qualification.md` — Stage H row and final closure record.
- `project-management/reports/Production-Windows-Desktop-Fresh-Installation-Acceptance.md` — installer under test and installed hashes.
- `project-management/reports/Production-Installed-Payload-Integrity-Acceptance.md` — 8,973/8,973 payload verification.
- `project-management/reports/Production-NSIS-Fresh-Install-Acceptance.md` — compile and payload details.
- `project-management/reports/Desktop-Release-Completion-Baseline.md` — historical Stage H PASS summary.

### 6.2 Two historical Stage H-equivalent records

| Record | Environment | Installer hash recorded | Synthetic files | Result |
|---|---|---|---|---|
| Stage F (earlier) | `ReleaseQual-20261127-01` | **Not recorded** | 3 (resume, application, backup) | Uninstall exit 0; install dir removed; 3 hashes identical; port 3313 free |
| Stage H addendum (MSVCFresh-02) | `ReleaseQual-MSVC-20261127-01` | `746C5899…F1039` | 5 (resume, application, settings, ZIP backup, DB backup JSON) | Uninstall exit 0; install dir removed; 5/5 hashes identical; 267 datadir files preserved; ports 3313/8080/8100 free; no owned processes; protected 3306 untouched |

### 6.3 MSVCFresh-02 Stage H evidence detail

From `ReleaseQual-MSVC-20261127-01\evidence\stage-h-before.json` and `stage-h-after.json`:

| Check | Observed |
|---|---|
| Uninstaller | `<root>\install-msvc\Uninstall.exe` |
| Arguments | `/S` |
| Exit code | **0** |
| Started / completed | 2026-11-29T13:59:36Z → 13:59:57Z |
| Install directory exists after | **false** |
| `ApplyMate.exe` exists after | **false** |
| `ApplyMate.RuntimeManager.exe` exists after | **false** |
| All synthetic files preserved | **true** |
| Synthetic file count | 5, all SHA-256 identical before/after |
| Database directory state | 1 database directory retained; report records 267 datadir files and `ibdata1` SHA-256 `6106c076…1942` |
| Ports 3313 / 8080 / 8100 after | 0 / 0 / 0 listeners |
| Owned processes after | none |
| Port 3306 | PID 3408 `mysqld`, external, not connected to or modified |

Synthetic hashes recorded before/after:

- `documents\synthetic-resume.txt` — `212d2843…f269`
- `applications\synthetic-application.json` — `57a7e125…19b7`
- `settings\synthetic-settings.json` — `0f2aa048…9857`
- `backups\synthetic-backup.zip` — `992e1762…6b7e`
- `backups\synthetic-db-backup.json` — `36257217…a9e8`

### 6.4 Historical acceptance limitations

- Stage H PASS applies to **MSVCFresh-02** (`746C5899…F1039`), not to either current repository installer.
- The Stage F record does not name the tested installer hash, so it cannot be tied to a byte-identical artifact.
- No application-level restore after uninstall was executed; the evidence proves file-level preservation and datadir presence only.
- The same qualification workstream remained **BLOCKED** overall because Stage G graceful shutdown and queue/scheduler workload evidence were incomplete.
- The qualification report itself says Stage H “must be revalidated against the final corrected installer before final release.”
- The `Production-Windows-Desktop-Release-Qualification.md` summary contains an earlier non-MSVC fresh-install reference (installed shell `4985946…`) alongside the later MSVC addendum (installed shell `d9070304…`), reflecting two different qualification roots. Any future Stage H report must explicitly bind itself to one installer hash and one payload aggregate to avoid this ambiguity.

**Historical conclusion:** Stage H was genuinely PASS for the disposable MSVCFresh-02 installation and its payload, including uninstall cleanup and user-data preservation. That PASS does **not** transfer to `7287A2…FAB17`, `8360E7…7BA9`, or a future Phase 2 RM installer.

---

## 7. Missing evidence and risks

### 7.1 Blocking gaps

| # | Gap | Impact |
|---|---|---|
| B1 | No installer contains the Phase 2 accepted RM `40E866…CE0E` | Stage H would validate the wrong runtime |
| B2 | Current installer payload is stale (`4985946…` shell, `68482D…` RM) | Historical Stage H results are inapplicable |
| B3 | Historical Stage H installer hash is not the current candidate | Cannot claim Stage H coverage by artifact identity |
| B4 | Both repository installers are unsigned | Release/signing gate remains open; trust and tamper evidence absent |
| B5 | Admin installer has never been executed; Phase 6.13C used a user-level variant | Elevated install path is unqualified |
| B6 | Stage G graceful-stop and queue/scheduler residuals remain | Stage H revalidation alone cannot close the release gate |

### 7.2 Evidence limitations in this preflight

- No installer was executed; no service, process, port, registry, PATH, `.env`, database, or migration was touched.
- No installer contents were extracted from the `.exe`; provenance was established from NSIS scripts, build logs, the qualified payload tree, and an installed user-test artifact. This is sufficient to prove the current candidate payload is stale, but not a substitute for byte-level installer extraction in H2.
- `7z` is unavailable and no extraction tool was installed. No system modification was made to obtain one.
- The top-level acceptance directory listing did not contain `R16-Isolated`; no targeted access was made to that path. The protected `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate`, XAMPP, port 3306, and port 8000 were not accessed.
- No existing report, artifact, log, or untracked work was modified or deleted. This report is the only file created.

### 7.3 Residual risks if Stage H were forced now

- A PASS would create a false release signal by associating Phase 2 acceptance with an older RM.
- A FAIL could be misattributed to the Phase 2 RM rather than the stale payload.
- Elevated install behavior, signing, WebView2 readiness, and desktop E2E would remain unqualified regardless of the Stage H result.
- Reusing a prior acceptance root could contaminate evidence; a new unique root is required.

---

## 8. Proposed H1–H5 plan (not authorized, not executed)

### H1 — Freeze inputs and rebuild the candidate

1. Record the exact Phase 2 accepted RM (`40E866…CE0E`) and the current shell source hash.
2. Build a **new** payload tree in a new unique staging directory; do not overwrite `Run-20261126-Payload-03` or any qualified payload.
3. Regenerate `payload-manifest.json`; record file count, aggregate SHA-256, shell SHA-256, and RM SHA-256.
4. Compile a **new** NSIS installer to a new unique output path; do not overwrite `ApplyMate-0.1.0-Setup.exe`, `ApplyMate-0.1.0-Setup-UserTest.exe`, or MSVCFresh-02.
5. Record NSIS version, compile log, installer size, installer SHA-256, and Authenticode status.

**Exit criterion:** a new installer whose packaged RM and shell hashes are independently shown to equal the approved inputs.

### H2 — Static package verification

1. Extract or list the new installer in a disposable temp directory without installing it.
2. Verify the packaged `ApplyMate.RuntimeManager.exe` equals `40E866…CE0E`.
3. Verify the packaged `ApplyMate.exe` equals the approved shell.
4. Verify the payload manifest aggregate and file count.
5. Record the extraction method and tool version.

**Exit criterion:** byte-level installer contents match the approved payload; no unexplained files.

### H3 — Isolated fresh installation

1. Use a **new** unique root under `%LOCALAPPDATA%\ApplyMate-Acceptance\StageH-<timestamp>-<nonce>\`; never `Program Files`, never real `%APPDATA%\ApplyMate`, never `R16-Isolated`.
2. Confirm the target does not exist before install.
3. Run the installer silently with `/S /D=<new root>\install`; capture exit code and duration.
4. Verify installed file count, `version.txt`, `Uninstall.exe`, `payload-manifest.json`, installed shell hash, and installed RM hash.
5. Do not start the runtime or any service during H3.

**Exit criterion:** exit 0; installed RM equals `40E866…CE0E`; payload verification 100%; no writes outside the approved root.

### H4 — Bounded first-run / Stage H behavior (only if separately authorized)

1. Create synthetic files **outside** the install root: resume, application record, settings, ZIP backup, DB backup JSON.
2. Record SHA-256 for every synthetic file and the datadir inventory.
3. If runtime execution is authorized, perform only the approved bounded start/stop sequence; otherwise skip runtime execution and record the limitation.
4. Run `<install>\Uninstall.exe /S`; capture exit code.
5. Verify install directory, `ApplyMate.exe`, and `ApplyMate.RuntimeManager.exe` are absent.
6. Re-hash every synthetic file and the datadir; require identical hashes and preserved datadir.
7. Verify no listeners on 3313/8080/8100 and no owned process remains.
8. Record protected 3306 state without connecting to it; require no interaction.

**Exit criterion:** uninstall exit 0; 5/5 synthetic hashes identical; datadir preserved; no orphan; no unrelated interference.

### H5 — Evidence review and Stage H verdict

1. Consolidate H1–H4 evidence under one new evidence root.
2. Produce `Stage-H-Acceptance-Report.md` binding the report to exactly one installer SHA-256, one payload aggregate, and one RM SHA-256.
3. Record signing status, elevation status, WebView2 status, and any skipped runtime steps as explicit limitations.
4. Issue a verdict of PASS / PASS WITH LIMITATIONS / FAIL / BLOCKED.
5. Do **not** start signing, WebView2 work, elevated installation, desktop E2E, or later gates under this plan.

**Exit criterion:** owner-reviewable Stage H report with unambiguous artifact identity.

---

## 9. Safety and isolation requirements

These are mandatory for any future authorized execution:

- **No protected paths:** do not access or write `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate`, XAMPP, or `%LOCALAPPDATA%\ApplyMate-Acceptance\R16-Isolated\`.
- **No protected ports:** do not connect to, probe, start, stop, or reconfigure port 3306 (MariaDB) or port 8000 (PHP). Record their existence only from approved read-only snapshots if needed.
- **No elevation:** do not request UAC or run the admin installer unless a separate elevated-install gate is explicitly approved.
- **No real user data:** use synthetic files and a disposable datadir only. Never point the test at real documents, real backups, or the production database.
- **No overwrite:** every new payload, installer, install root, and evidence directory must use a new unique path. Existing artifacts and reports are immutable inputs.
- **No service installation:** do not register Windows services, scheduled tasks, firewall rules, or startup entries.
- **No registry/PATH changes:** do not modify machine or user environment, `.env`, application config, or source code.
- **No migrations or DB connections:** Stage H is packaging/uninstall validation; database provisioning is out of scope unless separately authorized.
- **No destructive Git:** no reset, clean, checkout, stage, commit, or push.
- **Process discipline:** capture before/after process and port snapshots; never terminate unrelated processes; stop immediately on unexpected interference.
- **Evidence preservation:** never delete, move, or overwrite prior evidence; failures must be recorded, not cleaned up.
- **Fail closed:** any unexpected listener, process, file outside the approved root, or hash mismatch stops the run and requires owner review.

---

## 10. Exact owner approval required

Stage H execution remains **UNAUTHORIZED**. Two separate decisions are required.

### Decision A — Accept the Phase 0 verdict and plan

```
STAGE H PHASE 0 DECISION
Report: project-management/reports/Stage-H-Phase-0-Read-only-Preflight.md
Verdict: BLOCKED
Plan: H1-H5 as proposed

[ ] ACCEPT verdict and plan
[ ] REJECT
[ ] DEFER

Owner:
Date:
Comments:
```

### Decision B — Authorize H1 rebuild and, if desired, H2–H5 execution

Because no current installer is compatible with the Phase 2 RM, approval must explicitly authorize creation of a **new** artifact. Approval of an unknown future hash cannot be implied; the owner should approve the criteria and the creation step, then review the resulting hashes before H3–H5.

```
STAGE H EXECUTION AUTHORIZATION
Accepted RM: 40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E
Required new installer: built from the accepted RM; new payload and output paths
Test root: %LOCALAPPDATA%\ApplyMate-Acceptance\StageH-<timestamp>-<nonce>\
Scope: H1 (rebuild + static verification), H2 (package verification),
       H3 (isolated install), H4 (bounded first-run/uninstall), H5 (report)

[ ] AUTHORIZE H1 only (rebuild and static verification; return for hash review)
[ ] AUTHORIZE H1-H5 with the safety requirements in section 9
[ ] AUTHORIZE H1-H4 only (defer H5 report until evidence review)
[ ] DO NOT AUTHORIZE

Explicitly out of scope unless separately approved:
[ ] Code signing        [ ] WebView2 work       [ ] Elevated installation
[ ] Desktop E2E         [ ] Database migrations [ ] Later release gates

Owner:
Date:
Comments:
```

**No H1–H5 action may begin until Decision B is recorded.** Until then, the correct state is: Phase 0 complete, Stage H blocked, no installer execution, no signing, no WebView2, no elevated installation, no desktop E2E.

---

## 11. Phase 0 completion statement

This preflight was read-only. It inspected existing installer artifacts, NSIS sources, payload manifests, installed user-test evidence, historical Stage H evidence, and the Phase 2 acceptance record. It did not execute an installer, start or stop a service, connect to a database, access a protected path, modify source/config/registry/PATH, or mutate Git state.

**Final Phase 0 disposition: BLOCKED — installer candidate does not contain the Phase 2 accepted Runtime Manager; historical Stage H evidence does not apply to the current candidate. Rebuild and explicit owner authorization are required before Stage H execution.**
