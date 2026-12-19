# Stage H Phase 0.1 — Runtime Manager Payload Alignment Investigation

**Date:** 2026-12-03 (local)  
**Mode:** Read-only investigation and planning only  
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate`  
**HEAD observed:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`  
**Working-tree entries observed:** 197 (read-only `git status --porcelain` count)  
**Stage H execution:** **NOT AUTHORIZED**  
**Build / NSIS / installer execution:** **NOT PERFORMED**

---

## 1. Executive verdict

> ## **READY FOR OWNER APPROVAL**
>
> The root cause is established with direct file and log evidence, and the minimal remediation is well-scoped.  
> **Stage H itself remains BLOCKED** until a new installer is built from the accepted Runtime Manager and verified.

The accepted Phase 2 Runtime Manager is:

`40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E`

The installer pipeline is **not coupled** to that binary. It consumes a manually frozen payload created on **2026-11-26**, whose Runtime Manager is:

`68482D2F31B67EEB25EE0CC30E64490CEEF583E5B177958430E9C58FC590EE8C`

Phase 2 rebuilt the Runtime Manager on **2026-12-02** in `runtime-manager\target\release\`, but no payload was refreshed and no installer was rebuilt after that. Every installer produced on 2026-11-27 or 2026-11-29 therefore embeds an earlier Runtime Manager.

The exact cause is not a Tauri resource misconfiguration and not an NSIS compilation error. The payload builder reads a **snapshot copy** of the helper from its own `build-logs\rust-target\release\` directory, and the NSIS scripts consume the frozen 2026-11-26 staging tree by default. Neither path points at the canonical accepted binary.

**Owner decision requested:** authorize creation of a new, uniquely named payload and installer candidate that replaces only the Runtime Manager with the accepted Phase 2 binary, followed by static hash verification. No execution or Stage H acceptance is included in that authorization.

---

## 2. Scope, method, and governing references

### 2.1 Method

This investigation used only:

- file metadata and SHA-256 hashing;
- read-only inspection of NSIS, Tauri, Rust, and payload-builder source files;
- existing build logs and payload manifests;
- existing installed-artifact copies;
- read-only Git identity/status queries.

No installer was executed, extracted by execution, installed, or uninstalled. No build, copy, rename, delete, or overwrite was performed. No service, process, port, database, registry, PATH, `.env`, or protected acceptance environment was touched.

`7z`, `7za`, and `innounp` are not available, and no extraction tool was installed. Therefore direct extraction of the NSIS `.exe` payload is **NOT VERIFIED**. Installer payload identity is established from build logs, the exact `PAYLOADDIR` used at compile time, payload manifests, and installed artifacts produced by those installers.

### 2.2 Governing acceptance

| Item | Value |
|---|---|
| Phase 2 acceptance report | `project-management/reports/Runtime-Manager-Phase-2-Final-Acceptance-Review.md` |
| Owner decision | **ACCEPT**, 2026-12-03 |
| Phase 2 overall status | **ACCEPTED** |
| Accepted Runtime Manager path | `runtime-manager\target\release\applymate-runtime-manager.exe` |
| Accepted Runtime Manager SHA-256 | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` |
| Accepted Runtime Manager size / timestamp | 4,300,800 bytes / 2026-12-02 18:16:47 |
| Phase 2 limitation | Acceptance covers documented Phase 2 scenarios only; it does not authorize Stage H, signing, WebView2, elevated installation, desktop E2E, or later gates. |

---

## 3. Build and packaging pipeline map

### 3.1 Intended pipeline (documented)

`project-management/reports/ApplyMate-Runtime-Payload-Build-and-Verification-Plan.md` defines the intended sequence:

```
canonical build outputs
        ↓
unique run workspace  ...\Payload-Build\<run-id>\
        ├─ build-logs\
        ├─ staging\        (assembly area)
        └─ output\         (frozen, publishable payload)
        ↓
manifest generation + independent verification
        ↓
frozen output\ consumed read-only by NSIS
        ↓
installer
```

The plan explicitly says `staging\` and `output\` are distinct and that only `output\` may be published after approval. NSIS is supposed to consume the frozen `output\` and verify the manifest before writing files.

### 3.2 Actual pipeline observed

```
runtime-manager source
  runtime-manager\src\*.rs
        ↓ cargo build --release
  runtime-manager\target\release\applymate-runtime-manager.exe
  SHA-256 40E866…CE0E   (2026-12-02)
        │
        │  NOT referenced by the payload builder
        │
        ▼
