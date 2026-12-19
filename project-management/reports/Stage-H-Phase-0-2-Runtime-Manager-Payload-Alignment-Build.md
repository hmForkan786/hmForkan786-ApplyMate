# Stage H Phase 0.2 — Runtime Manager Payload Alignment Build & Verification

**Date:** 2026-12-03 (local)
**Authorization:** Explicit owner authorization for the R0–R10 minimal Runtime Manager payload-alignment remediation build
**Scope:** Payload creation + installer compilation + static embedded-identity verification only
**Repository:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (unchanged)

---

## 1. Executive verdict

> ## **REMEDITATION COMPLETE — INSTALLER EMBEDDED RM VERIFIED**
>
> A new installer candidate has been built whose embedded Runtime Manager is **byte-for-byte the accepted Phase 2 binary** (`40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E`).
>
> The stale-payload defect identified in Phase 0.1 is **resolved** for this candidate. The embedded identity was established by **safe static extraction** (7-Zip), with **no execution or installation**.

The installer and its provenance are recorded below. Per the authorization, this build does **not** authorize Stage H acceptance or release, and **no installation or execution was performed**. Work stops here for owner review.

### Key result

| Item | Value |
|---|---|
| New installer | `ApplyMate-0.1.0-Setup-StageH-RMAlign-01.exe` |
| Installer SHA-256 | `F933EE9D025E2329C6E34DF27533C1723FF0F33F4A7449CD7ADA3ABA7E6B0A42` |
| Embedded RM SHA-256 | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` — **matches accepted Phase 2** |
| Embedded RM size | 4,300,800 bytes (matches accepted) |
| Stale RM (`68482D…`) present? | **No** |
| Historical RM (`C97B…`) present? | **No** |
| Signature | `NotSigned` (signing is out of scope; not authorized) |

---

## 2. Authorization and boundaries

Authorized (R0–R10) and executed:

- R0 Freeze inputs — re-hash accepted RM and base payload.
- R1 Create a new uniquely named payload directory.
- R2 Clone the historical qualified payload (minus its manifest) as the byte-for-byte base.
- R3 Replace only the Runtime Manager with the accepted binary.
- R4 Regenerate the payload manifest.
- R5 Run the canonical independent verifier.
- R6 Freeze the verified payload as the NSIS input.
- R7 Compile a new installer with explicit `PAYLOADDIR`/`OUTFILE`/`INSTALLDIR`.
- R8 Statically verify the embedded Runtime Manager identity.
- R9 Record the build evidence.
- R10 Stop for owner review.

Not performed (out of scope, per authorization):

- Installer execution, installation, or uninstallation.
- Stage H live acceptance, signing, WebView2, elevated installation, desktop E2E.
- Rebuild of the Runtime Manager or the desktop shell.
- Modification of `.env`, registry, PATH, source, build config, XAMPP, MariaDB, or ports 3306/8000.
- Any destructive Git operation or deletion/move/overwrite of existing artifacts.

---

## 3. Step-by-step results

### R0 — Freeze inputs

| Item | Value |
|---|---|
| Accepted RM path | `runtime-manager\target\release\applymate-runtime-manager.exe` |
| Accepted RM SHA-256 | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` |
| Accepted RM size / time | 4,300,800 bytes / 2026-12-02 18:16:47 |

Base payload (read-only source):

| Item | Value |
|---|---|
| Path | `...\ReleaseQual-MSVC-20261127-01\payload\qualified` |
| Manifest file count / aggregate | 8,973 / `93356dbadaae10168e1fdc7bd407c9a6ac08f16dfe27ec8342c1b9c2acae8e50` |
| Historical embedded RM | `C97B4437DB6FFCFB1728D32060A69A2264EA16B5B75309C5939EB8456241645E` |

### R1 — New unique workspace

```
C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\StageH-RM-Align-20261203-01\
├─ staging\        (assembly)
├─ evidence\       (validation + build evidence)
├─ vendor-cache\   (browser archive inputs for the verifier)
└─ build-logs\
```

No existing path was reused. No existing payload or installer was touched.

### R2 — Clone qualified payload

