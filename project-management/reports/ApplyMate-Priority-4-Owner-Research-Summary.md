# ApplyMate Priority 4 — Owner Research Summary

**Research date:** 2026-12-05
**Source revision / Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only research only. No implementation, build, installer execution, package install, database/port access or protected-runtime change.
**Final verdict:** `NOT READY`

---

## 1. Research completion status

All six required reports were created:

1. `project-management/reports/ApplyMate-Priority-4-Current-Source-Installer-Architecture-Research.md`
2. `project-management/reports/ApplyMate-Priority-4-Windows-Installer-Technology-Comparison.md`
3. `project-management/reports/ApplyMate-Priority-4-Installer-Security-and-Failure-Analysis.md`
4. `project-management/reports/ApplyMate-Priority-4-Installer-Gap-Register.md`
5. `project-management/reports/ApplyMate-Priority-4-Installer-Implementation-Roadmap.md`
6. `project-management/reports/ApplyMate-Priority-4-Owner-Research-Summary.md` (this file)

Research used four parallel current-source audits plus direct inspection of installer scripts and measured file sizes. No previous report was treated as proof over code.

---

## 2. Answers to the owner's 17 questions

1. **Is the current source ready for installer development?** No. The runtime architecture is largely implemented, but installer-critical sources are untracked, the NSIS scripts are copy-only/stale, the Inno script is corrupted, and no production runtime payload exists in the repo.
2. **Which components are already package-ready?** Vue SPA build to `backend/public/build`; authoritative Laravel `backend/` tree; Tauri shell source; Runtime Manager source and protected pipe/DPAPI design; Python worker source and pins; queue/scheduler definitions; backup/restore services.
3. **Which components block installation?** Missing version control for helper/installer/shell/worker helpers (G-01); hardcoded `PAYLOADDIR` (G-02); absent `runtime\php|mariadb|python` payload (G-04); stale binaries (G-11); no first-run handoff in installer (G-07); port allocation stub (G-08).
4. **Should MariaDB be bundled or managed separately?** Bundled as a private portable 10.11.20 runtime under `runtime\mariadb`, with data/config under `%APPDATA%\ApplyMate`. Never reuse XAMPP/3306.
5. **Should PHP and Python be bundled?** Yes — helper paths are hardcoded to `runtime\php\php.exe` and `runtime\python\python.exe`. PHP 8.4.x (locked deps need ≥8.4.1), Python 3.12.10 embeddable with pinned packages.
6. **Should Playwright browsers be bundled?** Yes for offline reliability: Chromium r1134 (~344.5 MiB) must stay in lockstep with pinned Playwright 1.47.0.
7. **Is NSIS still the best fit?** Yes for MVP — it is the only implemented packaging path and matches the staged payload model. It must be parameterized and hardened.
8. **Is Tauri MSI/WiX worth considering?** Not now. No MSI/WiX source exists; MSI cannot be cross-compiled, requires VBSCRIPT for Tauri builds, and mainly benefits enterprise/GPO deployment. Reconsider later if enterprise distribution is required.
9. **What should the installation directory structure be?** Per-user default `%LOCALAPPDATA%\Programs\ApplyMate` (or per-machine `C:\Program Files\ApplyMate` only with approval): `ApplyMate.exe`, `ApplyMate.RuntimeManager.exe`, `app\backend`, `app\worker`, `runtime\php|mariadb|python|chromium`. Mutable state always `%APPDATA%\ApplyMate`.
10. **How should application data be preserved?** Preserve `%APPDATA%\ApplyMate` byte-for-byte on upgrade, repair and uninstall; keep `install.id`, DPAPI secrets, MariaDB datadir, `mariadb-identity.json`, `runtime-state.v2`, marker, diagnostics and backups. Current NSIS already preserves this directory on uninstall.
11. **How should upgrades work?** Detect existing install ID → drain/Stop via helper → backup DB/user data → replace only application binaries → preserve user data/marker → rebuild hash manifest → Start → health → commit version marker; rollback via snapshot + DB backup on failure.
12. **How should repair work?** Diagnose via status/health; reinstall application files only; never delete user data; state/DB repair requires explicit owner-approved flow because recovery/adoption are library-only and no `repair` CLI exists.
13. **How should uninstall work?** Authenticated Stop → remove install tree, shortcuts and uninstaller → preserve `%APPDATA%\ApplyMate`; optional full data removal only with explicit confirmation and exact scope.
14. **What are the major security risks?** Stale/unsigned payload and installers; secrets entering payload via wildcard copy; admin-by-default elevation; port collision with stub allocation; no installer version/downgrade gate; no supported repair path; WebView2 and signing unverified. Protected pipe/DPAPI design itself is strong.
15. **What is the estimated installer size?** Measured historical EXE 196.6 MiB; estimated typical offline installed footprint ~1.0–1.5 GB including Chromium (~350–450 MB) and optional offline WebView2 (~127 MB); minimum ~0.5–1.0 GB; staging needs 3–5 GB free. Runtime binary estimates are not byte-verified.
16. **What is the recommended implementation sequence?** Gate 0 owner decisions → Phase 0/P0 source integrity and reproducible staging → Phase 1/P1 install correctness and hardening → Phase 2/P2 operations → Phase 3/P3 polish. See the roadmap report.
17. **Which owner decisions are required before implementation?** Per-user vs per-machine; WebView2 offline mode; code-signing certificate and update key custody; auto-start policy; repair scope; version/update channel; Git approval to version missing sources; approval of external runtime binaries.

