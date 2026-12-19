# Stage 3C-5X-P4-R29 — Authorized Live First-Run Provisioning Acceptance

**Final verdict: BLOCKED** — Stage 0 failed. The protected R11 helper PID `15988` was absent, its named pipes and mutex were absent, and the port `3306` listener PID had changed from `6948` to `8044`. The authorized `--execute` command was **not** run. No provisioning or MariaDB initialization was performed.

Date: 2026-11-25  
Stage 0 fast snapshot: `2026-11-25T11:03:28.0271748+06:00`  
Protected-resource recheck: `2026-11-25T11:03:54.4540339+06:00`  
Execution: **not attempted**

---

## 1. Final verdict

`BLOCKED`

R29 stopped at the mandatory Stage 0 pre-execution gate. The approved R16 installation identity, artifact, configuration, and initial datadir state still matched R28, but a protected-process safety check failed. Under the authorization terms, this requires an immediate stop before `--execute`, with no repair or modification of the target.

The installation remains in its pre-provisioning state: `install.id` only, empty datadir, no token, no runtime state, no helper log.

---

## 2. R28 report review

Reviewed:

```text
project-management/reports/Stage-3C-5X-P4-R28-Isolated-First-Run-CLI-Read-Only-Preflight-Acceptance.md
```

R28 recorded **PASS** for the default read-only preflight:

```text
first-run mode=preflight result=preflight_passed state=initialization_eligible state_class=preservable_install_id identity=record_deferred datadir=empty blocker=none state_provision=false initializer=false
```

R28 also recorded:

- PID `15988` present as `ApplyMate.RuntimeManager.R11.exe`.
- R11 pipes `ApplyMate.RuntimeManager.a304d6e20cea167d` and `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` present.
- R11 mutex `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` owned by PID `15988`.
- Port `3313` free.
- Port `3306` listener PID `6948`.
- Empty datadir and only `install.id` in state.

Those R28 safety conditions are no longer fully present at R29 Stage 0.

---

## 3. R27 artifact hash and architecture verification

| Check | Result |
|---|---|
| Path | `C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Exists | Yes |
| SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` |
| Expected SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` |
| Match | **Yes** |
| Length | `4,088,832` bytes |
| PE architecture | `0x8664` (Windows x64) |
| Rebuilt or patched | **No** |
| Executed | **No** |

Packaged MariaDB components were also read-only verified:

| Component | Evidence |
|---|---|
| `mariadb-install-db.exe` | SHA-256 `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4`; PE `0x8664`; x64 |
| `mysqld.exe` | SHA-256 `A5AFB817D7EBE276CD8896CC446D37BC26F7AB6C5D2F4D16FD123C8550276764`; PE `0x8664` |
| `mysql_config.pl` | `my $version = '10.11.20';` |
| R16 binary | SHA-256 `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` — unchanged |
| R11 binary | SHA-256 `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` — unchanged |
| R8 binary | SHA-256 `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` — unchanged |

---

## 4. Stage 0 pre-execution evidence

### Identity and configuration — passed

| Check | Result |
|---|---|
| Approved root exists | Yes: `C:\ApplyMate-Integration-Test\R16-Isolated` |
| Install ID | `install_id=45f25f78443b8524` |
| Install ID SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` — matches |
| Config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` — unchanged |
| `bind-address` | `127.0.0.1` — passed |
| `port` | `3313` — passed |
| `datadir` | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` — passed |
| `basedir` | `C:\ApplyMate-Integration-Test\R16-Isolated\install\runtime\mariadb` — passed |
| Datadir entries | `0` — expected initial state |
| State files | `install.id` only; `control.token`, `runtime.json`, `helper.log`, identity record, and secrets directory absent |

### Safety checks — failed

| Check | R28 baseline | R29 Stage 0 | Result |
|---|---|---|---|
| PID `15988` | Present, R11 helper | **Absent** | **FAILED** |
| Any `ApplyMate.RuntimeManager.R11.exe` process | PID `15988` | None | **FAILED** |
| R11 pipe `ApplyMate.RuntimeManager.a304d6e20cea167d` | Present | Absent | **FAILED** |
| R11 AppKey pipe | Present | Absent | **FAILED** |
| R11 mutex `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` | Owned by PID `15988` | Absent (`open_status=0x00000002`) | **FAILED** |
| R20 singleton mutexes | Absent | Absent | Passed |
| Port `3313` | `0` listeners | `0` listeners | Passed |
| Port `3307` | `0` listeners | `0` listeners | Passed |
| Port `3306` listener | PID `6948` | PID `8044` | **Changed externally** |
| PID `6948` | Present | Absent | Changed externally |
| Services matching ApplyMate/R16/R20/MariaDB/MySQL | None | None | Passed |
| Unexpected R16 runtime process | None | None | Passed |

The only R16 command-line match during evidence collection was the evidence-collection PowerShell process itself (PID `14036`), whose command line contained the approved root path; it was redacted in the evidence and is not a Runtime Manager process.

### Evidence-collection note

An initial combined Stage 0 snapshot command exceeded the harness timeout (`600 s`, exit `143`) and was terminated before producing output. It was read-only with respect to the installation and did not run the Runtime Manager. The fast Stage 0 snapshot and protected-resource recheck above were then completed successfully.

---

## 5. Exact live command and exit code

Authorized command (prepared but **not executed**):

```powershell
& 'C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe' first-run --isolated-root 'C:\ApplyMate-Integration-Test\R16-Isolated' --execute
```

| Field | Result |
|---|---|
| Executed | **No** |
| Start timestamp | N/A |
| Completion timestamp | N/A |
| Process exit code | N/A — no process launched |
| Stdout / stderr | N/A |
| Retry | None |

