# Phase 6.15 — Production Release Gates

## Objective

Track the six owner-controlled release gates separately from product acceptance.

## Gate status

| Gate | Status | Evidence / Blocker | Owner action |
|---|---|---|---|
| 1 — Production Ed25519 trust | BLOCKED | Test key only; `SIGNATURE_REQUIRED` disabled | Provision production public key + key id; enable only after approval |
| 2 — NSIS code signing | BLOCKED | No certificate; installer unsigned | Provide approved code-signing certificate |
| 3 — Elevated/admin install | BLOCKED | Elevation not authorized in this environment | Owner-approved elevated test VM |
| 4 — WebView2 minimum version | PARTIAL | Runtime 158.0.4370.33 present; minimum undefined | Owner defines supported minimum |
| 5 — Chromium vendor SHA-256 | BLOCKED | CDN `.sha256` returned 400; no authoritative source | Locate and verify official checksum/signature |
| 6 — Full desktop carry-forward E2E | PARTIAL | Desktop shell launch proven; full payload install in progress | Complete install + journey on a build host |

## Notes

- Phase 6.14 remediation remains formally closed; no rebuild performed.
- Production trust must never be enabled with a test key.
