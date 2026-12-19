# ApplyMate Priority 4.1.3 — `src-tauri/ui/**` Inclusion Decision

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only. No asset regenerated, moved, deleted or modified.
**Verdict:** `EXCLUDE` from installer source inclusion manifest.

---

## 1. Question

Should `src-tauri/ui/index.html` and `src-tauri/ui/styles.css` (currently counted in the 18 packaging paths) be included as installer source?

## 2. Evidence (NEWLY VERIFIED)

| Evidence | Path / line | Observation |
|---|---|---|
| Active frontendDist | `src-tauri/tauri.conf.json:7` | `"frontendDist": "../backend/public/build"` |
| Active webview URLs | `src-tauri/src/lib.rs:404,406` | `WebviewUrl::External(app_url)` / `WebviewUrl::App(app_url)` using the helper-provided local backend URL |
| Fallback asset | `src-tauri/src/lib.rs:388` | fallback loads `index.html` from `frontendDist` (i.e. `backend/public/build/index.html`), not from `src-tauri/ui/` |
| No references to `ui/` | grep across `src-tauri/src/*.rs`, `tauri.conf.json`, `Cargo.toml`, `build.rs`, `capabilities/default.json` | 0 matches for `ui/` |
| Asset size/date | `src-tauri/ui/index.html` 683 B, `styles.css` 788 B, both 2026-11-18 | Tiny, unchanged legacy skeleton |
| Asset content | `src-tauri/ui/index.html` | Title "ApplyMate - Shell Skeleton"; text "R3C-1 minimal skeleton", "Shell running; no backend connection", "Runtime Manager — Not integrated (O-A1 open)", "Capabilities — None granted" |
| Canonical built SPA | `backend/public/build/index.html`, `manifest.json`, 44 files / 570,626 B | Present, generated from `frontend/` by Vite |

## 3. Analysis

- The current Tauri config and Rust entry point load the built SPA from `backend/public/build`; the fallback `index.html` also resolves there.
- No build script, Cargo target, capability or Rust code references `src-tauri/ui/**`. There is no build dependency on these files.
- The files are an obsolete skeleton that contradicts current configuration (claims no backend integration and no capabilities, while the shell now implements seven IPC commands and helper lifecycle).
- Including them would add stale UI content to the installer source set and could confuse future maintenance.

## 4. Unresolved questions

- None affecting the inclusion decision. The files remain preserved as historical evidence, consistent with D-02's legacy preservation statement.

## 5. Decision

`EXCLUDE` `src-tauri/ui/index.html` and `src-tauri/ui/styles.css` from the installer source inclusion manifest; retain on disk unchanged. Future manifest revision should move them to DO_NOT_INCLUDE/HISTORICAL (not performed in this phase).

**No assets were regenerated and no source file was modified.**
