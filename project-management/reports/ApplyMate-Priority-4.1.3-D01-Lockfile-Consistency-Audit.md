# ApplyMate Priority 4.1.3 — D-01 Lockfile Consistency Audit

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Read-only. No package manager run, no lockfile regenerated, no dependency installed.

---

## 1. Dependency pair matrix

| Manifest | Lockfile | Manager | In 280 manifest? | Consistency verdict | Evidence | Outstanding issue |
|---|---|---|---|---|---|---|
| `backend/composer.json` | `backend/composer.lock` | Composer 2 | No (both tracked) | PASS (mapping + declared versions) | `php ^8.2`, `laravel/framework ^12.0`, `laravel/sanctum ^4.0`; lock `content-hash 241498ae…`, platform `php ^8.2`; prior audit: 86 prod / 35 dev, Laravel 12.72.0, Sanctum 4.4.0 | Production-only vendor not built; local vendor includes dev packages |
| `composer.json` (root) | `composer.lock` (root) | Composer 2 | No (both tracked) | PASS (mapping), duplicate root | root has no dompdf/phpword/pdfparser; 78 prod / 35 dev vs backend 86 prod | Dual-root dependency divergence (NEW-3) |
| `frontend/package.json` | `frontend/package-lock.json` | npm (lockfileVersion 3) | No (tracked; lock MODIFIED in working tree) | PASS (declared versions agree) | lockfileVersion 3; `@tauri-apps/api ^2.12.5`, `vue ^3.5.45`, `vue-router ^4.6.4`, `vite ^6.0.11` present in both | Modified lock must be versioned; clean HEAD lacks `@tauri-apps/api` |
| `package.json` (root) | `package-lock.json` (root) | npm (lockfileVersion 3) | No (both tracked) | PASS (mapping), legacy duplicate | no `@tauri-apps/api`; `vue-router 4.6.4` vs frontend lock `4.6.5` | Divergent npm roots |
| `src-tauri/Cargo.toml` | `src-tauri/Cargo.lock` | Cargo (lock format v4) | **Yes (both)** | PASS | `rust-version 1.90`, `tauri 2.12`; lock format `version = 4`; prior audit locked tauri 2.12.6 / tauri-build 2.7.5 | Lock currently untracked; must be versioned |
| `runtime-manager/Cargo.toml` | `runtime-manager/Cargo.lock` | Cargo (lock format v4) | **Yes (both)** | PASS | `rust-version 1.90`; exact `mysql =28.0.4`, `ureq =3.1.4`; lock format `version = 4`; entries `name = "mysql"` / `name = "ureq"` present | Lock currently untracked; must be versioned |
| `worker/requirements.txt` | **none** | pip | manifest tracked (not in 280); no lock | **FAIL — manifest without lock** | six exact `==` pins: fastapi 0.115.0, uvicorn 0.30.6, playwright 1.47.0, httpx 0.27.2, pydantic 2.9.2, python-dotenv 1.0.1 | No transitive lock/hash manifest; dev venv drifted to 3.14.7 / Playwright 1.65.2 |

## 2. Orphan lockfiles / competing manifests

- **Orphan lockfiles:** none found — every lockfile has a corresponding manifest.
- **Competing dependency roots:** two Composer roots (backend authoritative; root legacy), two npm roots (frontend authoritative; root legacy).
- **Python lock candidates checked and absent:** `worker/requirements.lock`, `worker/uv.lock`, `worker/poetry.lock`, `worker/Pipfile.lock`, `worker/constraints.txt`.
- **Manager/format compatibility:** Composer lock is standard JSON with `content-hash`; npm locks are `lockfileVersion 3` (compatible with npm 11.x detected locally); both Cargo locks are format v4 (compatible with Rust 1.100 dev toolchain, above declared 1.90 minimum). Node/npm are **unpinned in source** (`package.json` has no `engines`).

## 3. Documented vs actual versions

| Component | Documented requirement | Actual lock evidence | Agrees? |
|---|---|---|---|
| PHP platform | `^8.2` (composer.json + lock platform) | locked packages require ≥8.4.1 (prior audit) | Partially — effective minimum higher than declared |
| Laravel | `^12.0` | 12.72.0 | YES |
| Tauri | `2.12` | 2.12.6 | YES |
| tauri-build | `2.7` | 2.7.5 | YES |
| mysql (Rust) | `=28.0.4` | 28.0.4 | YES |
| ureq (Rust) | `=3.1.4` | 3.1.4 | YES |
| Vue / Vite | `^3.5.45` / `^6.0.11` | 3.5.45 / 6.4.6 | YES |
| Python direct pins | six `==` pins | no lock to compare; dev venv mismatched | NOT VERIFIED |

## 4. Limitations

- Composer `content-hash` was read but not recomputed (would require Composer command; not authorized).
- No `cargo metadata --locked`, `npm ci`, or `composer validate` was run.
- No package was downloaded or installed.

## 5. Conclusion

Manifest↔lockfile mapping is fully documented for all seven dependency pairs; declared versions agree with lock entries where a lock exists. Two material issues remain outside D-01's condition scope: **Python has no transitive lock**, and **dual Composer/npm roots diverge**.

**Condition verdict:** `PASS` — lockfile-to-manifest mapping resolved; residual issues are recorded as separate P4.1.1 blockers (D-02-adjacent canonicalization and D-05 Python distribution), not as D-01 condition failures.