---

## 3. Main findings

- Current source is a **local desktop runtime architecture**: Tauri shell → helper pipe → five loopback services → Laravel-served Vue SPA. Core launch needs no internet.
- `backend/` is authoritative (41 migrations); root Laravel tree is stale (12 migrations). Root frontend assets are stale duplicates.
- Tauri bundling is disabled; the only installer is external NSIS over a staged payload. Admin `ApplyMate.nsi` has a hardcoded payload path and no exclusions; user test variant references a protected acceptance path (never used).
- `installer/ApplyMate.iss` is corrupted with foreign analysis text and must not be compiled.
- Runtime Manager implements strong identity, DPAPI secret storage, protected pipes, fail-closed readiness and safe shutdown — but no auto-start, no kill-on-close, no repair CLI, and a stub listener check in production port allocation.
- Version-control gap: installer, runtime manager, Tauri shell and worker helper sources are untracked.
- Existing setup EXEs (2026-11-27) predate current source (2026-12-03/04 edits).

---

## 4. Critical blockers (P0)

G-01 untracked sources · G-02 hardcoded payload path · G-03 no payload exclusions · G-04 missing runtime payload directories · G-11 stale binaries · G-20 wrong-tree packaging risk. Details in the gap register.

## 5. Recommended installer technology

External **NSIS with a parameterized staged payload and installer hooks**, retaining the existing copy-only baseline plus an explicit first-run handoff. Keep Tauri bundling disabled until resources/icons/per-machine policy are decided. Defer MSI/WiX.

## 6. Safety and environment evidence

- No XAMPP Apache/MySQL change; no connection to port 3306 or port 8000; no protected runtime (`37c32b63fcab9f08`, `7a7879e878ad1934`, `f1a264d1ab7a2293`) touched; no protected path used as a test target.
- No process termination, registry change, .env/key change, package install, model download, GPU change, Git staging/commit/push or destructive command.
- Git before/after: HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, 249 dirty files, 0 staged — unchanged.
- Disk: ~12.56 GB free on C: at start and finish.
- Protected-path string `ApplyMate-Acceptance` was observed only inside the historical test NSIS script; it was not accessed or executed.

## 7. Limitations / unverified assumptions

No installer compile, Windows deployment, DPAPI decryption, pipe handshake, migration, MariaDB readiness, WebView2 behavior, code-signing validation or ACL test was executed. Externally staged runtime binaries and browser payloads were not byte-verified. Size estimates for those components are explicitly labeled.

## 8. Exact next action requested

Approve **Gate 0 owner decisions** (per-user vs per-machine, offline WebView2 mode, signing/update keys, auto-start, repair scope, version policy, Git versioning of missing sources, and external runtime binary approval). After those decisions, Phase 1 can begin: version the missing sources, parameterize NSIS, build a clean hash-verified payload and rebuild binaries from current source.

**Final verdict:** `NOT READY` — installer implementation must not begin until the P0 gaps and owner decisions above are resolved.