manual payload run  Run-20261126-Payload-03
  build-logs\rust-target\release\applymate-runtime-manager.exe
  SHA-256 68482D…EE8C   (2026-11-26)
        ↓ stage_payload.py
  staging\ApplyMate.RuntimeManager.exe
  SHA-256 68482D…EE8C
        ↓ generate_manifest.py / verify_payload.py
  staging\payload-manifest.json
  aggregate 373526cc…d789
        ↓ NSIS default PAYLOADDIR
  installer\ApplyMate-0.1.0-Setup.exe
  SHA-256 7287A2A5…FAB17
```

### 3.3 Pipeline component table

| Stage | Exact path / configuration | Evidence |
|---|---|---|
| Runtime Manager source | `runtime-manager\` (`Cargo.toml` package `applymate-runtime-manager`, bin `applymate-runtime-manager`) | Source inspection |
| Canonical release binary | `runtime-manager\target\release\applymate-runtime-manager.exe` | SHA-256 `40E866…CE0E`, 4,300,800 bytes, 2026-12-02 18:16:47 |
| Alternate target binary | `runtime-manager\target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` | SHA-256 `21F369E4…6FCF`, 4,026,368 bytes, 2026-11-24 19:15:33 — older, not accepted |
| Payload builder input helper | `...\Payload-Build\Run-20261126-Payload-03\build-logs\rust-target\release\applymate-runtime-manager.exe` | SHA-256 `68482D…EE8C`, 4,228,096 bytes, 2026-11-26 20:18:40 |
| Payload builder input shell | `...\Run-20261126-Payload-03\build-logs\tauri-target\release\applymate-shell.exe` | SHA-256 `4985946…16BB1`, 8,958,464 bytes, 2026-11-26 20:25:55 |
| Staging script | `...\Run-20261126-Payload-03\build-logs\stage_payload.py` | Lines 14–15 select the frozen `build-logs` copies; line 70 copies helper to `ApplyMate.RuntimeManager.exe`; line 20 refuses a non-empty staging directory |
| Manifest generator | `...\Run-20261126-Payload-03\build-logs\generate_manifest.py` | Produces `payload-manifest.json`, per-file SHA-256, aggregate SHA-256 |
| Manifest verifier | `...\Run-20261126-Payload-03\build-logs\verify_payload.py` | Validates structure, hashes, component set, helper CLI |
| Payload staging | `C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\Run-20261126-Payload-03\staging` | 8,973 manifest files + manifest; aggregate `373526cc…d789` |
| Frozen output | `...\Run-20261126-Payload-03\output` | Directory present; observed **empty** |
| Qualified payload (historical Stage H) | `...\ReleaseQual-MSVC-20261127-01\payload\qualified` | Shell `D9070304…C474`; RM `C97B4437…645E`; aggregate `93356dba…8e50` |
| Admin NSIS | `installer\ApplyMate.nsi` | Line 8 hardcodes `Payload-Build\Run-20261126-Payload-03\staging`; line 17 `RequestExecutionLevel admin`; line 28 `File /r "${PAYLOADDIR}\*.*"` |
| User-test NSIS | `installer\ApplyMate-UserTest.nsi` | Lines 13–14 allow `PAYLOADDIR` override but default to the same 2026-11-26 staging; line 28 `RequestExecutionLevel user`; line 39 `File /r` |
| Tauri bundler | `src-tauri\tauri.conf.json` | Line 28 `bundle.active: false`; lines 29–30 `targets: ["nsis"]`, `icon: []`; no `resources` entry |
| Repository build automation | `scripts\` | Only `spa-checksum.mjs`, `start-dev.ps1`, `status-dev.ps1`, `stop-dev.ps1`; no installer/payload build script |
| CI workflow | none observed | No `.github` workflow or equivalent |

### 3.4 How the Runtime Manager reaches the installer

1. The Runtime Manager is built as a standalone `applymate-runtime-manager.exe`.
2. The payload builder copies that helper to the install root as `ApplyMate.RuntimeManager.exe`.
3. NSIS copies the **entire payload tree** with `File /r "${PAYLOADDIR}\*.*"`.
4. The Tauri shell does **not** spawn the helper and does not bundle it as a Tauri resource. `src-tauri\src\lib.rs` only opens the named pipe `\\.\pipe\ApplyMate.RuntimeManager.<install-id>` and sends authenticated frames.
5. `runtime-manager\src\install_layout.rs` requires the helper to sit directly in the install root because the install root is derived from the helper executable's parent.
6. Therefore the helper must be present at the install root and must match the Runtime Manager version the backend/control protocol expects. The installer payload is the only delivery mechanism.

### 3.5 Tauri resource conclusion

`src-tauri\tauri.conf.json` has no `resources` field; `bundle.active` is `false`. Tauri does not copy or embed the Runtime Manager. A Tauri resource configuration change is **not** part of the root cause or the minimal remediation.

---

## 4. Binary identity table

All hashes are SHA-256. Filenames were not used as identity evidence.

### 4.1 Runtime Manager identities

| Artifact | Path | Size (bytes) | Last write | SHA-256 | Status |
|---|---|---:|---|---|---|
| Accepted Phase 2 RM | `runtime-manager\target\release\applymate-runtime-manager.exe` | 4,300,800 | 2026-12-02 18:16:47 | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` | **ACCEPTED** |
| Payload-03 builder snapshot | `...\Run-20261126-Payload-03\build-logs\rust-target\release\applymate-runtime-manager.exe` | 4,228,096 | 2026-11-26 20:18:40 | `68482D2F31B67EEB25EE0CC30E64490CEEF583E5B177958430E9C58FC590EE8C` | **STALE** |
| Payload-03 staging | `...\Run-20261126-Payload-03\staging\ApplyMate.RuntimeManager.exe` | 4,228,096 | 2026-11-26 20:18:40 | `68482D2F31B67EEB25EE0CC30E64490CEEF583E5B177958430E9C58FC590EE8C` | **STALE** |
| Payload-01 staging | `...\Run-20261126-Payload-01\staging\ApplyMate.RuntimeManager.exe` | 4,228,096 | 2026-11-26 20:18:40 | `68482D2F31B67EEB25EE0CC30E64490CEEF583E5B177958430E9C58FC590EE8C` | Stale diagnostic run |
| Payload-02 staging | `...\Run-20261126-Payload-02\staging\ApplyMate.RuntimeManager.exe` | 4,228,096 | 2026-11-26 20:18:40 | `68482D2F31B67EEB25EE0CC30E64490CEEF583E5B177958430E9C58FC590EE8C` | Stale diagnostic run |
| Historical qualified payload | `...\ReleaseQual-MSVC-20261127-01\payload\qualified\ApplyMate.RuntimeManager.exe` | 4,228,096 | 2026-11-27 11:19:15 | `C97B4437DB6FFCFB1728D32060A69A2264EA16B5B75309C5939EB8456241645E` | Historical Stage H payload |
| MSVC target (alternate) | `runtime-manager\target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` | 4,026,368 | 2026-11-24 19:15:33 | `21F369E409C970B74254CD93758DC6BF002C176714A82CAE027CA8DDE9E86FCF` | Older, not accepted |
| Installed Phase 6.13C user-test | `...\Phase613Install-UserTest\ApplyMate.RuntimeManager.exe` | 4,228,096 | 2026-11-26 20:18:40 | `68482D2F31B67EEB25EE0CC30E64490CEEF583E5B177958430E9C58FC590EE8C` | Confirms stale payload delivery |

