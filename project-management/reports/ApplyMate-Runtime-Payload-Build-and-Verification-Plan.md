# ApplyMate Runtime Payload Build and Verification Plan

**Date:** 2026-11-26  
**Status:** Draft workflow for owner approval — no build performed  
**Verdict:** `PARTIAL` (plan defined; prerequisites and approvals pending)  
**Companion documents:** `ApplyMate-Runtime-Payload-Architecture.md`, `ApplyMate-Runtime-Payload-Manifest-Specification.md`.

---

## 1. Purpose

This plan defines a repeatable, auditable workflow for producing and verifying an **immutable ApplyMate runtime payload** and for gating the subsequent acceptance stages A–H.

It does **not** authorize any build, download, install, runtime start, cleanup, or installer implementation in the current phase.

---

## 2. Non-negotiable safety constraints

- No access to `C:\ApplyMate-Integration-Test\R16-Isolated`, R11, or R8 resources/processes.
- No port `3306`, no XAMPP database, no XAMPP binary substitution, no Apache/PHP config change.
- No `.env`, `.env.*`, token, password, certificate, private key, DPAPI record, or generated user data in the payload.
- No production install root (`C:\Program Files\ApplyMate`) and no real `%APPDATA%\ApplyMate` state.
- No cleanup, delete, move, rename, overwrite, stage, commit, push, or unrelated file change without explicit owner approval.
- No cleanup script is to be authored or included in the payload.
- NSIS only; do not use, repair, or implement the malformed `installer/ApplyMate.iss` draft.
- No lifecycle behavior change and no weakening of Runtime Manager fail-closed security.

---

## 3. Roles and approval gates

| Gate | Decision required | Owner action |
|---|---|---|
| G0 | Approve candidate versions/hashes in architecture report §5 | Written approval |
| G1 | Approve WebView2 minimum build (O-B3) and offline bootstrap strategy (O-B2) | Written decision |
| G2 | Approve license notices and legal-review evidence (O-L1) | Written decision |
| G3 | Approve signing/certificate workflow (O-J1) and updater policy (NEW-1) | Written decision |
| G4 | Approve unique build workspace and payload run ID | Written path approval |
| G5 | Approve published payload after Stage A/B | Written hash/evidence acceptance |
| G6 | Approve each live stage C–G entry/exit | Written decision per stage |
| G7 | Approve NSIS implementation and Stage H | Written decision |

No gate may be inferred from a previous report. A blocked gate stops the workflow.

---

## 4. Proposed build workspace

A new, unique, run-specific root is proposed, **not created**:

```text
C:\Users\Admin\AppData\Local\ApplyMate-Acceptance\Payload-Build\<run-id>\
  source-snapshot\
  vendor-cache\
  build-logs\
  staging\
  output\
  evidence\
```

Rules:

- The exact `<run-id>` path must be checked for absence before creation. Refuse to proceed if it exists; never overwrite.
- The workspace is outside the repository, outside `C:\Program Files\ApplyMate`, outside real `%APPDATA%\ApplyMate`, and outside protected R16/R11/R8 roots.
- `staging\` and `output\` are distinct. Only `output\` may be published after G5.
- No cleanup script; retention and any later removal require a separate explicit approval. Prior acceptance artifacts remain preserved.

---

## 5. Build workflow (repeatable)

### Step 0 — Preconditions

1. Record current repository revision and working-tree state; do not stage or commit.
2. Confirm gates G0–G4 are approved and recorded.
3. Confirm no existing target workspace path.
4. Record tool versions: `rustc`, `cargo`, `cargo tauri`, Node/npm, Composer, PHP CLI, Python, NSIS compiler (if available), OS build.

### Step 1 — Acquire pinned vendor artifacts

For each vendor artifact:

1. Use only the official URL recorded in architecture report §7 or a newly verified official URL approved at G0.
2. Download to `vendor-cache\` only after approval; no download occurs in this preparation phase.
3. Compare SHA-256 against the vendor-published digest. Record URL, digest, retrieved time, and byte count.
4. Do not claim signature verification unless an actual signature verifier is available and executed; checksum match is not signature verification.
5. Quarantine any mismatch; stop the workflow.

Expected vendor artifacts: MariaDB 10.11.20 x64 archive, PHP 8.4.28 TS VS17 x64 archive, Python 3.12.10 embeddable x64 archive, locked Python wheels, Playwright Chromium r1134 archive.

### Step 2 — Build project artifacts

| Artifact | Build source | Output |
|---|---|---|
| Runtime Manager helper | `runtime-manager/` Rust source | `<run>\build-logs\` + `staging\ApplyMate.RuntimeManager.exe` |
| Tauri shell | `src-tauri/` with approved NSIS settings | `staging\ApplyMate.exe` |
| Frontend SPA | `frontend/` (`vue-tsc -b && vite build`) | `staging\app\backend\public\build\`; SPA `manifest.json` must contain `resources/js/app.js`, `resources/css/app.css`, `isEntry:true` |
| Laravel backend | `backend/` production Composer install from lock | `staging\app\backend\` |
| Worker | `worker/` source + locked wheels | `staging\app\worker\`, `staging\runtime\python\Lib\site-packages\` |
| License notices | Official license texts + project notices | `staging\legal\` |
| Config templates | Non-secret templates only | `staging\config\` |

Rules:

- Composer uses production locked packages; no dev dependencies in payload.
- No `bootstrap/cache/config.php`; runtime providers must remain fail-closed.
- No `.env` is generated. Laravel receives DB/AppKey data only through the authenticated named pipe at runtime.
- PHP extensions must be the approved 16-item allowlist from `runtime-manager/src/php_config.rs:25-42`, including `pdo_mysql`; verify with `php -m` on the candidate binary.
- Python wheels must be `cp312/win_amd64` and match `worker/requirements.txt:1-6` plus transitive locks.
- Tauri `bundle.active:false` and `icon:[]` must be reconciled in a later owner-approved change before a real NSIS artifact can be produced.

### Step 3 — Stage immutable payload

Populate `staging\` with the authoritative layout from the architecture report §2.1 only. Apply the exclusion gate in §6 below before any manifest generation. A file excluded by policy cannot be rescued by being listed in the manifest.

### Step 4 — Generate manifest

Generate `staging\payload-manifest.json` according to `ApplyMate-Runtime-Payload-Manifest-Specification.md`. This is distinct from the existing SPA `app\backend\public\build\manifest.json`; do not merge or substitute them:

- canonical relative paths, exact sizes, SHA-256 per file;
- aggregate digest and file count;
- component versions, entrypoints, architecture, vendor/source, license, dependencies;
- exclusions and user-data path names only.

### Step 5 — Independent verification

Re-verify `staging\` with a fresh process and a separate verifier implementation path where practical:

- re-hash every listed file;
- verify aggregate digest and file count;
- assert no forbidden content and no undeclared files;
- assert required components/dependencies present;
- assert architecture and version policy;
- assert license notice files exist.

Any mismatch stops the build; no repair-in-place.

### Step 6 — Publish (G5 only)

If and only if G5 is approved:

1. Copy the verified staging tree into a new `output\<run-id>\` directory; never overwrite an existing path.
2. Record final aggregate hash, manifest hash, source revision, tools, approvals, and verification log in `evidence\`.
3. Freeze `output\`; the NSIS step consumes it read-only.

---

## 6. Exclusion gate

The build must exclude:

- `.env`, `.env.*`, `.env.example`, any environment file with values.
- MariaDB datadir/database contents, `*.sqlite*`, `*.db`, any test database.
- Logs (`*.log`), caches (`node_modules`, `.git`, `bootstrap/cache/*.php`, framework cache/session/view files), build temp files.
- Tokens, passwords, certificates, private keys (`*.pem`, `*.pfx`, `*.p12`, `*.key`, `*.crt`, `*.cer`), DPAPI records, `runtime-state\`, `secrets\`.
- User files, backups, acceptance artifacts, `R16-Isolated`, R11, R8 paths.
- XAMPP configuration or any development-root file.
- The malformed Inno draft `installer/ApplyMate.iss`.
- Any absolute-path artifact from a prior POC `php.ini` (for example stale `extension_dir` values).

The exclusion report is evidence; it must list what was excluded by count and pattern, not contents of secrets.

---

## 7. Stage A–H verification plan

Each stage requires explicit owner entry approval, a unique disposable root, preserved logs, and a stop-on-unexpected-conflict rule. No stage starts another stage automatically.

| Stage | Name | Scope | Pass condition | Stop / fail condition |
|---|---|---|---|---|
| A | Static Payload Validation | Inspect frozen payload + manifest without execution | Required files, hashes, paths, components, licenses, dependencies all valid; no forbidden content | Any fail-closed check triggers; no fallback |
| B | Offline Payload Integrity | Re-verify from a second process/tool path; simulate corrupted/missing/traversal cases in copies only | Valid payload passes; injected faults are rejected with correct codes | Corruption accepted, warning-only behavior, or fallback to unverified path |
| C | Disposable First-Run | Run `first-run --install-root <disposable> --user-data-root <disposable>`; preflight default then explicit `--execute` | Preflight read-only; execute creates only approved user-data paths; no payload mutation | Any write to install root, any real `%APPDATA%` use, any secret on argv |
| D | Isolated Live MariaDB | Start packaged MariaDB on approved port with runtime-managed config/identity | Loopback bind, port policy, version/artifact identity, narrow initializer, healthy datadir | Port 3306/XAMPP use, foreign datadir, identity mismatch, unexpected process |
| E | Isolated Laravel/Worker | Start Laravel + Python worker through helper; verify named-pipe config and health | Runtime DB/AppKey via pipe, no `.env`, worker loopback health with protected token | `local_fallback`, config cache present, secret exposure, health failure |
| F | Queue/Scheduler | Verify queue worker and scheduler start/stop/activity gates under helper ownership | Correct process identity, bounded logs, activity gates, no orphan process; command supervision may force-terminate only after the graceful window and only while exact identity still verifies | Kill-by-PID, unmanaged process adoption, gate bypass, forced core-service termination |
| G | Shutdown/Recovery | Reverse-order stop (Scheduler → Queue Worker → Worker → Laravel → MariaDB), restart/idempotency, offline read-only recovery classification | `STOP_OK` only after verified exits and clear activity; recovery remains `Conditional`/`NotEligible` with no default strategy | State corruption accepted, unsafe cleanup, destructive recovery, recovery writing state or launching processes |
| H | Clean Windows Installer | NSIS install/upgrade/uninstall drill on clean disposable Windows target | NSIS artifact verifies manifest; per-machine install; user data preserved; safe stop; no PATH/XAMPP change | Inno draft use, unverified payload, data deletion, elevation outside install, signing gap |

Stage H requires gates G1–G7 and a real NSIS artifact; it is not part of payload preparation.

---

## 8. Runtime Manager integration requirements (future)

- Add a `payload_manifest` validation module; keep `install_layout.rs` as the path authority.
- In packaged mode, require the manifest before first-run state checks; preserve legacy isolated fixtures for offline tests only.
- Map manifest failures to existing secret-free first-run stages/codes and CLI exit `6`/`7`.
- Do not change process lifecycle, pipe authentication, DPAPI handling, AppKey validation, activity gates, shutdown policy, or port policy.
- Do not add CLI lifecycle commands; `main.rs` dispatches only `serve`, `provision`, and `first-run`, and lifecycle remains IPC-only.
- Keep the new root-level payload manifest distinct from the existing SPA `backend/public/build/manifest.json` provider in `laravel_probe.rs`.
- Do not accept a manifest path or any secret on argv.

---

## 9. NSIS relationship (future)

- NSIS consumes the frozen `output\` payload read-only and verifies the manifest before writing files.
- Installer owns only immutable program files and shortcuts; it must not create or overwrite `%APPDATA%\ApplyMate` identity/state.
- First-run coordinator, not the installer, creates user data on explicit execution.
- Upgrade replaces program files transactionally and never deletes `database\`; uninstall calls helper `stop` with activity gates.
- Inno Setup is superseded; `installer/ApplyMate.iss` must not be used or repaired.
- Signing/certificate and updater policy remain open (O-J1, NEW-1).

---

## 10. Evidence package

Each completed stage must produce, under its own run-specific evidence root:

- exact command lines with disposable paths;
- stdout/stderr and structured result lines;
- manifest and aggregate hashes;
- source revision and tool versions;
- exclusion report;
- approval IDs for gates;
- unexpected-conflict log (including "none observed" if applicable).

No evidence from protected R16/R11/R8 roots may be reused as payload evidence.

---

## 11. Failure handling

1. Stop immediately on any unexpected path, process, port, file, or secret discovery.
2. Preserve the failed run directory for inspection; do not clean or overwrite.
3. Record the exact failure code and affected component.
4. Return to the relevant approval gate; do not patch a staged payload in place.
5. Re-run from a new run ID once the decision is recorded.

---

## 12. Conclusion

The workflow is defined but unexecuted. The next actionable work is owner approval of version/license/WebView2 decisions and implementation of manifest generation/validation with tests; only then may Stage A begin.
