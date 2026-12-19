# MBSTRING Fix Report — repo-only PHP launch fix

**Date:** 2026-12-13
**Repo:** `C:\xampp\htdocs\Laravel\ApplyMate`
**HEAD:** `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` (unchanged)
**Scope:** Repo-only change to `worker/runtime_orchestrator.py` and `worker/tests/test_runtime_orchestrator.py`.
**Installed `C:\p16` / backups / database / secrets:** not modified.
**Git:** no `add`, no `commit`, no `push`. No production installer.

## Verdict

**PASS.** The Laravel PHP server launch now enables `mbstring` explicitly with an absolute `extension_dir` derived from the runtime root. On a PHP runtime with **no `php.ini`**, `mb_split()` is available (`OK`, exit 0).

Worker canonical suite: **93 tests, OK, exit 0** (92 previous + 1 new test).

---

## Preconditions

| Check | Expected | Actual | Result |
|---|---|---|---|
| `git rev-parse HEAD` | `c4231ed` | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` | PASS |
| porcelain at task start | 256 | **256** | PASS |
| staged | 0 | **0** | PASS |

Porcelain is **258 after this task** because the two approved files became modified (`+2`); this is expected.

---

## Step 1 — Locate the current PHP server launch (PASS)

In `worker/runtime_orchestrator.py`, `Orchestrator.start_laravel()` (before the change):

```python
child = subprocess.Popen(
    [str(paths["php"]), "-d", "opcache.enable_cli=0",
     "-S", f"127.0.0.1:{backend_port}", "-t", "public", "server.php"],
    cwd=str(paths["backend"]), env=environment,
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
)
```

Effective command-line before:

```
<install>\runtime\php\php.exe -d opcache.enable_cli=0 -S 127.0.0.1:<port> -t public server.php
```

with `cwd=<install>\app\backend`.

No `-c`, no `-d extension=mbstring`, no `-d extension_dir=...` was present.

---

## Step 2 — Enable mbstring in the launch command (PASS)

`worker/runtime_orchestrator.py` lines 755–760 now:

```python
php_extension_dir = paths["php"].parent / "ext"
child = subprocess.Popen(
    [str(paths["php"]), "-d", "opcache.enable_cli=0",
     "-d", f"extension_dir={php_extension_dir}",
     "-d", "extension=mbstring",
     "-S", f"127.0.0.1:{backend_port}", "-t", "public", "server.php"],
```

- `extension_dir` is derived from `paths["php"]` (the runtime root), not hardcoded.
- Effective command-line after:

```
<install>\runtime\php\php.exe -d opcache.enable_cli=0 -d extension_dir=<install>\runtime\php\ext -d extension=mbstring -S 127.0.0.1:<port> -t public server.php
```

- Diff: **7 insertions, 0 deletions** (4 comment lines + path derivation + 2 directive pairs).

---

## Step 3 — PHP `mb_split()` verification (PASS)

The installed `C:\p16` tree was **not executed**. Verification used a repo-external packaged runtime copy whose `php.exe` SHA-256 is identical to the installed one:

| | |
|---|---|
| Test binary | `C:\Users\Admin\AppData\Local\Temp\opencode\ApplyMate-Prompt20-Final\program\runtime\php\php.exe` |
| Binary SHA-256 | `C650FDFD3D4CCE65B9A0985B799449AE4843A3F1B951510063B10BA7B5B8B69A` |
| Installed `runtime\php\php.exe` SHA-256 | `C650FDFD3D4CCE65B9A0985B799449AE4843A3F1B951510063B10BA7B5B8B69A` |
| Match | **YES** |
| PHP version | 8.4.28 (ZTS, x64) |

### No-ini simulation (matches installed runtime, which has no `php.ini`)

```powershell
php.exe -n -d "extension_dir=<runtime>\php\ext" -d extension=mbstring `
  -d opcache.enable_cli=0 -r "echo function_exists('mb_split') ? 'OK' : 'MISSING';"
```

Result: **`OK`**, exit **0**.

### Extension loaded

```powershell
php.exe -n -d "extension_dir=<runtime>\php\ext" -d extension=mbstring `
  -r "echo extension_loaded('mbstring') ? 'LOADED' : 'NOT_LOADED';"
```

Result: **`LOADED`**, exit **0**.

### Requested form without `-n`

```powershell
php.exe -d "extension_dir=<runtime>\php\ext" -d extension=mbstring `
  -r "echo function_exists('mb_split') ? 'OK' : 'MISSING';"
```

Result: **`OK`**, exit **0**. Warning `Module "mbstring" is already loaded` appears only because this copy ships its own `php.ini`; it is harmless and the installed runtime has no `php.ini`.

---

## Step 4 — Test added (PASS)

New class in `worker/tests/test_runtime_orchestrator.py`: `LaravelLaunchTests`.

Test: `test_launch_enables_mbstring_from_packaged_runtime`

It mocks `Popen` and `start_laravel` dependencies, then asserts:

- launch argv[0] is the packaged `runtime\php\php.exe`;
- `extension=mbstring` is present;
- `extension_dir=<runtime root>\ext` is present;
- `extension=mbstring` appears **before** `-S`;
- the built-in server bind is `127.0.0.1:8080`.

The test uses a temporary install root, so it proves the extension path is derived from the runtime root rather than hardcoded.

Single-test run:

```
test_launch_enables_mbstring_from_packaged_runtime ... ok
Ran 1 test in 0.060s
OK
PY_EXIT=0
```

---

## Step 5 — Worker test suite (PASS)

Command (from `worker/`, canonical suite):

```powershell
.venv\Scripts\python.exe -m unittest discover -s tests
```

| | |
|---|---|
| Python | 3.14.7 (repo-local `worker\.venv`) |
| Tests run | **93** |
| Result | **OK** |
| Exit code | **0** |

This is the 92-test worker suite plus the 1 new test.

### Note on bare `python -m unittest`

Running bare `python -m unittest` from `worker/` still fails at import of the **pre-existing legacy** `worker/test_control.py`. That file stubs `fastapi` but does not provide `Request`, while `main.py` imports `Request`:

```
ImportError: cannot import name 'Request' from 'fastapi' (unknown location)
```

`test_control.py` and `main.py` are unmodified by this task and are not in its diff, so this is pre-existing and unrelated. The canonical `tests/` discovery above is the 92→93 suite.

---

## Step 6 — Changed file hashes (PASS)

| File | Bytes | SHA-256 |
|---|---|---|
| `worker/runtime_orchestrator.py` | 42,835 | `233F4A717DFBD5BC24F45E36BB0C504963F2254CB6CA156E0D67B9091C4F754B` |
| `worker/tests/test_runtime_orchestrator.py` | 30,286 | `EA05201432C7E02EA430A6EF391A0DC98BBAD29A31FBBE600B1223703ED4CF4E` |

`git diff --numstat`:

```
7   0   worker/runtime_orchestrator.py
27  0   worker/tests/test_runtime_orchestrator.py
```

Only these two files were changed.

---

## Step 7 — Git state (PASS)

| | |
|---|---|
| HEAD | `c4231ed0bd40f91389fdb6b6fb4d1c2fdb552d81` |
| porcelain | **258** (was 256; `+2` task files) |
| staged | **0** |
| `git add` / `commit` / `push` | **none** |
| Working-tree entries | `M worker/runtime_orchestrator.py`, `M worker/tests/test_runtime_orchestrator.py` |

---

## Installed / backup state

- `C:\p16` and `C:\p16-backup-20261213-113306` / `C:\p16-prepatch-20261213-121907`: **no writes**.
- No ApplyMate service was started or stopped by this task.
- Only short-lived CLI checks were run: packaged `php.exe` from a temp copy and the repo-local `.venv` Python.
- Installed ApplyMate still runs the **old** orchestrator until a separately approved installed update and manifest entry update.

## Residual observation (outside this task's scope)

`migrate_if_required()` still launches:

```
<install>\runtime\php\php.exe -d opcache.enable_cli=0 artisan migrate --force
```

without the mbstring directives. The server launch is fixed, but a **fresh-database first boot** could still hit `mb_split()` during migrations. This invocation was not changed because the approved scope named only the PHP server launch. Enabling mbstring there would be a separate, small follow-up.

To deploy this fix to `C:\p16`, a separately approved step must copy the updated `runtime_orchestrator.py`, update its `payload-manifest.json` entry and aggregate, and restart via a supported stop/start. No such step was performed.