### 4.2 Desktop shell identities

| Artifact | SHA-256 | Notes |
|---|---|---|
| `src-tauri\target\release\applymate-shell.exe` (2026-11-27 20:30:10) | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` | Matches historical qualified payload shell |
| `...\Run-20261126-Payload-03\staging\ApplyMate.exe` | `49859462083E7B7A94436DBFA4D1EC6E3B3868B9DD7A09C5FBC7FB8740E16BB1` | Older payload shell |
| `...\Run-20261126-Payload-03\build-logs\tauri-target\release\applymate-shell.exe` | `49859462083E7B7A94436DBFA4D1EC6E3B3868B9DD7A09C5FBC7FB8740E16BB1` | Frozen build-log copy |
| `...\ReleaseQual-MSVC-20261127-01\payload\qualified\ApplyMate.exe` | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` | Historical qualified payload shell |

**Note:** the accepted Phase 2 scope covers the Runtime Manager, not the desktop shell. A minimal RM-only alignment would produce a new installer containing `40E866…` plus the historical `D9070304…` shell. Whether that shell is acceptable for Stage H is a separate owner decision; it must not be silently assumed to be current.

### 4.3 Installer identities

| Installer | Size (bytes) | Last write | SHA-256 | Signature | Build input |
|---|---:|---|---|---|---|
| `installer\ApplyMate-0.1.0-Setup.exe` | 206,111,016 | 2026-11-27 13:07:37 | `7287A2A5FF36E3A68796A1363A280BF6ACFAA798CDA6F413752E28CA6C4FAB17` | NotSigned | `Payload-03\staging` (68482D) |
| `installer\ApplyMate-0.1.0-Setup-UserTest.exe` | 206,148,058 | 2026-11-27 13:21:07 | `8360E725FE16A32D410D0A4AC45F30A17534CC7008D854A5DB6F622E88747BA9` | NotSigned | `Payload-03\staging` (68482D) |
| `...\ReleaseQual-20261127-01\stage-c\ApplyMate-0.1.0-Setup-ReleaseQual-01.exe` | 206,171,131 | 2026-11-27 19:02:46 | `1030D35FA6ED02D3CE61CA2E396416414B84178170A3761E5EE6647D874ACBC8` | NotSigned | `Payload-03\staging` (68482D) |
| `...\ReleaseQual-MSVC-20261127-01\stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-01.exe` | 137,335,841 | 2026-11-27 21:09:44 | `87F9203A7831A188E23128142C26062F3A5D50FCF85B6B49921EEE944CB0172E` | NotSigned | `payload\qualified` (C97B) |
| `...\ReleaseQual-MSVC-20261127-01\stage-c\ApplyMate-0.1.0-Setup-MSVCFresh-02.exe` | 205,051,885 | 2026-11-29 15:31:40 | `746C58997350CB48296B16B2D48A089B700C2FC87C97E4D6C29096E9807F1039` | NotSigned | `payload\qualified` (C97B) — **historical Stage H PASS** |
| `...\Phase615-20261127-01\stage-h\ApplyMate-0.1.0-Setup-Phase615.exe` | 126,850,081 | 2026-11-27 17:39:39 | `8911C82C8E02FA2DF74379C2557FFA3E50CBFC8586A77072D072617E06A0F40F` | NotSigned | `Payload-03\staging` (68482D) |
| `...\Phase614Remediation-NSIS-20261127-01\ApplyMate-0.1.0-Setup.exe` | 206,123,724 | 2026-11-27 16:01:08 | `52FD423208ED4C741071314A6ED92A2A6DB58B6F386E8E334E5C6DD054154D5C` | NotSigned | Not traced; preserve |
| `...\Phase614Remediation-NSIS-20261127-01\ApplyMate-0.1.1-Setup.exe` | 206,136,134 | 2026-11-27 16:14:04 | `4E5D267C5B065E1E016FA37813DE8457392CDC33E557ADC398B4264EDD51833F` | NotSigned | Not traced; preserve |

