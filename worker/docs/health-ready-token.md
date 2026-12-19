# Worker readiness token

`GET /health/ready` requires the `X-WORKER-TOKEN` header. The same token
protects `POST /tasks`.

## Source of truth

The Worker token is read only from the Runtime Manager's DPAPI CurrentUser
protected record:

```
<state-dir>/install.id
<state-dir>/secrets/worker_token.v1.bin
```

`<state-dir>` is the standard per-user ApplyMate runtime state directory unless
a non-secret `--state-dir <path>` argument is supplied. The secret itself is
never passed as an argument or through the environment. There is no
`WORKER_TOKEN` environment fallback and no default token.

The Python reader (`protected_token.py`) mirrors the Rust envelope exactly:
`APPLYRM-SECRET\n`, five ordered ASCII header fields (`v`, `kind`, `alg`,
`install_id`, `revision`), `\n--PAYLOAD--\n`, then the DPAPI blob. Maximum file
size is 128 KiB and maximum payload size is 64 KiB. The install id, secret kind
(`worker_token`), schema, algorithm, and nonzero revision must all match.

DPAPI uses CurrentUser scope only with `CRYPTPROTECT_UI_FORBIDDEN`, and output
buffers are released with `LocalFree` on every path. Failures are fixed codes;
ciphertext and plaintext are never logged or exposed in exceptions.

## Token validation

After decryption the token must be the canonical URL-safe base64 encoding of
exactly 32 CSPRNG bytes (43 characters). Placeholder values are rejected.

## Readiness semantics

- `readiness: "ready"` requires a successfully loaded protected token.
- Missing, corrupt, wrong-install, malformed, or undecryptable records leave
  the Worker unauthenticated; both `/tasks` and `/health/ready` return HTTP 401.
- Authentication failures return a fixed `Unauthorized` detail; no token,
  hash, prefix, suffix, or length is disclosed.

Python strings are immutable, so the decrypted token cannot be reliably
zeroized after use; its lifetime is limited to the Worker process. This is a
documented platform limitation, not a claimed guarantee.
