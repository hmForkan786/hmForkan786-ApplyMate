"""Canonical ApplyMate release metadata.

Missing values are never invented. DEVELOPMENT and TEST artifacts cannot be
promoted to PRODUCTION by a command-line switch; production metadata requires
explicit signing evidence supplied by the caller.
"""
from __future__ import annotations

import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path

SCHEMA = 1
CHANNELS = ("DEVELOPMENT", "TEST", "PRODUCTION")
UNKNOWN = "NOT_PROVIDED"
UNVERIFIED = "NOT_VERIFIED"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def build_metadata(
    channel: str,
    product_name: str = "ApplyMate",
    product_version: str = UNKNOWN,
    architecture: str = "x64",
    build_id: str = UNKNOWN,
    manifest_path: Path | None = None,
    manifest_signature: dict | None = None,
    installer_path: Path | None = None,
    authenticode: dict | None = None,
    runtime_inventory: list[dict] | None = None,
    notice_status: dict | None = None,
) -> dict:
    if channel not in CHANNELS:
        raise ValueError("channel must be DEVELOPMENT, TEST or PRODUCTION")
    manifest_hash = sha256(manifest_path) if manifest_path and Path(manifest_path).is_file() else UNKNOWN
    installer = Path(installer_path) if installer_path else None
    installer_hash = sha256(installer) if installer and installer.is_file() else UNKNOWN
    signature = manifest_signature or {}
    code = authenticode or {}
    metadata = {
        "schema_version": SCHEMA,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "product_name": product_name,
        "product_version": product_version,
        "release_channel": channel,
        "architecture": architecture,
        "build_id": build_id,
        "manifest_schema_version": 1,
        "manifest_sha256": manifest_hash,
        "manifest_signature_identity": signature.get("key_id", UNKNOWN),
        "manifest_signature_algorithm": signature.get("signature_algorithm", UNKNOWN),
        "manifest_signature_status": UNVERIFIED,
        "installer_filename": installer.name if installer else UNKNOWN,
        "installer_size": installer.stat().st_size if installer and installer.is_file() else UNKNOWN,
        "installer_sha256": installer_hash,
        "authenticode_publisher": code.get("publisher", UNKNOWN),
        "authenticode_certificate_fingerprint": code.get("fingerprint", UNKNOWN),
        "authenticode_status": code.get("status", UNVERIFIED),
        "authenticode_timestamp": code.get("timestamp", UNKNOWN),
        "runtime_artifact_inventory": runtime_inventory or [],
        "publisher_verification_status": UNVERIFIED,
        "license_redistribution_status": UNVERIFIED,
    }
    metadata["notice_status"] = notice_status or {}
    if channel == "PRODUCTION":
        missing = [
            key for key in (
                "product_version", "build_id", "manifest_sha256", "installer_sha256",
            ) if metadata[key] in (UNKNOWN, "", None)
        ]
        if signature.get("verified") is not True:
            missing.append("manifest_signature")
        if code.get("verified") is not True:
            missing.append("authenticode_signature")
        if metadata["authenticode_publisher"] in (UNKNOWN, "", None):
            missing.append("publisher_identity")
        if missing:
            raise ValueError("production metadata incomplete: " + ", ".join(sorted(missing)))
        metadata["manifest_signature_status"] = "VERIFIED"
    return metadata


def write(path: Path, metadata: dict) -> Path:
    target = Path(path)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return target


def main() -> int:
    import argparse
    parser = argparse.ArgumentParser(description="Generate ApplyMate release metadata")
    parser.add_argument("--channel", required=True, choices=CHANNELS)
    parser.add_argument("--product-version", default=UNKNOWN)
    parser.add_argument("--build-id", default=UNKNOWN)
    parser.add_argument("--manifest")
    parser.add_argument("--installer")
    parser.add_argument("--signature-report")
    parser.add_argument("--authenticode-report")
    parser.add_argument("--output", required=True)
    args = parser.parse_args()

    def load_json(value):
        if not value or not Path(value).is_file():
            return None
        return json.loads(Path(value).read_text(encoding="utf-8"))

    signature = load_json(args.signature_report) or {}
    if signature.get("exit_code") == 0 and signature.get("verified") is True:
        signature = dict(signature)
    authenticode = load_json(args.authenticode_report) or {}
    try:
        metadata = build_metadata(
            channel=args.channel,
            product_version=args.product_version,
            build_id=args.build_id,
            manifest_path=Path(args.manifest) if args.manifest else None,
            manifest_signature=signature,
            installer_path=Path(args.installer) if args.installer else None,
            authenticode=authenticode,
        )
        write(Path(args.output), metadata)
    except ValueError as error:
        print(json.dumps({"ok": False, "error": str(error)}, indent=2))
        return 3
    print(json.dumps({"ok": True, "output": args.output, "channel": args.channel}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