### 4.4 Direct installer extraction status

| Installer | Embedded RM hash | Basis | Direct `.exe` extraction |
|---|---|---|---|
| `7287A2…FAB17` | `68482D…EE8C` | `ApplyMate.nsi` `PAYLOADDIR` + Phase 6.13C + installed user-test artifact | **NOT VERIFIED** |
| `8360E7…7BA9` | `68482D…EE8C` | User-test default payload + installed `Phase613Install-UserTest` artifact | **NOT VERIFIED** |
| `1030D35F…ACBC8` | `68482D…EE8C` | `ReleaseQual-20261127-01\logs\makensis.log` `PAYLOADDIR=Payload-03` | **NOT VERIFIED** |
| `87F9203A…172E` | `C97B4437…645E` | `makensis-msvc.log` `PAYLOADDIR=payload\qualified` | **NOT VERIFIED** |
| `746C5899…F1039` | `C97B4437…645E` | `makensis-msvc-02.log` + Stage D installed RM record | **NOT VERIFIED** |
| `8911C82C…40F` | `68482D…EE8C` | `Phase615\logs\nsis-compile.log` `PAYLOADDIR=Payload-03` | **NOT VERIFIED** |

No extraction tool is installed. No installer was executed to obtain these identities.

### 4.5 Manifest search for the accepted binary

18 `payload-manifest.json` files exist under `%LOCALAPPDATA%\ApplyMate-Acceptance`. **None contains `40E866…CE0E`.**

- **7** manifests contain `68482D…EE8C`: `Payload-01`, `Payload-02`, `Payload-03`, `Phase613Install-UserTest`, `Phase615-20261127-01\stage-h\install`, `ReleaseQual-20261127-01\install2`, and `ReleaseQual-MSVC-20261127-01\payload\staging`.
- **11** manifests contain `C97B4437…645E`: the historical `payload\qualified` manifest and 10 Stage G install manifests (`StageG-Bounded`, `StageG-Final`, `Final2`–`Final6`, `StageG-Remediation`, `StageG-Stop`, `StageG-Stop2`).
- **0** manifests contain `40E866…CE0E`.

This is direct evidence that the accepted Phase 2 Runtime Manager has never been staged into any payload or installed by any installer on this machine.

---

## 5. Installer payload provenance

### 5.1 Exact build-log mapping

