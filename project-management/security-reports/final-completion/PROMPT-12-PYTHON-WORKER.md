# Prompt 12/20 — Python Runtime & Worker Qualification

**Date:** 2026-12-09
**Project:** `C:\xampp\htdocs\Laravel\ApplyMate`
**Scope:** Technically qualify the Python 3.12.10 Windows embeddable x64 runtime, the offline
wheelhouse, and the real ApplyMate Worker (FastAPI + Playwright) using only isolated staging
directories. No production payload, archive, wheelhouse, environment or database was modified.

---

## 1. Baseline and preservation

- Git: branch `main`, HEAD `a5c885ba48cc7327ff8987b27a57bbcd7029ddc7`; 315 porcelain entries,
  0 staged, 0 stashes.
- Python archive unchanged: `C:\ApplyMate-Integration-Test\packages\python-3.12.10-embeddable-amd64.zip`
  11,128,720 bytes, SHA-256 `156c7eea90d58cd7e91a23f28a0056616b13e9f4cf4901b7b99b837b7848c6da`.
- Wheelhouse unchanged (samples): fastapi wheel `17ea4276…`, playwright wheel `0ec10560…`.
- MariaDB Prompt 11 evidence unchanged (archive SHA-256 `aad30008…` matches).
- Pin: Python **3.12.10**, Windows **x64**; Worker pins FastAPI 0.115.0, Uvicorn 0.30.6,
  Playwright 1.47.0, httpx 0.27.2, Pydantic 2.9.2, python-dotenv 1.0.1.

## 2. Python distribution verification

- Official source: `https://www.python.org/ftp/python/3.12.10/python-3.12.10-embeddable-amd64.zip`;
  official digest source `https://www.python.org/ftp/python/3.12.10/windows-3.12.10.json` records
  SHA-256 `156c7eea90d58cd7e91a23f28a0056616b13e9f4cf4901b7b99b837b7848c6da` — **matches**.
- Extracted interpreter: `Python 3.12.10`, 64-bit (`struct.calcsize('P')*8 = 64`).
- Authenticode of extracted `python.exe`: **Valid** —
  `CN=Python Software Foundation, O=Python Software Foundation, L=Beaverton, S=Oregon, C=US`.
- Required embedded files present: `python.exe`, `python312.dll`, `python312.zip`, `LICENSE.txt`.
- Publisher authenticity limitation: the ZIP archive itself carries no detached signature here;
  no GPG/Sigstore verification tool was run. Official JSON digest + valid Authenticode executable
  = **LIMITED**, not full publisher verification.

## 3. Offline dependency qualification

- Wheelhouse: 19 wheels under `C:\ApplyMate-Integration-Test\packages\wheelhouse` including all
  direct pins and required cp312/win_amd64 transitive wheels (starlette, anyio, h11, click,
  pydantic_core, annotated_types, typing_extensions, greenlet 3.0.3 cp312, pyee, idna, httpcore,
  sniffio, certifi, python-dotenv).
- Offline staging (no downloads, no global config, no PATH/PYTHONPATH changes):
  `python -m pip install --isolated --no-index --find-links <wheelhouse> --target <isolated>
  --platform win_amd64 --python-version 3.12 --implementation cp --abi cp312 --only-binary=:all:
  -r worker/requirements.txt` → **exit 0**, 19 packages installed.
- Embeddable integration: `python312._pth` in the isolated extraction gained `Lib\site-packages`;
  staged packages were copied there (documented embeddable packaging method; pip is not bundled).
- Interpreter import check: `fastapi 0.115.0`, `uvicorn 0.30.6`, `pydantic 2.9.2` — **PASS**.

## 4. Real Worker startup test (isolated copy, real source)

- Isolated copy of `worker/main.py`, `launcher.py`, `protected_token.py`, `source_extract.py`,
  `runtime_orchestrator.py`, `requirements.txt` into the Prompt 12 run directory.
