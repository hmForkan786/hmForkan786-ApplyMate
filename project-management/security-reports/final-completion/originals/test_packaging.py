"""Isolated packaging tests. Uses stdlib unittest; no packages are installed."""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SRC / "packaging"))

from allowlist import blocked_payload_report, classify, validate_staging  # noqa: E402
from payload_manifest import generate, render_nsis_include, verify, write as write_manifest  # noqa: E402


class AllowlistTests(unittest.TestCase):
    def test_approved_paths(self):
        for rel in (
            "ApplyMate.exe",
            "ApplyMate.RuntimeManager.exe",
            "app/backend/artisan",
            "app/backend/public/build/index.html",
            "app/backend/database/migrations/2026_11_16_400001_create_ai_tables.php",
            "app/worker/launcher.py",
            "runtime/php/php.exe",
            "runtime/mariadb/bin/mysqld.exe",
            "runtime/chromium/chrome.exe",
            "runtime/webview2/msedgewebview2.exe",
            "ApplyMate.cmd",
            "installer/uninstall_cleanup.ps1",
            "installer/provision_worker_hmac_secret.ps1",
        ):
            self.assertEqual(classify(rel), "ACCEPT", rel)

    def test_excluded_paths(self):
        for rel in (
            ".env",
            "backend/.env.local",
            "app/backend/.env",
            "app/backend/storage/logs/laravel.log",
            "app/backend/bootstrap/cache/config.php",
            "app/backend/database/database.sqlite",
            "runtime/mariadb/data/ibdata1",
            "node_modules/vue/index.js",
            "project-management/reports/old.md",
            "../outside.txt",
            "C:/Windows/system32/x.dll",
        ):
            self.assertNotEqual(classify(rel), "ACCEPT", rel)

    def test_unexpected_path(self):
        self.assertEqual(classify("random/file.txt"), "UNEXPECTED")

    def test_staging_validation_is_fail_closed(self):
        root = Path(tempfile.mkdtemp(prefix="applymate-allowlist-"))
        (root / "ApplyMate.exe").write_bytes(b"app")
        (root / "app" / "backend").mkdir(parents=True)
        (root / "app" / "backend" / "artisan").write_bytes(b"artisan")
        (root / ".env").write_text("DB_PASSWORD=not-a-real-value")
        result = validate_staging(root)
        self.assertFalse(result["ok"])
        self.assertIn(".env", [v["path"] for v in result["violations"]])


class ManifestTests(unittest.TestCase):
    def test_generate_verify_and_tamper(self):
        root = Path(tempfile.mkdtemp(prefix="applymate-manifest-"))
        (root / "a.bin").write_bytes(b"alpha")
        (root / "b.bin").write_bytes(b"beta")
        manifest = generate(root, "0.1.0", ["a.bin", "b.bin"])
        self.assertEqual(manifest["file_count"], 2)
        write_manifest(root, manifest)
        self.assertTrue(verify(root)["ok"])
        (root / "a.bin").write_bytes(b"tampered")
        failed = verify(root)
        self.assertFalse(failed["ok"])
        self.assertTrue(any("hash mismatch" in e for e in failed["errors"]))

    def test_unmanifested_file_fails(self):
        root = Path(tempfile.mkdtemp(prefix="applymate-manifest-extra-"))
        (root / "a.bin").write_bytes(b"alpha")
        manifest = generate(root, "0.1.0", ["a.bin"])
        (root / "extra.bin").write_bytes(b"extra")
        result = verify(root, manifest)
        self.assertFalse(result["ok"])
        self.assertTrue(any("unmanifested" in e for e in result["errors"]))

    def test_nsis_include_has_no_wildcard(self):
        text = render_nsis_include(["ApplyMate.exe", "app/worker/main.py"])
        self.assertIn('File "/oname=ApplyMate.exe"', text)
        self.assertIn('File "/oname=main.py"', text)
        self.assertNotIn("File /r", text)
        self.assertNotIn("*.*", text)


