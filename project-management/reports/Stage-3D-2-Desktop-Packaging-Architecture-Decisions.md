# Stage 3D-2 — Desktop Packaging Architecture Decisions

**Date:** 2026-11-21
**Type:** Read-only decision documentation
**Decision result:** **PASS** — all five requested decision areas resolved or explicitly deferred with an owner action recorded.
**Implementation performed:** **None.** No source, configuration, installer, dependency, process, or runtime state was changed.

This report reads and supersedes the relevant parts of:
- `project-management/reports/Stage-3D-1-Desktop-Packaging-Architecture-Audit.md`
- `project-management/documentation/phase-6.12C-R3C-specification.md` (R3C spec)
- `project-management/documentation/system-requirements-and-diagnostics.md`

---

## 1. Decision register

| ID | Decision | Result | Authority / basis |
|---|---|---|---|
| D1 | Installer technology | **NSIS selected**; Inno Setup requirements superseded | Owner explicitly requested NSIS; no technical blocker found |
| D2 | Desktop/runtime architecture | **Thin Tauri client + separate Runtime Manager helper**; O-A1 resolved | Owner requirement "Runtime Manager as sole lifecycle controller"; implemented helper architecture |
| D3 | WebView2 | **Evergreen Runtime**; detect, bootstrap-or-block; exact minimum build deferred (O-B3) | Tauri 2 dependency; owner "self-contained" requirement; no download performed |
| D4 | Desktop window lifecycle | **Close keeps runtime running**; explicit Stop requires confirmation; activity gates fail closed; no auto-start/restart | Owner default; consistent with D-07 Keep Running and spec §C.5 |
| D5 | Licensing and distribution | **Legal review required before release**; no legal conclusions invented; NSIS replaces Inno in licence inventory | Spec §L; owner "do not invent legal conclusions" |

### Resolved open-decision IDs

| ID | Resolution |
|---|---|
| O-A1 | (b) separate helper executable — **approved** |
| O-B1 | System browser only for external links — **approved** |
| O-B4 | No tray minimisation in Stage 3D — **approved** |
| O-B5 | Second instance: adopt/read-only status; never kill unmanaged processes — **approved** |
| O-B6 | No native file-picker capability unless proven required — **approved** |
| O-C1 | Loopback-only browser access — **approved** |
| O-C2 | Superseded: closing the shell keeps services running; explicit Stop is a separate confirmed action |
| O-C3 | No background launcher/tray in Stage 3D; stop by reopening the shell or via authenticated helper CLI |
| O-E1 | Private portable runtimes under the install root — **approved** |
| O-E2 | Bundle the pinned Playwright Chromium payload (r1134) — **approved** |
| O-I1 | Per-machine install only for Stage 3D — **approved** |
| O-I2 | Desktop shortcut opt-in — **approved** |

### Still unresolved (owner action required)

| ID | What is needed | Consequence if delayed |
|---|---|---|
| O-B2 | Decide whether offline installer embeds the WebView2 bootstrapper or declares an online prerequisite | Offline acceptance criterion cannot be finalised |
| O-B3 | Approve exact Windows 11 x64 build baseline and minimum WebView2 build | Prerequisite check cannot be written |
| O-J1 | Name certificate owner, type (EV/OV), and release-signing workflow | Production release blocked |
| O-L1 | Name licence-review authority and required evidence (legal sign-off vs engineering checklist) | Production release blocked |
| NEW-1 | Define updater endpoint, update channel, version policy, and signing-key custody | Updater stage cannot be implemented |
| NEW-2 | Define the optional, separately confirmed user-data removal workflow scope | Uninstall data-removal acceptance undefined |
| NEW-3 | Authorise canonical `backend/` reconciliation with Stage 3C runtime integration | No valid packaging source |

---

## 2. Selected options and rationale

### D1 — NSIS installer

Evaluation against the required criteria:

