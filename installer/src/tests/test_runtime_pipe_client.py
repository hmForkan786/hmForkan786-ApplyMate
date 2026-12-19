"""Regression tests for the PowerShell Runtime Manager named-pipe client.

Uses only disposable fake pipe servers in temporary directories. No real
Runtime Manager, production pipe or process is contacted except the client's
own unavailable-pipe path.
"""
from __future__ import annotations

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
PACKAGING = SRC / "packaging"
CLIENT = PACKAGING / "runtime_pipe_client.ps1"
POWERSHELL = shutil.which("powershell") or r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"

FAKE_SERVER = r"""
param([Parameter(Mandatory=$true)][string]$PipeName, [Parameter(Mandatory=$true)][string]$Mode, [Parameter(Mandatory=$true)][string]$ReadyPath)
$ErrorActionPreference='Stop'
function Read-Frame($Stream){
  $header=New-Object byte[] 4; $off=0
  while($off -lt 4){ $n=$Stream.Read($header,$off,4-$off); if($n -le 0){ throw 'closed' }; $off+=$n }
  $len=[BitConverter]::ToUInt32($header,0)
  $buf=New-Object byte[] $len; $off=0
  while($off -lt $len){ $n=$Stream.Read($buf,$off,$len-$off); if($n -le 0){ throw 'closed' }; $off+=$n }
  return [System.Text.Encoding]::UTF8.GetString($buf)
}
function Send-Frame($Stream,[string]$Payload){
  $bytes=[System.Text.Encoding]::UTF8.GetBytes($Payload)
  $frame=New-Object byte[] (4+$bytes.Length)
  [BitConverter]::GetBytes([uint32]$bytes.Length).CopyTo($frame,0); $bytes.CopyTo($frame,4)
  $Stream.Write($frame,0,$frame.Length); $Stream.Flush()
}
$index=0
'ready' | Set-Content -LiteralPath $ReadyPath
while($true){
  $server=New-Object System.IO.Pipes.NamedPipeServerStream($PipeName,[System.IO.Pipes.PipeDirection]::InOut,1)
  $server.WaitForConnection()
  try {
    $request=Read-Frame $server
    if($Mode -eq 'incomplete'){
      $partial=[byte[]](10,0)
      $server.Write($partial,0,$partial.Length); $server.Flush()
    } elseif($index -eq 0){
      if($Mode -eq 'err'){ Send-Frame $server "APPLYRM2-RESP`nS:ERR`nC:AUTH_FAILED`nM:unauthorized`nD:`n" }
      else { Send-Frame $server "APPLYRM2-RESP`nS:OK`nC:OK`nM:helper session`nD:{""session_hex"":""00112233445566778899aabbccddeeff""}`n" }
    } else {
      Send-Frame $server "APPLYRM2-RESP`nS:OK`nC:STOP_OK`nM:stop lifecycle result`nD:{}`n"
    }
  } catch { } finally { $server.Dispose(); $index++ }
}
"""


class RuntimePipeClientTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="applymate-pipe-client-")
        self.root = Path(self.temp.name)
        self.state = self.root / "state"
        self.state.mkdir()
        self.install_id = "0123456789abcdef"
        (self.state / "install.id").write_text(f"install_id={self.install_id}\n", encoding="ascii")
        (self.state / "control.token").write_text(
            "v=1\ntoken_hex=" + "a" * 64 + "\nissued_unix_ms=1\nexpires_unix_ms=9999999999999\n",
            encoding="ascii",
        )
        self.server_proc = None

    def tearDown(self):
        if self.server_proc is not None and self.server_proc.poll() is None:
            self.server_proc.terminate()
            try:
                self.server_proc.wait(timeout=10)
            except Exception:
                self.server_proc.kill()
        err_file = getattr(self, "_err_file", None)
        if err_file is not None:
            err_file.close()
        self.temp.cleanup()

    def _client(self, *extra):
        return subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
             "-File", str(CLIENT), "-StateDir", str(self.state), *extra],
            capture_output=True, text=True, timeout=60, check=False,
        )

    def _start_fake(self, mode: str):
        script = self.root / f"fake-{mode}.ps1"
        ready = self.root / f"ready-{mode}.txt"
        script.write_text(FAKE_SERVER, encoding="ascii")
        pipe_name = f"ApplyMate.RuntimeManager.{self.install_id}"
        err_path = self.root / f"fake-{mode}.err"
        err_file = open(err_path, "w")
        self._err_file = err_file
        self.server_proc = subprocess.Popen(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
             "-File", str(script), "-PipeName", pipe_name, "-Mode", mode, "-ReadyPath", str(ready)],
            stdout=subprocess.DEVNULL, stderr=err_file,
        )
        for _ in range(50):
            if ready.exists():
                return
            time.sleep(0.1)
        self.fail(f"fake server ({mode}) did not become ready")

    def test_source_has_no_unsupported_timeout_assignment(self):
        text = CLIENT.read_text(encoding="utf-8")
        self.assertNotIn("ReadTimeout", text)
        self.assertNotIn("WriteTimeout", text)
        self.assertIn("NamedPipeClientStream", text)
        self.assertIn("ConnectTimeoutSeconds", text)

    def test_valid_framed_exchange(self):
        self._start_fake("valid")
        result = self._client("-Command", "stop", "-ConnectTimeoutSeconds", "5")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        payload = json.loads(result.stdout)
        self.assertTrue(payload["ok"])
        self.assertEqual(payload["code"], "STOP_OK")
        self.assertNotIn("a" * 64, result.stdout)

    def test_server_error_propagates_code_and_exit(self):
        self._start_fake("err")
        result = self._client("-Command", "status", "-ConnectTimeoutSeconds", "5")
        self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
        self.assertEqual(json.loads(result.stdout)["code"], "AUTH_FAILED")

    def test_incomplete_response_fails_closed(self):
        self._start_fake("incomplete")
        result = self._client("-Command", "status", "-ConnectTimeoutSeconds", "5")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertFalse(json.loads(result.stdout)["ok"])

    def test_unavailable_pipe_times_out(self):
        started = time.monotonic()
        result = self._client("-Command", "status", "-ConnectTimeoutSeconds", "2")
        elapsed = time.monotonic() - started
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertLess(elapsed, 30)

    def test_invalid_state_fails_without_connecting(self):
        missing = self.root / "missing-state"
        result = subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
             "-File", str(CLIENT), "-StateDir", str(missing), "-Command", "status"],
            capture_output=True, text=True, timeout=60, check=False,
        )
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertEqual(json.loads(result.stdout)["code"], "STATE_UNREADABLE")


if __name__ == "__main__":
    unittest.main()