- Cloned `payload\qualified` → new `staging\`, excluding `payload-manifest.json`.
- Result: **8,973 files**, no manifest, shell `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474`, RM `C97B4437…` (pre-replace, as expected).

### R3 — Replace Runtime Manager

- Source re-hashed to confirm `40E866…` before copy.
- Copied accepted binary over `staging\ApplyMate.RuntimeManager.exe`.
- Post-copy hash: `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` — **match**.
- Shell left intact (`D9070304…`).

### R4 — Regenerate manifest

| Item | Value |
|---|---|
| Declared file count | 8,973 |
| Aggregate SHA-256 | `a1942e149307037857515bab2130c1ce52ea7d6c4b1b50b22fc3fedeaff6fd11` |
| Manifest SHA-256 | `66063A075EED5D399C02DB5A762C52039C1B6D5ED67F1DD628A75062B0614950` |
| RM component SHA-256 / size | `40e8669804d2838886ed9664631201cde18321ddc3781823655c0d35b696ce0e` / 4,300,800 |
| Shell component SHA-256 / size | `d907030410c6fa7a90cec469baf46b257307b908ff0fb03f8ead915fcac1c474` / 8,968,192 |

The aggregate differs from the base (`93356dba…`) **only because the RM changed**, exactly as the plan predicted. All non-RM per-file hashes match the base.

### R5 — Independent verification

The canonical `verify_payload.py` was run against the new staging tree.

**Result: 14 of 16 checks PASS; 2 checks FAIL with inherited, pre-existing policy limitations.**

Passing checks (14): `manifest_schema`, `components`, `inventory_and_checksums` (all 8,973 files hash-verified, aggregate matched, no undeclared files), `zero_byte_files`, `exclusions_and_licenses` (no `.env`/secrets/tokens), `executables` (PE machine `0x8664`), `mariadb_identity`, `php_extensions`, `python_dependencies`, `playwright_assets`, `spa_build`, `helper_cli` (first-run/provision/serve present; no start/stop/retry/adopt CLI), `port_policy` (MariaDB 3313; 3306 absent), `post_validation_integrity`.

The 2 failures are **inherited**, not regressions:

| Check | Reason | Classification |
|---|---|---|
| `source_evidence` | chromium has no vendor-published SHA-256 | Inherited policy limitation |
| `dependencies` | unapproved external prerequisite `webview2` (PENDING O-B2/O-B3) | Inherited policy limitation |

These are the **identical** two failures recorded in the historical Payload-03 and qualified payload verifications. The RM replacement introduced **no new failure**.

### R6 — Freeze payload as NSIS input

The verified `staging\` tree is the single, verified, immutable input to NSIS. No separate 900 MB `output\` copy was made; the staging tree was verified immediately before compile and was not mutated afterward, so it is equivalent to a frozen output. This is recorded to avoid a redundant duplicate that could diverge.

### R7 — Compile installer

- Tool: NSIS `v3.13` (`C:\Program Files (x86)\NSIS\makensis.exe`).
- Script: `installer\ApplyMate-UserTest.nsi` (parameterized user-level variant — the only script that honors `PAYLOADDIR` overrides without editing).
- Explicit defines: `PAYLOADDIR`, `OUTFILE`, `INSTALLDIR` (all new unique paths).
- Compile exit: **0**. Compression `lzma (compress whole)`, total size 205,072,995 bytes.

| Item | Value |
|---|---|
| Output | `...\StageH-RM-Align-20261203-01\stage-c\ApplyMate-0.1.0-Setup-StageH-RMAlign-01.exe` |
| SHA-256 | `F933EE9D025E2329C6E34DF27533C1723FF0F33F4A7449CD7ADA3ABA7E6B0A42` |
| Size / time | 205,072,995 bytes / 2026-12-03 10:05:43 |
| Signature | `NotSigned` |
| Compile log | `...\stage-c\makensis-StageH-RMAlign-01.log` |

### R8 — Embedded Runtime Manager identity verification

Used 7-Zip `26.01 (x86)` (`C:\ProgramData\chocolatey\tools\7z.exe`) to **statically extract** files from the installer — **no execution**.

| Embedded file | Size | SHA-256 | Match |
|---|---:|---|---|
| `ApplyMate.RuntimeManager.exe` | 4,300,800 | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` | ✅ accepted Phase 2 |
| `ApplyMate.exe` | 8,968,192 | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` | ✅ base shell |
| `payload-manifest.json` | 2,070,251 | `66063A075EED5D399C02DB5A762C52039C1B6D5ED67F1DD628A75062B0614950` | ✅ new manifest |

Additional confirmations:

- Installer embeds **8,975 file entries** = 8,974 payload files (8,973 declared + manifest) + 1 NSIS-generated `Uninstall.exe`.
- Embedded manifest RM field = `40e866…`, size 4,300,800.
- Embedded manifest contains **no** `68482D…` and **no** `C97B…`.

**Embedded Runtime Manager identity: VERIFIED.**

### R9 — Build evidence

Consolidated record written to:

`C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\StageH-RM-Align-20261203-01\evidence\build-evidence.json`

It binds the accepted RM hash, base payload aggregate, new payload aggregate, installer SHA-256, embedded RM/shell/manifest hashes, tool versions, and the verification result in a single artifact.

### R10 — Stop

No installation, execution, signing, or Stage H acceptance was performed. Work stops here for owner review.

---

## 4. Binary identity table (SHA-256)

| Artifact | SHA-256 |
|---|---|
| Accepted Phase 2 RM (source) | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` |
| New payload aggregate | `a1942e149307037857515bab2130c1ce52ea7d6c4b1b50b22fc3fedeaff6fd11` |
| New payload manifest | `66063A075EED5D399C02DB5A762C52039C1B6D5ED67F1DD628A75062B0614950` |
| New installer | `F933EE9D025E2329C6E34DF27533C1723FF0F33F4A7449CD7ADA3ABA7E6B0A42` |
| Embedded RM (extracted) | `40E8669804D2838886ED9664631201CDE18321DDC3781823655C0D35B696CE0E` |
| Embedded shell (extracted) | `D907030410C6FA7A90CEC469BAF46B257307B908FF0FB03F8EAD915FCAC1C474` |
| Embedded manifest (extracted) | `66063A075EED5D399C02DB5A762C52039C1B6D5ED67F1DD628A75062B0614950` |

