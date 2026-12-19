# ApplyMate Priority 4.1.1 — Packaging and Reproducible Build Remediation Plan

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Mode:** Design only. No installer script created/repaired, no build, no package install.
**Evidence baseline:** Priority 4 packaging/technology reports and Priority 4.1 Packaging/Version reports.

---

## 1. Installer script remediation strategy (DESIGN ONLY)

| Script | Newly verified | Future role | Treatment |
|---|---|---|---|
| `installer/ApplyMate.nsi` | Parameterized `PAYLOADDIR` (good); `File /r` and admin default remain | Production NSIS base, rebuilt from clean staging | Replace wildcard copy with generated explicit `File` directives; add payload hash gate and first-run handoff hook |
| `installer/ApplyMate-UserTest.nsi` | Hardcoded acceptance paths; user-level; writes `version.txt` | Acceptance-only variant | Keep for isolated acceptance; remove hardcoded paths in future revision |
| `installer/ApplyMate.iss` | **NEWLY VERIFIED:** repo-wide search found only self-references (line 2 comment, line 58 corrupted text); no build process references it | None | Retain as historical evidence; do not repair, delete or use |

No script was modified. No replacement NSIS script was created.

---

## 2. Explicit allowlist design (fail-closed)

### 2.1 Authoritative roots
- Source: `backend/`, `frontend/`, `src-tauri/`, `runtime-manager/`, `worker/` (G1 PASS).
- Build outputs: `backend/public/build`, `src-tauri/target/release/appmate-shell.exe`, `runtime-manager/target/release/appmate-runtime-manager.exe`.
- Approved payload roots: owner-supplied PHP/MariaDB/Python/Chromium/WebView2 directories (not present today).
- Staging: unique new directory outside protected paths; never copy the repository root.

### 2.2 Inclusion rules
1. Root: `ApplyMate.exe`, `ApplyMate.RuntimeManager.exe`, `payload-manifest.json`, generated `version.txt`.
2. `app/backend/`: explicit `artisan`, `composer.json`, `composer.lock`, `app/**`, `bootstrap/{app.php,providers.php}`, `config/**`, `database/{factories,migrations,seeders}/**`, `public/{index.php,.htaccess,build/**}`, `resources/**`, `routes/**`, production-only `vendor/**`.
3. `app/worker/`: `main.py`, `launcher.py`, `protected_token.py`, `requirements.txt`.
4. `runtime/php`, `runtime/mariadb/bin|share`, `runtime/python`, `runtime/chromium`: explicit binary/library sets only; MariaDB **never** `data/`, `data_backup*/`, `my.ini`, logs.
5. Every staged file must match an allowlist entry; unexpected file → build fails closed or requires explicit owner approval.

### 2.3 Denylist (defense in depth)
Regex classes: `(^|/)\.env(\..*)?$`; `\.(key|pem|crt|cer|pfx|p12)$`; `\.(sqlite|db|mdb|ibd|frm|bak|tmp|log|cache|map|pdb|d|rlib|gguf|onnx|safetensors)$`; directories `(^|/)(node_modules|\.venv|__pycache__|\.git|tests|coverage|project-management|installer|storage/logs|bootstrap/cache)(/|$)`; `auth.json`; `phpunit*`; `*backup*`.

### 2.4 Required-file gate
Mirror `install_layout.rs:58-72` (eight directories, three executables) plus `python_config.rs:445-479` (`main.py`, `launcher.py`) and `php_config.rs:708-739` (`artisan`, `public/index.php`). Reject reparse points and install/user-data overlap as current code does.

---

## 3. Hash manifest design (future)

