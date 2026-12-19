# Stage 3C-5X-P4-R8-R17 — Release Artifact Verification & Isolated Installation Readiness

**Date:** 2026-11-24  
**Stage:** 3C-5X-P4-R8-R17  
**Type:** Read-only artifact verification and isolation planning  
**Verdict:** **PASS** — the R16 artifact identity is valid, source/build correspondence is established, and a safe isolated installation plan is available. No installation, execution, attach, IPC, service action, or rebuild was performed.

---

## 1. Artifact existence and exact path

| Property | Value |
|---|---|
| Expected artifact | `C:\Users\Admin\AppData\Local\Temp\opencode\r16-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Exists | Yes |
| Verified path | `C:\Users\Admin\AppData\Local\Temp\opencode\r16-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` |
| Expected SHA-256 | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Independently calculated SHA-256 | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Hash match | Yes |

No rebuild was performed. The existing artifact was used exactly as found.

---

## 2. Independently calculated SHA-256

`Get-FileHash -LiteralPath <artifact> -Algorithm SHA256` returned:

```text
03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378
```

This equals the R16 expected hash recorded in `Stage-3C-5X-P4-R8-R16-Server-Side-Control-Pipe-Authorization.md`.

---

## 3. PE architecture and file metadata

| Field | Value |
|---|---|
| File size | `4,023,296` bytes |
| DOS signature | `MZ` |
| PE signature | `PE` |
| COFF machine | `0x8664` (`AMD64`) |
| Optional header magic | `0x020B` (`PE32+`) |
| x64 confirmation | Yes — machine `0x8664` plus PE32+ optional header |
| COFF timestamp field | `0x6B055C05` |
| Creation time (UTC) | `2026-11-24T09:40:57.2251145Z` |
| Last write time (UTC) | `2026-11-24T09:42:30.0503774Z` |
| Last access time (UTC) | `2026-11-24T09:48:07.7209223Z` |

The last-access timestamp reflects this read-only verification; file content was not changed.

---

## 4. Source/build correspondence evidence

Evidence inspected without rebuilding or modifying Git:

| Evidence | Result |
|---|---|
| R16 build command from prior report | `CARGO_TARGET_DIR=...\r16-release-target` with `cargo build --release --target x86_64-pc-windows-msvc`; exit `0` |
| Output path layout | `r16-release-target\x86_64-pc-windows-msvc\release\applymate-runtime-manager.exe` confirms target triple and Release profile |
| Rust toolchain metadata (`r16-release-target\.rustc_info.json`) | `rustc 1.100.0 (0ef1bc386 2026-11-09)`, host `x86_64-pc-windows-msvc`, target arch `x86_64`, target env `msvc` |
| Binary dep-info (`applymate-runtime-manager.d`) | Lists `runtime-manager\src\main.rs`, `server.rs`, `lib.rs`, and the new `control_pipe_auth.rs` as build inputs |
| Library dep-info (`libapplymate_runtime_manager.d`) | Also lists `control_pipe_auth.rs`, `server.rs`, and `lib.rs` |
| Package/bin identity (`runtime-manager\Cargo.toml`) | Package `applymate-runtime-manager`; binary `applymate-runtime-manager`, path `src/main.rs` |
| Artifact hash | Matches R16 expected hash exactly |

Final R16 source hashes re-calculated read-only and matching the R16 report:

| Source file | SHA-256 |
|---|---|
| `runtime-manager/src/control_pipe_auth.rs` | `B3F4093E44FB42DAA6F70A25934AF76B3189C956546AEBDE856BD71E5673532D` |
| `runtime-manager/src/server.rs` | `1F0A5BD7C4E7C03D573F7CFAE196788BD3516B04D890482B162435EDA44011DB` |
| `runtime-manager/src/lib.rs` | `4E7DBC5FC88C780E78A808924B3FEB49BC55A76418F7D5D337AA4862670815BC` |

Working-tree state identified read-only:

| Field | Value |
|---|---|
| `git rev-parse HEAD` | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` |
| Short HEAD | `a5c885b` |
| Staged entries | `0` |
| Unstaged tracked entries | `21` |
| Relevant R16 source files | Untracked in the existing worktree: `control_pipe_auth.rs`, `lib.rs`, `server.rs` |
| Git operations performed | None; only read-only `rev-parse`, `status`, and `diff` queries |

No `.fingerprint` directory or persisted Cargo command log was present in the separate target directory. Provenance therefore rests on the exact source hashes, dep-info inputs, toolchain metadata, output path, and the R16 build record/artifact hash. This is sufficient to establish correspondence for R17; there is no immutable Git commit containing the R16 source changes.

---

## 5. Confirmation that the artifact is distinct from R11