| Criterion | NSIS | Inno Setup | Assessment |
|---|---|---|---|
| Tauri 2 compatibility | **Native**: `tauri.conf.json` already declares `bundle.targets: ["nsis"]`; Tauri 2 bundler emits NSIS installers | Not a native Tauri target; requires an external packaging step | NSIS is the lower-risk path |
| Per-user / per-machine | Supports both; Tauri NSIS must be explicitly configured for per-machine (`perMachine`) | Supports both | Equivalent; per-machine selected under D1/O-I1 |
| Runtime payload packaging | Tauri resource mapping plus NSIS file directives; requires an exact manifest and checksum verification | Equivalent capability | Equivalent; manifest required either way |
| Upgrade and rollback | NSIS install/uninstall sections plus a custom transaction marker; no automatic safe rollback | Equivalent custom scripting required | Equivalent; design rule mandated |
| Uninstall hooks | Generated uninstaller with custom `un.*` sections; can call helper `stop` before removal | Equivalent | Equivalent; must respect activity gates |
| WebView2 handling | Can run the WebView2 bootstrapper or block with a diagnostic | Equivalent | Equivalent; decision D3 applies |
| User-data preservation | Must explicitly preserve `%APPDATA%\ApplyMate\`; no automatic deletion | Equivalent | Equivalent; spec §H rules adopted unchanged |

**No concrete technical blocker prevents NSIS.** NSIS is therefore selected as the default and, per the owner requirement, as the Stage 3D target.

### D2 — Desktop/runtime architecture

- Tauri is a **thin client**: window, webview, narrow `invoke` commands, status display, and explicit Start/Stop controls. It contains no lifecycle implementation, no database access, and no Worker access.
- Runtime Manager is the **sole lifecycle controller**: it owns service launch order (MariaDB → Laravel → Worker), port allocation, process identity verification, Job Object ownership, readiness, activity snapshots, Start/Stop guard, graceful shutdown, and quarantine.
- Communication is **APPLYRM2 over the authenticated local named pipe** using the implemented framing, token/session bootstrap, nonce replay protection, and size/time bounds. The APP_KEY pipe retains its dedicated zero-token connection challenge, CID/SID validation, and must not be weakened.
- Desktop and Browser Dashboard share **one Laravel backend, one database, and one Worker**. They maintain **separate cookie jars and Laravel sessions** (spec §C.2); logout in one surface does not affect the other.
- Runtime status and health are reported by the helper's `status`, `health`, `logs`, and `preflight` commands; the shell never infers readiness from port liveness alone.
- The shared `OperationGuard` continues to reject overlapping Start/Stop; `START_IN_PROGRESS` / `STOP_BLOCKED` semantics are preserved.
- Process identity verification (PID, executable path, start FILETIME, command-line hash) is mandatory before any lifecycle or uninstall action; adoption of unmanaged processes is read-only only.

### D3 — WebView2

- Windows 11 commonly ships WebView2 Evergreen, but availability must be **detected, never assumed** (spec §B.5; requirements §1.5).
- **Evergreen Runtime** is selected over Fixed Version Runtime: it receives independent security updates and avoids bundling a second browser update channel. Fixed Version is not required by the product.
- Installer behaviour:
  1. Detect WebView2 registration and version via supported Windows APIs/registry.
  2. If present and at or above the approved minimum (O-B3), continue.
  3. If absent or too old, run the WebView2 bootstrapper for the online path, or block with a clear, non-secret diagnostic for offline builds until O-B2 is decided and evidence exists.
- No WebView2 payload was downloaded, copied, or installed in this stage.

### D4 — Window lifecycle

- Closing the desktop window **keeps the runtime running** so the Browser Dashboard remains independently accessible.
- An explicit **Stop** action in the desktop UI requires user confirmation and is executed only through the Runtime Manager.
- Stop is blocked/pended when `ActivitySnapshot` reports active Laravel requests, dashboard leases, or Worker in-flight work; `Unknown`/stale activity fails closed.
- No automatic runtime start on Windows login and no automatic restart after helper failure (spec §A.5, §C.5, §B.6).
- No background resident control process or tray launcher is added in Stage 3D (O-C3).

Consistency check: this preserves the D-07 "Keep Running" default and spec §C.5 approved facts. It **supersedes only the close-time prompt recommended in O-C2**; the underlying intent — never silently stop services that the Browser Dashboard needs — is retained more directly by simply not stopping on close.

### D5 — Licensing and distribution

No legal conclusion is asserted. All redistributed components require authoritative licence verification and notice production before release (spec §L, O-L1). NSIS replaces Inno Setup in the licence inventory; all other entries remain open.

---

## 3. Superseded decisions (explicit, not silent)

| Spec location | Original text/decision | Superseding decision |
|---|---|---|
| §A.3 R3C Windows Packaging | "Produce an **Inno Setup** installer installing to `C:\Program Files\ApplyMate\`." | Produce an **NSIS** installer to the same path. All other §A.3 bullets (payload verification, shortcuts, preserve-user-data, WebView2) remain in force. |
| §I.1 Windows installer strategy | "Inno Setup evaluation [APPROVED choice]" | "NSIS evaluation [APPROVED choice]"; Inno Setup is no longer the default. |
| §I.2 Installer parameters | Generic parameters, Inno-oriented heading context | Retain all parameter rows; apply them to NSIS. Add explicit `perMachine` configuration requirement. |
| §N gate `R3C-3` | "Inno Setup packaging prototype" | "NSIS packaging prototype"; evidence unchanged. |
| §L.1 licence inventory row | "Inno Setup [UNVERIFIED]" | "NSIS [UNVERIFIED]"; still requires review. |
| §O open decision O-A1 | Runtime Manager placement undecided | Resolved: separate helper executable. |
| §O open decision O-C2 | Prompt on shell close recommended | Resolved: closing keeps runtime running; explicit confirmed Stop instead. |
| §A.5 out-of-scope bullet | "Automatic updates and release signing pipeline (future phase)" | Re-scoped: application updates and rollback are now in the Stage 3D roadmap (later implementation gate), not abandoned. |
| §N future row | "Updater / release pipeline — separate authorisation" | Re-scoped as Stage 3D-9 in the updated sequence below. |

No other R3C decision is superseded. All security decisions in §J remain fully in force.

---

## 4. Security implications

1. **Capability scope:** with O-A1 resolved as a separate helper, the Tauri capability list may include only `core:default` minus unneeded items, `core:event` for lifecycle coordination, and `core:app` if version metadata is displayed. `fs:*`, `shell:*`, and `process:*` remain denied.
2. **No second secret plane:** the shell must never receive tokens, passwords, APP_KEY, or DPAPI contents. It receives only status codes and non-secret readiness data.
3. **APP_KEY channel unchanged:** dedicated pipe, zero-token challenge, SID/process identity validation, replay cache, and bounded framing stay intact.
4. **Installer payload hygiene:** no `.env`, DPAPI record, DB data, token, certificate, private key, or XAMPP configuration may enter the installer or updater artifact.
5. **Loopback-only:** all runtime services bind to `127.0.0.1`; the browser dashboard is same-machine only (O-C1).
6. **Identity before action:** helper hash/PID/path/start time verified before lifecycle, update, and uninstall operations.
7. **Never kill by PID alone:** force termination, `taskkill /F`, `Stop-Process -Force`, console injection, and offline recovery remain prohibited.
8. **Update authenticity:** signed manifest and signature verification are mandatory before applying any update; no unsigned update path.
9. **Code signing:** no certificate exists yet (O-J1); only unsigned development prototypes are possible until resolved.

---

## 5. Packaging and licensing requirements

### 5.1 Installer requirements (NSIS)
- Install root: `C:\Program Files\ApplyMate\`; per-machine; elevation only for installation, never for runtime.
- User data: `%APPDATA%\ApplyMate\`, preserved on install, upgrade, update, and uninstall.
- Payload manifest with SHA-256 for every bundled file; verify at build time and install time.
- Shortcuts: Start Menu "ApplyMate"; desktop shortcut opt-in.
- WebView2: detect/bootstrap-or-block per D3; O-B2/O-B3 still open.
- Upgrade/rollback: transaction marker; replace program files only; restore previous program files on failure; never delete the database directory.
- Uninstall: call helper `stop` with activity gates, remove only installer-owned files/shortcuts, preserve user data by default, optional data removal only under NEW-2 with explicit confirmation.
- No XAMPP or system PATH modification; no root Laravel tree in payload.

### 5.2 Licence inventory requiring review (no conclusions)
| Component | Status |
|---|---|
| Tauri 2 / Tauri build tooling | UNVERIFIED — verify authoritative licence and notice obligations |
| NSIS | UNVERIFIED — newly added; replaces Inno Setup row |
| PHP 8.4 runtime + extensions | UNVERIFIED |
| MariaDB 10.11 LTS | UNVERIFIED — GPL/notice obligations must be assessed |
| Python 3.12 embeddable | UNVERIFIED |
| Worker packages (fastapi, uvicorn, playwright, httpx, pydantic, python-dotenv + transitive wheels) | UNVERIFIED |
| Playwright Chromium r1134 build | UNVERIFIED — Chromium/BSD-style notices |
| WebView2 Evergreen runtime/bootstrapper | UNVERIFIED — redistribution terms |
| Composer production dependencies (Laravel, Sanctum, Dompdf, PhpWord, PDF parser + transitive) | UNVERIFIED |
| npm dependencies (Vue, Vite, Pinia, Axios, TypeScript, Tailwind, vue-tsc + transitive) | UNVERIFIED |
| Fonts/CDN assets | UNVERIFIED — no bundled font licence established |

Required artefact: `legal/` notices file listing every redistributed component, exact version, licence, and required notice, with review evidence defined by O-L1.

---

## 6. Updated Stage 3D implementation sequence

| Gate | Scope | Prerequisites | Exit evidence |
|---|---|---|---|
| 3D-2 | This decision stage | — | This report; owner actions on unresolved IDs tracked |
| 3D-3 | Canonical `backend/` reconciliation with Stage 3C runtime integration (APP_KEY/DB config providers, runtime routes, middleware, activity support) | NEW-3 approval | `backend/` contains all runtime files; PHP syntax/tests pass; root tree untouched |
| 3D-4 | Stage 3C integration acceptance on the fresh isolated runtime | 3D-3; P3 account provisioning | Controlled lifecycle PASS; no force kills; no queue access |
| 3D-5 | Tauri shell integration | 3D-4; O-A1 resolved | Runtime commands, status UI, runtime-origin webview, close policy, minimal capabilities |
| 3D-6 | Build pipeline and payload manifest | 3D-5 | Exact versions/hashes; reproducible clean-checkout build; no secrets |
| 3D-7 | NSIS installer prototype | 3D-6; O-B2/O-B3 | Install/upgrade/uninstall on clean Windows 11 x64 VM; data preserved |
| 3D-8 | First-run provisioning orchestrator | 3D-7 | Fresh profile reaches `overall=ready`; no plaintext `.env` |
| 3D-9 | Updater, signing, rollback | NEW-1, O-J1 | Signed update accepted; corrupted update rejected; rollback verified |
| 3D-10 | Uninstall data-preservation drill and optional removal workflow | NEW-2, 3D-9 | Data preserved by default; explicit removal requires typed confirmation |

Every gate still requires explicit owner approval before work starts.

---

## 7. Acceptance criteria

| Gate | Mandatory acceptance evidence |
|---|---|
| 3D-3 | All Stage 3C runtime providers/services/routes/middleware/support present in `backend/`; `php -l` clean; no `.env` packaged; APP_KEY and DB config fail closed. |
| 3D-4 | Full Start → ready → activity gates → Stop → recovery sequence PASS in isolated env; exact process identity evidence; six dev queue jobs untouched. |
| 3D-5 | Tauri commands allowlisted; helper identity verified; no broad capabilities; close keeps runtime running; explicit Stop confirmation gates on activity; runtime port not hard-coded. |
| 3D-6 | Payload manifest with exact versions and SHA-256 for PHP, MariaDB, Python, wheels, Chromium r1134, Laravel, SPA, helper, shell; no secrets in payload. |
| 3D-7 | NSIS per-machine install to `C:\Program Files\ApplyMate\`; WebView2 handled; shortcuts as approved; upgrade/uninstall preserve `%APPDATA%\ApplyMate\`. |
| 3D-8 | Fresh install reaches `preflight overall=ready` via generated secrets; no `.env`; no XAMPP contact; no service auto-start. |
| 3D-9 | Signed manifest and signature verification; atomic apply; rollback after failed post-update preflight; user data untouched. |
| 3D-10 | Stop gates respected; no unrelated process terminated; data preserved by default; optional removal requires explicit typed confirmation. |

---

## 8. Files inspected
- `project-management/reports/Stage-3D-1-Desktop-Packaging-Architecture-Audit.md`
- `project-management/documentation/phase-6.12C-R3C-specification.md` — §§A.2–A.6, B.1–B.8, C.2–C.5, H, I, J, K, L, M, N, O
- `project-management/documentation/system-requirements-and-diagnostics.md` — §§1.4–1.7, 2
- `runtime-manager/src/protocol.rs`, `server.rs`, `install_layout.rs`, `operation_guard.rs`, `activity.rs`, `identity.rs`, `inspect.rs`, `protected_secret.rs` (read-only spot checks supporting D2)
- `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/capabilities/default.json` (read-only spot checks supporting D1/D2)

---

## 9. Final decision and safety confirmation

**Decision stage result: PASS.** All five requested decision areas are resolved or explicitly deferred with a named owner action. The NSIS choice is recorded together with the exact superseded R3C sections, so no contradictory Inno Setup requirement remains implicit.

**Remaining blockers:** O-B2, O-B3, O-J1, O-L1, NEW-1, NEW-2, NEW-3, plus the Stage 3C acceptance and runtime payload availability blockers listed in Stage 3D-1.

**No implementation or runtime state changed:** no source, Tauri config, installer script, build, dependency, signing key, `.env`, DPAPI record, database, queue job, XAMPP setting, Windows setting, or process was created, modified, started, or stopped. Git remains staged 0 / tracked modified 18 / untracked 39,096 (this report adds one untracked file after the recorded check), HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`. No staging, commit, reset, stash, push, or destructive command was used.
