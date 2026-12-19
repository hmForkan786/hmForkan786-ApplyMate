# ApplyMate Priority 4.1.3 — `resources/js/**` Inclusion Decision

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only. No file moved, deleted, renamed or modified.
**Verdict:** `EXCLUDE` from installer source inclusion manifest.

---

## 1. Question

Should the eight untracked root-level `resources/js/**` files (currently counted in the 280-path inclusion manifest) be included as installer source?

## 2. Evidence (NEWLY VERIFIED)

| Evidence | Path / line | Observation |
|---|---|---|
| Authoritative backend | D-02 (accepted) | `backend/` is the canonical Laravel tree; root tree is legacy |
| Authoritative frontend | D-02 (accepted) | `frontend/` is canonical Vue SPA source |
| Canonical Vite entry | `frontend/vite.config.ts:43-46` | `input: [..., 'resources/js/app.js', 'resources/css/app.css']` — resolved relative to `frontend/` root |
| Canonical entry exists | `frontend/resources/js/app.js`, `frontend/resources/css/app.css` | Both present |
| Build output | `frontend/vite.config.ts:38-40` | `outDir: '../backend/public/build'`, `manifest: 'manifest.json'` |
| Backend asset resolution | `backend/resources/views/app.blade.php:16` | `@vite(['resources/css/app.css', 'resources/js/app.js'])` — keys resolved through `backend/public/build/manifest.json`, not through local source files |
| Manifest keys | `backend/public/build/manifest.json` | Contains `resources/js/app.js` / `resources/css/app.css` keys produced by the canonical frontend build |
| Root legacy Vite | `vite.config.js:10,18` | Input and `@` alias point to root `./resources/js` — legacy duplicate config |
| Root legacy Blade | `resources/views/app.blade.php:17` | Same `@vite` keys in legacy root tree |
| Root duplicate exists | `resources/js/app.js` and 7 more root files | Present but not referenced by canonical build or runtime |
| Backend duplicate exists | `backend/resources/js/app.js`, `backend/resources/css/app.css` | Present in canonical backend tree but not build inputs for frontend Vite config |

## 3. Analysis

- The production SPA is reproduced entirely from `frontend/` sources. Its Vite inputs resolve to `frontend/resources/...`, and its manifest is written into `backend/public/build`.
- Laravel renders the SPA via `@vite` keys resolved from that manifest; no root `resources/js` source file is needed at build or runtime.
- Root `resources/js/**` is referenced only by the legacy root `vite.config.js` and legacy root Blade — both explicitly preserved as legacy by D-02.
- Including root `resources/js/**` would risk packaging a stale duplicate frontend and contradicts the accepted canonical mapping.

## 4. Unresolved questions

- Whether the owner wants the entire root legacy tree preserved as historical evidence — yes, per D-02; this does **not** mean packaging it.
- `backend/resources/js/**` duplicates exist but are outside the 280 manifest and are not build inputs; no action required for D-01.

## 5. Decision

`EXCLUDE` root `resources/js/**` from the installer source inclusion manifest. Keep the files on disk unchanged as legacy evidence. The eight paths should be moved from REQUIRED_SOURCE to DO_NOT_INCLUDE in a future manifest revision (not in this phase).

**No source movement, deletion or modification was performed.**
