# Stage 3C-5X-P4-R39 — Recovery Owner Decision Package

**Status: awaiting owner decision. No option is selected by R39.**

Prepared: `2026-11-25T15:02:16+06:00`  
Phase: planning and authorization documentation only  
Technical verdict in companion plan: `RECOVERY_DESIGN_REQUIRES_IMPLEMENTATION`

Companion technical report:

`project-management/reports/Stage-3C-5X-P4-R39-Controlled-Datadir-Recovery-Authorization-Execution-Plan.md`

---

## 1. Purpose

This document presents the explicit owner choices for the R34 partially provisioned ApplyMate installation. It separates recovery strategy approval from every other authorization boundary.

R39 does **not** authorize live recovery. The R34 partial installation must remain exactly as found until a separate owner decision, further explicit execution authorization, required implementation work, and a fresh Stage 0 gate are complete.

**Approved installation:** `C:\ApplyMate-Integration-Test\R16-Isolated`  
**Install ID:** `45f25f78443b8524`  
**Expected Install ID SHA-256:** `4EE369AE3C34215F0C87217D1D36072829FA6AB7BB020BDA29FA19552B2F6BC0`

---

## 2. Technical readiness summary

Current source code does not support an execution-ready datadir recovery:

- **B1 — existing partial datadir:** current `mariadb_init::ensure_uninitialized()` refuses `Partial` datadir state before launch.
- **B2 — separate recovery datadir:** current first-run request validation pins the datadir to `appdata\database`; a different target cannot be selected through the approved CLI contract.
- **Token non-read requirement:** current `classify_state()` internally calls `state::load_token()`, which reads token contents. A metadata-only recovery classification seam is required before live recovery.

Therefore, selecting B1 or B2 still requires prior offline engineering and evidence. Selecting B3 authorizes no recovery.

---

## 3. Required owner decision — choose exactly one strategy

### Option B1 — Existing Partial Datadir

**Owner decision:** Approve a future controlled initialization attempt using the existing partial datadir, only if later implementation evidence proves this safe.

Meaning:

- The existing `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\database` remains the target.
- The known `my.ini` (738 bytes) must be explicitly dispositioned before any action.
- Recovery remains blocked until the initializer/controller contract is changed to define safe handling of `Partial` datadir state.
- No source implementation is performed or authorized by this selection alone.

Preconditions before execution:

1. Offline implementation supports a bounded partial-datadir disposition.
2. Exact file-level handling of the existing `my.ini` is documented and approved.
3. Token contents are never read.
4. Install ID, control token, runtime state, and helper log remain byte-for-byte unchanged.
5. R36 diagnostic evidence is complete and redacted.
6. Fresh Stage 0 passes.
7. Separate execution authorization is signed.

Current feasibility: **conditional only; implementation required.**

---

### Option B2 — Separate Recovery Datadir

**Owner decision:** Approve a future controlled recovery using a new isolated datadir while preserving the existing partial datadir.

Meaning:

- A uniquely named recovery datadir under the approved R16 installation would be selected.
- The existing `appdata\database` partial datadir remains preserved as evidence.
- Configuration and path selection must bind only to the approved recovery target.
- No source implementation is performed or authorized by this selection alone.

Preconditions before execution:

1. Offline implementation adds an explicitly bounded recovery target mechanism.
2. All resolved paths remain under the approved R16 root and pass traversal/reparse checks.
3. Configuration references only the selected recovery target.
4. Existing partial datadir is not modified.
5. Token contents are never read.
6. Install ID, control token, runtime state, and helper log remain byte-for-byte unchanged.
7. R36 diagnostic evidence is complete and redacted.
8. Fresh Stage 0 passes.
9. Separate execution authorization is signed.

Current feasibility: **conditional only; implementation required.**

---

### Option B3 — Require Further Engineering

**Owner decision:** Do not authorize recovery until the coordinator or initializer contract is improved and separately accepted.

Meaning:

- No datadir disposition is approved.
- No file modification is approved.
- No initializer execution is approved.
- No MariaDB, Laravel, or Worker startup is approved.
- R34 evidence remains preserved.

Current feasibility: **available immediately as a no-recovery decision.**

---

## 4. Independent authorization boundaries

Each boundary is separate. Approving one does **not** approve any other. Every applicable box must be explicitly checked by the owner in a later authorization record.