- Format: `payload-manifest.json` with `schema_version`, `generator.name/version`, `application_version`, per-component versions, per-file `{relative_path, sha256, size, classification}`, aggregate SHA-256, acquisition sources, signature status, license references.
- Generate deterministically from canonical relative paths (sorted); no absolute host paths.
- Verify at build time and install time before finish page; fail closed on mismatch.
- A hash match alone is **not** authenticity — require official vendor source + signature where available + license evidence (per trust policy in final package).
- `scripts/spa-checksum.mjs` remains SPA-only; it is not a payload manifest generator.

---

## 4. Ordered build stages (future, not executed)

| # | Stage | Inputs | Outputs | Tools / versions | Precondition | Validation | Failure | Modifies repo? | Owner approval? |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Source checkout | approved Git baseline | clean worktree | Git at HEAD after versioning | D-01/D-02 approved | required paths present | stop | No | YES (versioning) |
| 2 | Dependency resolution | tracked lockfiles | installed deps | Composer 2.x, npm 11.x, Rust 1.90+; Node pin pending | locks tracked | `--locked` / `npm ci` success | stop | build dirs only | YES (Node pin) |
| 3 | Laravel production prep | `backend/` | prod-only `vendor`, no `.env`/tests | `composer install --no-dev --optimize-autoloader` | B-01 | manifest + no dev packages | stop | No (staging only) | NO |
| 4 | SPA build | `frontend/`, lock | `backend/public/build` | Vue 3.5.45 / Vite 6.4.6 | lock clean | `spa-checksum.mjs`, manifest keys | stop | No (output to build) | NO |
| 5 | Rust builds | `src-tauri/`, `runtime-manager/` | shell + helper EXEs | rust 1.90+, tauri 2.12.6 | locks tracked | hash vs baseline, then rebuild fresh | stop | No | YES (fresh build) |
| 6 | Payload acquisition | approved external sources | PHP/MariaDB/Python/Chromium/WebView2 | official vendor archives | D-03…D-07 | version, SHA-256, signature, license | stop | No | YES |
| 7 | Worker packaging | `worker/` + Python payload | `app/worker` + runtime | Python 3.12.10 pinned | D-05 | `all_pins_present()` pass | stop | No | NO |
| 8 | Allowlist staging | stages 3–7 outputs | staged tree | allowlist manifest | B-07 design approved | deny-list scan, no extras | fail closed | No | YES |
| 9 | Manifest generation | staged tree | `payload-manifest.json` | deterministic generator | stage 8 | per-file + aggregate hash | stop | No | NO |
| 10 | NSIS packaging | staged tree + script | setup EXE | NSIS 3.13 | script remediated | install-time hash gate | stop | No | YES (signing policy) |
| 11 | Signing | final EXE/binaries | signed artifact | owner certificate | D-11 | signature valid | stop | No | YES |
| 12 | Verification | final artifact + manifest | acceptance evidence | test harness | all above | clean-checkout acceptance | stop | No | NO |

---

## 5. Clean-checkout acceptance (future test)

1. Fresh checkout of approved Git baseline contains every path in source/test/packaging manifest.
2. Both Cargo locks, Composer locks and frontend lock present and clean.
3. Approved payloads available with pinned versions.
4. Payload hashes and signatures verified; Chromium vendor digest present.
5. Allowlist rejects an intentionally injected `.env`, database file and historical report.
6. Staged tree contains no secrets, user data, dev artifacts or POC files.
7. Build output versioned; manifest matches staged tree exactly.
8. Final installer inputs auditable and reproducible.

No clean checkout or build was performed in this phase.

---

## 6. Signing and failure handling

- Signing approach: owner-provided certificate; sign final installer and first-party EXEs; external vendor binaries retain vendor signatures where available.
- Failure handling: any stage failure stops the pipeline; no silently substituted model/binary/version; no fallback to POC or dev binaries; staged tree discarded only in an authorized isolated directory (never broad deletion).
- Security checks: secret scan, user-data scan, database-file scan, `.git` exclusion, signature verification, license notice presence, fail-closed unexpected-file rejection.

**Status:** `BLOCKED` — design complete; implementation and owner approvals required.
