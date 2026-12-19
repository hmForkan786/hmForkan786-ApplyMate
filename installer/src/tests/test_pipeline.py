"""Canonical unified build pipeline tests (isolated fixtures only)."""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
PACKAGING = SRC / "packaging"
sys.path.insert(0, str(PACKAGING))

from allowlist import audit_paths, classify, exclusion_reason  # noqa: E402
from build_payload import INSTALLER_FILES, build, main as build_main  # noqa: E402
from payload_manifest import generate, verify, write as write_manifest  # noqa: E402
from qualification import gate_report  # noqa: E402
from qualify_payloads import main as qualify_main  # noqa: E402

REPO = SRC.parents[1]
QUALIFICATION = REPO / "installer" / "manifests" / "production-payload-qualification.json"
POWERSHELL = shutil.which("powershell") or r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
VERIFIER = PACKAGING / "verify_payload.ps1"


class SourceFixture:
    def __init__(self, root: Path):
        self.root = root
        (root / "backend" / "public" / "build").mkdir(parents=True)
        (root / "backend" / "app").mkdir(parents=True)
        (root / "backend" / "config").mkdir(parents=True)
        (root / "worker").mkdir(parents=True)
        (root / "src-tauri" / "target" / "release").mkdir(parents=True)
        (root / "runtime-manager" / "target" / "release").mkdir(parents=True)
        (root / "installer" / "src").mkdir(parents=True)
        (root / "legal").mkdir(parents=True)
        (root / "src-tauri" / "target" / "release" / "applymate-shell.exe").write_bytes(b"shell")
        (root / "runtime-manager" / "target" / "release" / "applymate-runtime-manager.exe").write_bytes(b"helper")
        (root / "backend" / "artisan").write_bytes(b"artisan")
        (root / "backend" / "public" / "index.php").write_bytes(b"index")
        (root / "backend" / "public" / "build" / "index.html").write_bytes(b"spa")
        (root / "backend" / "app" / "Http" ).mkdir(parents=True, exist_ok=True)
        (root / "backend" / "app" / "Http" / "HealthController.php").write_bytes(b"<?php")
        (root / "backend" / "config" / "app.php").write_bytes(b"<?php")
        (root / "backend" / "config" / "view.php").write_bytes(b"<?php")
        (root / "backend" / "bootstrap").mkdir(parents=True)
        for name in ("app.php", "providers.php", "services.php", "packages.php"):
            (root / "backend" / "bootstrap" / name).write_bytes(b"<?php")
        (root / "backend" / "routes").mkdir(parents=True)
        for name in ("api.php", "web.php", "console.php"):
            (root / "backend" / "routes" / name).write_bytes(b"<?php")
        (root / "backend" / "composer.json").write_text("{}", encoding="utf-8")
        (root / "backend" / "composer.lock").write_text("{}", encoding="utf-8")
        (root / "backend" / "vendor" / "composer").mkdir(parents=True)
        (root / "backend" / "vendor" / "composer" / "installed.php").write_bytes(b"<?php")
        (root / "backend" / "resources" / "views").mkdir(parents=True)
        (root / "backend" / "resources" / "views" / "welcome.blade.php").write_bytes(b"html")
        (root / "backend" / "public" / "branding").mkdir(parents=True)
        (root / "backend" / "public" / "branding" / "manifest.webmanifest").write_bytes(b"{}")
        for name in ("main.py", "launcher.py", "protected_token.py", "source_extract.py",
                     "runtime_orchestrator.py", "requirements.txt"):
            (root / "worker" / name).write_bytes(name.encode())
        for rel, _dst in INSTALLER_FILES:
            src = SRC / rel
            if src.is_file():
                target = root / "installer" / "src" / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(src, target)
        (root / "legal" / "THIRD-PARTY-NOTICES.txt").write_bytes(b"notices")


RECONCILED_EXCLUSIONS = [
    "app/backend/.editorconfig",
    "app/backend/.gitattributes",
    "app/backend/.gitignore",
    "app/backend/bootstrap/cache/.gitignore",
    "app/backend/bootstrap/cache/packages.php",
    "app/backend/bootstrap/cache/services.php",
    "app/backend/database/.gitignore",
    "app/backend/debug2.txt",
    "app/backend/public/favicon.ico",
    "app/backend/public/robots.txt",
    "app/backend/README.md",
]
TMP_PREFIX = "app/backend/_tmp_"


