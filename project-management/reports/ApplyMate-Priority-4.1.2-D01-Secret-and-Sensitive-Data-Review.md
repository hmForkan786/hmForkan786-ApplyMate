# ApplyMate Priority 4.1.2 — D-01 Secret and Sensitive Data Review

**Research date:** 2026-12-05
**Git HEAD:** `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`
**Scope:** the 280 proposed inclusion files (211 source/config, 51 tests, 18 packaging).
**Mode:** Read-only. No secret value was printed to terminal or report. No staging or modification.

---

## 1. Method and evidence limits

1. Reused the Priority 4.1 name/structure review, which classified all 764 non-POC untracked files and found no `.env`, private-key, certificate, database or user-data files inside the 280-file inclusion set.
2. **NEWLY VERIFIED:** targeted read-only content scan of 11 high-risk files using high-signal patterns only (`sk-or-v1-`, `sk-proj-`, `BEGIN RSA/OPENSSH/PRIVATE KEY`, 64-hex token). Output was counts only — no matched lines or values. All 11 returned `0` hits:
   `backend/config/runtime.php`, `backend/config/updates.php`, `backend/config/ai_safety.php`, `backend/config/ai.php`, `config/runtime.php`, `worker/launcher.py`, `worker/protected_token.py`, `installer/ApplyMate.nsi`, `installer/ApplyMate-UserTest.nsi`, `src-tauri/src/lib.rs`, `src-tauri/src/helper_lifecycle.rs`.
3. Two attempted bulk verification commands produced **corrupted, interleaved output** (binary bytes and unrelated coverage JSON) and are **excluded as evidence**. Consequently, a full content-level scan of all 280 files is `NOT VERIFIED`.
4. No `.env` file was opened; only file names and pattern counts were inspected.

---

## 2. Confirmed findings (no secret exposure)

| Finding | Paths | Severity | Status |
|---|---|---|---|
| No environment/secret files in 280-file inclusion set | all 280 (prior classification) | INFO | CONFIRMED |
| No private key/certificate files in inclusion set | all 280 | INFO | CONFIRMED |
| No runtime database or user-data files in inclusion set | all 280 | INFO | CONFIRMED |
| High-signal secret patterns absent in highest-risk files | 11 paths listed in §1.2 | INFO | NEWLY VERIFIED |
| `.env.example` files contain key names/placeholders only; they are modified tracked files, **not** in the 280 inclusion set | `.env.example`, `backend/.env.example`, `frontend/.env.example`, `worker/.env.example` | LOW | CONFIRMED FROM PRIOR AUDIT |
| Synthetic test token literal (name checked; value not printed) | `worker/test_control.py` | LOW | CONFIRMED FROM PRIOR AUDIT |
| NSIS test variant contains developer-specific absolute path, not a credential | `installer/ApplyMate-UserTest.nsi:13-15` | LOW | CONFIRMED |
| Corrupted `.iss` contains assistant prose and an absolute report path | `installer/ApplyMate.iss:56-62` | LOW | CONFIRMED (retain as historical) |

---

## 3. Suspected / informational indicators (names only)

| Indicator | Paths | Assessment |
|---|---|---|
| Config key *names* (not values): `APP_KEY`, `DB_PASSWORD`, `BROWSER_WORKER_TOKEN`, `GMAIL_CLIENT_SECRET`, AWS/MAIL keys | `.env.example` variants; `backend/config/{services,ai,app}.php` | Expected configuration placeholders; no values observed. LOW |
| Runtime control hash / public-key path names | `backend/config/runtime.php`, `backend/config/updates.php` | Non-secret identifiers; hash values not present in source. LOW |
| DPAPI/secret handling symbols | `runtime-manager/src/{protected_secret,runtime_secrets,app_key,server}.rs`, `worker/protected_token.py` | Source code only; no ciphertext or plaintext secrets. LOW |
| AI provider credential fields | `backend/app/Services/Ai/...`, `frontend/src/pages/AiSettings.vue` | Encrypted `AiSetting.api_keys`; masked UI; no values in source. LOW |

No CRITICAL or HIGH secret finding was confirmed or suspected.

---

## 4. Excluded from secret review (by design)

- 5 generated artifacts: two setup EXEs, `tsconfig.tsbuildinfo`, `skills-lock.json`, `runtime-manager/stop-test.log`.
- 303 historical files under `project-management/` and `worker/docs/` (may reference protected paths in prose; not installer inputs).
- 176 optional tooling files under `.opencode/`, `.agents/`.
- 39,072 POC runtime files (contain logs/data; never packaged, never cleaned).
- All `.env` files (not part of inclusion set; values never read).

---

## 5. D-01 condition assessment

- "Secret review completed without exposing values": **SUBSTANTIALLY MET** for name/structure review and targeted high-risk content scan; **NOT VERIFIED** for full 280-file content scan due to corrupted bulk output.
- "No unresolved critical or high-risk inclusion remains": **MET** — no CRITICAL/HIGH finding.
- Overall D-01 condition verdict: `PARTIAL` — documentation is complete; full content-level verification requires a later authorized, non-corrupted scan.

**No secret value appears in this report or terminal output.**
