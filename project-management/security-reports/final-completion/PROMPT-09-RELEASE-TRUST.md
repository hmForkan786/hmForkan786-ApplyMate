# Prompt 09/20 — Release Signing, Manifest Authentication & Installer Trust

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Implement authenticated manifest signing, release metadata, optional Authenticode signing
and trust-aware qualification. No production key, certificate, signature or owner approval was
created or used. No production installer was produced. No private key material was printed,
exported or stored in Git.

---

## A. Baseline source hashes (recorded before edits)

| File | Bytes | SHA-256 |
|---|---:|---|
| `installer/src/packaging/payload_manifest.py` | 4,097 | `d7b7925922b46a176d3be8d52b1bc93f60dce781854d134be12a3a2827863301` |
| `installer/src/packaging/qualification.py` | 14,796 | `1f2e918b8f00d697cc1366917da1e3b7319abad841d17c9890b80910fb3b228e` |
| `installer/src/packaging/qualify_payloads.py` | 1,627 | `8a9cb52b69e1ae34f4f79525428da418d8022296fd97f77e0adb8df213162a84` |
| `installer/build_release.ps1` | 5,663 | `86dd396f97ed65b70f198a9cbfc60028094b61a31f3309a6e3ee4becb61693da` |
| `installer/src/packaging/build_payload.py` | 12,923 | `11e1990cb85629e55f5129c32dbd17f572b56e8d05894fc8bb3e662084b33a03` |
| `installer/manifests/production-payload-qualification.json` | 4,593 | `9168733441c92704ee91464ef167b9e41b8769402e81b41c9c2a80ac82dba77e` |
| `installer/docs/PRODUCTION-RELEASE-METADATA.md` | 1,818 | `b5c190ed16b79835b450bda736685793b9ac41c3c9ce93a2028ed87d8bed2d6e` |
| `installer/docs/LICENSE-NOTICES-REQUIRED.md` | 1,859 | `38d8ed5cf0c918243b925f778b65823bd39bb732f6afa053adafb1e252ced27d` |
| `installer/src/ApplyMate-Installer.nsi` | 7,937 | `887a9ad93d07db0db0e2aaa745c7fa09dcc23297ac0405da141f7743db82740e` |
| `backend/app/Services/UpdateTrustService.php` | 3,845 | `3ca662733c35c748448c7a84fe0a7a8b33fc323402bbe0568a0b19382760db04` |

