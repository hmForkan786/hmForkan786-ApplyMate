# ApplyMate Protected Baseline — R32

**Status:** ACCEPTED — CURRENT PROTECTED BASELINE  
**Owner decision:** Option A — Accept Current Baseline  
**Decision reference:** R31 — `project-management/reports/Stage-3C-5X-P4-R31-Protected-Baseline-Change-Review-Owner-Approval.md`  
**R31 assessment verdict:** `READY_FOR_OWNER_DECISION`  
**Baseline acceptance timestamp:** `2026-11-25T11:26:59.3265470+06:00`  
**Recorded by:** R32 documentation-only phase

This document is the authoritative record of the protected baseline accepted by the owner. It does **not** authorize provisioning, `first-run --execute`, process lifecycle actions, database operations, or R29 retry.

---

## 1. Decision record

The owner explicitly selected **R31 Option A — Accept Current Baseline**.

The decision accepts the currently documented Windows environment, as established by R30 and reviewed by R31, as the new protected baseline for future ApplyMate isolated testing readiness.

Recorded consequences:

- R30 verdict `BASELINE CHANGED` is superseded for baseline-adoption purposes by this owner acceptance.
- R29 remains `BLOCKED`; this document does not reauthorize it.
- Historical R28–R31 reports remain unchanged and are evidence records, not replaced documents.
- R11 is accepted as protected **at rest**, not as an active helper.
- Port `3306` is accepted as an external protected XAMPP-associated resource, not an ApplyMate resource.
- The R16 isolated installation remains approved but unprovisioned.

---

## 2. Protected resource inventory