| Installer | Compile log | `PAYLOADDIR` at compile time | Resulting RM |
|---|---|---|---|
| `7287A2…FAB17` | No compile log required; `installer\ApplyMate.nsi` is the source | `Payload-Build\Run-20261126-Payload-03\staging` | `68482D…EE8C` |
| `8360E7…7BA9` | Phase 6.13C user-test build (exact log not preserved in repo) | `Run-20261126-Payload-03\staging` (default) | `68482D…EE8C` — confirmed by installed artifact |
| `1030D35F…ACBC8` | `...\ReleaseQual-20261127-01\logs\makensis.log` | `Payload-Build\Run-20261126-Payload-03\staging` | `68482D…EE8C` |
| `87F9203A…172E` | `...\ReleaseQual-MSVC-20261127-01\logs\makensis-msvc.log` | `...\ReleaseQual-MSVC-20261127-01\payload\qualified` | `C97B4437…645E` |
| `746C5899…F1039` | `...\ReleaseQual-MSVC-20261127-01\logs\makensis-msvc-02.log` | `...\ReleaseQual-MSVC-20261127-01\payload\qualified` | `C97B4437…645E` |
| `8911C82C…40F` | `...\Phase615-20261127-01\logs\nsis-compile.log` | `Payload-Build\Run-20261126-Payload-03\staging` | `68482D…EE8C` |

### 5.2 Historical tested installer

`ApplyMate-0.1.0-Setup-MSVCFresh-02.exe` (`746C5899…F1039`) is the only installer with a recorded Stage H PASS:

- compiled 2026-11-29 15:31:40 from `payload\qualified`;
- payload aggregate `93356dbadaae10168e1fdc7bd407c9a6ac08f16dfe27ec8342c1b9c2acae8e50`;
- payload shell `D9070304…C474`;
- payload RM `C97B4437…645E`;
- installed RM verified during Stage D as `C97B4437…645E`;
- Stage H uninstall exit 0, install directory removed, 5/5 synthetic files preserved, 267 datadir files preserved, ports 3313/8080/8100 free, no orphan.

That PASS does **not** transfer to `7287A2…FAB17`, `8360E7…7BA9`, or any future installer.

### 5.3 Current unqualified installers

`7287A2…FAB17` and `8360E7…7BA9` are the two repository candidates. Both derive from `Payload-Build\Run-20261126-Payload-03\staging`:

- 8,973 manifest files;
- aggregate `373526ccbade10be008a1609ff9a2358b9a6816c77fdb3404b54a9472933d789`;
- shell `4985946…16BB1`;
- RM `68482D…EE8C`;
- manifest generated 2026-11-26 21:03:50 local;
- no Phase 2 Runtime Manager.

`ApplyMate.nsi` is admin-level and has **no** `!ifndef PAYLOADDIR` override. Passing a new `PAYLOADDIR` on the `makensis` command line will not safely redirect it without editing the script. `ApplyMate-UserTest.nsi` does support overrides, but it is user-level and writes a `version.txt`.

---

## 6. Root-cause findings

### 6.1 Primary cause — confirmed

**The payload builder and NSIS pipeline are tied to a frozen 2026-11-26 staging tree and were never refreshed after the Phase 2 Runtime Manager rebuild.**

Evidence chain:

1. `stage_payload.py` line 14 explicitly selects:
   `...\Run-20261126-Payload-03\build-logs\rust-target\release\applymate-runtime-manager.exe`.
2. That snapshot file is `68482D…EE8C`, 4,228,096 bytes, 2026-11-26 20:18:40.
3. The builder copies it to `staging\ApplyMate.RuntimeManager.exe` (line 70).
4. `ApplyMate.nsi` line 8 hardcodes `...\Run-20261126-Payload-03\staging`; line 28 recursively copies that tree into the installer.
5. Build logs for `ReleaseQual-01`, `Phase615`, and the MSVC `-01`/`-02` installers show the same `Payload-03` or `qualified` input. No later build log points at `runtime-manager\target\release`.
6. The accepted Phase 2 binary `40E866…CE0E` was created 2026-12-02, **after** the last installer compile (2026-11-29 15:31:40).
7. No `payload-manifest.json` anywhere contains `40E866…CE0E`.

### 6.2 Contributing causes

