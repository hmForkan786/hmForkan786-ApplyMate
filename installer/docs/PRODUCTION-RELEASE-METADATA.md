# Production Release Metadata (prepared, not published)

| Field | Value |
|---|---|
| Application version | 0.1.0 |
| Installer version | 0.1.0 (production candidate not built) |
| Build date | not produced |
| Source revision | `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7` |
| Payload manifest version | 1 (`installer/manifests/production-payload-qualification.json`) |
| Runtime versions | PHP 8.4.28, MariaDB 10.11.20, Python 3.12.10 — all BLOCKED/unverified |
| Package SHA-256 | not produced |
| Architecture | x64 target |
| Signature | unsigned development harness only; production signing not authorized |
| Known limitations | no production payloads; D-06 Chromium, D-07 WebView2, D-09 licensing blocked; fresh-machine compatibility not claimed |
| Blocked features | browser automation, offline WebView2 provisioning, redistribution of third-party runtimes |
| License notices | required but not assembled (`LICENSE-NOTICES-REQUIRED.md`) |
| Local official archives (Prompt 08) | PHP/MariaDB/Python/Chromium archives exist under `C:\ApplyMate-Integration-Test`; SHA-256 values recomputed and match `ACQUISITION-MANIFEST.md` |
| Verification gap | no GPG/Sigstore signature verification was performed; `signature_status` remains `NOT VERIFIED` |
| WebView2 observation | Evergreen Runtime 158.0.4370.61 detected via EdgeUpdate registry; this is an OS prerequisite observation, not an approved offline/fixed payload pin |

Development artifact preserved from Priority 4.3 (not a production release):
`C:\Users\Admin\AppData\Local\Temp\applymate-p43-final3-50a003e3bd88495786a4b78c0f2b47c2\ApplyMate-0.1.0-DEV-HARNESS-Setup.exe`, 11,935,025 bytes, SHA-256 `720ae174262e5ae10d28e821f8db07dd9d96cb6d041b42490a995c981b2df068`.

No release was uploaded or published. Automatic online updates were not implemented.