| Resource | Accepted classification | Identity / state | Notes |
|---|---|---|---|
| R11 installation | `PROTECTED_AT_REST — NOT_ACTIVE` | Path `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe`; SHA-256 `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` | Historical helper PID `15988` is absent. Do not describe R11 as an active helper. |
| R11 helper process | Inactive | No process found at R30/R31 evidence time | Historical PID `15988`, parent `15608`, and TID `1520` ownership are historical only. |
| R11 named pipes | Absent | `ApplyMate.RuntimeManager.a304d6e20cea167d`; `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` | Not required to exist for the accepted baseline. Do not create or connect to them. |
| R11 mutex | Absent | `Local\ApplyMate.RuntimeManager.a304d6e20cea167d` | Historical owner PID `15988`, TID `1520` is not current. Do not acquire or create it. |
| Port `3306` listener | `PROTECTED_EXTERNAL_XAMPP_RESOURCE` | PID `8044`; `mysqld.exe`; parent `xampp-control.exe` PID `6608`; listening `::`; start `2026-11-25T04:54:04Z`; owner `OFFICE-DESKTOP\Admin`; SID `S-1-5-21-2084447576-299464282-1451329343-1001` | XAMPP-associated by process/parent evidence. Exact executable path, hash, and version unavailable under current token. |
| Historical port `3306` PID `6948` | Historical only | Previously XAMPP-associated `mysqld.exe`; absent at R29/R30 | Replacement cause and exact exit event: `UNKNOWN`. Do not attribute to ApplyMate. |
| R16 isolated installation | `UNCHANGED — UNPROVISIONED` | Root `C:\ApplyMate-Integration-Test\R16-Isolated\`; Install ID `45f25f78443b8524`; Install ID SHA-256 `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0` | Datadir empty; state contains `install.id` only; no token, runtime state, helper log, identity record, or secrets directory. |
| R16 MariaDB config | Protected configuration | `appdata\mariadb\my.ini`; SHA-256 `90A225CA3A9F0CB240479DDA1F5E62F252E5DC613E95304B3040E5FE97CE1449`; `bind-address=127.0.0.1`; `port=3313`; approved datadir and basedir | Do not modify. |
| R16 packaged initializer | Protected artifact | `mariadb-install-db.exe` SHA-256 `736EF1E33603703749989A031EE5D6858CE85BD9C3B0942FC1125C170B7C7AC4`; PE `0x8664`; version metadata `10.11.20` | Not executed by R32. |
| R27 Runtime Manager artifact | Protected build artifact | Path `C:\Users\Admin\AppData\Local\Temp\opencode\r27-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe`; SHA-256 `DD04B9465F4269485770AC614EE83739A35B972CF80A9DF24627543250140CC6`; PE `0x8664` | Do not rebuild, replace, patch, or copy over an installed executable. |
| R8 installation | Protected | Last verified R29 hash `73CC0095281D5219E48DE57E24B7037F4F925A4B5812E4354D8FF69D569771E9` | Not launched or modified. R30 did not re-hash R8. |
| XAMPP | External, outside ApplyMate control | Port `3306` listener parent `xampp-control.exe` PID `6608` | Do not modify, control, or attribute ApplyMate ownership. |
| Port `3313` | Isolated target | `0` listeners at R28/R29/R30 evidence | Reserved for the approved R16 isolated MariaDB target. |
| Port `3307` | Out-of-scope observed port | `0` listeners at R28/R29 evidence | Not an ApplyMate target in R29. |

---

## 3. Active versus inactive protected resources

- **R11 is protected at rest, not active.** Its executable and installation are protected; the helper process, named pipes, and mutex are inactive/absent under the accepted baseline.
- **Port `3306` is active but external.** It is a live XAMPP-associated listener protected from ApplyMate interaction.
- **R16 is approved but unprovisioned.** No MariaDB server, token, runtime state, helper log, or credential set exists under the approved root.

Historical process IDs are not current identities. A future check must identify resources from current metadata, not from PID memory alone.

---

## 4. Accepted isolation rules

These are the accepted baseline rules resulting from the owner's Option A decision:

1. R16 remains the only approved ApplyMate provisioning target.
2. Port `3306` is an external protected resource.
3. ApplyMate must never stop, restart, reconfigure, or connect to the port `3306` listener.
4. Port `3313` remains the isolated MariaDB target.
5. XAMPP remains outside ApplyMate's control.
6. R11 and R8 installations and executable files remain protected.
7. R11 helper process, named pipes, and mutex are not assumed to be running or present.
8. Any unexpected process identity or resource mismatch must stop the operation.
9. Process identification must use verified executable identity and available metadata, not process names alone.
10. No automatic cleanup or destructive rollback is permitted after partial provisioning.

These rules are now part of the accepted baseline protection contract. They do not themselves authorize execution.

---

## 5. Evidence references

- `project-management/reports/Stage-3C-5X-P4-R28-Isolated-First-Run-CLI-Read-Only-Preflight-Acceptance.md` — read-only first-run preflight PASS and prior protected-state baseline.
- `project-management/reports/Stage-3C-5X-P4-R29-Authorized-Live-First-Run-Provisioning-Acceptance.md` — Stage 0 BLOCKED; `--execute` not run.
- `project-management/reports/Stage-3C-5X-P4-R30-Protected-Baseline-Investigation-Reauthorization-Assessment.md` — `BASELINE CHANGED`; current protected-resource identity and limitations.
- `project-management/reports/Stage-3C-5X-P4-R31-Protected-Baseline-Change-Review-Owner-Approval.md` — owner decision package; `READY_FOR_OWNER_DECISION`.
- `project-management/reports/Stage-3C-5X-P4-R8-R12-R11-Live-Lifecycle-Acceptance.md` — historical R11 helper identity and protection evidence.
- `project-management/reports/Stage-3C-5X-P4-R8-R11-Targeted-Lifecycle-Correction.md` — preserved singleton, graceful-shutdown, and no-force-kill protections.
- `project-management/reports/Stage-3C-5X-P4-Controlled-Live-Runtime-Acceptance.md` — earlier XAMPP port `3306` protection evidence.

---

## 6. Limitations and revalidation requirements

### Accepted limitations

- R32 performed **no live baseline revalidation**. Values here are adopted from R30/R31 evidence and the owner's Option A decision.
- Port `3306` PID `8044` is a documented current identity, not a permanent identity. Future checks must identify the listener using current executable path, hash, owner, parent process, and other available metadata.
- The executable path, version, and SHA-256 of PID `8044` were unavailable under the current token. If stronger identity is required, it must be obtained by a separately authorized read-only method.
- Historical PID `6948` replacement cause remains `UNKNOWN`.
- R11 helper exit cause and timing remain unknown; absence is accepted as the baseline state, not explained.
- A fresh full-tree digest for R16 was not computed by R30/R32. R30 used targeted hashes and listings only.
- R8 was not re-hashed by R30/R32; its last recorded hash is from R29.

### Revalidation requirements

Before any future provisioning authorization:

1. Perform a fresh Stage 0-style read-only verification of all accepted baseline values.
2. Reverify the R27 artifact path, hash, and x64 PE identity; never rebuild or replace it.
3. Reverify R16 Install ID, config, state listing, empty datadir, and absence of partial provisioning artifacts.
4. Reverify port `3313` is free and port `3306` is identified by current metadata, not by the historic PID.
5. Reverify R11 executable hash and the accepted inactive state; treat unexpected helper process, pipes, or mutex as a mismatch requiring stop and reassessment.
6. Reverify R8 executable hash and confirm R11/R8 installations were not modified.
7. Confirm no unexpected Runtime Manager process, R20/R16 singleton, pipe, or service exists.
8. Re-run the default read-only first-run preflight under a future explicit authorization before any `--execute` is considered.
9. Stop on any identity, path, hash, configuration, port, ownership, or partial-state mismatch.
10. Never perform automatic cleanup, destructive rollback, process termination, database connection, or XAMPP modification after a mismatch.
