# ApplyMate Priority 4.1.3 — D-01 Complete Secret Review

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` (baseline unchanged)
**Scope:** all 280 proposed inclusion paths (211 source/config, 51 tests, 18 packaging).
**Mode:** Read-only. No secret value printed to terminal or report. No file modified.

---

## 1. Method (reliable, bounded)

- Path list derived from the exact 280-path manifest categories, not from `git status -uall` (which previously produced corrupted/interleaved output and long-path warnings). Two earlier bulk attempts were excluded as unreliable; this review uses explicit, deterministic path sets.
- Batch size: **20 files per batch**, processed sequentially, each result captured separately.
- SOURCE: 211 paths → 11 batches (B0–B10: 20×10 + 11).
- TEST + PACKAGING: 69 paths → 4 batches (B0–B3: 20+20+20+9).
- Detection regex (one combined pass per file): high-signal key/token patterns (`sk-or-v1-`, `sk-proj-`, `ghp_…`, `BEGIN … PRIVATE KEY`), 64-hex token/hash pattern, and credential-assignment pattern (`password|client_secret|worker_token|api[_-]?key` followed by a quoted literal).
- Output was **path + match count only**; matched lines were never printed. Hit context was re-checked with quoted literals and 64-hex values replaced by `[REDACTED]` / `[HEX64]` before display.

## 2. Coverage

| Set | Expected | Scanned | Skipped | Failed/Inaccessible |
|---|---:|---:|---:|---:|
| SOURCE | 211 | 211 | 0 | 0 |
| TEST + PACKAGING | 69 | 68 | 1 (binary `src-tauri/icons/icon.ico`, not text-scannable) | 0 |
| **Total** | **280** | **279** | **1** | **0** |

Every expected path was processed exactly once; no batch returned corrupted or truncated output.

## 3. Findings by severity (no values)

| Severity | Finding count | Detail |
|---|---:|---|
| CRITICAL | 0 | No live API key, private key, OAuth client secret or password value found |
| HIGH | 0 | — |
| MEDIUM | 0 | — |
| LOW / INFO | 23 hit paths | All classified below as code identifiers, protocol constants, synthetic test values or Cargo checksums |

### Hit classification (tool observations)
- **High-signal secret patterns:** 0 matches across all 279 scanned text files.
- **64-hex constants (expected):** protocol challenge/zero-token constants in `app/Services/PipeRuntimeAppKeyClient.php:15`, `app/Services/RuntimeConfigClient.php:21`, `backend/app/Services/PipeRuntimeAppKeyClient.php:15`, `backend/app/Services/RuntimeConfigClient.php:21`, `runtime-manager/src/server.rs:437`; hash pins and test data in `runtime-manager/src/{mariadb_init,command_supervision,db_probe,inspect,laravel_probe,readiness,service_spec,start_lifecycle,worker_probe}.rs`; `runtime-manager/tests/generic_first_run.rs:174,213`.
- **Credential-assignment patterns (expected code, not values):** `backend/app/Services/RestoreService.php:208` (config key names), `runtime-manager/src/{db_shutdown.rs:839,stop_lifecycle.rs:1394}` (`password: <variable>.to_string()`), `runtime-manager/src/logging.rs:52` (`SECRET_KEYS` redaction list), `backend/tests/Unit/RuntimeDatabaseConfigTest.php:31` (synthetic test constant), `worker/tests/test_health_ready.py:79` (synthetic `WORKER_TOKEN` assignment).
- **Cargo lock files:** `runtime-manager/Cargo.lock` (114 matches) and `src-tauri/Cargo.lock` (427 matches) are package integrity checksums, not credentials.
- **Binary skip:** `src-tauri/icons/icon.ico` is an image asset; text pattern scanning is not applicable.

## 4. Limitations (explicit)

1. Zero pattern matches do **not** prove absence of secrets; pattern-based review cannot detect novel encodings or human-readable secrets in prose.
2. One binary asset was not content-scanned; it is a known icon, not a configuration file.
3. No package-manager or runtime command was executed; no lockfile regeneration.
4. Contextual classification used redacted output; values were never reproduced.

## 5. Conclusion

Full path coverage achieved with reliable, bounded, separately captured batches. No CRITICAL/HIGH secret finding. All 23 pattern hits are explained as expected code constants, synthetic test values or dependency checksums.

**Condition verdict:** `PASS` — with the documented binary-skip and pattern-detection limitations.
