# ApplyMate Release Trust

Integrity, authenticity and approval are separate decisions. A matching SHA-256 proves only
integrity. A matching hash never proves publisher identity, license approval or owner authorization.

## Components

| Concern | Mechanism | Tool |
|---|---|---|
| File integrity | SHA-256 + byte size + aggregate hash | `payload_manifest.py`, `verify_payload.ps1` |
| Manifest authenticity | Detached Ed25519 signature over canonical manifest | `manifest_sign.php`, `manifest_signing.py` |
| Installer authenticity | Authenticode signature + publisher/thumbprint + timestamp | `sign_release.ps1` |
| Runtime artifact identity | Vendor signature/checksum adapter per publisher | `qualification.py` diagnostics only |
| License / redistribution | D-09 notice bundle and approval | `LICENSE-NOTICES-REQUIRED.md` |
| Production authorization | D-11 approval record | owner decision, never inferred by code |

## Trust anchor

The release public key and key id are supplied through environment variables
(`APPLYMATE_RELEASE_PUBLIC_KEY`, `APPLYMATE_RELEASE_KEY_ID`) from an owner-controlled location
outside Git and outside the package. The private key path is supplied only through
`APPLYMATE_RELEASE_SECRET_KEY`; no private key, password, PFX/P12 blob or secret is accepted by a
script argument or logged. Test keys are disposable and are never production trust anchors.

## Allowed signature format

`signature_format = applymate-manifest-signature/1`, `signature_algorithm = ed25519`.
Unknown algorithms, wrong key ids, missing trust anchors and invalid signatures fail closed.

## Release channels

- `DEVELOPMENT` / `TEST`: unsigned artifacts are permitted and must be labelled accordingly.
- `PRODUCTION`: requires qualified runtime payloads, authenticated manifest, verified Authenticode
  signature, expected publisher, trusted timestamp when required, complete release metadata, D-09
  and D-11 owner approval. A command-line switch cannot promote TEST to PRODUCTION.

## Commands (owner-controlled)

```powershell
# Sign/verify a manifest with an owner key (outside the repository)
$env:APPLYMATE_RELEASE_SECRET_KEY = '<owner-controlled path>'
$env:APPLYMATE_RELEASE_KEY_ID = '<key id>'
python -c "import sys; sys.path.insert(0,'installer/src/packaging'); import manifest_signing as m; from pathlib import Path; s=m.sign(__import__('json').loads(Path('staging/payload-manifest.json').read_text()),Path($env:APPLYMATE_RELEASE_SECRET_KEY),$env:APPLYMATE_RELEASE_KEY_ID); Path('staging/manifest-signature.json').write_text(__import__('json').dumps(s))"

# Sign the exact installer (dry-run by default; -Execute and D-11 approval required)
powershell -File installer\src\packaging\sign_release.ps1 -Artifact <installer.exe> -DryRun
powershell -File installer\src\packaging\sign_release.ps1 -Artifact <installer.exe> -CertificateThumbprint <40-hex> -D11Approved -Execute -ResultPath signing-result.json

# Generate release metadata and evaluate the trust-enhanced gate
python installer\src\packaging\release_metadata.py --channel PRODUCTION --product-version 0.1.0 --build-id <id> --manifest staging\payload-manifest.json --installer <installer.exe> --signature-report manifest-signature.json --authenticode-report signing-result.json --output release-metadata.json
python installer\src\packaging\qualify_payloads.py --check installer\manifests\production-payload-qualification.json --trust release-trust-blockers.json
```

No production signing identity or owner approval exists in this environment; the production gate
remains BLOCKED. See `PRODUCTION-RELEASE-METADATA.md` and `LICENSE-NOTICES-REQUIRED.md`.
