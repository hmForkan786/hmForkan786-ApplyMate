"""Focused MariaDB 10.11.20 Windows ZIP runtime qualification tests.

These tests execute only when a candidate runtime directory is available via
APPLYMATE_MARIADB_RUNTIME_DIR or the canonical Prompt 11 extraction path.
The smoke test runs entirely in disposable temporary directories, binds to
127.0.0.1 on a dynamically selected high port, installs no Windows service and
never touches existing database instances.
"""
from __future__ import annotations

import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1]
PACKAGING = SRC / "packaging"
sys.path.insert(0, str(PACKAGING))

from artifact_evidence import mariadb_runtime_report  # noqa: E402

PROMPT11_ROOT = Path(r"C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt11-MariaDB")
EXPECTED_VERSION = "10.11.20"


def candidate_runtime() -> Path | None:
    env = os.environ.get("APPLYMATE_MARIADB_RUNTIME_DIR")
    if env and Path(env).is_dir():
        return Path(env)
    if PROMPT11_ROOT.is_dir():
        extracted = sorted(PROMPT11_ROOT.glob("download-*/extracted/mariadb-10.11.20-winx64"))
        if extracted:
            return extracted[0]
    return None


def free_port() -> int:
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    return port


def run(args, timeout=120):
    return subprocess.run(args, capture_output=True, text=True, timeout=timeout, check=False)


class MariaDbRuntimeReportTests(unittest.TestCase):
    def test_report_fails_closed_for_empty_directory(self):
        with tempfile.TemporaryDirectory(prefix="applymate-mariadb-empty-") as tmp:
            report = mariadb_runtime_report(Path(tmp))
            self.assertFalse(report["ok"])
            self.assertIn("missing required executables", report["blockers"])
            self.assertIn("server.dll missing or too small to be a complete server core", report["blockers"])

    def test_report_verifies_real_candidate(self):
        runtime = candidate_runtime()
        if runtime is None:
            self.skipTest("MariaDB Prompt 11 runtime directory not present")
        report = mariadb_runtime_report(runtime)
        self.assertTrue(report["ok"], report["blockers"])
        self.assertTrue(report["version_ok"])
        self.assertTrue(report["x64"])
        self.assertGreaterEqual(report["server_dll_size"], 10 * 1024 * 1024)
        self.assertIn(EXPECTED_VERSION, report["version_output"])


class MariaDbSmokeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.runtime = candidate_runtime()
        if cls.runtime is None:
            raise unittest.SkipTest("MariaDB Prompt 11 runtime directory not present")
        cls.bin = cls.runtime / "bin"
        cls.client = cls.bin / "mariadb.exe"
        cls.admin = cls.bin / "mariadb-admin.exe"
        cls.server = cls.bin / "mariadbd.exe"
        cls.installdb = cls.bin / "mariadb-install-db.exe"
        for tool in (cls.client, cls.admin, cls.server, cls.installdb):
            if not tool.is_file():
                raise unittest.SkipTest(f"missing {tool.name}")

    def _initialize(self, data: Path):
        result = run([str(self.installdb), f"--datadir={data}"])
        self.assertEqual(result.returncode, 0, result.stderr)

    def _start(self, data: Path, port: int):
        proc = subprocess.Popen(
            [str(self.server), "--no-defaults", f"--datadir={data}", f"--port={port}",
             "--bind-address=127.0.0.1", "--console"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        return proc

    def _wait_ready(self, port: int, query: str, attempts: int = 90):
        for _ in range(attempts):
            result = run([str(self.client), "--protocol=tcp", "--host=127.0.0.1",
                          f"--port={port}", "-u", "root", "-e", query])
            if result.returncode == 0:
                return result
            time.sleep(1)
        self.fail("server did not become ready")

    def _shutdown(self, port: int, proc):
        result = run([str(self.admin), "--protocol=tcp", "--host=127.0.0.1",
                      f"--port={port}", "-u", "root", "shutdown"])
        self.assertEqual(result.returncode, 0, result.stderr)
        proc.wait(timeout=60)
        self.assertEqual(proc.returncode, 0)

    def test_full_smoke_cycle(self):
        with tempfile.TemporaryDirectory(prefix="applymate-mariadb-p11-") as tmp:
            data = Path(tmp)
            self._initialize(data)
            port = free_port()
            proc = self._start(data, port)
            try:
                version = self._wait_ready(port, "SELECT VERSION();")
                self.assertIn("10.11.20-MariaDB", version.stdout)

                setup = run([str(self.client), "--protocol=tcp", "--host=127.0.0.1",
                             f"--port={port}", "-u", "root", "-e",
                             "CREATE DATABASE p11test; USE p11test; "
                             "CREATE TABLE t (id INT PRIMARY KEY, v VARCHAR(64)); "
                             "INSERT INTO t VALUES (1, 'applymate-p11');"])
                self.assertEqual(setup.returncode, 0, setup.stderr)

                read = run([str(self.client), "--protocol=tcp", "--host=127.0.0.1",
                            f"--port={port}", "-u", "root", "-e",
                            "SELECT v FROM p11test.t WHERE id=1;"])
                self.assertEqual(read.returncode, 0, read.stderr)
                self.assertIn("applymate-p11", read.stdout)

                self._shutdown(port, proc)

                proc = self._start(data, port)
                try:
                    persisted = self._wait_ready(port, "SELECT v FROM p11test.t WHERE id=1;")
                    self.assertIn("applymate-p11", persisted.stdout)
                finally:
                    self._shutdown(port, proc)
            finally:
                if proc.poll() is None:
                    run([str(self.admin), "--protocol=tcp", "--host=127.0.0.1",
                         f"--port={port}", "-u", "root", "shutdown"])
                    try:
                        proc.wait(timeout=60)
                    except Exception:
                        proc.kill()
                        proc.wait(timeout=30)

    def test_package_completeness(self):
        for name in ("mariadbd.exe", "mysqld.exe", "server.dll", "mariadb.exe",
                     "mariadb-install-db.exe", "mariadb-admin.exe", "mariadb-dump.exe"):
            self.assertTrue((self.bin / name).is_file(), name)
        self.assertTrue((self.runtime / "COPYING").is_file())
        self.assertTrue((self.runtime / "THIRDPARTY").is_file())


if __name__ == "__main__":
    unittest.main()
