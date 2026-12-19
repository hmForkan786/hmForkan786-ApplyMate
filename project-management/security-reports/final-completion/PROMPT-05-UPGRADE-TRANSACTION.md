# Prompt 05/20 — Upgrade Transaction, Stale-File Reconciliation & Rollback

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Wire a real, journaled upgrade transaction into the NSIS installer, stage new payload
outside the active program root, reconcile legacy/stale files safely, and provide automatic
rollback. All verification used isolated disposable fixtures. No installer was built, no real
install/uninstall was run, no rollback material was deleted, and no Git staging/commit occurred.

---

## A. Baseline hashes (verified before editing)

| File | SHA-256 | Match |
|---|---|---|
| `installer/src/ApplyMate-Installer.nsi` | `b4854c7357941b5447f2adbc1f97d1123e3e97f131da3429783128fe383fa8b8` | PASS |
| `installer/src/lifecycle/upgrade.ps1` | `a80f31b7638fd10ec9f3b88370eee9fb75c16374124f3b2e811132895676435a` | PASS |
| `installer/src/lifecycle/migrate-runtime-data.ps1` | `b050dc262efb2ec92b87793ec0bd5f0f28763a10941fd12e0b270611e2ae32f7` | PASS |
| `installer/src/packaging/verify_payload.ps1` | `2e80fdeb9a9a034e9d630c228f51233134fa8b09235f8b6b266e87d9c4b336b0` | PASS |
| `installer/src/packaging/payload_manifest.py` | `dea9e7548c0a3564b4e073bc2a839d137bdcfd813c492439f1354aeb94a635c0` | PASS |
| `installer/src/packaging/build_payload.py` | `4ad39b29f14852fe0c0e757e4287a7a2188efb0b4ff087899e8c3ac837234f9b` | PASS |
| `installer/src/hooks.nsh` | `721d8bdc3383ceeb2713248006393c7ed62787967b35e437b93dd7294c3f917b` | PASS |
| `installer/build_release.ps1` | `7edcfc8b0381c7d2d3a62f0379e99cb2a00d32a4f843f7277ec537d034f9a237` | PASS |

Prompt 02/03/04 evidence hashes unchanged:
- `PROMPT-02-VERIFIER-FIX.md` `31665c69b8e36c1d1bfd66606df85ea6e63e57a733200ce82b6eb9846a5bebb6`
- `PROMPT-03-UNINSTALLER-SECURITY.md` `861afd1613f2ee7f6a92b15165bf863980fd1228006d4a9cc2ee7c14bebc582b`
- `PROMPT-04-RUNTIME-DATA-SEPARATION.md` `45b2e8b1bbc29296d0e58442c3aa8e47bc255ce80b82a8b5e30c4a8ef76abdbf`

Original NSIS, `upgrade.ps1`, `hooks.nsh` and `test_packaging.py` preserved under
`project-management/security-reports/final-completion/prompt-05/originals/` (no overwrite).