| # | Contributing condition | Evidence | Effect |
|---|---|---|---|
| C1 | Payload builder uses a run-local snapshot, not the canonical release output | `stage_payload.py` lines 14–15 | A Phase 2 rebuild in `runtime-manager\target\release` does not affect the payload |
| C2 | NSIS defaults to a fixed 2026-11-26 path | `ApplyMate.nsi` line 8; `ApplyMate-UserTest.nsi` line 14 | Recompiling without an override silently reuses stale bytes |
| C3 | Admin NSIS cannot be redirected by command line | `ApplyMate.nsi` `!define PAYLOADDIR` has no `!ifndef` guard | A future build must edit the script or use the user-test variant |
| C4 | No automated payload/installer workflow in the repository | `scripts\` contains only dev scripts; no CI; no installer build script | Refresh depends on manual steps and is easy to omit |
| C5 | No hash gate between RM build and packaging | NSIS uses `File /r`; no pre-compile or install-time hash check in the script | Any stale or wrong binary is packaged without objection |
| C6 | `output\` is not used as the NSIS input | `Run-20261126-Payload-03\output` observed empty; NSIS consumes `staging` | The documented freeze/publish separation is not implemented |
| C7 | Multiple payload generations exist with similar contents | Payload-01/02/03 all contain `68482D…`; `qualified` contains `C97B…` | Humans/tools can select the wrong generation |

### 6.3 Causes investigated and not supported

| Hypothesis | Finding |
|---|---|
| Tauri resource configuration points to an obsolete Runtime Manager | **Not supported.** `src-tauri\tauri.conf.json` has no `resources` field and `bundle.active: false`. Tauri does not package the helper. |
| Wrong build output path produced the wrong binary | **Partially relevant, but not the direct cause.** `runtime-manager\target\release` contains the correct accepted binary. The payload builder simply never reads it; it reads its own `build-logs` snapshot. |
| NSIS compiled the wrong script or failed silently | **Not supported.** Build logs show successful NSIS compiles, correct output names, and the expected `PAYLOADDIR` for each run. The input payload was stale, not the compiler. |
| The installer deliberately embeds an older "compatible" RM | **Not supported.** No compatibility statement or hash pin exists. The payload acceptance report records `68482D…` as then-current; Phase 2 later superseded it. |
| The Phase 2 binary was built into a different profile and ignored | **Not supported.** The accepted binary is the standard `target\release` output. There is an older `target\x86_64-pc-windows-msvc\release` binary (`21F369…`), but it is not the accepted one either. |

### 6.4 Can stale payload directories be reused accidentally?

**Yes, and the current repository scripts make that the default outcome.**

- `ApplyMate.nsi` always uses `Run-20261126-Payload-03\staging`.
- `ApplyMate-UserTest.nsi` defaults to the same path; only an explicit `PAYLOADDIR` override avoids it.
- `stage_payload.py` refuses a non-empty staging directory, so it cannot refresh `Payload-03` in place. A new run directory is required, but none was created after Phase 2.
- Even a new run would still copy `build-logs\rust-target\release\applymate-runtime-manager.exe` unless the script or its input is changed. Re-running the old script as-is would reproduce `68482D…`, not `40E866…`.
- `Payload-01`, `Payload-02`, and `Payload-03` all contain the same stale RM; selecting "another run" does not help.
- `runtime-manager\target\x86_64-pc-windows-msvc\release` contains an even older `21F369…`; choosing that path would be worse.

---

## 7. Missing or unverified evidence

| # | Item | Status / impact |
|---|---|---|
| U1 | Direct byte-level extraction of any NSIS installer | **NOT VERIFIED** — no `7z`/`innounp`; no installer execution. Identity is inferred from compile logs and payload sources. |
| U2 | Exact `ApplyMate-UserTest.nsi` revision used for the 13:21 installer | **NOT PROVEN** — script mtime is 15:46, after the installer build. The installed `Phase613Install-UserTest` artifact confirms the payload RM, but not the exact script bytes. |
| U3 | Installer-time manifest validation | **ABSENT** — NSIS `File /r` copies the payload without verifying `payload-manifest.json`. |
| U4 | Accepted RM version metadata | **ABSENT** — file version fields are blank; identity is hash-only. |
| U5 | Authenticode signature | **ABSENT** — all inspected installers are `NotSigned`. |
| U6 | Elevated/admin installation behavior | **NOT EXERCISED** — Phase 6.13C used the user-level variant because elevation was unavailable. |
| U7 | Desktop shell freshness | **OPEN** — Phase 2 accepted the RM only. The historical qualified payload uses shell `D9070304…`; the older Payload-03 uses `4985946…`. A minimal RM-only alignment leaves this decision open. |
| U8 | Base payload qualification | **PARTIAL** — the 2026-11-26 payload acceptance was `PARTIAL` (Chromium vendor digest, WebView2 prerequisite). Stage H alignment does not resolve those inherited gates. |
| U9 | `Phase614` installer payload provenance | **NOT TRACED** — two installers exist; they are preserved and are not Stage H candidates. |

---

## 8. Minimal remediation plan

This plan is **not authorized** and **not implemented**. It is deliberately limited to replacing the Runtime Manager and re-verifying the package. It does not rebuild the Runtime Manager, sign anything, or run Stage H.

### 8.1 Recommended base payload

Use the historical qualified payload as the byte-for-byte base:

`C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\ReleaseQual-MSVC-20261127-01\payload\qualified`

Rationale:

- it is the exact payload used by the historical Stage H PASS;
- it has a complete 8,973-file manifest and known aggregate `93356dba…8e50`;
- it already contains the `D9070304…` shell and all runtime components;
- replacing only the RM keeps the change minimal and makes the hash delta auditable.

**Caveat:** this base retains the historical shell and the inherited payload limitations. If the owner requires a fresh shell too, that is a larger rebuild, not this minimal alignment.

### 8.2 Step sequence

| Step | Action | Gate / evidence |
|---|---|---|
| **R0 — Freeze inputs** | Re-hash `runtime-manager\target\release\applymate-runtime-manager.exe`; require `40E866…CE0E`. Record size and timestamp. | Hash must equal the Phase 2 accepted value; stop on mismatch. |
| **R1 — New unique workspace** | Create a new run root, e.g. `...\Payload-Build\StageH-RM-Align-20261203-01\` with `staging\`, `output\`, `evidence\`, `build-logs\`. Do not touch any existing run. | New path only; no overwrite. |
| **R2 — Clone qualified payload** | Copy the `payload\qualified` tree to the new `staging\`, excluding `payload-manifest.json`. Preserve file bytes and relative paths. | Source is read-only; destination is new. |
| **R3 — Replace only the RM** | Copy the accepted `40E866…` binary to `staging\ApplyMate.RuntimeManager.exe` using a controlled single-file replacement that verifies the source hash before and after. Do not run `stage_payload.py` as-is; it would copy the stale `68482D…` snapshot. | Staged RM hash must be `40E866…CE0E`. |
| **R4 — Regenerate manifest** | Generate a new `payload-manifest.json` in the new staging tree using the existing generator logic. Record file count and aggregate. | New aggregate must differ from `93356dba…` only as expected; all non-RM per-file hashes must match the base. |
| **R5 — Verify staging** | Run the independent verifier against the new staging tree. Require: 8,973 files, no missing/mismatched/extra files, RM `40E866…`, shell `D9070304…`, no `.env`/secrets, no reparse points. | Any mismatch stops the build; no repair in place. |
| **R6 — Freeze output** | Copy the verified staging tree to `output\StageH-RM-Align-20261203-01\`, excluding the manifest only if the plan requires regeneration there. Freeze it read-only for NSIS. | `output\` is the only NSIS input. |
| **R7 — Compile installer** | Compile a **new** installer with explicit parameters: `PAYLOADDIR=<new output>`, `OUTFILE=<new stage-c>\ApplyMate-0.1.0-Setup-StageH-RMAlign-01.exe`, `INSTALLDIR=<new disposable root>\install`. Use the parameterized user-test NSIS script or an owner-approved NSIS edit; never the hardcoded admin default. | NSIS 3.13; compile exit 0; new output path; no overwrite. |
| **R8 — Verify package** | Extract/list the new installer statically (requires an approved `7z`/`innounp` tool) and hash the embedded `ApplyMate.RuntimeManager.exe`; require `40E866…CE0E`. If no safe extraction tool is available, defer to a separately authorized disposable install and hash the installed file. | Embedded RM must equal accepted hash; installer SHA-256 recorded with it. |
| **R9 — Record evidence** | Write a build manifest containing: accepted RM hash, base payload aggregate, new payload aggregate, installer SHA-256, embedded RM hash, NSIS log path, tool versions, timestamps. | One artifact binds installer and RM identity together. |
| **R10 — Stop** | Do not install, run, sign, elevate, or start Stage H under this plan. Return for owner review. | Separate Stage H authorization required. |

### 8.3 Stale-payload prevention

The future build must include all of the following; none are implemented now:

1. **Explicit input path** — no default to `Run-20261126-Payload-03`; the build command must name the new output directory.
2. **Hash gate before NSIS** — abort if `PAYLOADDIR\ApplyMate.RuntimeManager.exe` is not `40E866…CE0E`.
3. **Path guard** — abort if the payload path contains `Run-20261126-Payload-03` or if its manifest lacks `40E866…`.
4. **New run ID and new output file** — never overwrite an existing payload or installer.
5. **Manifest check** — require the new `payload-manifest.json` aggregate and file count to be recorded before compile.
6. **No use of `stage_payload.py` unchanged** — its helper source is the stale `build-logs\rust-target` snapshot; a future builder must either update that source or use the controlled clone-and-replace step.
7. **Post-build extraction or installed-file hash** — do not rely on the filename or compile log alone.

### 8.4 What this plan explicitly does not do

- Does not rebuild the Runtime Manager.
- Does not rebuild the desktop shell.
- Does not change Tauri configuration.
- Does not modify `ApplyMate.nsi` or `ApplyMate-UserTest.nsi` without separate approval.
- Does not sign the installer.
- Does not perform WebView2 work.
- Does not request elevation.
- Does not install, execute, or uninstall anything.
- Does not begin Stage H acceptance.

---

## 9. Safety considerations

- **No build now:** this report is investigative only. Any build requires the authorization in section 10.
- **Preserve all artifacts:** `installer\ApplyMate-0.1.0-Setup.exe`, `installer\ApplyMate-0.1.0-Setup-UserTest.exe`, all `Payload-Build\Run-*` trees, the qualified payload, and all historical installers are immutable evidence and must not be deleted, moved, renamed, or overwritten.
- **New paths only:** the remediation payload, output, installer, test root, and evidence root must all use new unique names.
- **No protected paths:** do not use `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate`, XAMPP, `%LOCALAPPDATA%\ApplyMate-Acceptance\R16-Isolated\`, port 3306, or port 8000.
- **No real data:** synthetic files only; no real user documents, backups, database, tokens, or secrets.
- **No service interaction:** no service install, start, stop, restart, scheduled task, firewall rule, or startup entry.
- **No environment mutation:** no registry, PATH, `.env`, backend config, source, or migration changes.
- **No destructive Git:** no reset, clean, checkout, stage, commit, or push.
- **Fail closed:** any hash mismatch, unexpected file, unexpected listener, or path outside the approved root stops the work and returns to the owner.
- **Evidence preservation:** failures must be recorded, not cleaned up.

---

## 10. Exact owner authorization required for a future build

The following authorization is for **payload creation and installer compilation only**. It does not authorize installation, execution, Stage H acceptance, signing, WebView2, or elevation.

```
STAGE H PHASE 0.1 — RUNTIME MANAGER PAYLOAD ALIGNMENT AUTHORIZATION

