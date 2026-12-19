# Stage 3C-5X-P4-R32 — Protected Baseline Adoption & R29 Reauthorization Readiness

**Final verdict: `BASELINE_ADOPTED_REAUTHORIZATION_REVIEW_READY`**

Date: 2026-11-25  
Baseline acceptance timestamp: `2026-11-25T11:26:59.3265470+06:00`  
Phase type: documentation-only. No live revalidation, provisioning, or runtime action was performed.

---

## 1. Final verdict

`BASELINE_ADOPTED_REAUTHORIZATION_REVIEW_READY`

The owner explicitly selected **R31 Option A — Accept Current Baseline**. R32 records that decision and adopts the current documented protected environment as the new authoritative baseline.

This verdict means:

- The protected baseline has been adopted.
- The R29 reauthorization readiness review is ready for an owner decision.
- R29 is **not** authorized by this report.
- `first-run --execute` remains prohibited until a separate explicit owner authorization is issued.

R29 remains `BLOCKED` with respect to live execution.

---

## 2. Explicit owner decision

| Field | Value |
|---|---|
| Decision | Option A — Accept Current Baseline |
| Reference assessment | R31 — `READY_FOR_OWNER_DECISION` |
| Reference report | `project-management/reports/Stage-3C-5X-P4-R31-Protected-Baseline-Change-Review-Owner-Approval.md` |
| Decision source | Owner instruction in the R32 phase request |
| Decision timestamp recorded | `2026-11-25T11:26:59.3265470+06:00` |
| Effect | Accepts the currently documented protected environment as the new baseline |
| Does not effect | Does not authorize provisioning, process lifecycle operations, database operations, MariaDB startup, or R29 retry |

The owner's Option A decision accepts the protected-resource state documented by R30/R31, including inactive R11 runtime objects and the current external XAMPP-associated port `3306` listener.

---

## 3. Baseline adoption evidence

Authoritative baseline document created:

```text
project-management/baselines/ApplyMate-Protected-Baseline-R32.md
```

Evidence chain reviewed and preserved unchanged:

| Evidence | Role |
|---|---|
| R27 report | Explicit first-run CLI entrypoint implemented and offline-validated; no live provisioning |
| R28 report | Read-only first-run preflight PASS; prior protected baseline recorded |
| R29 report | Stage 0 BLOCKED; authorized `--execute` not run; installation unchanged |
| R30 report | `BASELINE CHANGED`; current protected-resource identity and limitations documented |
| R31 report | Owner decision package; `READY_FOR_OWNER_DECISION` |
| R32 owner decision | Option A — Accept Current Baseline |

No R28–R31 report was overwritten or amended.

### Adopted baseline facts

- R11: `PROTECTED_AT_REST — NOT_ACTIVE`.
- R11 executable SHA-256: `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC`.
- R11 historical helper PID `15988`: absent.
- R11 named pipes: absent.
- R11 mutex: absent.
- Port `3306`: `PROTECTED_EXTERNAL_XAMPP_RESOURCE`.
- Current listener: PID `8044`, `mysqld.exe`, parent `xampp-control.exe` PID `6608`, start `2026-11-25T04:54:04Z`.
- Historical PID `6948` replacement cause: `UNKNOWN`.
- R16: `UNCHANGED — UNPROVISIONED`.

---

## 4. R11 and port `3306` protection rules

### R11

Accepted classification: `PROTECTED_AT_REST — NOT_ACTIVE` as recorded in the baseline document, meaning:

- R11 executable file and installation are protected.
- Expected hash is `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC`.
- Historical PID `15988` is not a current identity.
- Helper process, named pipes, and mutex are not assumed to be running or present.
- R11 must not be launched merely to recreate the old PID or named objects.

### Port `3306`

Accepted classification: `PROTECTED_EXTERNAL_XAMPP_RESOURCE`.