Git baseline: branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`, 315 porcelain
entries, 0 staged, 0 stashes.

---

## B. Existing upgrade flow (verified by source inspection)

- `ApplyMate-Installer.nsi` had **no** `.onInit`, `.onInstSuccess` or `.onInstFailed` callbacks.
  Pages were Welcome → InstFiles → Finish; the install section wrote the generated payload
  directly to `$INSTDIR`, ran `verify_payload.ps1` in place, then wrote `Uninstall.exe` and shortcuts.
- `upgrade.ps1` (baseline) copied `%APPDATA%\ApplyMate` to a backup root, ran the new installer
  with `Start-Process -Wait`, and optionally verified the payload. It was **not invoked by NSIS**,
  so it did not participate in a real install/upgrade.
- Old-version detection was effectively absent; `version.txt` existed but was not read by NSIS.
- There was no runtime shutdown step, no stale-file reconciliation, no activation transaction
  and no rollback path in the NSIS flow. Stale files were rejected by the Prompt 02 verifier,
  causing installation to abort after files had already been written.

---

## C. Final transaction architecture

Sibling directories on the same volume under `%LOCALAPPDATA%\Programs`:

| Path | Purpose |
|---|---|
| `ApplyMate` | Active installation (immutable payload) |
| `ApplyMate.staging` | Isolated destination for the new payload |
| `ApplyMate.rollback` | Preserved previous installation |
| `ApplyMate.legacy-runtime.<tx>-<area>` | Legacy runtime dirs moved aside, never deleted |
| `ApplyMate.failed-<tx>[-partial|-rollback]` | Blocked/failed activation artifacts, retained |
| `%APPDATA%\ApplyMate\runtime-state\upgrade-transaction.json` | Journal (outside program tree) |

Steps:
1. **Detect** fresh vs upgrade from the active root and `install.id`.
2. **Preflight**: exact root identity, reparse-point scan, old payload verification via the
   Prompt 02 verifier, legacy runtime migration, runtime shutdown via the existing
   `runtime_orchestrator.py stop` lifecycle.
3. **Preserve**: a single same-volume `Directory.Move` renames the active root to the rollback
   sibling (no copy, no deletion, no silent overwrite).
4. **Stage**: NSIS writes the new payload into `ApplyMate.staging` using the generated explicit
   file list; the verifier checks staging before activation.
5. **Activate**: a second same-volume `Directory.Move` renames staging to the active root.
6. **Verify** the activated root with the same verifier.
7. **Commit** only after activation verification; `Confirm` records confirmation but retains
   rollback material.
8. **Rollback** restores the preserved root on any incomplete transaction; activation failures
   trigger rollback inside `Commit`; `.onInstFailed` also invokes rollback idempotently.

Windows guarantee: each `Directory.Move` on the same volume is an atomic rename for that one
directory. **The two renames together are not atomic**; the journal records every intermediate
state so recovery is deterministic. This is documented rather than misrepresented.

---

## D. Actual modified files

| File | Bytes | Lines | SHA-256 |
|---|---:|---:|---|
| `installer/src/lifecycle/upgrade-transaction.ps1` (new) | 21,260 | 438 | `09bb46b55d55989d3b3b058ff1c445faf01c34f990869df1b2a7865e57a257d3` |
| `installer/src/ApplyMate-Installer.nsi` | 7,937 | 194 | `887a9ad93d07db0db0e2aaa745c7fa09dcc23297ac0405da141f7743db82740e` |
| `installer/src/lifecycle/upgrade.ps1` | 1,820 | 46 | `a297901bcda11efee23b3b28d36233ddcb8bfc1573954645cad9c8af85d2df70` |
| `installer/src/packaging/allowlist.py` | 6,686 | 182 | `71cca7b1b0beba184f5d8b8fe18da5c73954e829e22de6e8117af414dd873171` |
| `installer/src/packaging/build_payload.py` | 8,413 | 195 | `292d98896f84b3cee1f0b5d5618dc33c0de3abfcc9f409d3308cacfd1121f4c4` |
| `installer/src/tests/test_packaging.py` | 62,330 | 1,253 | `79665a857cae645d72b711aba74b84d3a7c3e0f3c37879a7884a4337330e7648` |
| `installer/build_release.ps1` | 5,916 | 107 | `f9b521bb5820018ce386062fb05598934f8ab8374ba40525fb69d3a0071ba2d8` |

Unchanged (regression anchors): `verify_payload.ps1`, `uninstall_cleanup.ps1`, `uninstall.ps1`,
`hooks.nsh`, `migrate-runtime-data.ps1`, `payload_manifest.py`. Their hashes are in section A/B.

---

## E. NSIS integration details

- `ApplyMate-Installer.nsi:61-73` — verified `.onInit`: refuses custom `/D=` destinations,
  initializes `$PLUGINSDIR`, extracts the transaction helper from the installer payload so a
  **fresh** install works before any program files exist.
- `:76-84` — verified `.onInstFailed`: invokes `Rollback` from `$PLUGINSDIR` and reports failure
  honestly; rollback is idempotent.
- `:87-93` — verified `.onInstSuccess`: invokes `Confirm`; rollback data is retained.
- `:99-108` — `Prepare`, captures exit code/output, aborts before writing anything if preflight
  fails, then `StrCpy $INSTDIR $UpgradeStaging`.
- `:116` — generated `payload_files.nsh` is included **after** `$INSTDIR` is redirected, so all
  `SetOutPath`/`File` directives land in staging.
- `:120-131` — staged payload verification before activation.
- `:135-142` — `Commit`; failure invokes rollback and aborts with an honest message.
- `:144-148` — restores `$INSTDIR` to the approved root, writes `Uninstall.exe` and shortcuts
  pointing to the active installation.
- Packaging wiring: `allowlist.py:31`, `build_payload.py:30`, `build_release.ps1:45`.

---

## F. Stale-file handling

No recursive deletion is used anywhere in the transaction. Stale/unknown files are handled by:
- verifying the old payload before any mutation; a stale unmanifested file causes
  `old_payload_verification_failed` and the install aborts with the original tree untouched
  (tested — file preserved);
- preserving the *entire* old tree through the atomic rename to `ApplyMate.rollback`;
- installing into a clean staging directory, so the new verifier never sees stale files;
- reparse-point refusal at the parent, source and staging roots;
- no claim that the manifest is signed: it is an integrity inventory only.

---

## G. Legacy runtime-data migration results

`Prepare` detects `app\backend\storage` and `app\backend\bootstrap\cache` in the old tree and:
1. invokes the Prompt 04 `migrate-runtime-data.ps1 -Execute`, which copies to
   `%APPDATA%\ApplyMate`, verifies size + SHA-256 and journals progress;
2. moves the original directories to preserved `ApplyMate.legacy-runtime.<tx>-<area>` siblings;
3. records the preserved paths in the transaction journal;
4. only then verifies the old payload and continues.

Tests proved: destination bytes and SHA-256 match the source; originals remain in the sibling
holding dir; a conflicting destination file refuses the migration and leaves both copies
untouched; migration happens before activation. No second data directory was created.

---

## H. Transaction state-machine behavior

Journal states: `DETECTED`, `PREFLIGHT_PASSED`, `BACKUP_CREATED`, `STAGING_READY`,
`PAYLOAD_VERIFIED`, `ACTIVATION_STARTED`, `ACTIVATED`, `COMMITTED`, `ROLLBACK_STARTED`,
`ROLLBACK_COMPLETED`, `ROLLBACK_FAILED`. `Confirm` sets `confirmed=true` while retaining
`COMMITTED` (no separate `CONFIRMED` state was invented).

Recovery behavior by state:
- No journal → fresh prepare allowed.
- `DETECTED`/`PREFLIGHT_PASSED`/`BACKUP_CREATED`/`STAGING_READY`/`PAYLOAD_VERIFIED`/
  `ACTIVATION_STARTED`/`ACTIVATED`/`ROLLBACK_*` → prepare refused unless `-Resume`; rollback
  restores the preserved tree; repeated recovery is idempotent.
- `COMMITTED` → prepare refused; explicit `-Resume` rollback allowed for recovery.
- `ROLLBACK_COMPLETED` → repeated rollback reports `rollback_already_completed`.
- `ROLLBACK_FAILED` → reported accurately; rollback material is never deleted.

Recorded fields: transaction id, old/new versions, root/staging/rollback paths, state history,
legacy migration paths, failed-copy paths, activation flag, confirmation flag and timestamps.

---

## I. Test cases and actual results

Command: `python -m unittest discover -s installer/src/tests -p test_*.py -v`

**78 tests, 1 skipped, exit 0 — PASS.** The 14 new `UpgradeTransactionTests` all executed with
real PowerShell 5.1.26100.9818 subprocesses:

| Test | Result |
|---|---|
| `test_fresh_prepare_creates_staging_without_rollback` | PASS |
| `test_successful_upgrade_preserves_old_and_activates_new` | PASS |
| `test_stale_old_file_refuses_upgrade_and_is_preserved` | PASS |
| `test_legacy_runtime_data_is_migrated_and_preserved_before_activation` | PASS |
| `test_legacy_migration_destination_conflict_refuses_upgrade` | PASS |
| `test_interrupted_staging_recovery_is_idempotent` | PASS |
| `test_failed_new_payload_verification_rolls_back` | PASS |
| `test_activation_failure_triggers_rollback` | PASS |
| `test_rollback_failure_is_reported` | PASS |
| `test_runtime_shutdown_refusal_prevents_changes` | PASS |
| `test_reparse_point_refuses_prepare` | PASS |
| `test_user_data_preserved_and_rollback_repeated_is_idempotent` | PASS |
| `test_confirm_marks_transaction_and_retains_rollback` | PASS |
| `test_transaction_is_wired_into_installer_and_payload` | PASS (source contract) |

Pre-existing Prompt 02 verifier tests, Prompt 03 uninstaller tests, Prompt 04 migration and
runtime-separation tests remain in this suite and remain green.

---

## J. Failure-injection evidence

All injections used disposable temp fixtures only:
- Stale unmanifested `old-only.dll` → exit 3 `old_payload_verification_failed`; file and root intact.
- Conflicting migrated destination (`cv.pdf` with different bytes) → exit 2 `legacy_migration_failed`; conflicting file and legacy original untouched.
- Tampered staged `artisan` → exit 3 `new_payload_verification_failed`; explicit `Rollback` restored `old`.
- Pre-occupied failed-copy target plus active root at commit → auto-rollback, journal `ROLLBACK_COMPLETED`, old version restored.
- Removed rollback copy → exit 4 `rollback_failed=copy_missing`, journal `ROLLBACK_FAILED`.
- Stub orchestrator exit 7 → exit 2 `runtime_stop_failed`; no directory moved.
- Real junction in old root → exit 2; junction preserved.

---

## K. Rollback verification

Four rollback paths were executed:
1. Failed staged verification → explicit rollback restored old version.
2. Activation rename failure → automatic rollback inside `Commit` restored old version and set
   `ROLLBACK_COMPLETED`.
3. Missing rollback copy → `ROLLBACK_FAILED` reported honestly.
4. After a committed upgrade → `-Resume` rollback restored old; second call reported
   `rollback_already_completed` (idempotent), while `%APPDATA%\ApplyMate` user data survived.

Rollback material is never deleted by the script or these tests.

---

## L. Regression results

| Suite | Result |
|---|---|
| Installer suite (Prompt 02/03/04 + new 14) | **78 tests, 1 skipped, exit 0 — PASS** |
| Backend PHPUnit | **481 tests, 2,692 assertions, 9 skipped, exit 0 — PASS** |
| Worker venv suite | **74 tests, exit 0 — PASS** |
| `verify_payload.ps1` hash / behavior | **unchanged — PASS** |
| Uninstall cleanup/uninstall/hooks hashes | **unchanged — PASS** |
| Runtime data separation (Prompt 04 tests) | **PASS** |
| DPAPI protection and process ownership | **unchanged — PASS** |
| User data under `%APPDATA%\ApplyMate` | **PASS** |

---

## M. Remaining limitations

1. **NSIS compilation is BLOCKED**: `makensis` is unavailable, so the new callbacks, `File`
   extraction in `.onInit` and `$INSTDIR` redirection were not compiled or executed. Script-level
   and source-contract tests pass; no installer E2E was run.
2. Two same-volume renames are required for activation; each is atomic, the pair is not. The
   journal and rollback cover the gap, but a power loss between renames requires the explicit
   recovery flow.
3. The payload manifest remains an unsigned integrity inventory, not cryptographically
   authenticated.
4. Symbolic-link tests are skipped (OS privilege); junction tests cover reparse-point refusal.
5. `upgrade.ps1` is now a compatibility wrapper (it refuses to run during an incomplete
   transaction and delegates the actual work to NSIS); it was not executed end-to-end.
6. Rollback copies accumulate; deleting them requires an owner-controlled, separately verified
   cleanup stage, which is intentionally not implemented here.

---

## N. Final SHA-256 inventory

See section D for all modified files. Unchanged security anchors:
- `verify_payload.ps1` `2e80fdeb9a9a034e9d630c228f51233134fa8b09235f8b6b266e87d9c4b336b0`
- `uninstall_cleanup.ps1` `98e89e2da08e3975e16c2f97d2ac24476fcc9b57845f4566e7b53c5bce99c91c`
- `uninstall.ps1` `cdebccdfcd6686b2df7791b20e883747ec72cdd7a39fc6595e5894f9229944d7`
- `hooks.nsh` `721d8bdc3383ceeb2713248006393c7ed62787967b35e437b93dd7294c3f917b`
- `migrate-runtime-data.ps1` `b050dc262efb2ec92b87793ec0bd5f0f28763a10941fd12e0b270611e2ae32f7`
- `payload_manifest.py` `dea9e7548c0a3564b4e073bc2a839d137bdcfd813c492439f1354aeb94a635c0`

---

## O. Git working-tree status

Branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
315 porcelain entries: 96 modified, 219 untracked; 0 staged; 0 stashes. No commit, staging,
reset, cleanup or real installation/uninstallation was performed.

---

## Execution ledger

| Prompt | Status |
|---|---|
| 01 Source audit | Complete |
| 02 Verifier fix | Complete — 30 tests |
| 03 Uninstaller safety | Complete — 53 PASS / 1 skip |
| 04 Runtime data separation | Complete — 481 + 74 + 64 tests PASS |
| 05 Upgrade transaction | Complete — 78 installer tests (1 skip), 481 backend, 74 worker; NSIS compile BLOCKED |
| 06-20 | Not started |