Accepted RM:
  40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E

Base payload (read-only):
  C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\ReleaseQual-MSVC-20261127-01\payload\qualified
  aggregate 93356dbadaae10168e1fdc7bd407c9a6ac08f16dfe27ec8342c1b9c2acae8e50

Proposed new payload root:
  C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\StageH-RM-Align-20261203-01\

Proposed new installer output:
  C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\StageH-RM-Align-20261203-01\stage-c\ApplyMate-0.1.0-Setup-StageH-RMAlign-01.exe

Authorized actions (only if checked):
  [ ] R0-R6: clone qualified payload to new root, replace RM with accepted binary,
             regenerate/verify manifest, freeze output — no build yet
  [ ] R7: compile the new installer with explicit PAYLOADDIR/OUTFILE
  [ ] R8: static extraction verification with an approved tool if available
  [ ] R8 alternative: defer embedded-hash verification to a separately authorized
      disposable install

Explicitly NOT authorized by this form:
  [ ] Rebuild the Runtime Manager        [ ] Rebuild the desktop shell
  [ ] Execute/install/uninstall          [ ] Stage H acceptance
  [ ] Code signing                       [ ] WebView2 work
  [ ] Elevated installation              [ ] Desktop E2E
  [ ] Modify source/build configuration  [ ] Delete/move/overwrite artifacts

Decision:
  [ ] AUTHORIZE the checked actions above
  [ ] REJECT
  [ ] DEFER

Owner:
Date:
Comments:
```

**No R0–R10 action may begin until this authorization is recorded.** Installer execution, installation, Stage H testing, signing, WebView2, and elevation each require a separate written authorization.

---

## 11. Read-only confirmation and stop

This investigation was read-only. It created only this report. It did not:

- build or rebuild the application or Runtime Manager;
- run NSIS or produce an installer;
- execute, install, or uninstall any installer;
- start, stop, restart, or interact with any service or process;
- modify source, build configuration, runtime configuration, `.env`, registry, PATH, or system settings;
- access XAMPP, port 3306, port 8000, `%APPDATA%\ApplyMate`, `C:\Program Files\ApplyMate`, or `%LOCALAPPDATA%\ApplyMate-Acceptance\R16-Isolated\`;
- perform database operations;
- perform any Git reset, clean, checkout, stage, commit, or push;
- delete, move, rename, or overwrite any existing artifact, payload, installer, report, or untracked file.

**Final disposition: READY FOR OWNER APPROVAL for the remediation build; Stage H remains BLOCKED. Investigation stopped here.**
