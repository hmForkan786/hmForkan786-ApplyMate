"""Isolated packaging tests. Uses stdlib unittest; no packages are installed."""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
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


POWERSHELL = shutil.which("powershell") or r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
VERIFIER = SRC / "packaging" / "verify_payload.ps1"


class VerifyPayloadRuntimeTests(unittest.TestCase):
    """Run the real verifier under the real Windows PowerShell 5.1 executable.

    Fixtures live only in tempfile-created directories and are removed by the
    TemporaryDirectory context managers. The real staging tree and installed
    application are never touched.
    """

    def _run(self, install_dir: Path) -> subprocess.CompletedProcess:
        return subprocess.run(
            [
                POWERSHELL,
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                str(VERIFIER),
                "-InstallDir",
                str(install_dir),
            ],
            capture_output=True,
            text=True,
            check=False,
        )

    def _write_files(self, root: Path, files: dict) -> None:
        for rel, data in files.items():
            target = root / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)

    def _write_manifest(self, root: Path, paths) -> dict:
        manifest = generate(root, "0.1.0", list(paths))
        write_manifest(root, manifest)
        return manifest

    def test_runtime_is_windows_powershell_5(self):
        result = subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command", "$PSVersionTable.PSVersion.Major"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "5", "verifier tests must run under Windows PowerShell 5.x")

    def test_valid_payload_exits_zero(self):
        with tempfile.TemporaryDirectory(prefix="applymate-verify-ok-") as tmp:
            root = Path(tmp)
            self._write_files(root, {"a.txt": b"alpha", "sub/b.bin": b"beta"})
            self._write_manifest(root, ["a.txt", "sub/b.bin"])
            # Installer-generated files outside the manifest must stay tolerated.
            (root / "Uninstall.exe").write_bytes(b"stub")
            result = self._run(root)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("payload verification OK: 2 files", result.stdout)

    def test_modified_file_contents_fails(self):
        with tempfile.TemporaryDirectory(prefix="applymate-verify-tamper-") as tmp:
            root = Path(tmp)
            self._write_files(root, {"a.txt": b"alpha"})
            self._write_manifest(root, ["a.txt"])
            (root / "a.txt").write_bytes(b"bravo")  # same length, different bytes
            result = self._run(root)
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn("hash mismatch: a.txt", result.stderr)

    def test_modified_file_size_fails(self):
        with tempfile.TemporaryDirectory(prefix="applymate-verify-size-") as tmp:
            root = Path(tmp)
            self._write_files(root, {"a.txt": b"alpha"})
            manifest = self._write_manifest(root, ["a.txt"])
            manifest["files"][0]["size"] += 1
            write_manifest(root, manifest)
            result = self._run(root)
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn("size mismatch: a.txt", result.stderr)

    def test_missing_manifest_entry_file_fails(self):
        with tempfile.TemporaryDirectory(prefix="applymate-verify-missing-") as tmp:
            root = Path(tmp)
            self._write_files(root, {"a.txt": b"alpha", "b.txt": b"beta"})
            self._write_manifest(root, ["a.txt", "b.txt"])
            (root / "b.txt").unlink()
            result = self._run(root)
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn("missing payload file: b.txt", result.stderr)

    def test_unexpected_extra_file_fails_including_hidden(self):
        with tempfile.TemporaryDirectory(prefix="applymate-verify-extra-") as tmp:
            root = Path(tmp)
            self._write_files(root, {"a.txt": b"alpha"})
            self._write_manifest(root, ["a.txt"])
            extra = root / "hidden-extra.bin"
            extra.write_bytes(b"extra")
            subprocess.run(["attrib", "+H", str(extra)], capture_output=True, check=False)
            self.assertTrue(os.stat(str(extra)).st_file_attributes & 0x2, "hidden attribute not set")
            result = self._run(root)
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn("unmanifested file: hidden-extra.bin", result.stderr)

    def test_unsafe_manifest_paths_are_rejected(self):
        with tempfile.TemporaryDirectory(prefix="applymate-verify-unsafe-") as tmp:
            root = Path(tmp)
            self._write_files(root, {"a.txt": b"alpha"})
            base = self._write_manifest(root, ["a.txt"])
            for unsafe in (
                "..\\evil.txt",
                "sub\\..\\..\\evil.txt",
                "C:\\Windows\\win.ini",
                "\\\\server\\share\\evil.txt",
                "\\absolute\\evil.txt",
            ):
                manifest = json.loads(json.dumps(base))
                manifest["files"].append({"path": unsafe, "sha256": "a" * 64, "size": 1})
                manifest["file_count"] = len(manifest["files"])
                write_manifest(root, manifest)
                result = self._run(root)
                self.assertEqual(result.returncode, 2, f"{unsafe}: {result.stderr}")
                self.assertIn("invalid manifest path", result.stderr, unsafe)

    def test_reparse_point_is_rejected(self):
        with tempfile.TemporaryDirectory(prefix="applymate-verify-reparse-") as tmp:
            root = Path(tmp)
            self._write_files(root, {"a.txt": b"alpha"})
            target = root / "junction-target"
            target.mkdir()
            (target / "inside.txt").write_bytes(b"inside")
            link = root / "junction-link"
            created = subprocess.run(
                [
                    POWERSHELL,
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null".format(
                        str(link).replace("'", "''"), str(target).replace("'", "''")
                    ),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            if created.returncode != 0:
                self.skipTest(f"junction creation not supported here: {created.stderr.strip()}")
            try:
                self._write_manifest(root, ["a.txt"])
                result = self._run(root)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn("reparse point in payload: junction-link", result.stderr)
            finally:
                os.rmdir(link)


CLEANUP = SRC / "lifecycle" / "uninstall_cleanup.ps1"
UNINSTALL = SRC / "lifecycle" / "uninstall.ps1"


class UninstallCleanupRuntimeTests(unittest.TestCase):
    """Execute the real uninstall cleanup with a controlled LOCALAPPDATA.

    Each fixture is a disposable TemporaryDirectory. No real installation or
    user-data directory is ever touched.
    """

    def _env(self, localappdata: Path, appdata: Path = None) -> dict:
        env = dict(os.environ)
        env["LOCALAPPDATA"] = str(localappdata)
        if appdata is not None:
            env["APPDATA"] = str(appdata)
        return env

    def _run_cleanup(self, install_root, localappdata: Path, *args, appdata: Path = None):
        return subprocess.run(
            [
                POWERSHELL,
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                str(CLEANUP),
                "-InstallRoot",
                str(install_root),
                *args,
            ],
            capture_output=True,
            text=True,
            check=False,
            env=self._env(localappdata, appdata),
        )

    def _make_install(self, localappdata: Path, files: dict) -> Path:
        root = localappdata / "Programs" / "ApplyMate"
        for rel, data in files.items():
            target = root / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        write_manifest(root, generate(root, "0.1.0", list(files)))
        return root

    def _assert_refused(self, candidate: Path, localappdata: Path) -> None:
        candidate.mkdir(parents=True, exist_ok=True)
        marker = candidate / "audit-marker.txt"
        marker.write_bytes(b"keep")
        result = self._run_cleanup(candidate, localappdata)
        self.assertEqual(result.returncode, 3, f"{candidate}: {result.stdout} {result.stderr}")
        self.assertTrue(marker.is_file(), f"marker deleted under {candidate}")

    def _new_junction(self, link: Path, target: Path):
        return subprocess.run(
            [
                POWERSHELL,
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null".format(
                    str(link).replace("'", "''"), str(target).replace("'", "''")
                ),
            ],
            capture_output=True,
            text=True,
            check=False,
        )

    def _new_file_symlink(self, link: Path, target: Path):
        return subprocess.run(
            [
                POWERSHELL,
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "New-Item -ItemType SymbolicLink -Path '{}' -Target '{}' | Out-Null".format(
                    str(link).replace("'", "''"), str(target).replace("'", "''")
                ),
            ],
            capture_output=True,
            text=True,
            check=False,
        )

    # 1. Exact approved installation root
    def test_exact_approved_root_is_cleaned(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-ok-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha", "sub/b.bin": b"beta"})
            result = self._run_cleanup(root, local)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("cleanup_result=complete", result.stdout)
            self.assertFalse(root.exists())

    # 2. ApplyMate-old sibling rejection
    def test_applymate_old_sibling_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-old-") as tmp:
            local = Path(tmp) / "LocalAppData"
            self._assert_refused(local / "Programs" / "ApplyMate-old", local)

    # 3. ApplyMate2 sibling rejection
    def test_applymate2_sibling_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-two-") as tmp:
            local = Path(tmp) / "LocalAppData"
            self._assert_refused(local / "Programs" / "ApplyMate2", local)

    # 4. Parent of the approved root rejection
    def test_programs_parent_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-parent-") as tmp:
            local = Path(tmp) / "LocalAppData"
            self._assert_refused(local / "Programs", local)

    # 5. Drive-root rejection
    def test_drive_root_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-drive-") as tmp:
            local = Path(tmp) / "LocalAppData"
            result = self._run_cleanup(Path("C:\\"), local)
            self.assertEqual(result.returncode, 3, result.stdout + result.stderr)

    # 6. Unrelated directory rejection
    def test_unrelated_directory_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-unrelated-") as tmp:
            local = Path(tmp) / "LocalAppData"
            self._assert_refused(Path(tmp) / "unrelated", local)

    # 7. Acceptance-test root rejection in production cleanup
    def test_acceptance_root_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-accept-") as tmp:
            local = Path(tmp) / "LocalAppData"
            self._assert_refused(local / "ApplyMate-Acceptance" / "p7-1-fixture", local)

    # 8. Parent traversal refusal even when it canonicalizes to the approved root
    def test_parent_traversal_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-traversal-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha"})
            traversal = str(root) + "\\..\\ApplyMate"
            result = self._run_cleanup(traversal, local)
            self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
            self.assertTrue((root / "a.txt").is_file())

    # 9. Invalid inventory (modified contents) refusal before any deletion
    def test_modified_inventory_refused_before_deleting(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-modified-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha", "b.txt": b"beta"})
            (root / "a.txt").write_bytes(b"bravo")
            result = self._run_cleanup(root, local)
            self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
            self.assertIn("hash_mismatch:a.txt", result.stdout)
            self.assertTrue((root / "a.txt").is_file())
            self.assertTrue((root / "b.txt").is_file())
            self.assertTrue((root / "payload-manifest.json").is_file())

    # 10. Missing manifest entry refusal
    def test_missing_inventory_file_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-missing-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha", "b.txt": b"beta"})
            (root / "b.txt").unlink()
            result = self._run_cleanup(root, local)
            self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
            self.assertIn("missing:b.txt", result.stdout)
            self.assertTrue((root / "a.txt").is_file())

    # 11. Invalid/unsafe manifest path refusal
    def test_unsafe_manifest_path_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-unsafe-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha"})
            manifest = json.loads((root / "payload-manifest.json").read_text(encoding="utf-8"))
            manifest["files"].append({"path": "..\\evil.txt", "sha256": "a" * 64, "size": 1})
            manifest["file_count"] = len(manifest["files"])
            (root / "payload-manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
            result = self._run_cleanup(root, local)
            self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
            self.assertIn("invalid_manifest_path", result.stdout)
            self.assertTrue((root / "a.txt").is_file())

    # 12. Unknown file preservation and refusal
    def test_unknown_file_preserved(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-unknown-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha"})
            (root / "user-note.txt").write_bytes(b"mine")
            result = self._run_cleanup(root, local)
            self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
            self.assertIn("unknown_file:user-note.txt", result.stdout)
            self.assertTrue((root / "user-note.txt").is_file())
            self.assertTrue((root / "a.txt").is_file())

    # 13. Unknown directory preservation
    def test_unknown_directory_preserved(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-unknowndir-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha"})
            unknown = root / "user-empty-dir"
            unknown.mkdir()
            result = self._run_cleanup(root, local)
            self.assertEqual(result.returncode, 5, result.stdout + result.stderr)
            self.assertTrue(unknown.is_dir())
            self.assertFalse((root / "a.txt").exists())
            self.assertTrue((root / "payload-manifest.json").is_file())

    # 14. Junction detection at the root's child
    def test_junction_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-junction-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha"})
            target = Path(tmp) / "junction-target"
            target.mkdir()
            link = root / "junction-link"
            created = self._new_junction(link, target)
            if created.returncode != 0:
                self.skipTest(f"junction creation unsupported: {created.stderr.strip()}")
            try:
                result = self._run_cleanup(root, local)
                self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
                self.assertIn("reparse_point:junction-link", result.stderr)
                self.assertTrue((root / "a.txt").is_file())
            finally:
                os.rmdir(link)

    # 15. Descendant reparse point refusal
    def test_descendant_junction_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-descendant-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"sub/a.txt": b"alpha"})
            target = Path(tmp) / "descendant-target"
            target.mkdir()
            link = root / "sub" / "junction-link"
            created = self._new_junction(link, target)
            if created.returncode != 0:
                self.skipTest(f"junction creation unsupported: {created.stderr.strip()}")
            try:
                result = self._run_cleanup(root, local)
                self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
                self.assertIn("reparse_point:sub\\junction-link", result.stderr)
            finally:
                os.rmdir(link)

    # 16. Symbolic-link detection
    def test_symbolic_link_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-symlink-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha"})
            target = Path(tmp) / "symlink-target.txt"
            target.write_bytes(b"outside")
            link = root / "link.txt"
            created = self._new_file_symlink(link, target)
            if created.returncode != 0:
                self.skipTest(f"symbolic link creation unsupported: {created.stderr.strip()}")
            try:
                result = self._run_cleanup(root, local)
                self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
                self.assertIn("reparse_point:link.txt", result.stderr)
                self.assertTrue(target.is_file())
            finally:
                os.unlink(link)

    # 17. Persistent user data preservation and explicit user-data-root refusal
    def test_user_data_preserved(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-userdata-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            user_data = appdata / "ApplyMate"
            (user_data / "documents").mkdir(parents=True)
            (user_data / "documents" / "cv.pdf").write_bytes(b"cv")
            root = self._make_install(local, {"a.txt": b"alpha"})
            result = self._run_cleanup(root, local, appdata=appdata)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertTrue((user_data / "documents" / "cv.pdf").is_file())
            refused = self._run_cleanup(user_data, local, appdata=appdata)
            self.assertEqual(refused.returncode, 3, refused.stdout + refused.stderr)
            self.assertTrue((user_data / "documents" / "cv.pdf").is_file())

    # 18. Plan-only behavior
    def test_plan_only_deletes_nothing(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-plan-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha"})
            result = self._run_cleanup(root, local, "-PlanOnly")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("plan=verified_files=1", result.stdout)
            self.assertTrue((root / "a.txt").is_file())
            self.assertTrue((root / "payload-manifest.json").is_file())

    # 19. Cleanup failure reporting (file held open blocks deletion)
    def test_deletion_failure_reported_as_partial(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-locked-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = self._make_install(local, {"a.txt": b"alpha", "b.txt": b"beta"})
            with open(root / "a.txt", "rb"):
                result = self._run_cleanup(root, local)
            self.assertEqual(result.returncode, 5, result.stdout + result.stderr)
            self.assertIn("delete_failed=a.txt", result.stdout)
            self.assertIn("cleanup_result=partial", result.stdout)
            self.assertTrue((root / "a.txt").is_file())


class UninstallSourceContractTests(unittest.TestCase):
    """Source-level contracts that cannot be executed without NSIS."""

    def test_no_recursive_directory_delete(self):
        text = CLEANUP.read_text(encoding="utf-8")
        self.assertNotIn("::Delete($extended, $true)", text)
        self.assertIn("::Delete($extendedRoot, $false)", text)
        self.assertIn("::Delete($extendedDir, $false)", text)

    def test_nsis_cleanup_uses_private_temp_and_conditional_status(self):
        nsi = (SRC / "ApplyMate-Installer.nsi").read_text(encoding="utf-8")
        self.assertIn('$PLUGINSDIR\\uninstall_cleanup.ps1', nsi)
        self.assertNotIn("RMDir /r", nsi)
        self.assertIn("!insertmacro NSIS_HOOK_POSTUNINSTALL $R0", nsi)
        for code in ('"0"', '"3"', '"4"'):
            self.assertIn(f"$R0 == {code}", nsi)

    def test_no_directory_page_offered(self):
        nsi = (SRC / "ApplyMate-Installer.nsi").read_text(encoding="utf-8")
        self.assertNotIn("MUI_PAGE_DIRECTORY", nsi)
        self.assertIn('!define INSTALLDIR "$LOCALAPPDATA\\Programs\\ApplyMate"', nsi)
        self.assertIn('InstallDir "${INSTALLDIR}"', nsi)

    def test_post_uninstall_status_is_conditional(self):
        hooks = (SRC / "hooks.nsh").read_text(encoding="utf-8")
        self.assertIn("!macro NSIS_HOOK_POSTUNINSTALL RESULT", hooks)
        self.assertIn('${If} ${RESULT} == "0"', hooks)
        self.assertNotIn('DetailPrint "User data, database, keys, backups and logs were preserved."', hooks)


class UninstallWrapperRuntimeTests(unittest.TestCase):
    """Prove uninstall.ps1 waits for a GUI-subsystem uninstaller."""

    def test_waits_for_gui_uninstaller_and_propagates_exit_code(self):
        with tempfile.TemporaryDirectory(prefix="applymate-uninstall-wait-") as tmp:
            install = Path(tmp) / "install"
            install.mkdir()
            appdata = Path(tmp) / "AppData"
            (appdata / "ApplyMate").mkdir(parents=True)
            stub = install / "Uninstall.exe"
            compile_result = subprocess.run(
                [
                    POWERSHELL,
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    (
                        "Add-Type -TypeDefinition 'using System.Threading; "
                        "public class Stub { [System.STAThread] public static int Main(string[] args) "
                        "{ Thread.Sleep(1500); return 7; } }' "
                        "-OutputAssembly '"
                        + str(stub).replace("'", "''")
                        + "' -OutputType WindowsApplication"
                    ),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            if compile_result.returncode != 0 or not stub.is_file():
                self.skipTest(f"stub compilation unsupported: {compile_result.stderr.strip()}")
            env = dict(os.environ)
            env["APPDATA"] = str(appdata)
            started = time.monotonic()
            result = subprocess.run(
                [
                    POWERSHELL,
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    str(UNINSTALL),
                    "-InstallRoot",
                    str(install),
                ],
                capture_output=True,
                text=True,
                check=False,
                env=env,
            )
            elapsed = time.monotonic() - started
            self.assertEqual(result.returncode, 7, result.stdout + result.stderr)
            self.assertGreaterEqual(elapsed, 1.2, "uninstaller was not awaited")
            self.assertTrue((appdata / "ApplyMate").is_dir())


MIGRATION = SRC / "lifecycle" / "migrate-runtime-data.ps1"
BACKEND = SRC.parents[1] / "backend"


class MigrationRuntimeTests(unittest.TestCase):
    """Execute the real legacy-data migration against disposable fixtures."""

    def _env(self, local: Path, appdata: Path) -> dict:
        env = dict(os.environ)
        env["LOCALAPPDATA"] = str(local)
        env["APPDATA"] = str(appdata)
        return env

    def _run(self, install: Path, appdata: Path, *args):
        return subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
             "-File", str(MIGRATION), "-InstallRoot", str(install), "-UserDataRoot", str(appdata / "ApplyMate"),
             *args],
            capture_output=True, text=True, check=False,
            env=self._env(install.parent.parent, appdata),
        )

    def _fixture(self, tmp: Path):
        local = tmp / "LocalAppData"
        appdata = tmp / "AppData"
        install = local / "Programs" / "ApplyMate"
        (install / "app" / "backend" / "storage" / "app" / "private").mkdir(parents=True)
        (install / "app" / "backend" / "bootstrap" / "cache").mkdir(parents=True)
        (install / "app" / "backend" / "storage" / "app" / "private" / "cv.pdf").write_bytes(b"cv-bytes")
        (install / "app" / "backend" / "bootstrap" / "cache" / "config.php").write_bytes(b"<?php // cached")
        return install, appdata, local

    def test_plan_only_does_not_copy(self):
        with tempfile.TemporaryDirectory(prefix="applymate-migrate-plan-") as tmp:
            install, appdata, _ = self._fixture(Path(tmp))
            result = self._run(install, appdata)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("migration_plan=files=2", result.stdout)
            self.assertFalse((appdata / "ApplyMate" / "storage").exists())

    def test_execute_copies_with_hashes_and_preserves_originals(self):
        with tempfile.TemporaryDirectory(prefix="applymate-migrate-exec-") as tmp:
            install, appdata, _ = self._fixture(Path(tmp))
            result = self._run(install, appdata, "-Execute")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("migration_complete=files=2", result.stdout)
            cv = appdata / "ApplyMate" / "storage" / "app" / "private" / "cv.pdf"
            self.assertEqual(cv.read_bytes(), b"cv-bytes")
            self.assertEqual(
                hashlib.sha256(cv.read_bytes()).hexdigest(),
                hashlib.sha256(b"cv-bytes").hexdigest(),
            )
            self.assertTrue((install / "app" / "backend" / "storage" / "app" / "private" / "cv.pdf").is_file())
            journal = json.loads((appdata / "ApplyMate" / "migration" / "runtime-data-journal.json").read_text())
            self.assertTrue(journal["complete"])
            self.assertEqual(journal["verified_count"], 2)
            for entry in journal["files"]:
                self.assertEqual(entry["status"], "verified")

    def test_migration_is_idempotent(self):
        with tempfile.TemporaryDirectory(prefix="applymate-migrate-idempotent-") as tmp:
            install, appdata, _ = self._fixture(Path(tmp))
            self.assertEqual(self._run(install, appdata, "-Execute").returncode, 0)
            second = self._run(install, appdata, "-Execute")
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            self.assertIn("migration_complete=files=2", second.stdout)
            self.assertEqual((appdata / "ApplyMate" / "storage" / "app" / "private" / "cv.pdf").read_bytes(), b"cv-bytes")

    def test_interrupted_migration_recovers(self):
        with tempfile.TemporaryDirectory(prefix="applymate-migrate-resume-") as tmp:
            install, appdata, _ = self._fixture(Path(tmp))
            destination = appdata / "ApplyMate" / "storage" / "app" / "private" / "cv.pdf"
            destination.parent.mkdir(parents=True)
            destination.write_bytes(b"cv-bytes")
            journal_path = appdata / "ApplyMate" / "migration" / "runtime-data-journal.json"
            journal_path.parent.mkdir(parents=True)
            journal_path.write_text(json.dumps({
                "schema_version": 1, "complete": False, "verified_count": 1, "total": 2, "files": []
            }))
            result = self._run(install, appdata, "-Execute")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            journal = json.loads(journal_path.read_text())
            self.assertTrue(journal["complete"])
            self.assertEqual(journal["verified_count"], 2)

    def test_destination_conflict_is_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-migrate-conflict-") as tmp:
            install, appdata, _ = self._fixture(Path(tmp))
            destination = appdata / "ApplyMate" / "storage" / "app" / "private" / "cv.pdf"
            destination.parent.mkdir(parents=True)
            destination.write_bytes(b"different-user-data")
            result = self._run(install, appdata, "-Execute")
            self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
            self.assertIn("destination_conflict", result.stdout)
            self.assertEqual(destination.read_bytes(), b"different-user-data")
            self.assertTrue((install / "app" / "backend" / "storage" / "app" / "private" / "cv.pdf").is_file())

    def test_reparse_point_is_refused(self):
        with tempfile.TemporaryDirectory(prefix="applymate-migrate-reparse-") as tmp:
            install, appdata, _ = self._fixture(Path(tmp))
            target = Path(tmp) / "outside"
            target.mkdir()
            link = install / "app" / "backend" / "storage" / "link"
            created = subprocess.run(
                [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command",
                 "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null".format(
                     str(link).replace("'", "''"), str(target).replace("'", "''"))],
                capture_output=True, text=True, check=False,
            )
            if created.returncode != 0:
                self.skipTest(f"junction creation unsupported: {created.stderr.strip()}")
            try:
                result = self._run(install, appdata, "-Execute")
                self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
                self.assertIn("reparse_point", result.stdout)
                self.assertFalse((appdata / "ApplyMate" / "storage").exists())
            finally:
                os.rmdir(link)

    def test_user_data_directory_is_never_inside_install_root(self):
        with tempfile.TemporaryDirectory(prefix="applymate-migrate-inside-") as tmp:
            install, appdata, _ = self._fixture(Path(tmp))
            result = subprocess.run(
                [POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                 "-File", str(MIGRATION), "-InstallRoot", str(install),
                 "-UserDataRoot", str(install / "inside"), "-Execute"],
                capture_output=True, text=True, check=False,
                env=self._env(install.parent.parent, appdata),
            )
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertFalse((install / "inside").exists())


class RuntimeSeparationUninstallTests(unittest.TestCase):
    def _run_cleanup(self, root: Path, local: Path):
        env = dict(os.environ)
        env["LOCALAPPDATA"] = str(local)
        env["APPDATA"] = str(local.parent / "AppData")
        return subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
             "-File", str(CLEANUP), "-InstallRoot", str(root)],
            capture_output=True, text=True, check=False, env=env,
        )

    def test_fresh_payload_only_install_cleans_completely(self):
        with tempfile.TemporaryDirectory(prefix="applymate-separation-fresh-") as tmp:
            local = Path(tmp) / "LocalAppData"
            root = local / "Programs" / "ApplyMate" / "app" / "backend"
            root.mkdir(parents=True)
            (root / "artisan").write_bytes(b"immutable")
            write_manifest(root.parent.parent, generate(root.parent.parent, "0.1.0", ["app/backend/artisan"]))
            install_root = local / "Programs" / "ApplyMate"
            result = self._run_cleanup(install_root, local)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertFalse(install_root.exists())

    def test_legacy_runtime_data_is_preserved_and_refuses_cleanup(self):
        with tempfile.TemporaryDirectory(prefix="applymate-separation-legacy-") as tmp:
            local = Path(tmp) / "LocalAppData"
            install_root = local / "Programs" / "ApplyMate"
            backend = install_root / "app" / "backend"
            backend.mkdir(parents=True)
            (backend / "artisan").write_bytes(b"immutable")
            legacy_log = backend / "storage" / "logs" / "laravel.log"
            legacy_log.parent.mkdir(parents=True)
            legacy_log.write_bytes(b"runtime-generated")
            write_manifest(install_root, generate(install_root, "0.1.0", ["app/backend/artisan"]))
            result = self._run_cleanup(install_root, local)
            self.assertEqual(result.returncode, 4, result.stdout + result.stderr)
            self.assertIn("unknown_file:app\\backend\\storage\\logs\\laravel.log", result.stdout)
            self.assertTrue(legacy_log.is_file())
            self.assertTrue((backend / "artisan").is_file())

    def test_runtime_data_paths_source_contracts(self):
        helper = BACKEND / "app" / "Support" / "RuntimeDataPaths.php"
        orchestrator = SRC.parents[1] / "worker" / "runtime_orchestrator.py"
        spec = SRC.parents[1] / "runtime-manager" / "src" / "service_spec.rs"
        bootstrap = BACKEND / "bootstrap" / "app.php"
        self.assertTrue(helper.is_file())
        self.assertTrue((BACKEND / "config" / "view.php").is_file())
        self.assertIn("LARAVEL_STORAGE_PATH", helper.read_text(encoding="utf-8"))
        self.assertIn("RuntimeDataPaths::fromEnvironment", bootstrap.read_text(encoding="utf-8"))
        self.assertIn("runtime_data_paths", orchestrator.read_text(encoding="utf-8"))
        self.assertIn("laravel_data_environment", spec.read_text(encoding="utf-8"))


TRANSACTION = SRC / "lifecycle" / "upgrade-transaction.ps1"
VERIFIER_SOURCE = SRC / "packaging" / "verify_payload.ps1"
MIGRATION_SOURCE = SRC / "lifecycle" / "migrate-runtime-data.ps1"


class UpgradeTransactionTests(unittest.TestCase):
    """Execute the real upgrade transaction under Windows PowerShell 5.1.

    All fixtures are disposable TemporaryDirectory trees with synthetic
    LOCALAPPDATA/APPDATA. No real installation, rollback copy or user data is
    touched, and nothing is deleted outside those fixtures.
    """

    def _env(self, local: Path, appdata: Path) -> dict:
        env = dict(os.environ)
        env["LOCALAPPDATA"] = str(local)
        env["APPDATA"] = str(appdata)
        return env

    def _run(self, action: str, local: Path, appdata: Path, *args):
        return subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
             "-File", str(TRANSACTION), "-Action", action,
             "-InstallRoot", str(local / "Programs" / "ApplyMate"),
             "-PythonExe", sys.executable, *args],
            capture_output=True, text=True, check=False,
            env=self._env(local, appdata),
        )

    def _fixture(self, tmp: Path):
        local = tmp / "LocalAppData"
        appdata = tmp / "AppData"
        root = local / "Programs" / "ApplyMate"
        state = appdata / "ApplyMate" / "runtime-state"
        state.mkdir(parents=True)
        (state / "install.id").write_text("install_id=0123456789abcdef\n", encoding="ascii")
        return local, appdata, root, state

    def _new_tree(self, root: Path, version: str, contents: dict = None, extra_scripts: bool = False):
        contents = contents or {}
        root.mkdir(parents=True, exist_ok=True)
        (root / "installer").mkdir(parents=True, exist_ok=True)
        shutil.copy2(VERIFIER_SOURCE, root / "installer" / "verify_payload.ps1")
        if extra_scripts:
            shutil.copy2(MIGRATION_SOURCE, root / "installer" / "migrate-runtime-data.ps1")
        (root / "version.txt").write_text(version + "\n", encoding="ascii")
        (root / "app" / "backend").mkdir(parents=True, exist_ok=True)
        (root / "app" / "backend" / "artisan").write_text(contents.get("artisan", version), encoding="utf-8")
        paths = ["installer/verify_payload.ps1", "version.txt", "app/backend/artisan"]
        if extra_scripts:
            paths.append("installer/migrate-runtime-data.ps1")
        write_manifest(root, generate(root, version, paths))

    def _old_tree(self, local, appdata, version="old", extra_scripts=True, orchestrator_exit=0):
        _, _, root, state = self._fixture(local.parent)
        # _fixture expects tmp root; our local is already under it.
        self._new_tree(root, version, {"artisan": "old-artisan"}, extra_scripts=extra_scripts)
        (root / "app" / "worker").mkdir(parents=True, exist_ok=True)
        (root / "app" / "worker" / "runtime_orchestrator.py").write_text(
            f"import sys\nsys.exit({orchestrator_exit})\n", encoding="utf-8"
        )
        paths = ["installer/verify_payload.ps1", "version.txt", "app/backend/artisan",
                 "app/worker/runtime_orchestrator.py"]
        if extra_scripts:
            paths.append("installer/migrate-runtime-data.ps1")
        write_manifest(root, generate(root, version, paths))
        return root, state

    def _journal(self, appdata: Path):
        path = appdata / "ApplyMate" / "runtime-state" / "upgrade-transaction.json"
        return json.loads(path.read_text(encoding="utf-8")), path

    def _staging_path(self, local: Path) -> Path:
        return local / "Programs" / "ApplyMate.staging"

    def _rollback_path(self, local: Path) -> Path:
        return local / "Programs" / "ApplyMate.rollback"

    def _prepare(self, local, appdata, *args):
        result = self._run("Prepare", local, appdata, *args)
        staging = result.stdout.strip().splitlines()[-1] if result.stdout.strip() else ""
        return result, staging

    # 1. Fresh installation
    def test_fresh_prepare_creates_staging_without_rollback(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-fresh-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            result, staging = self._prepare(local, appdata)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(staging, str(self._staging_path(local)))
            self.assertTrue(Path(staging).is_dir())
            self.assertFalse(self._rollback_path(local).exists())
            journal, _ = self._journal(appdata)
            self.assertEqual(journal["state"], "STAGING_READY")

    # 2-3. Successful upgrade and old-version preservation
    def test_successful_upgrade_preserves_old_and_activates_new(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-success-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata)
            result, staging = self._prepare(local, appdata)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertTrue(self._rollback_path(local).is_dir())
            self.assertFalse(root.exists())
            self._new_tree(Path(staging), "new", {"artisan": "new-artisan"})
            commit = self._run("Commit", local, appdata, "-StagingDir", staging)
            self.assertEqual(commit.returncode, 0, commit.stdout + commit.stderr)
            self.assertTrue((root / "version.txt").read_text().startswith("new"))
            self.assertEqual((self._rollback_path(local) / "version.txt").read_text().strip(), "old")
            journal, _ = self._journal(appdata)
            self.assertEqual(journal["state"], "COMMITTED")
            self.assertEqual(journal["old_version"], "old")
            self.assertEqual(journal["new_version"], "new")

    # 4-6. Stale/unknown file is preserved, not silently deleted
    def test_stale_old_file_refuses_upgrade_and_is_preserved(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-stale-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata)
            stale = root / "old-only.dll"
            stale.write_bytes(b"do-not-delete")
            result, _ = self._prepare(local, appdata)
            self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
            self.assertIn("old_payload_verification_failed", result.stdout)
            self.assertTrue(stale.is_file())
            self.assertTrue(root.is_dir())

    # 7-9. Legacy runtime data migration before activation, with hash proof
    def test_legacy_runtime_data_is_migrated_and_preserved_before_activation(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-legacy-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata)
            legacy = root / "app" / "backend" / "storage" / "app" / "private" / "cv.pdf"
            legacy.parent.mkdir(parents=True)
            legacy.write_bytes(b"legacy-cv")
            result, staging = self._prepare(local, appdata)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            migrated = appdata / "ApplyMate" / "storage" / "app" / "private" / "cv.pdf"
            self.assertTrue(migrated.is_file())
            self.assertEqual(hashlib.sha256(migrated.read_bytes()).hexdigest(), hashlib.sha256(b"legacy-cv").hexdigest())
            held = list((local / "Programs").glob("ApplyMate.legacy-runtime.*"))
            self.assertTrue(held, "legacy originals were not preserved")
            journal, _ = self._journal(appdata)
            self.assertTrue(journal.get("legacy_runtime"))
            self._new_tree(Path(staging), "new")
            self.assertEqual(self._run("Commit", local, appdata, "-StagingDir", staging).returncode, 0)

    def test_legacy_migration_destination_conflict_refuses_upgrade(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-conflict-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata)
            legacy = root / "app" / "backend" / "storage" / "app" / "private" / "cv.pdf"
            legacy.parent.mkdir(parents=True)
            legacy.write_bytes(b"legacy-cv")
            conflict = appdata / "ApplyMate" / "storage" / "app" / "private" / "cv.pdf"
            conflict.parent.mkdir(parents=True)
            conflict.write_bytes(b"different-user-data")
            result, _ = self._prepare(local, appdata)
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("legacy_migration_failed", result.stdout)
            self.assertEqual(conflict.read_bytes(), b"different-user-data")
            self.assertTrue(legacy.is_file())
            self.assertTrue(root.is_dir())

    # 10. Interrupted staging recovery
    def test_interrupted_staging_recovery_is_idempotent(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-resume-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            self._old_tree(local, appdata)
            first, staging = self._prepare(local, appdata)
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            journal, _ = self._journal(appdata)
            journal["state"] = "STAGING_READY"
            (appdata / "ApplyMate" / "runtime-state" / "upgrade-transaction.json").write_text(
                json.dumps(journal, indent=2), encoding="utf-8"
            )
            second, staging2 = self._prepare(local, appdata, "-Resume")
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            self.assertEqual(staging, staging2)

    # 11. Failed payload verification then rollback
    def test_failed_new_payload_verification_rolls_back(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-verify-fail-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata)
            _, staging = self._prepare(local, appdata)
            self._new_tree(Path(staging), "new")
            (Path(staging) / "app" / "backend" / "artisan").write_bytes(b"tampered")
            commit = self._run("Commit", local, appdata, "-StagingDir", staging)
            self.assertEqual(commit.returncode, 3, commit.stdout + commit.stderr)
            self.assertIn("new_payload_verification_failed", commit.stdout)
            rollback = self._run("Rollback", local, appdata)
            self.assertEqual(rollback.returncode, 0, rollback.stdout + rollback.stderr)
            self.assertEqual((root / "version.txt").read_text().strip(), "old")

    # 12. Activation failure and automatic rollback
    def test_activation_failure_triggers_rollback(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-activation-fail-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata)
            _, staging = self._prepare(local, appdata)
            # Pre-occupy the transaction's failed-copy target. With an active
            # root also present, the first activation rename fails and the
            # automatic rollback path must restore the preserved version.
            journal, _ = self._journal(appdata)
            blocked = local / "Programs" / ("ApplyMate.failed-" + journal["transaction_id"])
            blocked.mkdir()
            root.mkdir()
            (root / "activation-blocked.txt").write_bytes(b"blocker")
            self._new_tree(Path(staging), "new")
            commit = self._run("Commit", local, appdata, "-StagingDir", staging)
            self.assertEqual(commit.returncode, 4, commit.stdout + commit.stderr)
            self.assertIn("rollback_completed", commit.stdout)
            self.assertEqual((root / "version.txt").read_text().strip(), "old")
            journal, _ = self._journal(appdata)
            self.assertEqual(journal["state"], "ROLLBACK_COMPLETED")

    # 13. Rollback failure reporting
    def test_rollback_failure_is_reported(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-rollback-fail-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            self._old_tree(local, appdata)
            self._prepare(local, appdata)
            shutil.rmtree(self._rollback_path(local))
            rollback = self._run("Rollback", local, appdata)
            self.assertEqual(rollback.returncode, 4, rollback.stdout + rollback.stderr)
            self.assertIn("rollback_failed=copy_missing", rollback.stdout)
            journal, _ = self._journal(appdata)
            self.assertEqual(journal["state"], "ROLLBACK_FAILED")

    # 14-15. Runtime shutdown refusal and locked installation
    def test_runtime_shutdown_refusal_prevents_changes(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-locked-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata, orchestrator_exit=7)
            result, _ = self._prepare(local, appdata)
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("runtime_stop_failed", result.stdout)
            self.assertTrue(root.is_dir())
            self.assertFalse(self._rollback_path(local).exists())

    # 16. Reparse-point refusal
    def test_reparse_point_refuses_prepare(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-reparse-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata)
            target = Path(tmp) / "outside"
            target.mkdir()
            link = root / "link"
            created = subprocess.run(
                [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command",
                 "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null".format(
                     str(link).replace("'", "''"), str(target).replace("'", "''"))],
                capture_output=True, text=True, check=False,
            )
            if created.returncode != 0:
                self.skipTest(f"junction creation unsupported: {created.stderr.strip()}")
            try:
                result, _ = self._prepare(local, appdata)
                self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
                self.assertTrue(link.is_dir())
            finally:
                os.rmdir(link)

    # 17. User data preserved and repeated recovery idempotency
    def test_user_data_preserved_and_rollback_repeated_is_idempotent(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-userdata-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            root, _ = self._old_tree(local, appdata)
            user_file = appdata / "ApplyMate" / "documents" / "cv.pdf"
            user_file.parent.mkdir(parents=True)
            user_file.write_bytes(b"cv")
            _, staging = self._prepare(local, appdata)
            self._new_tree(Path(staging), "new")
            self.assertEqual(self._run("Commit", local, appdata, "-StagingDir", staging).returncode, 0)
            first = self._run("Rollback", local, appdata, "-Resume")
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            second = self._run("Rollback", local, appdata, "-Resume")
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            self.assertTrue((root / "version.txt").read_text().startswith("old"))
            self.assertTrue(user_file.is_file())

    # 18. Confirm after commit; rollback copy retained
    def test_confirm_marks_transaction_and_retains_rollback(self):
        with tempfile.TemporaryDirectory(prefix="applymate-tx-confirm-") as tmp:
            local = Path(tmp) / "LocalAppData"
            appdata = Path(tmp) / "AppData"
            self._old_tree(local, appdata)
            _, staging = self._prepare(local, appdata)
            self._new_tree(Path(staging), "new")
            self.assertEqual(self._run("Commit", local, appdata, "-StagingDir", staging).returncode, 0)
            confirm = self._run("Confirm", local, appdata)
            self.assertEqual(confirm.returncode, 0, confirm.stdout + confirm.stderr)
            journal, _ = self._journal(appdata)
            self.assertTrue(journal["confirmed"])
            self.assertTrue(self._rollback_path(local).is_dir())

    # 19. NSIS / packaging source contracts
    def test_transaction_is_wired_into_installer_and_payload(self):
        nsi = (SRC / "ApplyMate-Installer.nsi").read_text(encoding="utf-8")
        self.assertIn("Function .onInit", nsi)
        self.assertIn("Function .onInstFailed", nsi)
        self.assertIn("Function .onInstSuccess", nsi)
        self.assertIn("-Action Prepare", nsi)
        self.assertIn("-Action Commit", nsi)
        self.assertIn("-Action Rollback", nsi)
        self.assertIn("-Action Confirm", nsi)
        self.assertIn("upgrade-transaction.ps1", nsi)
        self.assertIn("StrCpy $INSTDIR $UpgradeStaging", nsi)
        build_payload_text = (SRC / "packaging" / "build_payload.py").read_text(encoding="utf-8")
        self.assertIn("upgrade-transaction.ps1", build_payload_text)
        allowlist_text = (SRC / "packaging" / "allowlist.py").read_text(encoding="utf-8")
        self.assertIn("installer/upgrade-transaction.ps1", allowlist_text)


if __name__ == "__main__":
    unittest.main()
