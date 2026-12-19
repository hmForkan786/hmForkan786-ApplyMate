# Phase 6.16 — Owner Dependency Register

| # | Dependency | Required for | Status | Owner action |
|---|---|---|---|---|
| 1 | MSVC Build Tools (C++ workload) | 6.16A fresh Tauri rebuild | BLOCKED | Approve installation on build host |
| 2 | Real OpenRouter/OpenAI credentials | 6.16B live provider acceptance | BLOCKED | Provision approved credentials |
| 3 | Gmail OAuth app + test account + scopes | 6.16E live email acceptance | BLOCKED (implementation + 12 mock tests complete) | Approve Google Cloud OAuth app |
| 4 | Production Ed25519 public key + key id | Production trust gate | BLOCKED | Provision key (never commit private key) |
| 5 | NSIS code-signing certificate | Installer signing gate | BLOCKED | Provide approved certificate |
| 6 | Elevated Windows test environment | Elevated install acceptance | BLOCKED | Approve elevated VM |
| 7 | WebView2 minimum version decision | Compatibility gate | BLOCKED | Owner decision |
| 8 | Chromium vendor checksum source | Provenance gate | BLOCKED | Locate authoritative source |
| 9 | Valid public Lever board slug | Lever live test | BLOCKED | Provide slug |
| 10 | Target hardware for performance baselines | 6.16H performance | NOT TESTED | Provide hardware/environment |

No protected resources, production databases, real user data or secrets were accessed.
All acceptance work to date uses synthetic data and disposable directories.
