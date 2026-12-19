# ApplyMate Priority 4.1.2 — D-02 Dependency and Legacy Reference Map

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Scope:** dependency relationships among canonical trees and classification of references to legacy/duplicate trees.
**Evidence:** `ApplyMate-Priority-4.1.2-D02-Canonical-Source-Ownership-Matrix.md` (ownership), Priority 4 architecture research §3–7, targeted reference scan performed in this phase.
**Mode:** Read-only. No tree modification.

---

## 1. Dependency relationships (verified)

| From | To | Relationship | Evidence | Required for build? |
|---|---|---|---|---|
| `frontend/` | `backend/public/build` | Vite emits SPA + `manifest.json` | `frontend/vite.config.ts:38-41` | YES |
| `backend/public/build` | `src-tauri/` | `frontendDist` consumed by shell | `src-tauri/tauri.conf.json:7` | YES |
| `src-tauri/` | `runtime-manager/` | Spawns/verifies helper via named pipe; expects EXE at install root | `src-tauri/src/helper_lifecycle.rs`, `lib.rs` | YES |
| `runtime-manager/` | `backend/` | Launches PHP server + `artisan queue:work` + `schedule:work` with `app\backend` workdir | `runtime-manager/src/service_spec.rs:519` | YES |
| `runtime-manager/` | `worker/` | Launches `app\worker\launcher.py` | `runtime-manager/src/service_spec.rs:520`, `python_config.rs:445-479` | YES |
| `backend/` | protected pipe | DB config + APP_KEY at boot | `backend/app/Providers/RuntimeDatabaseConfigServiceProvider.php`, `RuntimeAppKeyServiceProvider.php` | YES |
| `worker/` | `backend/` | HTTP POST `/tasks` with `X-WORKER-TOKEN` from DPAPI | `backend/app/Jobs/RunBrowserTask.php`, `worker/main.py` | YES (feature) |
| `frontend/` | `backend/` | Same-origin `/api/v1`, `/sanctum`, `/up` | `frontend/src/config/api.ts`, `services/api.ts` | YES |
| `installer/` | staging payload | Consumes staged tree; no source-tree dependency at install time | `installer/ApplyMate.nsi:16-18,52` | YES (external input) |

## 2. Active versus historical reference register

| ID | Reference string | Location | Active / Historical / Ambiguous | Installer implication |
|---|---|---|---|---|
| AR-01 | `../backend/public/build` | `frontend/vite.config.ts:38` | ACTIVE | Must build SPA into authoritative backend |
| AR-02 | `../backend/public/build` | `src-tauri/tauri.conf.json:7` | ACTIVE | Shell loads canonical SPA |
| AR-03 | `app/backend`, `app/worker`, `runtime/php`, `runtime/python`, `runtime/mariadb/bin` | `runtime-manager/src/service_spec.rs:516-527` | ACTIVE | Defines exact staged layout |
| AR-04 | `../backend/public/build` | `scripts/spa-checksum.mjs:7` | ACTIVE | SPA validation target |
| AR-05 | `resources/js/app.js`, `resources/css/app.css` | `frontend/vite.config.ts:45-46` | ACTIVE (frontend-local) | Do not mistake for root legacy tree |
| AR-06 | `resources/css/app.css`, `resources/js/app.js` | `scripts/spa-checksum.mjs:43` | ACTIVE (frontend-local) | Same |
| HR-01 | `..\src-tauri\target\release\applymate-shell.exe`, `..\backend\*` | `installer/ApplyMate.iss:34-35` | HISTORICAL | Script corrupted; not release path |
| HR-02 | `..\runtime\php|mariadb|python\*` | `installer/ApplyMate.iss:36-38` | HISTORICAL / AMBIGUOUS | Points to absent tree; do not use script |
| HR-03 | root `public/build`, root `resources/js`, root Laravel `app/` | root `vite.config.js`, reports | HISTORICAL | Preserve; never package |
| AM-01 | `src-tauri/ui/index.html` "Not integrated" | `src-tauri/ui/` | AMBIGUOUS | Stale skeleton; not in current config |
| AM-02 | hardcoded acceptance payload path | `installer/ApplyMate-UserTest.nsi:13-15` | AMBIGUOUS | Test-only; never access or use |
| AM-03 | corrupted assistant text + absolute report path | `installer/ApplyMate.iss:56-62` | AMBIGUOUS | Retain as evidence; exclude from builds |

## 3. Boundary risks

- **Wrong-tree packaging:** wildcard staging could copy root Laravel artifacts instead of `backend/`; D-02 canonical mapping plus allowlist must prevent this (see D-10 allowlist plan).
- **Stale SPA:** `frontend/dist` and root `public/build` have no `index.html`; only `backend/public/build` is shippable.
- **Helper naming:** build output `applymate-runtime-manager.exe` must be staged as `ApplyMate.RuntimeManager.exe` for both shell and installer contracts.
- **Legacy config divergence:** root providers (3) and migrations (12) differ from backend (4/41); packaging root would omit AI/RBAC features.

## 4. Preservation statement

Ambiguous and historical references were recorded without change. No file was moved, merged, deleted, renamed or overwritten. No protected path was accessed.

## 5. D-02 acceptance cross-reference

Ownership matrix and acceptance criteria are in `ApplyMate-Priority-4.1.2-D02-Canonical-Source-Ownership-Matrix.md` §5–6. This map supplies the dependency and reference evidence for those criteria.

**D-02 verdict:** `ACCEPTED` (no source movement required).
