# ApplyMate Runtime Payload Manifest Specification

**Date:** 2026-11-26  
**Status:** Draft schema `1.0` for owner review — no manifest has been generated  
**Verdict:** `PARTIAL` (specification defined; implementation and payload generation pending)  
**Companion documents:** `ApplyMate-Runtime-Payload-Architecture.md`, `ApplyMate-Runtime-Payload-Build-and-Verification-Plan.md`.

---

## 1. Purpose

This document defines the authoritative machine-readable manifest for the immutable ApplyMate Windows x64 payload. The manifest is the single integrity record consumed by:

1. the build pipeline (generation and self-verification),
2. the future NSIS installer (pre-install verification),
3. the Runtime Manager packaged first-run path (fail-closed preflight).

It describes **files only**. It never contains secrets, generated user data, absolute host paths, or installation-specific identity.

This payload manifest is distinct from the already-existing SPA build manifest at `app/backend/public/build/manifest.json` consumed by `runtime-manager/src/laravel_probe.rs:206-228`. Do not merge, rename, or substitute the two.

---

## 2. File identity and general rules

- Proposed filename: `payload-manifest.json`, at the install root.
- Encoding: UTF-8, LF line endings, no BOM, no trailing commas.
- Paths: forward slashes, relative to the install root, case-insensitively unique after normalization.
- Forbidden path forms: absolute paths, drive prefixes, UNC prefixes, `..`, `.` segments, empty segments, reparse/junction targets, duplicate paths with different casing.
- Hash algorithm: SHA-256, lowercase hex, 64 characters.
- Sizes: decimal byte counts.
- Timestamps: UTC ISO-8601 (`YYYY-MM-DDTHH:MM:SSZ`).
- All `<...>` values below are placeholders. No example hash in this document is a real artifact digest.

---

## 3. Top-level schema

```json
{
  "schema_version": "1.0",
  "manifest_version": "1",
  "generated_at": "<UTC ISO-8601>",
  "generator": {
    "name": "<build tool name>",
    "version": "<build tool version>"
  },
  "app": {
    "name": "ApplyMate",
    "version": "0.1.0",
    "product_name": "ApplyMate",
    "identifier": "com.applymate.desktop"
  },
  "target": {
    "os": "windows",
    "arch": "x86_64",
    "pe_machine": "0x8664",
    "install_root_relative": "."
  },
  "integrity": {
    "hash_algorithm": "sha256",
    "canonical_path_rules": "relative-forward-slash-no-parent-no-absolute-no-unc",
    "file_count": 0,
    "aggregate_sha256": "<sha256-hex>"
  },
  "components": [],
  "exclusions": [],
  "user_data_paths": []
}
```

### 3.1 Top-level field contract

| Field | Required | Validation |
|---|---:|---|
| `schema_version` | Yes | Must be exactly `1.0`; unsupported values fail closed |
| `manifest_version` | Yes | Positive integer string; increments on any breaking schema edit |
| `generated_at` | Yes | Parseable UTC ISO-8601 |
| `generator.name`, `generator.version` | Yes | Non-empty, no secrets; recorded for chain of custody |
| `app.name`, `app.version`, `app.product_name`, `app.identifier` | Yes | Must match the approved build inputs; `version` matches Tauri `0.1.0` until bumped |
| `target.os`, `target.arch`, `target.pe_machine` | Yes | `windows`, `x86_64`, `0x8664` only for this release line |
| `target.install_root_relative` | Yes | Must be `.` |
| `integrity.hash_algorithm` | Yes | `sha256` only |
| `integrity.canonical_path_rules` | Yes | Fixed literal above |
| `integrity.file_count` | Yes | Non-negative integer; must equal total inventory entries |
| `integrity.aggregate_sha256` | Yes | SHA-256 over the canonical inventory digest input; verified by builder and verifier |
| `components` | Yes | Non-empty array; every required component present exactly once |
| `exclusions` | Yes | Array of non-secret patterns; documents what the build must never include |
| `user_data_paths` | Yes | Non-secret relative paths only; no contents, no identity values |

---

## 4. Component entry

```json
{
  "name": "mariadb",
  "version": "10.11.20",
  "required": true,
  "path": "runtime/mariadb",
  "entrypoint": "runtime/mariadb/bin/mysqld.exe",
  "architecture": "x86_64",
  "vendor": "MariaDB Foundation",
  "source": {
    "type": "official_archive",
    "url": "<official vendor URL>",
    "published_sha256": "<sha256-hex>",
    "retrieved_at": "<UTC ISO-8601>"
  },
  "license": {
    "spdx": "GPL-2.0-only",
    "notice_path": "legal/mariadb-LICENSE.txt",
    "verified": true
  },
  "dependencies": [
    { "name": "windows-vc-runtime", "version": "<approved version>", "required": true }
  ],
  "files": [
    {
      "path": "runtime/mariadb/bin/mysqld.exe",
      "size_bytes": 0,
      "sha256": "<sha256-hex>"
    }
  ]
}
```