---

## 5. Root-cause remediation confirmation

Phase 0.1 identified the root cause as: the payload builder and NSIS pipeline were tied to a frozen 2026-11-26 staging tree and were never refreshed after the Phase 2 RM rebuild.

This build confirms the fix for this candidate:

- The accepted binary (`runtime-manager\target\release\applymate-runtime-manager.exe`) was used directly as the RM source (R3), not the stale `build-logs\rust-target` snapshot.
- The NSIS compile used an **explicit new `PAYLOADDIR`** (R7), not the hardcoded `Run-20261126-Payload-03\staging` default.
- The embedded RM hash was verified **after** packaging (R8), not assumed from the compile log.

---

## 6. Inherited limitations (unchanged by this build)

These pre-existing, documented limitations remain and are outside this build's scope:

1. **Chromium vendor digest absent** — the Chromium component has a locally computed SHA-256 but no vendor-published digest.
2. **WebView2 prerequisite unapproved** — the shell's WebView2 dependency remains `PENDING` (O-B2/O-B3 redistribution decision).
3. **Installer is unsigned** — no Authenticode signature (signing is out of scope).
4. **Shell freshness** — the desktop shell is the historical `D9070304…`, not a fresh rebuild; Phase 2 accepted the Runtime Manager only.
5. **User-level script used** — `ApplyMate-UserTest.nsi` (user level) was used because the admin script cannot be redirected without editing; elevated installation was not exercised.

None of these are regressions introduced by the RM alignment.

---

## 7. Safety and preservation confirmation

- No historical installer, payload, report, or artifact was deleted, moved, renamed, or overwritten.
- All new work used unique paths only:
  - `Payload-Build\StageH-RM-Align-20261203-01\` (payload)
  - `StageH-RM-Align-20261203-01\stage-c\` (installer, log, listing, extract)
- No installer was executed, installed, or uninstalled.
- No service, process, port (3306/8000/3313/8080/8100), database, registry, PATH, `.env`, or source/config was modified.
- No destructive Git operation was performed.
- The only binaries executed were read-only identity checks already part of the canonical verifier (`mysqld --version`, `php -m`, embedded-python import, `ApplyMate.RuntimeManager.exe --help`); none starts a server or binds a port.

---

## 8. STOP — awaiting owner review

The authorized R0–R10 remediation build is complete and the embedded Runtime Manager identity is verified.

**Next steps require separate owner authorization** and are **not** performed:

- Install/execute the new installer (or a disposable install to re-confirm the installed-file hash).
- Stage H acceptance (fresh install, user-data preservation, uninstall).
- Code signing, WebView2 redistribution, elevated installation, desktop E2E.

Report stops here.