- Test state dir provisioned via existing Runtime Manager (`provision` + `provision-worker-token`);
  token read in-process, never printed.
- Worker modules import: `WORKER_NAME=applymate-browser`, FastAPI app initialized — **PASS**.
- `launcher.py --state-dir … --host 127.0.0.1 --port <dynamic>` started;
  `GET /health` → `{"status":"ok","worker":"applymate-browser","version":"1.1.0","uptime_seconds":N}`.
- Graceful shutdown: `POST /control/drain` → **200**, `POST /control/exit` → **200**;
  worker process exit code **0** (no hang, no kill).

## 5. Playwright and Chromium integration

- `PLAYWRIGHT_BROWSERS_PATH` pointed at isolated `browsers/chromium-1134/chrome-win` (junction to the
  existing read-only r1134 runtime; nothing copied or modified there).
- `sync_playwright()` → `p.chromium.launch(headless=True)` → **browser version 129.0.6668.29**
  (revision r1134, matching the Playwright 1.47.0 pin).
- Offline local page opened via `file://`, `inner_text('#t')` = `applymate-p12`; browser closed;
  no leftover Chromium processes from the test paths.

## 6. Qualification code

- `artifact_evidence.py` gained `python_runtime_report()` (version, 64-bit, embedded files,
  fail-closed) and `python_offline_dependency_report()` (pin→wheel mapping, no substitution).
- New `installer/src/tests/test_python_runtime.py` (6 tests): fail-closed empty-dir report,
  pin mapping, real runtime report, worker module imports, full FastAPI startup/health/
  drain/exit cycle, Chromium offline launch. Real tests skip cleanly when the Prompt 12
  environment is absent. Windows core env defaults are supplied only when a harness shell
  provides a minimal environment (the earlier `WinError 10106` was an environment deficiency,
  not a runtime defect).

## 7. Tests and preservation

- Installer suite: **153 tests, 1 skipped, exit 0 — PASS** (147 prior + 6 new).
- Worker suite (venv): **74 tests, exit 0 — PASS**.
- Unchanged: Python archive, wheelhouse wheels, MariaDB Prompt 11 archive/evidence, all
  previously recorded source hashes outside the approved scope.
- No production database touched, no Windows service installed, no unrelated file deleted/moved.
- Evidence preserved under `%TEMP%\opencode\ApplyMate-Prompt12-Python\run-2c27e07c`
  (runtime, staged site-packages, worker copy, browsers junction, test page, provisioned state).

## 8. Changed files

| File | Bytes | SHA-256 |
|---|---:|---|
| `installer/src/packaging/artifact_evidence.py` | 12,132 | `aedec65a91f55b691052f657dd44c6bcbeaefc86816939c35ba8d995cf000116` |
| `installer/src/tests/test_python_runtime.py` (new) | 10,416 | `00fe1d132da58591daca296d54e077a3e560b6deee5d75721edfa7b94809c504` |

## 9. Final verdict

1. Official Python source: **PASS**
2. Archive integrity: **PASS**
3. Publisher authenticity: **LIMITED** (official JSON digest matched; executable Authenticode
   Valid (PSF); no detached archive signature verified)
4. Python version and architecture: **PASS**
5. Embeddable interpreter startup: **PASS**
6. Offline dependencies: **PASS**
7. Worker imports: **PASS**
8. FastAPI startup and health check: **PASS**
9. Playwright integration: **PASS**
10. Chromium compatibility and launch: **PASS** (129.0.6668.29 / r1134)
11. Graceful worker shutdown: **PASS** (drain 200, exit 200, process exit code 0)
12. Qualification tests: **PASS** (153 installer + 74 worker)

**Overall: `PARTIAL — Functional, but authenticity or packaging evidence remains open.`**

Technical qualification is proven. Production inclusion remains blocked by D-05 acquisition
authorization, D-09 redistribution approval, D-11 signing, and the absence of verified detached
archive signatures. No production authorization is claimed.