| Authorization boundary | What it permits | Granted by R39? |
|---|---|---|
| Recovery strategy approval | Selection of B1, B2, or B3 only | **No** |
| Engineering implementation | Offline source/test changes to close the implementation gap | **No** |
| File modification permission | Specific creates/moves/writes inside the approved R16 root | **No** |
| Datadir disposition permission | Specific handling of the existing partial datadir or creation of a recovery target | **No** |
| Initializer execution permission | One specifically approved R36/successor initializer execution | **No** |
| Credential mutation permission | Regeneration or modification of tokens/credentials | **No — prohibited under the proposed recovery** |
| Runtime state mutation permission | Any change to `runtime.json` or other persisted state | **No** |
| MariaDB startup permission | Starting `mysqld.exe` or connecting to port `3313` | **No** |
| Database connection permission | Connecting to any database or port `3306`/`3313` | **No** |
| Laravel startup permission | Starting the Laravel application | **No** |
| Worker startup permission | Starting any Worker process | **No** |
| Protected-resource permission | Touching R11, R8, XAMPP, port `3306`, backups, or protected jobs | **No — prohibited under R32** |
| Cleanup/rollback permission | Delete, rename, repair, clean, roll back, or restore files | **No** |
| Git mutation permission | Stage, commit, reset, stash, push, or source changes | **No** |

---

## 5. Exact execution authorization requirements

A later execution authorization must state all of the following without ambiguity:

1. Selected strategy: B1, B2, or B3.
2. Exact approved target path.
3. Exact files allowed to be created, moved, copied, or modified.
4. Exact files that must remain byte-for-byte unchanged:
   - `install.id`
   - `control.token`
   - `runtime.json`
   - `helper.log`
5. Whether `control.token` contents may ever be accessed. Required answer: **no**.
6. Approved initializer artifact path and exact SHA-256.
7. Approved command and exact arguments.
8. Whether a retry is permitted. Required answer for the first attempt: **no automatic retry**.
9. Expected transient result state.
10. Expected persistent runtime state.
11. Evidence capture destinations, all inside approved evidence boundaries.
12. Stop conditions.
13. Whether MariaDB startup is approved. Default: **no**.
14. Whether Laravel or Worker startup is approved. Default: **no**.
15. Whether database connection is approved. Default: **no**.
16. Whether cleanup or rollback is approved. Default: **no**.

Silence or a generic “proceed with recovery” is not authorization.

---

## 6. Stop conditions that remain mandatory

Any of the following stops the future operation immediately:

- Install ID mismatch.
- Artifact hash or architecture mismatch.
- Unexpected port, process, service, pipe, or mutex identity.
- Invalid configuration or path containment failure.
- Datadir content mismatch.
- `control.token` access requirement not satisfied.
- Initializer spawn failure.
- Initializer nonzero exit.
- Abnormal termination.
- Diagnostic observation failure.
- Missing diagnostic where diagnostic is required.
- Post-initialization validation failure.
- Any write outside the approved R16 root.
- Unexpected credential or state mutation.
- Any protected-resource change.

On any stop:

1. Do not retry automatically.
2. Do not delete partial state.
3. Do not regenerate credentials.
4. Do not roll back automatically.
5. Preserve evidence.
6. Verify protected resources remain untouched.
7. Report accurately; do not claim recovery completed.

---

## 7. Explicit non-authorization statement

This owner decision package does **not** authorize:

- Datadir initialization.
- Datadir cleanup, replacement, deletion, or rename.
- Creation of a recovery datadir.
- Modification of `my.ini`.
- Modification of `install.id`, `control.token`, `runtime.json`, or `helper.log`.
- Reading, copying, hashing for publication, printing, or disclosing `control.token` contents.
- First-run retry.
- `mariadb-install-db.exe` execution.
- `mysqld.exe` execution.
- Database connection.
- Laravel startup.
- Worker startup.
- Modification of backups, jobs, XAMPP, R11, R8, R27, R36, or Git state.

The R34 partial installation remains exactly as found and preserved for owner decision.

---

## 8. Blank approval section

**Do not complete this section in R39.**

### Owner strategy decision

Select exactly one:

- [ ] **B1 — Existing Partial Datadir** — conditional future attempt only if implementation evidence proves safe.
- [ ] **B2 — Separate Recovery Datadir** — conditional future recovery with existing partial datadir preserved.
- [ ] **B3 — Require Further Engineering** — no recovery authorized.

Owner name: ______________________________________________

Decision date/time: _______________________________________

Owner signature: __________________________________________

Notes: ____________________________________________________

___________________________________________________________

___________________________________________________________

### Separate execution authorization — not granted by strategy selection

Initializer execution approved? [ ] Yes [ ] No

If yes, exact artifact path: ________________________________

Exact artifact SHA-256: _____________________________________

Exact command and arguments: ________________________________

___________________________________________________________

Permitted file modifications: ________________________________

___________________________________________________________

___________________________________________________________

MariaDB startup approved? [ ] Yes [ ] No

Database connection approved? [ ] Yes [ ] No

Laravel startup approved? [ ] Yes [ ] No

Worker startup approved? [ ] Yes [ ] No

Cleanup or rollback approved? [ ] Yes [ ] No

Execution authorization date/time: ___________________________

Execution authorization signature: ___________________________

Execution authorization notes: _______________________________

___________________________________________________________

___________________________________________________________