The command was not run more than once; it was not run at all.

---

## 6. MariaDB datadir initialization evidence

No MariaDB initialization was performed.

| Check | Result |
|---|---|
| Initializer process launched | **No** |
| Datadir entries at Stage 0 | `0` |
| Datadir entries at stop | `0` |
| Expected system files | Not applicable — initialization did not occur |
| Writes outside approved root | None by R29 |
| XAMPP / foreign datadir used | **No** |
| Port `3306` process stopped/restarted/modified | **No** |
| Credentials exposed | **No** |

The packaged initializer was verified by hash, architecture, and version metadata, but was not executed.

---

## 7. Before/after installation state comparison

No R29 mutation occurred, so the R16 installation state is unchanged from R28 and from the R29 Stage 0 snapshot.

| Evidence | R28 after | R29 Stage 0 / stop | Result |
|---|---|---|---|
| Install ID content | `install_id=45f25f78443b8524` | Same | Unchanged |
| Install ID SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` | Same | Unchanged |
| Config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` | Same | Unchanged |
| State files | `install.id` only | Same | Unchanged |
| `control.token` | Absent | Absent | Not created |
| `runtime.json` | Absent | Absent | Not created |
| `helper.log` | Absent | Absent | Not created |
| `mariadb-identity.json` | Absent | Absent | Not created |
| `secrets` directory | Absent | Absent | Not created |
| Datadir entries | `0` | `0` | Unchanged |
| R16 binary hash | `03C61A…2E378` | Same | Unchanged |

The only observed differences from R28 are in protected external process/port state listed in section 4, which caused the block.

---

## 8. Install ID preservation evidence

| Evidence | Value |
|---|---|
| Path | `C:\ApplyMate-Integration-Test\R16-Isolated\state\install.id` |
| Content | `install_id=45f25f78443b8524` |
| Length | `28` bytes |
| Last write UTC | `2026-11-24T09:59:59.5261624Z` |
| SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| Modified by R29 | **No** |
| Regenerated or replaced | **No** |

No credential, token, or identity generation path was invoked.

---

## 9. Safe control-token and runtime-state verification

| Artifact | Stage 0 / stop | Evidence handling |
|---|---|---|
| `control.token` | Absent | No value exists; nothing printed or recorded |
| `runtime.json` | Absent | No runtime state exists |
| `helper.log` | Absent | No helper log exists |
| `runtime-state.v2` | Absent | No runtime state exists |
| `mariadb-identity.json` | Absent | No identity record exists |
| `secrets` directory | Absent | No secrets exist |
| Secret hashes | N/A | Withheld by design; no secret material captured |

No control token was generated, no secret was written, and no token value appears in evidence or this report.

---

## 10. Protected process and port observations

| Resource | Observation |
|---|---|
| PID `15988` | Absent at `11:03:28` and rechecked absent at `11:03:54` |
| R11 process image | No `ApplyMate.RuntimeManager.R11.exe` process present |
| R11 binary | Hash unchanged: `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| R11 named pipes | Absent |
| R11 mutex | Absent |
| R11 installation | Not modified by R29 |
| R8 installation | Not modified by R29; binary hash unchanged |
| Port `3306` | One listener, PID `8044`, `mysqld.exe`, address `::`, account `OFFICE-DESKTOP\Admin`, SID `S-1-5-21-2084447576-299464282-1451329343-1001`; image path not readable with current token |
| Port `3306` PID `6948` | Absent |
| Port `3313` | `0` listeners |
| Port `3307` | `0` listeners |
| XAMPP | Not touched |
| Backups / protected jobs | Not accessed or modified |
| Git state | Not changed by execution; no commit, stage, reset, stash, push, or ref operation performed |

PID `15988` was not signalled, terminated, attached to, communicated with, or replaced by R29. The port `3306` listener was not connected to, stopped, restarted, or reconfigured by R29.

---

## 11. Warnings, failures, or partial state

**Stage 0 failure:**

- Required protected process PID `15988` was absent.
- R11 pipes and mutex were absent.
- Port `3306` listener changed from PID `6948` to PID `8044`.

**No partial provisioning:**

- No first-run execution occurred.
- No state files were created.
- No datadir files were created.
- No MariaDB process was launched by R29.
- No retry, cleanup, rollback, or repair was attempted.
- The installation is classified as **unchanged**, not partially provisioned and not accepted.

**Evidence-collection warning only:** the initial combined snapshot timed out and was terminated; the subsequent fast snapshot completed and supplied the Stage 0 evidence used for this decision.

---

## 12. Explicit confirmation that no protected resource was modified

Confirmed:

- No protected resource was modified by any R29 action.
- The authorized `--execute` command was not run.
- No Runtime Manager binary was executed.
- No MariaDB initializer was executed.
- No database connection was made.
- No Laravel, Worker, service, or unrelated process was started or stopped.
- No credential, token, runtime state, helper log, pipe, or singleton was created.
- No write occurred outside the approved R16 root, except evidence files written under `C:\Users\Admin\AppData\Local\Temp\opencode\r29-evidence\` and this required report.
- PID `15988` was not touched; its absence and the port `3306` PID change were observed external conditions and are the reason for BLOCKED.

---

## Narrowly scoped next action

Do **not** retry R29 in its current form. First, investigate out-of-band why the protected R11 helper PID `15988`, its pipes/mutex, and the original port `3306` listener PID `6948` are no longer present. Re-establish and document the approved baseline, then issue a fresh explicit authorization for Stage 0 re-gating. R29 does not authorize any repair of those protected resources.