| Check | Result |
|---|---|
| R11 installed path | `C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe` |
| R11 SHA-256 | `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| R16 artifact SHA-256 | `03C61AADBF087C5389E9B6780A21F324BEDD392DD84CE75BC2A283C01FC2E378` |
| Hashes differ | Yes |
| Paths differ | Yes |

The R16 artifact is distinct from the existing R11 executable. R11 was not modified.

---

## 6. Proposed isolated installation directory and current state

**Proposed directory:** `C:\ApplyMate-Integration-Test\R16-Isolated\`

| Check | Result |
|---|---|
| Parent `C:\ApplyMate-Integration-Test` exists | Yes |
| Proposed directory exists | No |
| Proposed directory contents | Absent |
| Process references to proposed path | `0` after excluding the verification shell itself and its parent |
| Service references to proposed path | `0` |
| Scheduled task references to proposed path | `0` |
| Overlap with `C:\ApplyMate-Integration-Test\install` | No; proposed path is a distinct sibling |
| Overlap with `C:\ApplyMate-Integration-Test\appdata` | No; proposed path is a distinct sibling |

Existing top-level siblings include `install`, `appdata`, `config`, `data`, `evidence`, `packages`, and others. The new directory does not overlap them by path. It does not exist, so nothing has been created, copied, or overwritten.

---

## 7. Shared-resource and singleton-mutex collision analysis

### Source-derived identity boundaries

| Resource | Derivation | Isolation implication |
|---|---|---|
| Singleton mutex | `server.rs:161`: `Local\ApplyMate.RuntimeManager.{install_id}` | A fresh isolated state dir generates a new random `install_id`, therefore a different mutex. No competition with the R11 mutex. |
| Control pipe | `state.rs:133–137`: `\\.\pipe\ApplyMate.RuntimeManager.{install_id}` | Fresh install id produces a different pipe. `main.rs:454–457` also supports an explicit `--pipe-name` override if needed. |
| App Key pipe | `server.rs:232`: `\\.\pipe\ApplyMate.RuntimeManager.AppKey.{install_id}` | Fresh install id produces a different App Key pipe. |
| Control token / install id | `state.rs:33–70`: `provision` refuses to overwrite an existing token and generates new random token and 8-byte install id | The isolated install must provision its own state dir; do not reuse or copy R11 state files/secrets. |
| Install/user-data/runtime paths | `install_layout.rs:25–33`, `main.rs:443–453` | Use explicit isolated `--install-root`, `--user-data-root`, `--mariadb-runtime`, `--mariadb-config`, and `--mariadb-data` paths. |
| Ports | `port_alloc.rs:11–15`: MariaDB `3307–3317`, Laravel `8080–8090`, Worker `8100–8110` | Use preflight to select free ports inside approved ranges. |

### Read-only current-resource observations

| Observation | Value |
|---|---|
| ApplyMate named pipes enumerated | `ApplyMate.RuntimeManager.a304d6e20cea167d`, `ApplyMate.RuntimeManager.AppKey.a304d6e20cea167d` |
| Pipe connection attempted | No; enumeration only |
| TCP listeners in approved ranges | One listener on port `8090`; no listeners observed on other ports in `3307–3317`, `8080–8090`, or `8100–8110` |
| Listener owner queried | No, to avoid process interaction |
| Database accessed | No |

The observed pipe names use the known R11 install id `a304d6e20cea167d`. A fresh `provision` in the isolated state dir will create a different 16-hex install id, so both the mutex and pipe names will differ. Port `8090` is occupied; the future isolated acceptance must choose free ports via preflight rather than assuming `8090`.

### Singleton safety

The new binary can be tested without competing for the existing singleton mutex **only if** it is provisioned with a dedicated state dir and therefore a distinct install id. It must never be launched with the existing R11 state dir or a copied R11 `install.id`. Under that condition, PID `15988`’s mutex and pipe remain independent and untouched.

---

## 8. Safe future installation and acceptance procedure

**This procedure was not executed.** It is the recommended future path after separate owner authorization.

1. **Preconditions**
   - Keep the existing R11 installation and helper untouched.
   - Do not attach to, signal, stop, or query PID `15988` via IPC.
   - Re-verify the R16 artifact SHA-256 before any copy.
   - Confirm `C:\ApplyMate-Integration-Test\R16-Isolated\` is still absent or contains only files from an authorized prior isolated run.

2. **Create isolated layout** (future action)
   - Create `C:\ApplyMate-Integration-Test\R16-Isolated\install\`.
   - Create `C:\ApplyMate-Integration-Test\R16-Isolated\appdata\`.
   - Create `C:\ApplyMate-Integration-Test\R16-Isolated\state\`.
   - Copy the verified R16 artifact to a distinctly named binary such as `ApplyMate.RuntimeManager.R16.exe` under the isolated `install` directory.
   - Copy runtime payload directories from a controlled, non-destructive source into the isolated `install` root. Do not modify `C:\ApplyMate-Integration-Test\install`.

3. **Fresh provisioning**
   - Run `provision --state-dir C:\ApplyMate-Integration-Test\R16-Isolated\state`.
   - Let it generate a new token and new `install_id`.
   - Do not copy R11 `control.token`, `install.id`, DPAPI secrets, or protected credentials.
   - Provision all isolated secrets independently through the supported hidden-input/stdin commands. Do not print or report secret values.

4. **Dedicated resources**
   - Use isolated `--install-root`, `--user-data-root`, `--mariadb-runtime`, `--mariadb-config`, and `--mariadb-data` paths under `R16-Isolated`.
   - Use a fresh MariaDB data directory under the isolated root.
   - Select free ports via preflight inside the approved ranges; do not assume `3308`, `8080`, `8090`, or `8100` are free.
   - Do not connect to XAMPP, the existing R11 database, or any production database.

5. **Launch conditions**
   - Launch only the R16 binary from the isolated install root.
   - Use the isolated state dir, producing a distinct mutex and pipe names.
   - Do not launch a helper with the R11 state dir.
   - Do not launch a second helper under the R11 install id.

6. **Acceptance**
   - Connect only to the new isolated pipe derived from the new install id or an explicit isolated `--pipe-name`.
   - Verify server-side caller authorization with an authorized local caller.
   - Run Start → readiness → smoke → authenticated DB proof → authenticated Stop against isolated resources only.
   - Never use `--attach 15988`.

7. **Completion**
   - Leave R11 installation, R11 state, credentials, backups, and XAMPP untouched.
   - Leave any existing R11 helper process untouched; no forced termination.
   - Preserve isolated logs/evidence under `R16-Isolated\evidence` if desired.
   - Do not perform destructive cleanup of shared locations.

---

## 9. Exact blockers or unknowns

No blocker prevents artifact verification or approval of the isolation plan.

Documented unknowns/limitations:

1. **No immutable Git revision contains R16 changes.** The exact working-tree state is identified by HEAD `a5c885b` plus the three R16 source hashes in section 4. The source files remain untracked in the existing worktree.
2. **No Cargo fingerprint/log directory was available** in the separate target tree; build correspondence is established through dep-info inputs, rustc metadata, output path, recorded build command, and artifact hash.
3. **Live R11/PID state was not re-inspected.** This was intentional. Isolation relies on a fresh install id from a fresh state dir, not on the current state of PID `15988`.
4. **Port `8090` is currently occupied.** Future acceptance must re-run preflight and use free approved ports.
5. **No live isolated acceptance has been performed.** This task produced readiness only.

---

## 10. Final verdict

**PASS.**

- Artifact exists at the expected path.
- Independent SHA-256 matches the expected R16 hash.
- PE header confirms x64 (`0x8664` / PE32+ `0x020B`).
- Artifact is distinct from R11 by both path and hash.
- Source/build correspondence is supported by dep-info, source hashes, toolchain metadata, and R16 build evidence.
- Proposed isolated directory is absent and unreferenced by processes, services, or scheduled tasks.
- Dedicated state/install/runtime paths produce distinct pipe and mutex identities.
- A safe future procedure is documented without executing it.

---

## 11. Confirmation of no live state change

| Item | Confirmation |
|---|---|
| R16 binary | Hashed and PE-parsed only; never executed |
| Installation / copy | No directory created; no file copied; no install performed |
| Existing pipes | Enumerated by name only; never connected to any named pipe |
| IPC | No command sent |
| PID `15988` | Not attached, signalled, suspended, restarted, terminated, or queried via IPC; not used as a premise for live state |
| Process | No process started, stopped, or modified |
| Service | No service started, stopped, installed, or reconfigured |
| Database | No database connection, query, migration, DML, schema change, or queue action |
| HTTP | No HTTP request sent |
| R11 binary | Not modified; hash remains `22F0857865885FAC6EFC358EBC2A45E0099F606551F7EBDF303695736EBB51EC` |
| R8 binary | Not touched |
| Credentials / DPAPI | No credential value accessed or exposed; no protected file changed |
| Backups / XAMPP | Not modified or accessed |
| Rebuild | Not performed |
| Git | No stage, commit, reset, stash, push, or other Git mutation; only read-only Git queries were used |
| Secrets | No password, token, APP_KEY, DPAPI value, session, or SID value exposed |

**End of R17. Do not install, execute, attach, or perform live acceptance without separate owner authorization.**
