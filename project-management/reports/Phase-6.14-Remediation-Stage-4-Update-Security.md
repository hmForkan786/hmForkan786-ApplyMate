# Phase 6.14 Remediation — Stage 4: Production Update Security

Date: 2026-11-27
Acceptance root: `%LOCALAPPDATA%\ApplyMate-Acceptance\Phase614Remediation-UpdateSecurity-20261127-01`
Evidence: `evidence/update-security.json`
Trust mode: disposable Ed25519 test key generated inside the acceptance directory.
Production trust configured: **No** (no production public key exists in the repository or environment).

## Implementation

| Control | Implementation |
| --- | --- |
| Manifest authenticity | Ed25519 detached signature (`sodium_crypto_sign_verify_detached`) over a canonical payload |
| Canonicalisation | Recursively sorted keys; `signature`, `signature_algorithm`, `key_id` excluded; unescaped slashes/unicode |
| Key identity | Manifest `key_id` must match `updates.signature.key_id`; public key read from `updates.signature.public_key_path` |
| Fail-closed trust | `signature.required=true` + missing key => `trust_not_configured` |
| Transport policy | Remote release sources must be HTTPS; plain HTTP rejected. Local `file://` sources disabled unless explicitly allowed |
| Package integrity | SHA-256, byte size, Windows platform, safe version string, safe manifest file paths |
| Download safety | Temp `.part` download, size/checksum verification before promotion, no partial target left behind |
| State on failure | Failed/interrupted downloads are persisted as `FAILED` update states |
| Release availability | Unreachable release source degrades to `no_update` / `source_unavailable` without crashing the app |

## Executed security matrix — 19/19 checks PASS

| # | Test | Result |
| --- | --- | --- |
| 1 | Valid Ed25519 test signature accepted | PASS |
| 2 | Invalid signature rejected (`signature_invalid`) | PASS |
| 3 | Invalid checksum rejected (`checksum_mismatch`) | PASS |
| 4 | Unsupported platform rejected (`unsupported_platform`) | PASS |
| 5 | Malformed metadata (missing SHA-256) rejected (`invalid_manifest`) | PASS |
| 6 | Manifest file path traversal rejected (`files_unsafe_path`) | PASS |
| 7 | Untrusted plain-HTTP source rejected (`HTTPS is required`) | PASS |
| 8 | Local `file://` source rejected when policy disables it | PASS |
| 9 | Checksum-only mode allowed only when trust is not required | PASS |
| 10 | Required trust without key material rejected (`trust_not_configured`) | PASS |
| 11 | Valid package downloaded and checksum-matched | PASS |
| 12 | Interrupted loopback download reported | PASS |
| 13 | Interrupted download leaves no target file | PASS |
| 14 | Interrupted download leaves no `.part` file | PASS |
| 15 | Interrupted download recorded as `FAILED` state | PASS |
| 16 | Unreachable release source degrades safely (`no_update` / `source_unavailable`) | PASS |
| 17 | Signed local manifest reports `update_available` | PASS |
| 18 | `UPDATE_AVAILABLE` persisted | PASS |
| 19 | Acceptance evidence records production trust as not configured | PASS |

The interrupted-download test used a loopback-only HTTP test server on `127.0.0.1:34119`,
explicitly allowed for the test; no production endpoint or trust bypass was introduced.

## Automated evidence

`backend/tests/Feature/UpdateManager/UpdateLifecycleTest.php` covers signature
validity, key configuration, checksum/platform/size rejection, HTTP rejection,
install/rollback, recovery-point enforcement, migration policy, interrupted
recovery, and admin/confirmation gates (11 tests, all PASS in the 305-test suite).

## Accepted limitations

- No production signing identity or public key is provisioned. The verification
  path is real and tested, but production trust remains **disabled** until the owner
  supplies a public key (and keeps the private key outside the repository).
- TLS certificate validation against a real remote release CDN was not exercised;
  only an HTTPS-policy rejection and loopback HTTP interruption were tested.
- No signature/key rotation, revocation, or expiry policy is implemented.
- Metadata freshness/rollback-attack protection (downgrade to an older signed
  release) is not covered beyond the version/migration gates.

## Verdict

**PASS** for Stage 4 security behaviour with the stated limitations.
**Production signing identity: NOT CONFIGURED / BLOCKED (owner action).**