### 4.1 Component field contract

| Field | Required | Validation |
|---|---:|---|
| `name` | Yes | Stable identifier; unique across manifest |
| `version` | Yes | Exact version string from approved candidate matrix; no ranges |
| `required` | Yes | Boolean. `false` allowed only for owner-approved optional components |
| `path` | Yes | Relative directory; must exist unless explicitly optional and absent |
| `entrypoint` | Conditional | Required for executable components; must be inside `path`, must be a file |
| `architecture` | Yes | `x86_64` for this release; mismatch fails closed |
| `vendor` | Yes | Non-empty official owner/publisher name |
| `source.type` | Yes | `official_archive`, `official_installer`, `locked_registry`, `project_build` |
| `source.url` | Yes for vendor artifacts | Official URL previously verified; no invented URLs |
| `source.published_sha256` | Yes for vendor artifacts | Must equal vendor-published digest; absence is a blocker, not a warning |
| `source.retrieved_at` | Yes | UTC ISO-8601 |
| `license.spdx` | Yes | SPDX identifier or `PENDING` with a linked open decision |
| `license.notice_path` | Yes | Path under `legal/`; must be a file in inventory |
| `license.verified` | Yes | Boolean; `false` requires an open decision ID |
| `dependencies` | Yes | Array; empty allowed; each must resolve to a manifest component or an approved external prerequisite |
| `files` | Yes | Non-empty array; every file path unique, contained in `path`, non-secret |

### 4.2 File inventory field contract

| Field | Required | Validation |
|---|---:|---|
| `path` | Yes | Canonical relative path; no traversal, absolute path, UNC, or reparse target |
| `size_bytes` | Yes | Exact decimal byte count of staged file |
| `sha256` | Yes | Exact lowercase SHA-256 of staged file |

---

## 5. Required component set

The following component names are mandatory for schema `1.0` in this release line:

| Component name | Entrypoint / anchor | Source of version constraint |
|---|---|---|
| `shell` | `ApplyMate.exe` | Tauri 2.12 / product version |
| `runtime-manager` | `ApplyMate.RuntimeManager.exe` | Runtime Manager source build |
| `mariadb` | `runtime/mariadb/bin/mysqld.exe` | 10.11.20 candidate; initializer hash in `mariadb_init.rs:28-33` |
| `php` | `runtime/php/php.exe` | 8.4 candidate; 16-extension allowlist in `php_config.rs:25-42` |
| `python` | `runtime/python/python.exe` | 3.12 embeddable candidate; locked cp312 wheels |
| `chromium` | `runtime/chromium/...` | Playwright 1.47.0 → Chromium r1134 |
| `laravel-backend` | `app/backend/public/index.php` | `backend/composer.lock`, plus built SPA |
| `spa-build` | `app/backend/public/build/manifest.json` | Frontend build output; must contain `resources/js/app.js` and `resources/css/app.css` with `isEntry: true` (`laravel_probe.rs:27-31`, `600-651`) |
| `worker` | `app/worker/main.py` | `worker/requirements.txt:1-6` |
| `legal-notices` | `legal/...` | Stage 3D-2 D5 / O-L1 |
| `config-templates` | `config/...` | Non-secret templates only |

Optional components must be explicitly marked `required: false` with an owner-approved reason recorded in the acceptance report; no secret-bearing component is eligible.

---

## 6. Per-component dependency declarations

Dependencies must be explicit, not inferred from file presence.

| Component | Required declarations |
|---|---|
| `php` | The 16 extensions `ctype, dom, fileinfo, filter, hash, iconv, json, libxml, mbstring, openssl, pcre, session, tokenizer, xml, zlib, pdo_mysql`; PHP ini template under `config/`; extension files under `runtime/php/ext/` |
| `laravel-backend` | `vendor/autoload.php`, `artisan`, no `bootstrap/cache/config.php`, locked Composer production packages; `php` |
| `spa-build` | `manifest.json` and every asset referenced by it; required entries `resources/js/app.js`, `resources/css/app.css` with `isEntry:true`; SPA shell `<div id="app">`; must match `frontendDist` |
| `python` | Locked wheels for `fastapi 0.115.0`, `uvicorn 0.30.6`, `playwright 1.47.0`, `httpx 0.27.2`, `pydantic 2.9.2`, `python-dotenv 1.0.1`, plus transitive wheels |
| `worker` | `python`, `chromium`, `main.py`, `launcher.py`, loopback-only host contract, state-dir contract |
| `mariadb` | `mariadb-install-db.exe`, `mysql_config.pl`, x64 PE, approved port policy `3313`, expected identity `10.11.20-MariaDB` |
| `shell` | WebView2 prerequisite with approved minimum build (O-B3, still pending); `runtime-manager` named pipe identity |
| `runtime-manager` | No database credentials in payload; identity generated at first-run `--execute` |

