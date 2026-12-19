# Production payload directory

This directory is reserved for **owner-authorized, qualified** runtime artifacts only.

- No runtime binary has been placed here.
- No fake or placeholder binary may be added.
- Sources, versions and approval requirements: `../docs/PRODUCTION-PAYLOAD-ACQUISITION.md`.
- Qualification state: `../manifests/production-payload-qualification.json` — all components currently `BLOCKED`.
- Production packaging fails closed until every mandatory component is `QUALIFIED` with approved redistribution.

Do not commit binaries here without explicit owner approval.