class LifecycleWrapperTests(unittest.TestCase):
    def test_installer_invocations_wait_for_gui_process(self):
        for name in ("upgrade.ps1", "repair.ps1"):
            text = (SRC / "lifecycle" / name).read_text(encoding="utf-8")
            self.assertIn("Start-Process", text, name)
            self.assertIn("-Wait", text, name)
            self.assertIn("-PassThru", text, name)
            self.assertNotIn("& $NewInstallerPath", text, name)
            self.assertNotIn("& $InstallerPath", text, name)


class OfflineHardeningTests(unittest.TestCase):
    def test_nsis_uninstall_uses_bounded_cleanup(self):
        text = (SRC / "ApplyMate-Installer.nsi").read_text(encoding="utf-8")
        self.assertNotIn("RMDir /r", text)
        self.assertIn("uninstall_cleanup.ps1", text)
        self.assertIn("ApplyMate.cmd", text)

    def test_launcher_is_console_free_and_sets_offline_variables(self):
        cmd = (SRC / "applymate-launch.cmd").read_text(encoding="utf-8")
        self.assertIn("-WindowStyle Hidden", cmd)
        self.assertNotIn("--minimized", cmd)
        ps1 = (SRC / "applymate-launch.ps1").read_text(encoding="utf-8")
        self.assertIn("PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD", ps1)
        self.assertIn("PLAYWRIGHT_BROWSERS_PATH", ps1)
        self.assertIn("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", ps1)
        self.assertIn("runtime_orchestrator.py", ps1)

    def test_worker_launcher_derives_browser_path_from_install_root(self):
        text = (Path(SRC).parents[1] / "worker" / "launcher.py").read_text(encoding="utf-8")
        self.assertIn("PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD", text)
        self.assertIn("PLAYWRIGHT_BROWSERS_PATH", text)
        self.assertIn("parents[2]", text)


class PowerShellSyntaxTests(unittest.TestCase):
    def test_all_installer_scripts_parse(self):
        try:
            import subprocess
        except ImportError:  # pragma: no cover
            self.skipTest("subprocess unavailable")
        for script in sorted((SRC / "packaging").glob("*.ps1")) + sorted((SRC / "lifecycle").glob("*.ps1")):
            code = (
                "$tokens=$null;$errors=$null;"
                "[void][System.Management.Automation.Language.Parser]::ParseFile("
                f"'{script}',[ref]$tokens,[ref]$errors);"
                "Write-Output $errors.Count"
            )
            result = subprocess.run(
                ["powershell", "-NoProfile", "-Command", code],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, script.name)
            self.assertEqual(result.stdout.strip().splitlines()[-1].strip(), "0", script.name)


class BlockedPayloadTests(unittest.TestCase):
    def test_missing_payloads_reported_not_fabricated(self):
        root = Path(tempfile.mkdtemp(prefix="applymate-payload-blocked-"))
        blocked = blocked_payload_report(root)
        self.assertIn("runtime/php", blocked)
        self.assertIn("runtime/mariadb", blocked)
        self.assertIn("runtime/python", blocked)
        self.assertIn("runtime/chromium", blocked)
        self.assertFalse(any((root / p).exists() for p in blocked))


class NSISSourceTests(unittest.TestCase):
    def test_installer_source_files_exist(self):
        from build_payload import INSTALLER_FILES  # noqa: E402

        for rel, _dst in INSTALLER_FILES:
            self.assertTrue((SRC / rel).is_file(), rel)

    def test_clean_installer_source(self):
        text = (SRC / "ApplyMate-Installer.nsi").read_text(encoding="utf-8")
        self.assertNotIn("File /r", text)
        self.assertNotIn("ApplyMate.iss", text)
        self.assertNotIn("ApplyMate-Acceptance", text)
        self.assertIn("RequestExecutionLevel user", text)
        self.assertIn('!ifndef PAYLOAD_DIR', text)
        self.assertIn('!include "${PAYLOAD_FILES}"', text)
        self.assertNotIn("RMDir /r", text)  # bounded extended-length cleanup instead
        self.assertIn("uninstall_cleanup.ps1", text)


if __name__ == "__main__":
    unittest.main()