- ApplyMate must never stop, restart, reconfigure, or connect to the listener.
- XAMPP remains outside ApplyMate control.
- PID `8044` is a documented current identity, not a permanently stable identity.
- Future checks must identify the listener by executable path, hash, owner, parent process, and available metadata rather than PID alone.
- The exact executable path and hash were unavailable in R30; that limitation remains.
- Historical PID `6948` replacement cause remains `UNKNOWN` and must not be attributed to ApplyMate.

The full accepted rule set is recorded in `project-management/baselines/ApplyMate-Protected-Baseline-R32.md` section 4.

---

## 5. R16 identity

| Field | Value |
|---|---|
| Approved root | `C:\ApplyMate-Integration-Test\R16-Isolated\` |
| Status | `UNCHANGED — UNPROVISIONED` |
| Approved Install ID | `45f25f78443b8524` |
| Install ID SHA-256 | `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` |
| R27 artifact path | `C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| R27 artifact SHA-256 | `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` |
| R27 artifact PE | `0x8664` |
| Config SHA-256 | `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449` |
| Config `bind-address` | `127.0.0.1` |
| Config `port` | `3313` |
| Datadir | `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` |
| Datadir entries | `0` at R30 evidence time |
| State files | `install.id` only at R30 evidence time |
| `control.token` | Absent |
| `runtime.json` | Absent |
| `helper.log` | Absent |
| `mariadb-identity.json` | Absent |
| `secrets` directory | Absent |

R32 did not re-read or modify the R16 installation. These values are carried forward from R28–R30 evidence and adopted by the owner's decision.

---

## 6. R29 historical blocker

R29 was authorized for a single exact `first-run --isolated-root "C:\ApplyMate-Integration-Test\R16-Isolated" --execute` command, but Stage 0 failed before execution.

| Blocker | R28 expectation | R29 observation |
|---|---|---|
| R11 helper PID `15988` | Present | Absent |
| R11 named pipes | Present | Absent |
| R11 mutex | Owned by PID `15988` | Absent |
| Port `3306` listener PID | `6948` | `8044` |

R29 correctly stopped before `--execute`. No Runtime Manager process was run, no MariaDB initializer was launched, no state file was created, and no protected resource was modified.

The Option A decision changes the accepted baseline but does not erase the R29 blocker record. A future attempt must satisfy a fresh Stage 0 gate under the newly adopted baseline.

---

## 7. R29 reauthorization readiness assessment

### 7.1 Baseline accepted

- The owner accepted the current documented protected environment under R31 Option A.
- The accepted values are recorded in `project-management/baselines/ApplyMate-Protected-Baseline-R32.md`.
- R11 is accepted as inactive/protected-at-rest.
- Port `3306` is accepted as an external protected XAMPP-associated listener.

### 7.2 Technical prerequisites previously verified

The following were verified historically and remain useful readiness evidence:

- R27 CLI route implemented with default read-only preflight and mutation only via literal `--execute`.
- R27 artifact hash `DD04B946…40CC6`, length `4,088,832`, PE `0x8664`.
- R28 default preflight PASS with `preflight_passed` / `initialization_eligible`.
- R16 Install ID, config, datadir, and state classification matched the approved isolated installation.
- Packaged initializer `mariadb-install-db.exe` hash `736EF1E3…7AC4`, PE `0x8664`, MariaDB version metadata `10.11.20`.
- R29 Stage 0 correctly stopped with no execution and no state change.
- R30 identified and documented the changed protected baseline.
- R31 prepared the owner decision package without selecting an option.

### 7.3 Conditions requiring fresh verification

The following must be freshly verified in any future R29 attempt:

1. R27 artifact still exists at the exact expected path with SHA-256 `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6` and PE `0x8664`.
2. R27 artifact has not been rebuilt, replaced, patched, or copied over an installed executable.
3. R16 root is exactly `C:\ApplyMate-Integration-Test\R16-Isolated`.
4. Install ID content and SHA-256 match the approved values byte-for-byte.
5. Authoritative MariaDB config hash and required values are unchanged: `bind-address=127.0.0.1`, `port=3313`, approved datadir and basedir.
6. Datadir remains empty and state contains only `install.id`.
7. `control.token`, `runtime.json`, `helper.log`, identity record, and secrets directory remain absent.
8. Port `3313` is free; no isolated MariaDB server or initializer is already running.
9. Port `3306` listener is identified by current executable path, hash where available, owner, parent process, and address — not by historical PID `8044` alone.
10. Port `3306` remains external to ApplyMate and untouched.
11. R11 executable hash matches `22F08578…BB51EC`; R11 remains accepted as inactive/protected-at-rest.
12. Unexpected R11 helper process, pipes, or mutex are treated as a mismatch requiring stop and reassessment.
13. R8 installation and executable hash remain protected and unmodified.
14. No unexpected Runtime Manager process, R20/R16 singleton, pipe, or service exists.
15. Protected resources, XAMPP, backups, protected jobs, and unrelated project files remain untouched.
16. The default read-only `first-run` preflight passes again under the future authorization before any `--execute` is considered.
17. No secret material is printed or recorded in any future evidence.

### 7.4 Additional authorization still required

The owner's Option A baseline acceptance is **not** an R29 execution authorization.

A new, separate explicit owner authorization is required before running:

```powershell
& 'C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe' first-run --isolated-root 'C:\ApplyMate-Integration-Test\R16-Isolated' --execute
```

Until that authorization is issued, R29 remains `BLOCKED`.

---

## 8. Remaining technical checks

No live checks were performed during R32. Under a future authorization, the remaining technical checks are:

- Fresh R27 artifact identity and PE verification.
- Fresh R16 identity, config, datadir, and state verification.
- Fresh port and protected-resource inventory.
- Fresh R11/R8 installation verification under the accepted inactive/protected-at-rest rules.
- Fresh read-only first-run preflight.
- Fresh confirmation that port `3306` belongs to the current external XAMPP-associated listener and is not an ApplyMate process.
- Fresh confirmation that no partial provisioning state exists.
- Fresh confirmation that no secret-bearing output is produced.

Any mismatch must stop before `--execute`, with no repair, cleanup, rollback, process action, or database operation.

---

## 9. Explicit statement: no live provisioning authorization granted

R32 does **not** grant live provisioning authorization.

R32 does **not** authorize:

- R29 retry.
- `first-run --execute`.
- MariaDB initialization or startup.
- Laravel or Worker startup.
- Database connection or credential creation.
- Process lifecycle action.
- Pipe or mutex creation.
- XAMPP modification.
- R16 file modification.
- R27 executable modification.

The only effect of R32 is baseline adoption and readiness documentation.

---

## 10. Documentation-only confirmation

Confirmed:

- R32 inspected the existing `project-management` documentation structure before writing.
- No live baseline revalidation was performed.
- No process was started, stopped, signalled, attached to, or terminated.
- R11 and R8 were not launched.
- PID `8044` and all other processes were untouched.
- No connection was made to port `3306`, `3313`, or any database.
- No pipe or mutex was created, acquired, modified, or removed.
- No credential, token, runtime state, helper log, or secret was created.
- XAMPP, R11, R8, R16, backups, protected jobs, and unrelated project files were not modified.
- The R27 executable was not rebuilt, replaced, patched, or executed.
- No ports, services, or Git state were changed; no commit, stage, reset, stash, push, or ref operation was performed.
- No cleanup, repair, migration, seeder, or destructive script was run.
- Historical R28–R31 reports were preserved unchanged.

Files created by R32:

```text
project-management/baselines/ApplyMate-Protected-Baseline-R32.md
project-management/reports/Stage-3C-5X-P4-R32-Protected-Baseline-Adoption-Reauthorization-Readiness.md
```

R29 remains `BLOCKED` until a separate explicit owner authorization is issued.
