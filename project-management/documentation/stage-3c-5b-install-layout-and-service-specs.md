# Stage 3C-5B — Owner-Local Install Layout and Service Specifications

Status: **specification/validation only**. No process is launched, stopped, adopted or terminated; no port is bound; no runtime file is downloaded or installed. This stage adds `install_layout.rs` and `service_spec.rs` plus focused tests. Stage 3C-5B-R1 corrects the Worker launch contract and verifies Helper placement. Runtime startup remains **not implemented**.

R1 corrections: `worker/launcher.py` replaces the unsupported `-m uvicorn ... --state-dir` invocation; install-root derivation is now an explicit deterministic rule with tests for the intended and nested placements.

## Owner-local install layout

The Helper is a separate dedicated process. Per approved D-01, its intended placement is **directly in the application root**: `<install-root>\ApplyMate.RuntimeManager.exe` for the default `C:\Program Files\ApplyMate\`. The install root is therefore **exactly the parent of the Helper executable**, implemented by `install_root_from_executable(current_exe())`. The current working directory and `PATH` are never consulted.

Verification: deriving from `C:\Program Files\ApplyMate\ApplyMate.RuntimeManager.exe` yields `C:\Program Files\ApplyMate\` (tested with a synthetic path; no real install directory is read or written). A nested Helper such as `<root>\bin\...` derives `<root>\bin` and **fails payload validation** — there is no upward parent search and no PATH fallback. If a future installer chooses a nested Helper layout, a separately approved deterministic rule would be required.

The non-secret `--install-root <path>` (or `--install-root=<path>`) override is supported for installers/tests. It must be absolute, must not contain `..`, must not be UNC, and must not overlap the user-data root. The resolved root is canonicalized; junctions/reparse points are rejected.

User data is strictly separate: `%APPDATA%\ApplyMate\`. It is never treated as part of the immutable installation payload. The configured runtime-state directory is `%APPDATA%\ApplyMate\runtime-state\`.

## Required immutable payload structure

The layout validates that these directories and executable files exist before any specification is produced:

```
<install-root>\
├── runtime\
│   ├── mariadb\bin\mysqld.exe      (required executable)
│   ├── php\php.exe                 (required executable)
│   └── python\python.exe           (required executable)
└── app\
    ├── backend\                     (Laravel working directory; artisan)
    └── worker\                      (Worker working directory; main.py, launcher.py)
```

Required directories: `runtime`, `runtime\mariadb`, `runtime\mariadb\bin`, `runtime\php`, `runtime\python`, `app`, `app\backend`, `app\worker`.

## Service specifications

All ports come from the existing `PortAllocator` reservations (`ServiceRole::MariaDb`, `Laravel`, `PythonWorker`); a missing, foreign-role or out-of-range reservation fails closed. Arguments are structured `Vec<String>` arrays, never shell command strings. Environment additions are empty and secret-like keys/values are rejected. All services bind loopback only (`127.0.0.1`).

| Service | Executable | Working directory | Structured arguments | Port source |
|---|---|---|---|---|
| MariaDB | `<root>\runtime\mariadb\bin\mysqld.exe` | `<root>\runtime\mariadb` | `--defaults-file=<user-data>\mariadb\my.ini` | `ServiceRole::MariaDb` (3307–3317) |
| Laravel | `<root>\runtime\php\php.exe` | `<root>\app\backend` | `artisan`, `serve`, `--host=127.0.0.1`, `--port=<reserved>` | `ServiceRole::Laravel` (8080–8090) |
| Python Worker | `<root>\runtime\python\python.exe` | `<root>\app\worker` | `-m`, `launcher`, `--state-dir`, `%APPDATA%\ApplyMate\runtime-state`, `--host`, `127.0.0.1`, `--port`, `<reserved>` | `ServiceRole::PythonWorker` (8100–8110) |

Secrets are never passed through argv or environment:

- Worker receives only the non-secret `--state-dir`; it reads `install.id` and the DPAPI-protected token from that directory.
- MariaDB credentials remain in `ProtectedDbSecrets` and are supplied at probe time, not in the defaults file, arguments or environment.

## Corrected Worker launch contract (3C-5B-R1)

**Verified problem:** the Stage 3C-5B specification passed `--state-dir` to the Uvicorn CLI. The installed Uvicorn CLI does not define that option (its options were introspected from the installed package; passing `--state-dir` produces `Error: No such option '--state-dir'`). The old command would fail before the Worker started.

**Corrected command:**

```
python.exe -m launcher --state-dir <APPDATA>\ApplyMate\runtime-state --host 127.0.0.1 --port <reserved>
```

`worker/launcher.py` parses those non-secret arguments, resolves `--state-dir` with the Worker's own `protected_token.state_dir_from_argv()`, normalises `sys.argv` to that exact value, and starts the unchanged app with Uvicorn's supported programmatic API `uvicorn.run("main:app", host=..., port=...)`. Uvicorn's `run()` does not parse `sys.argv`, so `main.py` reads the same exact state directory. Host is restricted to loopback, port to 1–65535.

Preserved: DPAPI protected-token loading (`main.py` / `protected_token.py` unchanged), `/health/ready`, `X-WORKER-TOKEN` authentication, allocated port, and working directory. No token environment variable and no secret in argv or environment. Tests stub `uvicorn.run` (no server starts) and verify the real CLI option set, the real `uvicorn.run` signature, exact state-dir propagation, environment neutrality, and loopback enforcement.

## Application files vs user data

| Immutable application files (install root) | Mutable user data (`%APPDATA%\ApplyMate\`) |
|---|---|
| Helper, PHP, MariaDB and Python runtimes, Laravel source, Worker source | `.env`, `database\`, `storage\`, `backups\`, `runtime-state\`, `mariadb\my.ini` (non-secret config) |

## Runtime files still absent (startup still blocked)

None of the following exist in this repository; they must come from a later, separately approved packaging/installer stage:

- `runtime\mariadb\bin\mysqld.exe` and a MariaDB defaults file,
- `runtime\php\php.exe` plus PHP extensions/config,
- `runtime\python\python.exe` and the packaged Worker virtual environment,
- the packaged `app\backend` and `app\worker` payloads (including `launcher.py` and the Worker virtual environment),
- the installed Helper executable at `C:\Program Files\ApplyMate\ApplyMate.RuntimeManager.exe`,
- Playwright/Chromium payload and WebView2 prerequisite.

Because these files are absent, `InstallLayout::from_args()` with the default root does not validate on this development machine; only temporary fixtures containing representative placeholder files validate in tests. No attempt is made here to create them.

## Validation behavior

- Rejects relative, UNC, empty, non-existent or reparse-point install roots.
- Rejects `..` traversal in any root and any generated path that escapes its approved root.
- Rejects missing payload directories and missing executables.
- Rejects overlap between install root and user-data root.
- Derives the root only from the Helper executable's immediate parent; a nested Helper fails validation instead of searching ancestors.
- Validates every executable, working directory, loopback bind, port range, argument and environment entry before returning a `ServiceSpec`.

## Out of scope for this stage

Process launcher/supervisor, Job Objects, Start/Stop IPC, process adoption/termination, database creation/accounts, secret provisioning, runtime-state mutation, packaging and dependency additions.