Prompt 02–08 evidence unchanged (P08 `816d20440bab3dd324978f4735c9a6fb037c0239e57419e1763add621598f8b0`).
`prompt-09/README-originals.md` records that copied files were made after early edits and are not
byte-identical baselines. Git: branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`,
315 porcelain entries, 0 staged, 0 stashes.

---

## B. Signing environment inspection (read-only)

- `signtool.exe`: **available** at
  `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\signtool.exe`; not on PATH.
- Code-signing certificates in `CurrentUser\My` and `LocalMachine\My`: **0**.
- Root stores contain CA roots (no private keys) only; `hasPrivateKey=False` on every listed cert.
  No approved publisher code-signing certificate exists.
- No PFX/P12 blob, private key, password or signing secret was read, printed or exported.
- Existing policy: `project-management/builds/P7-1-…/artifacts/sign-release.ps1` is a dry-run-by-default
  owner hook requiring a real 40-hex thumbprint, `/fd SHA256`, `/tr` timestamp and `/td SHA256`;
  it explicitly never accepts passwords/PFX. It is a historical artifact, not the canonical tool.
- PHP libsodium is available (`sodium_crypto_sign_detached` / `sodium_crypto_sign_verify_detached`);
  no Python Ed25519 library or OpenSSL executable is installed, so the canonical signer is PHP-backed.

---

## C. Trust architecture

| Concern | Mechanism | Tool |
|---|---|---|
| File integrity | SHA-256, byte size, aggregate hash | `payload_manifest.py`, `verify_payload.ps1` |
| Manifest authenticity | Detached Ed25519 signature over canonical JSON | `manifest_sign.php`, `manifest_signing.py` |
| Installer authenticity | Authenticode + publisher + thumbprint + timestamp | `sign_release.ps1` |
| Vendor artifacts | Per-publisher checksum/signature diagnostics | `qualification.py` |
| License / redistribution | D-09 notice bundle + owner approval | `LICENSE-NOTICES-REQUIRED.md` |
| Production authorization | D-11 approval record | owner decision only |

Design mirrors the existing `UpdateTrustService.php:34-102` pattern: canonical payload excludes
signature fields, recursively sorts keys and uses deterministic JSON; only `ed25519` is allowed;
trust anchor is external to the manifest. A matching SHA-256 is never treated as authenticity.

---

## D. Manifest signature implementation

New `installer/src/packaging/manifest_sign.php`:
- `sign` reads the private key path only from `APPLYMATE_RELEASE_SECRET_KEY`, key id from
  `APPLYMATE_RELEASE_KEY_ID`, and emits `signature_format = applymate-manifest-signature/1`,
  `signature_algorithm = ed25519`, `key_id`, base64 signature. No key material is printed.
- `verify` reads the public key from `APPLYMATE_RELEASE_PUBLIC_KEY` (external trust anchor), checks
  algorithm allowlist and optional key id, and returns `verified`/`reason`. Missing trust anchor,
  unknown algorithm, malformed signature and invalid signature all fail closed.
- Canonicalization removes `signature`, `signature_algorithm`, `key_id` before signing.

New `installer/src/packaging/manifest_signing.py` wraps the verifier via subprocess with
environment-provided paths; `attach()` returns a manifest with signature fields added.

`payload_manifest.py` remains the single canonical inventory/aggregate implementation — no
duplicate manifest logic was added. Test keys were generated only in disposable temp fixtures.

---

## E. Vendor artifact verification matrix

| Component | Hash match | Signature presence / validity | Expected publisher | Version / arch | License | Redistribution | Owner |
|---|---|---|---|---|---|---|---|
| PHP 8.4.28 TS VS17 x64 | SHA-256 matches acquisition manifest; official `sha256sum.txt` is the documented source | SPDX/OpenVEX sidecars published but **no signature verification performed** | The PHP Group | 8.4.28 / x64 / TS | PHP License 3.01 | D-09 BLOCKED | D-03 not authorized |
| MariaDB 10.11.20 x64 ZIP | SHA-256 matches; official `sha256sums.txt` documented | GPG not performed | MariaDB Corporation Ab | 10.11.20 / x64 | GPLv2 + THIRDPARTY | D-09 BLOCKED; corresponding-source review open | D-04 not authorized |
| Python 3.12.10 embeddable x64 | SHA-256 matches; official `windows-3.12.10.json` documented | GPG/Sigstore sidecars published but not verified | Python Software Foundation | 3.12.10 / x64 | PSF License | D-09 BLOCKED | D-05 not authorized |
| Chromium r1134 | SHA-256 matches local official-CDN archive | **No official digest/signature published** per acquisition manifest | Playwright project | r1134 / 129.0.6668.29 | BSD-style + notices | D-09 + D-06 BLOCKED | D-06 prohibited |
| WebView2 | No bundled artifact; Evergreen 158.0.4370.61 observed via registry | N/A for bundle | Microsoft | no selected pin | WebView2 Runtime license | D-09 + D-07 BLOCKED | D-07 prohibited |

A verified SHA-256 never overrides a missing publisher trust chain.

---

## F. Final installer signing implementation

New `installer/src/packaging/sign_release.ps1`:
- Dry-run default; mutation only with `-Execute`.
- Refuses placeholder/short thumbprints; no password, PFX or private-key parameter exists.
- Discovers `signtool.exe`, signs the exact artifact with `/sha1`, `/fd SHA256`, optional `/tr`
  and `/td SHA256`, then `signtool verify /pa /all` and `Get-AuthenticodeSignature`.
- Records publisher, fingerprint, status, timestamp, pre/post SHA-256 and issues to a JSON result;
  requires `-D11Approved`, `Valid` status, optional expected publisher and trusted timestamp.
- Never signs test-only artifacts as production; no production certificate was available or used.

New `installer/src/packaging/release_metadata.py` emits one canonical JSON format. Missing values
are `NOT_PROVIDED`/`NOT_VERIFIED`; `PRODUCTION` raises unless manifest signature, Authenticode
signature, publisher, versions and hashes are all supplied. TEST artifacts cannot be promoted by a
switch. New `installer/docs/RELEASE-TRUST.md` documents owner-controlled commands.

---

## G. Release metadata schema

Fields: `schema_version`, `generated_at`, `product_name`, `product_version`, `release_channel`
(`DEVELOPMENT`/`TEST`/`PRODUCTION`), `architecture`, `build_id`, `manifest_schema_version`,
`manifest_sha256`, `manifest_signature_identity`, `manifest_signature_algorithm`,
`manifest_signature_status`, `installer_filename`, `installer_size`, `installer_sha256`,
`authenticode_publisher`, `authenticode_certificate_fingerprint`, `authenticode_status`,
`authenticode_timestamp`, `runtime_artifact_inventory`, `publisher_verification_status`,
`license_redistribution_status`, `notice_status`. No missing value is invented.

---

## H. Qualification gate changes

`qualification.py` adds `release_trust_blockers(...)` and optional `release_trust` in
`gate_report()` / `production_gate()`. `qualify_payloads.py --trust <json>` loads a machine-readable
blocker list (UTF-8/UTF-8-SIG). Production eligibility now requires runtime payload qualification
plus D-11 approval, verified manifest signature, verified installer signature, expected publisher,
timestamp when required, notices, and complete release metadata. Existing D-03…D-09 blockers are
unchanged; no status was flipped automatically.

---

## I. Security test results

Command: `python -m unittest discover -s installer/src/tests -p test_*.py -v`

**129 tests, 1 skipped, exit 0 — PASS.** New `ReleaseTrustTests` (15 tests) executed with disposable
PHP-sodium test keys: valid signature (PASS), manifest tampering (PASS), signature tampering (PASS),
wrong public key (PASS), unknown algorithm (PASS), missing trust anchor (PASS), private-key
non-leakage (PASS), artifact hash mismatch (PASS), invalid Authenticode (PASS), publisher mismatch
(PASS), expired certificate / missing timestamp (PASS), D-09/D-11/notice blockers (PASS), channel
separation (PASS), post-sign hash/metadata consistency (PASS), fail-closed production metadata
(PASS), source contract no password/PFX parameter (PASS). Prompt 02–08 tests remain green.
Symbolic-link test skipped (OS privilege).

---

## J. Actual production gate result

- Plain gate: `qualify_payloads.py --check installer/manifests/production-payload-qualification.json`
  → **exit 3**, `eligible=false`, 20 blocker lines.
- With trust blockers: same manifest + `--trust` file containing D-11, manifest signature,
  Authenticode and notice blockers → **exit 3**, `eligible=false`, **24 errors** (4 `release_trust:*`).
- `local_runtime_report()` from Prompt 08 remains `eligible=false`.
- No production-labelled installer was created, signed or published.

---

## K. Owner decisions still required

1. D-03/D-04/D-05 acquisition authorization for PHP/MariaDB/Python archives.
2. D-06 Chromium and D-07 WebView2: confirm or reverse bundling prohibition.
3. D-09 redistribution approval and exact assembled notice bundle.
4. D-11 production signing approval and an owner-issued code-signing identity.
5. Release public key + key id installed outside Git; private signing identity path configured only
   on the approved build host.
6. Expected publisher identity and trusted timestamp URL/policy.
7. Vendor signature/GPG/Sigstore verification evidence for every runtime artifact; checksums alone
   are insufficient.
8. Complete release metadata values (build id, versions) from the approved build.

---

## L. Exact files changed and new SHA-256

| File | Bytes | Lines | SHA-256 |
|---|---:|---:|---|
| `installer/src/packaging/manifest_sign.php` (new) | 3,885 | 122 | `33fb846d0f37fd2d528e904c87c251992a9af2ebd24ac52d38438f55d5f0bda8` |
| `installer/src/packaging/manifest_signing.py` (new) | 2,619 | 62 | `6a7e41e55e5f286b7761bac6869ba34b4547cac6e984a29e53bc5a625bedebce` |
| `installer/src/packaging/release_metadata.py` (new) | 5,589 | 139 | `8579965db6f86e02b710a9fa21de0c876d91c813f492c756c418fd6151ac5fc0` |
| `installer/src/packaging/qualification.py` | 16,847 | 386 | `bba5092f6c12e1cd5d389f6e4dbfc661e8a222c32e98e2478db5ad0974223246` |
| `installer/src/packaging/qualify_payloads.py` | 1,959 | 49 | `6d936f48ee32a1108f7976600ad28485df427844811c19f8d583f49319917cad` |
| `installer/src/packaging/sign_release.ps1` (new) | 5,154 | 120 | `b90e4f7044288edbef692f3810759e50625e474ab18006688cefee8a03ddd821` |
| `installer/src/tests/test_release_trust.py` (new) | 9,920 | 217 | `a781c85cbf033947fd720335c7a8ababa4f3daee4cc61b91ff50e21ed838bb05` |
| `installer/docs/RELEASE-TRUST.md` (new) | 3,629 | 55 | `03af933a8f9f2e84e811e59526799e6135697b83953fbedb236b05a25c3dd7a0` |

`payload_manifest.py`, `build_payload.py`, `build_release.ps1`, NSIS source and
`UpdateTrustService.php` were **not modified**.

---

## M. Git status

Branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`.
315 porcelain entries: 96 modified, 219 untracked; 0 staged; 0 stashes. No reset, clean, staging,
commit, download, install, key generation for production, private-key export or artifact
modification was performed.

---

## N. Updated completion ledger

| Prompt | Status | Evidence |
|---|---|---|
| 01–08 | Complete | respective reports |
| 09 Release trust | Complete — 129 tests PASS / 1 skip; production gate exit 3 (24 errors with trust) | this report |
| 10–20 | Not started | reserved |
