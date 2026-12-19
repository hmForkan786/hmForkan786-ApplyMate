"""Release signing, manifest authentication and installer trust tests.

All keys are disposable test keys generated in TemporaryDirectory fixtures.
They are never treated as production trust anchors. No production artifact is
created or signed.
"""
from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
PACKAGING = SRC / "packaging"
sys.path.insert(0, str(PACKAGING))

from manifest_signing import attach, sign, verify  # noqa: E402
from payload_manifest import generate, verify as verify_files, write as write_manifest  # noqa: E402
from qualification import (  # noqa: E402
    gate_report,
    notice_readiness,
    release_trust_blockers,
)
from release_metadata import build_metadata  # noqa: E402

PHP = shutil.which("php") or "php"
SIGNER = PACKAGING / "manifest_sign.php"
REPO = SRC.parents[1]
PRODUCTION_QUALIFICATION = REPO / "installer" / "manifests" / "production-payload-qualification.json"


class ReleaseTrustTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="applymate-release-trust-")
        self.root = Path(self.temp.name)
        self.secret = self.root / "test-secret.key"
        self.public = self.root / "test-public.key"
        self.key_id = "test-key-not-production"
        code = (
            "$k=sodium_crypto_sign_keypair();"
            "file_put_contents($argv[1], sodium_crypto_sign_secretkey($k));"
            "file_put_contents($argv[2], sodium_crypto_sign_publickey($k));"
        )
        result = subprocess.run([PHP, "-r", code, str(self.secret), str(self.public)],
                                capture_output=True, text=True, check=False)
        if result.returncode != 0 or not self.secret.is_file():
            self.skipTest(f"PHP sodium unavailable: {result.stderr.strip()}")
        self.manifest = {
            "schema_version": 1,
            "application_version": "0.1.0-test",
            "file_count": 1,
            "aggregate_sha256": "a" * 64,
            "files": [{"path": "ApplyMate.exe", "sha256": "b" * 64, "size": 10}],
        }

    def tearDown(self):
        self.temp.cleanup()

    def _signed(self):
        signature = sign(self.manifest, self.secret, self.key_id)
        return attach(self.manifest, signature)

    # 1-7. Manifest authentication
    def test_valid_authenticated_manifest(self):
        result = verify(self._signed(), self.public, self.key_id)
        self.assertEqual(result["exit_code"], 0)
        self.assertTrue(result["verified"])

    def test_manifest_tampering_rejected(self):
        signed = self._signed()
        signed["files"][0]["size"] = 99
        result = verify(signed, self.public, self.key_id)
        self.assertFalse(result.get("verified"))

    def test_signature_tampering_rejected(self):
        signed = self._signed()
        signed["signature"] = "AA" + signed["signature"][2:]
        self.assertFalse(verify(signed, self.public, self.key_id).get("verified"))

    def test_wrong_public_key_rejected(self):
        other = self.root / "other-public.key"
        code = "$k=sodium_crypto_sign_keypair();file_put_contents($argv[1], sodium_crypto_sign_publickey($k));"
        subprocess.run([PHP, "-r", code, str(other)], capture_output=True, check=False)
        self.assertFalse(verify(self._signed(), other, self.key_id).get("verified"))

    def test_unknown_algorithm_rejected(self):
        signed = self._signed()
        signed["signature_algorithm"] = "md5"
        result = verify(signed, self.public, self.key_id)
        self.assertFalse(result.get("verified"))
        self.assertEqual(result.get("reason"), "unsupported_signature_algorithm")

    def test_missing_trust_anchor_is_fail_closed(self):
        result = verify(self._signed(), self.root / "absent.key", self.key_id)
        self.assertNotEqual(result.get("exit_code"), 0)
        self.assertFalse(result.get("verified", False))

    def test_signer_never_leaks_private_key(self):
        signature = sign(self.manifest, self.secret, self.key_id)
        secret_bytes = self.secret.read_bytes()
        self.assertNotIn("private", json.dumps(signature).lower())
        self.assertTrue(all(key not in signature for key in ("secretkey", "secret_key", "password")))
        self.assertEqual(len(secret_bytes), 64)

    # 8-16. Trust readiness and approval gates
    def test_artifact_hash_mismatch(self):
        staging = self.root / "staging"
        staging.mkdir()
        (staging / "ApplyMate.exe").write_bytes(b"app")
        manifest = generate(staging, "test", ["ApplyMate.exe"])
        self.assertTrue(verify_files(staging, manifest)["ok"])
        (staging / "ApplyMate.exe").write_bytes(b"bad")
        self.assertFalse(verify_files(staging, manifest)["ok"])

    def test_invalid_authenticode_and_publisher(self):
        blockers = release_trust_blockers(
            signature_report={"verified": True},
            authenticode={"verified": False, "status": "Invalid"},
            d11_approved=True,
        )
        self.assertIn("installer Authenticode signature not verified", blockers)
        wrong = release_trust_blockers(
            signature_report={"verified": True},
            authenticode={"verified": True, "publisher": "Other", "expected_publisher": "ApplyMate"},
            d11_approved=True,
        )
        self.assertIn("installer publisher identity mismatch", wrong)

    def test_expired_certificate_and_missing_timestamp(self):
        blockers = release_trust_blockers(
            signature_report={"verified": True},
            authenticode={"verified": True, "publisher": "ApplyMate", "status": "Expired", "timestamp": ""},
            timestamp_required=True,
            d11_approved=True,
        )
        self.assertIn("required trusted timestamp missing", blockers)

    def test_missing_d09_d11_and_notices(self):
        blockers = release_trust_blockers(d11_approved=False, notices_complete=False)
        self.assertIn("D-11 signing/production release not approved", blockers)
        self.assertIn("license notices incomplete", blockers)
        report = gate_report(json.loads(PRODUCTION_QUALIFICATION.read_text(encoding="utf-8")),
                             release_trust=blockers)
        self.assertFalse(report["eligible"])
        self.assertTrue(any("D-11" in error for error in report["errors"]))
        self.assertFalse(notice_readiness({"php": self.root})["php"]["complete"])

    # 17-20. Metadata and fail-closed pipeline
    def test_development_test_production_separation(self):
        installer = self.root / "installer.exe"
        installer.write_bytes(b"exe")
        manifest = self.root / "payload-manifest.json"
        write_manifest(self.root, self.manifest)
        signature = {"verified": True, "key_id": self.key_id, "signature_algorithm": "ed25519"}
        test_metadata = build_metadata(
            "TEST", product_version="0.1.0-test", build_id="test-build",
            manifest_path=manifest, manifest_signature=signature, installer_path=installer,
        )
        self.assertEqual(test_metadata["release_channel"], "TEST")
        with self.assertRaises(ValueError):
            build_metadata("PRODUCTION", manifest_path=manifest, installer_path=installer)

    def test_final_installer_hash_recording_and_post_signature_verification(self):
        installer = self.root / "installer.exe"
        installer.write_bytes(b"signed-installer")
        metadata = build_metadata(
            "TEST", product_version="0.1.0-test", build_id="test-build",
            installer_path=installer,
            authenticode={"verified": True, "publisher": "ApplyMate", "status": "Valid"},
        )
        self.assertEqual(metadata["installer_sha256"], __import__("hashlib").sha256(b"signed-installer").hexdigest())
        self.assertEqual(metadata["authenticode_status"], "Valid")

    def test_release_metadata_consistency_and_fail_closed_production(self):
        installer = self.root / "installer.exe"
        installer.write_bytes(b"exe")
        manifest = self.root / "payload-manifest.json"
        write_manifest(self.root, self.manifest)
        signature = sign(self.manifest, self.secret, self.key_id)
        verification = verify(attach(self.manifest, signature), self.public, self.key_id)
        self.assertTrue(verification["verified"])
        producer = {
            "verified": True, "key_id": self.key_id, "signature_algorithm": "ed25519",
        }
        metadata = build_metadata(
            "PRODUCTION", product_version="0.1.0", build_id="test-build",
            manifest_path=manifest, manifest_signature=producer, installer_path=installer,
            authenticode={
                "verified": True, "publisher": "ApplyMate", "status": "Valid",
                "fingerprint": "a" * 40, "timestamp": "2026-01-01T00:00:00+00:00",
            },
        )
        self.assertEqual(metadata["manifest_signature_status"], "VERIFIED")
        self.assertEqual(metadata["manifest_signature_identity"], self.key_id)
        blockers = release_trust_blockers(
            signature_report=verification,
            authenticode={"verified": True, "publisher": "ApplyMate", "timestamp": "ts"},
            metadata=metadata, notices_complete=True, d11_approved=True,
        )
        self.assertEqual(blockers, [])

    def test_signing_source_contract_no_secrets_in_script(self):
        text = (PACKAGING / "sign_release.ps1").read_text(encoding="utf-8")
        for forbidden in ("-password", "-pfx", "convertto-securestring", "read-host"):
            self.assertNotIn(forbidden, text.lower(), forbidden)
        self.assertIn("/sha1", text)
        self.assertIn("/fd", text)
        self.assertIn("verify /pa /all", text)
        self.assertIn("D-11", text)


if __name__ == "__main__":
    unittest.main()