class BackendPayloadReconciliationTests(unittest.TestCase):
    def test_original_accepted_paths_remain_accepted(self):
        for rel in (
            "ApplyMate.exe", "ApplyMate.RuntimeManager.exe", "version.txt",
            "app/backend/artisan", "app/backend/composer.json", "app/backend/composer.lock",
            "app/backend/bootstrap/app.php", "app/backend/bootstrap/providers.php",
            "app/backend/config/app.php", "app/backend/database/migrations/2026_11_16_200000_create_job_tables.php",
            "app/backend/public/index.php", "app/backend/public/build/index.html",
            "app/backend/resources/views/app.blade.php", "app/backend/routes/api.php",
            "app/backend/vendor/laravel/framework/src/Illuminate/Foundation/Application.php",
            "app/worker/main.py", "installer/upgrade-transaction.ps1", "legal/THIRD-PARTY-NOTICES.txt",
        ):
            self.assertEqual(classify(rel), "ACCEPT", rel)

    def test_required_runtime_paths_are_accepted(self):
        for rel in (
            "app/backend/public/build/manifest.json",
            "app/backend/public/build/assets/app-Dqd6qIxl.js",
            "app/backend/public/branding/manifest.webmanifest",
            "app/backend/config/view.php",
            "app/backend/bootstrap/services.php",
            "app/backend/resources/views/welcome.blade.php",
            "app/backend/vendor/composer/installed.php",
        ):
            self.assertEqual(classify(rel), "ACCEPT", rel)

    def test_reconciled_exclusions_are_documented(self):
        for rel in RECONCILED_EXCLUSIONS:
            self.assertEqual(classify(rel), "EXCLUDED", rel)
            reason = exclusion_reason(rel)
            self.assertIn(":", reason, rel)
            self.assertNotEqual(reason, "EXPLICITLY_EXCLUDED: documented EXCLUDE_PATTERNS rule", rel)
        example = "app/backend/_tmp_phase65_jobs.php"
        self.assertEqual(classify(example), "EXCLUDED")
        self.assertIn("DEVELOPMENT_TEST_ONLY", exclusion_reason(example))

    def test_secrets_and_user_data_remain_excluded(self):
        for rel in (
            "app/backend/.env", "app/backend/.env.production", "app/backend/database/database.sqlite",
            "app/backend/storage/logs/laravel.log", "app/backend/storage/app/private/resumes/1/cv.pdf",
            "app/backend/storage/framework/sessions/abc", "app/backend/bootstrap/cache/config.php",
        ):
            self.assertNotEqual(classify(rel), "ACCEPT", rel)

    def test_unexpected_paths_still_rejected(self):
        self.assertEqual(classify("app/backend/surprise.php"), "UNEXPECTED")
        self.assertEqual(classify("app/backend/_tmp_phase65_jobs.php.bak"), "EXCLUDED")  # .bak rule
        self.assertEqual(classify("../escape.php"), "UNEXPECTED")


class PipelineTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="applymate-pipeline-")
        self.root = Path(self.temp.name)
        self.source = self.root / "source"
        self.source.mkdir()
        self.fixture = SourceFixture(self.source)
        self.staging = self.root / "staging"

    def tearDown(self):
        self.temp.cleanup()

    def _build(self, mode="test"):
        return build(self.source, self.staging, "0.1.0-test", mode, QUALIFICATION)

    # 1. Single authoritative pipeline
    def test_single_pipeline_builds_complete_inventory(self):
        report = self._build()
        self.assertTrue(report["ok"], report["blockers"])
        self.assertGreater(len(report["accepted"]), 10)
        self.assertEqual(report["nsis_include"]["file_directives"], report["manifest"]["file_count"] + 1)
        self.assertTrue(report["manifest"]["verification"]["ok"])
        self.assertTrue(report["manifest"]["verification"]["aggregate_verified"])

    def test_build_release_has_no_duplicate_validation_logic(self):
        text = (REPO / "installer" / "build_release.ps1").read_text(encoding="utf-8")
        for forbidden in ("from allowlist import", "payload_manifest import", "validate_staging(", "generate(staging"):
            self.assertNotIn(forbidden, text, forbidden)
        for required in ("qualify_payloads.py --check", "build_payload.py", "verify_payload.ps1",
                         "ApplyMate-Installer.nsi", "makensis"):
            self.assertIn(required, text, required)

    # 3-8. Strict source classification
    def test_unexpected_source_file_is_rejected(self):
        (self.source / "backend" / "surprise.txt").write_bytes(b"unexpected")
        report = self._build()
        self.assertFalse(report["ok"])
        self.assertTrue(any("unexpected source path" in b for b in report["blockers"]))

    def test_explicit_exclusion_is_recorded_not_silent(self):
        (self.source / "backend" / ".env").write_text("DB_PASSWORD=not-real")
        report = self._build()
        self.assertTrue(report["ok"], report["blockers"])
        self.assertIn("app/backend/.env", report["excluded"])

    def test_missing_required_source_fails(self):
        (self.source / "worker" / "protected_token.py").unlink()
        report = self._build()
        self.assertFalse(report["ok"])
        self.assertTrue(any("missing worker source" in b for b in report["blockers"]))

    def test_unsafe_path_rejected(self):
        for rel in ("../evil", "/abs/evil", "C:/Windows/x", "app/../evil"):
            self.assertEqual(classify(rel), "UNEXPECTED", rel)
        audit = audit_paths(["ApplyMate.exe", "applymate.exe"])
        self.assertTrue(any(b.get("reason") == "case_collision" for b in audit["blockers"]))

    def test_duplicate_destination_rejected(self):
        audit = audit_paths(["ApplyMate.exe", "ApplyMate.exe"])
        self.assertTrue(any(b.get("reason") == "duplicate" for b in audit["blockers"]))

    def test_reparse_point_in_source_is_rejected(self):
        target = self.root / "outside"
        target.mkdir()
        link = self.source / "backend" / "link"
        created = subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command",
             "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null".format(
                 str(link).replace("'", "''"), str(target).replace("'", "''"))],
            capture_output=True, text=True, check=False,
        )
        if created.returncode != 0:
            self.skipTest(f"junction creation unsupported: {created.stderr.strip()}")
        try:
            with self.assertRaises(RuntimeError):
                self._build()
        finally:
            os.rmdir(link)

    # 10-15. Manifest consistency
    def test_manifest_is_deterministic(self):
        first = self._build()
        self.assertTrue(first["ok"], first["blockers"])
        raw = (self.staging / "payload-manifest.json").read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        other = self.root / "staging2"
        second = build(self.source, other, "0.1.0-test", "test", QUALIFICATION)
        self.assertTrue(second["ok"], second["blockers"])
        self.assertEqual(digest, hashlib.sha256((other / "payload-manifest.json").read_bytes()).hexdigest())

    def test_hash_size_and_aggregate_verification(self):
        self.assertTrue(self._build()["ok"])
        manifest = json.loads((self.staging / "payload-manifest.json").read_text(encoding="utf-8"))
        self.assertTrue(verify(self.staging, manifest)["ok"])
        (self.staging / "ApplyMate.exe").write_bytes(b"tampered")
        self.assertTrue(any("hash mismatch" in e for e in verify(self.staging, manifest)["errors"]))
        (self.staging / "ApplyMate.exe").write_bytes(b"shell")
        manifest["aggregate_sha256"] = "0" * 64
        self.assertTrue(any("aggregate hash mismatch" in e for e in verify(self.staging, manifest)["errors"]))

    def test_extra_and_missing_staged_files_rejected(self):
        self.assertTrue(self._build()["ok"])
        manifest = json.loads((self.staging / "payload-manifest.json").read_text(encoding="utf-8"))
        (self.staging / "extra.bin").write_bytes(b"extra")
        self.assertTrue(any("unmanifested" in e for e in verify(self.staging, manifest)["errors"]))
        (self.staging / "extra.bin").unlink()
        (self.staging / "ApplyMate.exe").unlink()
        self.assertTrue(any("missing file" in e for e in verify(self.staging, manifest)["errors"]))

    def test_nsis_include_inventory_agreement_and_no_wildcard(self):
        report = self._build()
        self.assertTrue(report["ok"], report["blockers"])
        include = (self.staging / "installer" / "payload_files.nsh").read_text(encoding="utf-8")
        self.assertNotIn("File /r", include)
        self.assertNotIn("*.*", include)
        self.assertIn("/oname=upgrade-transaction.ps1", include)
        self.assertEqual(include.count('File "/oname='), report["manifest"]["file_count"] + 1)
        self.assertIn("/oname=payload-manifest.json", include)

    # 19-20. Qualification and release separation
    def test_production_gate_blocks_all_five_payloads(self):
        report = gate_report(json.loads(QUALIFICATION.read_text(encoding="utf-8")))
        self.assertFalse(report["eligible"])
        self.assertEqual(len(report["required_components"]), 5)
        for key in ("php", "mariadb", "python", "chromium", "webview2"):
            self.assertTrue(report["components"][key]["blockers"], key)

    def test_production_mode_never_runs_with_blocked_payloads(self):
        report = build(self.source, self.staging, "0.1.0", "production", QUALIFICATION)
        self.assertFalse(report["ok"])
        self.assertFalse(report["production_gate"]["eligible"])
        self.assertFalse(self.staging.joinpath("payload-manifest.json").exists())

    def test_test_only_bypass_cannot_produce_production_release(self):
        previous = sys.argv
        sys.argv = ["qualify_payloads.py", "--check", str(QUALIFICATION)]
        try:
            self.assertEqual(qualify_main(), 3)
        finally:
            sys.argv = previous
        sys.argv = [
            "build_payload.py", "--source-root", str(self.source),
            "--staging", str(self.root / "blocked"), "--version", "0.1.0",
            "--mode", "production", "--allow-blocked-runtime",
        ]
        try:
            self.assertEqual(build_main(), 4)
        finally:
            sys.argv = previous
        self.assertFalse((self.root / "blocked").exists())

    # 21-24. Preservation, PowerShell 5.1 and output collision
    def test_existing_installer_artifacts_are_preserved(self):
        hashes = {
            "ApplyMate-0.1.0-Setup.exe": "7287a2a5ff36e3a68796a1363a280bf6acfaa798cda6f413752e28ca6c4fab17",
            "ApplyMate-0.1.0-Setup-UserTest.exe": "8360e725fe16a32d410d0a4ac45f30a17534cc7008d854a5db6f622e88747ba9",
        }
        for name, expected in hashes.items():
            path = REPO / "installer" / name
            self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(), expected, name)

    def test_staging_directories_are_preserved(self):
        builds = REPO / "project-management" / "builds"
        before = sorted(p.name for p in builds.iterdir() if p.is_dir())
        self._build()
        after = sorted(p.name for p in builds.iterdir() if p.is_dir())
        self.assertEqual(before, after)

    def test_powershell_5_verifier_still_runs(self):
        self.assertTrue(self._build()["ok"])
        result = subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
             "-File", str(VERIFIER), "-InstallDir", str(self.staging)],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("payload verification OK", result.stdout)

    def test_source_inventory_is_fully_accounted_for(self):
        report = self._build()
        self.assertTrue(report["ok"], report["blockers"])
        totals = report["source_totals"]
        self.assertEqual(totals["accounted"], totals["discovered"])
        self.assertEqual(totals["discovered"], totals["accepted"] + totals["excluded"] + totals["unexpected"])
        self.assertEqual(totals["unexpected"], 0)
        self.assertGreater(totals["accepted"], 10)
        for entry in report["excluded_details"]:
            self.assertTrue(entry["path"])
            self.assertIn(":", entry["reason"])

    def test_backend_dependency_closure_is_complete(self):
        report = self._build()
        self.assertTrue(report["ok"], report["blockers"])
        accepted = set(report["accepted"])
        for required in (
            "app/backend/artisan", "app/backend/composer.json", "app/backend/composer.lock",
            "app/backend/bootstrap/app.php", "app/backend/bootstrap/providers.php",
            "app/backend/config/app.php", "app/backend/public/index.php",
            "app/backend/public/build/index.html", "app/backend/routes/api.php",
            "app/worker/main.py", "installer/upgrade-transaction.ps1",
        ):
            self.assertIn(required, accepted, required)

    def test_build_output_collision_refused(self):
        self.assertTrue(self._build()["ok"])
        with self.assertRaises(FileExistsError):
            self._build()


if __name__ == "__main__":
    unittest.main()
