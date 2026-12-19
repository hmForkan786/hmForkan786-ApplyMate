"""Detached manifest signature tooling backed by PHP libsodium (Ed25519).

Private signing material is supplied only by an owner-provided path in the
process environment. This module never reads, prints, copies or stores a
private key itself; it passes the path to manifest_sign.php and discards it.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

PHP = shutil.which("php") or "php"
SIGNER = Path(__file__).with_name("manifest_sign.php")
SIGNATURE_FIELDS = ("signature", "signature_algorithm", "key_id")


def _run(action: str, manifest: dict, env: dict[str, str]) -> tuple[int, dict]:
    with tempfile.TemporaryDirectory(prefix="applymate-manifest-sign-") as tmp:
        path = Path(tmp) / "payload-manifest.json"
        path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        completed = subprocess.run(
            [PHP, str(SIGNER), action, str(path)],
            capture_output=True, text=True, check=False, env=env,
        )
        payload = json.loads(completed.stdout) if completed.stdout.strip() else {}
        return completed.returncode, payload


def sign(manifest: dict, secret_key_path: Path, key_id: str) -> dict:
    """Return a detached signature record; never returns key material."""
    unsigned = {key: value for key, value in manifest.items() if key not in SIGNATURE_FIELDS}
    env = dict(os.environ)
    env["APPLYMATE_RELEASE_SECRET_KEY"] = str(secret_key_path)
    env["APPLYMATE_RELEASE_KEY_ID"] = key_id
    code, payload = _run("sign", unsigned, env)
    if code != 0:
        raise RuntimeError(f"manifest_signing_failed:{payload.get('reason', code)}")
    return payload


def verify(manifest: dict, public_key_path: Path, expected_key_id: str | None = None) -> dict:
    """Verify a detached signature against an external trust anchor."""
    env = dict(os.environ)
    env["APPLYMATE_RELEASE_PUBLIC_KEY"] = str(public_key_path)
    env.pop("APPLYMATE_RELEASE_SECRET_KEY", None)
    if expected_key_id:
        env["APPLYMATE_RELEASE_KEY_ID"] = expected_key_id
    else:
        env.pop("APPLYMATE_RELEASE_KEY_ID", None)
    code, payload = _run("verify", manifest, env)
    return {"exit_code": code, **payload}


def attach(manifest: dict, signature: dict) -> dict:
    """Return a manifest with signature fields attached (does not mutate input)."""
    result = {key: value for key, value in manifest.items() if key not in SIGNATURE_FIELDS}
    result.update({key: signature[key] for key in SIGNATURE_FIELDS if key in signature})
    return result