---

## 7. Validation algorithm (fail closed)

Validation must stop at the **first** failure and produce a secret-free structured code. No warning-only mode is permitted for integrity failures.

| Order | Check | Failure code |
|---:|---|---|
| 1 | Manifest file missing in packaged mode | `runtime_payload_manifest_missing` |
| 2 | JSON parse / required field missing / wrong type | `runtime_payload_manifest_invalid` |
| 3 | `schema_version` not `1.0` | `runtime_payload_unsupported_schema` |
| 4 | `target` is not `windows`/`x86_64`/`0x8664` | `runtime_payload_unsupported_architecture` |
| 5 | Component version outside approved candidate set | `runtime_payload_unsupported_version` |
| 6 | Path traversal, absolute/UNC path, duplicate normalized path, reparse point | `runtime_payload_path_escape` |
| 7 | Required component absent or marked optional without approval | `runtime_payload_dependency_missing` |
| 8 | Declared file absent, wrong size, or SHA-256 mismatch | `runtime_payload_checksum_mismatch` |
| 9 | Undeclared file in payload root (strict mode) | `runtime_payload_undeclared_file` |
| 10 | License notice path missing or `verified:false` without open decision | `runtime_payload_license_missing` |
| 11 | Aggregate digest mismatch / `file_count` mismatch | `runtime_payload_aggregate_mismatch` |
| 12 | Any forbidden path or secret pattern matched | `runtime_payload_forbidden_content` |

Additional rules:

- A present-but-invalid manifest never falls back to directory-only checks.
- A missing manifest fails closed in packaged mode; the legacy isolated fixture seam remains available only to offline tests and must never be selected in production.
- `runtime_payload_checksum_mismatch` covers zero-byte stub substitution; size `0` is never treated as a pass unless the manifest explicitly records size `0` for a legitimately empty file and the owner approves it.
- Validation is performed before any MariaDB init, Laravel start, worker start, named-pipe use, or state mutation.
- The SPA build manifest must independently satisfy `laravel_probe.rs` entry requirements; a payload manifest pass does not excuse a missing or malformed SPA manifest.
- Result codes map to first-run stage `runtime_config` or `artifact_identity` and CLI exit `6` (`preflight_blocked`) or `7` for execution-time verification failure. No secret material appears in messages.

---

## 8. Exclusions declaration

`exclusions` must document, at minimum, these patterns. The build must also enforce them independently; a manifest declaration alone is not an exclusion control.

```text
.env
.env.*
*.sqlite
*.sqlite3
*.db
*.log
**/database/**
**/datadir/**
**/node_modules/**
**/.git/**
**/bootstrap/cache/*.php
**/storage/framework/cache/**
**/storage/framework/sessions/**
**/storage/framework/views/**
**/runtime-state/**
**/secrets/**
*.pem
*.pfx
*.p12
*.key
*.crt
*.cer
**/*token*
**/*credential*
**/*backup*
**/*Acceptance*
**/R16-Isolated/**
**/R11/**
**/R8/**
**/temp/**
**/tmp/**
installer/ApplyMate.iss
```

`config/.env.example` is excluded even though it is non-secret, to keep the payload surface minimal and avoid confusion with a live `.env`.

---

## 9. User-data paths declaration

`user_data_paths` records **names only** under the user-data root:

```text
runtime-state/
mariadb/my.ini
database/
php/php.ini
logs/
backups/
```

No file content, generated identity, DPAPI blob, password, token, or database entry may appear in the manifest.

---

## 10. Change control

- Any version, hash, source URL, or dependency change requires: owner approval, updated candidate matrix in the architecture report, updated source constants where applicable (notably MariaDB in `mariadb_init.rs`), regenerated manifest, new aggregate digest, and a full Stage A/B verification pass.
- Manifest schema changes require `manifest_version` and `schema_version` increments plus a new acceptance report reference.
- The manifest must never be edited in place on a staged payload; generate a new run-specific manifest and verify it from a fresh process.

---

## 11. Conclusion

This specification defines a complete, secret-free, fail-closed manifest contract. It is a design artifact only: no manifest file has been generated, no payload has been staged, and no Runtime Manager or installer code has been changed to consume it.
