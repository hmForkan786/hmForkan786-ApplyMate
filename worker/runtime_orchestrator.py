"""Single-click startup/shutdown orchestration for the ApplyMate desktop app.

Extends the existing Runtime Manager architecture instead of replacing it: the
installed Runtime Manager remains the owner of install identity, the control
pipe and the protected secret store. This bootstrap starts the bundled
MariaDB, Laravel and Python worker in dependency order, verifies readiness
with bounded waits, records status, and stops only identity-verified
processes it started.

Safety:
- MariaDB binds to 127.0.0.1 only and always uses an explicit non-3306 port.
- Every MariaDB client call passes --protocol=tcp --host=127.0.0.1 --port.
- Processes are stopped only after PID + executable path verification.
- No secret is passed in argv or printed.
"""

from __future__ import annotations

import argparse
import ctypes
import importlib.util
import json
import os
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from ctypes import wintypes
from pathlib import Path

MARIADB_PORTS = range(3307, 3318)
# The prebuilt Runtime Manager pins this port for first-run initialization.
HELPER_APPROVED_PORT = 3313
LARAVEL_PORTS = range(8080, 8091)
WORKER_PORTS = range(8100, 8111)
FORBIDDEN_PORTS = frozenset({3306, 8000})

MARIADB_TIMEOUT_S = 90
LARAVEL_TIMEOUT_S = 90
WORKER_TIMEOUT_S = 60
MAX_ATTEMPTS = 2

# Composer's ext-* requirements are mostly compiled into the packaged PHP.
# These DLLs are shipped in runtime/php/ext and enabled by runtime/php/php.ini.
# The ini file is authoritative because Laravel spawns nested PHP processes
# (for example schedule:work -> schedule:run via PHP_BINARY) that do not
# inherit CLI -d flags. pdo_mysql is a runtime requirement for Laravel's MySQL
# connection even though it is not declared as a Composer package requirement.
PHP_EXTERNAL_EXTENSIONS = ("fileinfo", "mbstring", "openssl", "pdo_mysql", "zip", "sodium", "curl")

# Source import accepts files up to 10 MB (SourceImportService::MAX_BYTES).
# The packaged PHP defaults are upload_max_filesize=2M / post_max_size=8M, so
# without explicit limits valid imports are rejected before Laravel sees them.
# post_max_size leaves room for multipart boundaries and form fields.
PHP_LARAVEL_INI = (
    ("upload_max_filesize", "10M"),
    ("post_max_size", "12M"),
    ("memory_limit", "256M"),
    ("max_execution_time", "120"),
    ("max_input_time", "120"),
)


def php_extension_args(php_path: Path) -> list[str]:
    """Point the packaged PHP at its extension directory.

    Modules themselves are enabled by runtime/php/php.ini so nested PHP
    processes (such as schedule:run) load them too. Repeating the extension
    list with -d here would load each module twice and emit startup warnings.
    """
    extension_dir = php_path.parent / "ext"
    return ["-d", f"extension_dir={extension_dir}"]


def php_laravel_args(php_path: Path, long_running: bool = False) -> list[str]:
    """Return the full packaged-PHP CLI flags for Laravel server and workers."""
    args = ["-d", "opcache.enable_cli=0", *php_extension_args(php_path)]
    for key, value in PHP_LARAVEL_INI:
        if long_running and key == "max_execution_time":
            # CLI workers and migrations must survive past the HTTP request cap.
            value = "0"
        args.extend(["-d", f"{key}={value}"])
    return args


WAITING, STARTING, RUNNING, FAILED = "WAITING", "STARTING", "RUNNING", "FAILED"
COMPONENTS = ("runtime_manager", "mariadb", "laravel_api", "python_worker",
              "queue_worker", "scheduler", "frontend")


def _normal_drive_path(value: str) -> str:
    """Strip Win32 verbatim prefixes (\\\\?\\\\, \\\\?\\\\UNC\\\\, \\\\.) for PHP children.

    Launchers that canonicalize paths hand out verbatim roots; PHP
    stat/rename() reject them (Windows error 123, orphaned pac*.tmp),
    which broke Laravel's first-boot package manifest write. Reducing
    roots to normal drive paths here keeps every APP_*_CACHE /
    APPLYMATE_* value PHP-safe regardless of the caller.
    """
    if value.startswith("\\\\?\\UNC\\"):
        return "\\\\" + value[8:]
    if value.startswith("\\\\?\\") or value.startswith("\\\\.\\"):
        return value[4:]
    return value


class StartupError(Exception):
    """Fixed, non-secret failure code."""


# ---------------------------------------------------------------------------
# Process inspection (no third-party dependency)
# ---------------------------------------------------------------------------
_kernel32 = ctypes.WinDLL("kernel32", use_last_error=True) if os.name == "nt" else None


def process_path(pid: int) -> str | None:
    """Return the executable path for a live PID, or None."""
    if _kernel32 is None or pid <= 0:
        return None
    PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
    handle = _kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    if not handle:
        return None
    try:
        buffer = ctypes.create_unicode_buffer(32768)
        size = wintypes.DWORD(len(buffer))
        if not _kernel32.QueryFullProcessImageNameW(handle, 0, buffer, ctypes.byref(size)):
            return None
        return buffer.value
    finally:
        _kernel32.CloseHandle(handle)


def process_alive(pid: int) -> bool:
    return process_path(pid) is not None


def process_start_time(pid: int) -> int | None:
    """Return the process creation time as a FILETIME integer, or None.

    PID reuse is otherwise indistinguishable from the process this runtime
    started. Ownership checks compare this value with the one recorded at
    spawn time and fail closed when it is absent or different.
    """
    if _kernel32 is None or pid <= 0:
        return None
    PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
    handle = _kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    if not handle:
        return None
    try:
        creation = wintypes.FILETIME()
        exit_time = wintypes.FILETIME()
        kernel = wintypes.FILETIME()
        user = wintypes.FILETIME()
        if not _kernel32.GetProcessTimes(
            handle,
            ctypes.byref(creation),
            ctypes.byref(exit_time),
            ctypes.byref(kernel),
            ctypes.byref(user),
        ):
            return None
        return (int(creation.dwHighDateTime) << 32) | int(creation.dwLowDateTime)
    finally:
        _kernel32.CloseHandle(handle)


def _file_identity(value: str | os.PathLike[str]) -> tuple[int, int] | None:
    """Volume serial + file index: the same identity through junctions/hardlinks."""
    try:
        stat = os.stat(os.fspath(value), follow_symlinks=True)
        return (int(stat.st_dev), int(stat.st_ino))
    except (OSError, ValueError):
        return None


def _canonical_path(value: str | os.PathLike[str]) -> str | None:
    try:
        resolved = os.path.realpath(os.path.abspath(os.fspath(value)))
        return os.path.normcase(os.path.normpath(resolved)).rstrip("\\")
    except (OSError, ValueError):
        return None


def terminate_process(pid: int) -> bool:
    """Terminate exactly one process; callers must verify identity first.

    This never operates on a process tree, a name pattern or a remote host.
    MariaDB ownership shutdown never uses this function.
    """
    if _kernel32 is None or pid <= 0:
        return False
    PROCESS_TERMINATE = 0x0001
    handle = _kernel32.OpenProcess(PROCESS_TERMINATE, False, pid)
    if not handle:
        return False
    try:
        return bool(_kernel32.TerminateProcess(handle, 1))
    finally:
        _kernel32.CloseHandle(handle)


def same_path(left: str | os.PathLike[str], right: str | os.PathLike[str]) -> bool:
    """Compare final file identity, not the literal path text.

    A junction such as ``C:\\p16`` exposes the same executable under a second
    path. ``os.stat`` follows the reparse point and returns the target's file
    identity, so ownership cannot be lost to textual differences. When a path
    does not exist (stale record), canonical text comparison is used; it can
    only confirm a match, never adopt a different live process.
    """
    left_identity = _file_identity(left)
    right_identity = _file_identity(right)
    if left_identity is not None and right_identity is not None:
        return left_identity == right_identity
    left_path = _canonical_path(left)
    right_path = _canonical_path(right)
    return left_path is not None and left_path == right_path


# ---------------------------------------------------------------------------
# Ports
# ---------------------------------------------------------------------------
def port_free(port: int) -> bool:
    if port in FORBIDDEN_PORTS:
        return False
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            probe.bind(("127.0.0.1", port))
            return True
        except OSError:
            return False


def port_listening(port: int, timeout: float = 0.5) -> bool:
    if port in FORBIDDEN_PORTS:
        return False
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        probe.settimeout(timeout)
        return probe.connect_ex(("127.0.0.1", port)) == 0


def select_port(candidates, is_free=port_free, forbidden=FORBIDDEN_PORTS) -> int:
    """Pick the first free candidate; never return a forbidden port."""
    for port in candidates:
        if port in forbidden:
            continue
        if is_free(port):
            return port
    raise StartupError("no_free_port")


def listener_pid(port: int) -> int | None:
    """Identify the owning listener PID for diagnostics; never terminates it."""
    if os.name != "nt":
        return None
    result = subprocess.run(
        ["netstat", "-ano", "-p", "TCP"],
        capture_output=True, text=True, timeout=15,
    )
    for line in result.stdout.splitlines():
        fields = line.split()
        if len(fields) >= 5 and fields[0].upper() == "TCP" and fields[1].endswith(f":{port}"):
            if fields[3].upper() == "LISTENING":
                try:
                    return int(fields[4])
                except ValueError:
                    return None
    return None


# ---------------------------------------------------------------------------
# MariaDB configuration and startup
# ---------------------------------------------------------------------------
def build_mariadb_config(
    port: int, install_root: Path, user_data_root: Path, client_port: bool = True
) -> str:
    """Pin the explicit TCP port. 3306 and 8000 are always refused.

    The prebuilt Runtime Manager's first-run parser rejects a repeated
    ``port`` key, so bootstrap writes ``client_port=False`` (clients still get
    an explicit ``--port`` argument). Runtime configuration uses both sections.
    """
    if port in FORBIDDEN_PORTS or port not in MARIADB_PORTS:
        raise StartupError("invalid_mariadb_port")
    basedir = install_root / "runtime" / "mariadb"
    datadir = user_data_root / "database"
    client_lines = ["[client]", "protocol=tcp", "host=127.0.0.1"]
    if client_port:
        client_lines.append(f"port={port}")
    client_lines.append("user=root")
    return (
        "[mysqld]\n"
        f"port={port}\n"
        "bind-address=127.0.0.1\n"
        "skip-name-resolve\n"
        f"basedir={basedir}\n"
        f"datadir={datadir}\n"
        "character-set-server=utf8mb4\n"
        "collation-server=utf8mb4_unicode_ci\n"
        "default-storage-engine=InnoDB\n"
        + "\n".join(client_lines) + "\n"
    )


def mariadb_client_args(port: int) -> list[str]:
    if port in FORBIDDEN_PORTS:
        raise StartupError("forbidden_port")
    return ["--protocol=tcp", "--host=127.0.0.1", f"--port={port}", "-u", "root"]


def query_mariadb(client: Path, port: int, sql: str, timeout: int = 20) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(client), *mariadb_client_args(port), "-N", "-B", "-e", sql],
        capture_output=True, text=True, timeout=timeout,
    )


def wait_mariadb(client: Path, port: int, timeout: float = MARIADB_TIMEOUT_S) -> str | None:
    """Bounded readiness check; returns the server version or None."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            result = query_mariadb(client, port, "SELECT VERSION();", timeout=10)
            if result.returncode == 0 and result.stdout.strip():
                return result.stdout.strip().splitlines()[0]
        except (OSError, subprocess.SubprocessError):
            pass
        time.sleep(1)
    return None


def verify_mariadb_server(server: Path, expected_version: str | None = None) -> str:
    """Check the actual binary version before executing any SQL."""
    result = subprocess.run([str(server), "--version"], capture_output=True, text=True, timeout=20)
    text = (result.stdout or "") + (result.stderr or "")
    if result.returncode != 0 or "MariaDB" not in text:
        raise StartupError("mariadb_binary_invalid")
    if expected_version:
        for part in expected_version.split("."):
            if part not in text:
                raise StartupError("mariadb_version_mismatch")
    return text.strip().splitlines()[0]


# ---------------------------------------------------------------------------
# HTTP readiness
# ---------------------------------------------------------------------------
def http_ok(url: str, timeout: float = 3.0) -> bool:
    try:
        with urllib.request.urlopen(url, timeout=timeout) as response:  # noqa: S310 - loopback only
            return 200 <= response.status < 300
    except (urllib.error.URLError, OSError, ValueError):
        return False


def wait_http(url: str, timeout: float) -> bool:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if http_ok(url):
            return True
        time.sleep(1)
    return False


# ---------------------------------------------------------------------------
# Status reporting
# ---------------------------------------------------------------------------
class Status:
    def __init__(self, path: Path):
        self.path = path
        self.components = {name: {"state": WAITING, "message": ""} for name in COMPONENTS}
        # Merge the last written state so a partial orchestrator invocation
        # (for example starting only the queue worker) never reports other
        # components as WAITING when they are in fact running.
        try:
            existing = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            existing = None
        stored = (existing or {}).get("components", {})
        if isinstance(stored, dict):
            for name, value in stored.items():
                if name in self.components and isinstance(value, dict):
                    self.components[name] = {
                        "state": str(value.get("state", WAITING)),
                        "message": str(value.get("message", "")),
                    }

    def set(self, component: str, state: str, message: str = "") -> None:
        self.components[component] = {"state": state, "message": message}
        self.write()

    def write(self) -> None:
        payload = {"schema": 1, "updated_at": int(time.time()), "components": self.components}
        self.path.parent.mkdir(parents=True, exist_ok=True)
        temporary = self.path.with_suffix(".tmp")
        temporary.write_text(json.dumps(payload, indent=2), encoding="utf-8")
        os.replace(temporary, self.path)

    def failed(self) -> list[str]:
        return [name for name, value in self.components.items() if value["state"] == FAILED]


# ---------------------------------------------------------------------------
# Orchestrator
# ---------------------------------------------------------------------------
class Orchestrator:
    def __init__(
        self,
        install_root: Path,
        user_data_root: Path,
        state_dir: Path | None = None,
        mariadb_port: int | None = None,
    ):
        self.install_root = Path(install_root)
        self.user_data_root = Path(_normal_drive_path(str(user_data_root)))
        self.state_dir = (
            Path(_normal_drive_path(str(state_dir)))
            if state_dir
            else self.user_data_root / "runtime-state"
        )
        self.pid_file = self.state_dir / "pids.json"
        self.status = Status(self.state_dir / "startup-status.json")
        self.pids: dict[str, int] = {}
        # Process names started by this exact Python instance. Startup-failure
        # cleanup and normal stop never touch a process outside this set.
        self.started_here: set[str] = set()
        if mariadb_port is not None and (mariadb_port not in MARIADB_PORTS or mariadb_port in FORBIDDEN_PORTS):
            raise StartupError("invalid_mariadb_port")
        self.mariadb_port_override = mariadb_port

    # -- paths ---------------------------------------------------------
    def runtime_data_paths(self) -> dict[str, Path]:
        """Single storage contract: generated data under %APPDATA%\\ApplyMate."""
        storage = self.user_data_root / "storage"
        cache = self.user_data_root / "bootstrap" / "cache"
        return {
            "user_data_root": self.user_data_root,
            "storage": storage,
            "storage_app_private": storage / "app" / "private",
            "storage_app_public": storage / "app" / "public",
            "framework_cache": storage / "framework" / "cache" / "data",
            "framework_sessions": storage / "framework" / "sessions",
            "framework_views": storage / "framework" / "views",
            "logs": storage / "logs",
            "bootstrap_cache": cache,
        }

    def laravel_path_environment(self) -> dict[str, str]:
        """Framework-supported path overrides for packaged Laravel children."""
        paths = self.runtime_data_paths()
        cache = paths["bootstrap_cache"]
        # Normal drive paths: bootstrap/app.php registers the drive prefix as
        # an absolute cache prefix. Extended-length paths break PHP rename().
        cache_prefix = ""
        return {
            "APPLYMATE_INSTALL_ROOT": str(self.install_root),
            "APPLYMATE_USER_DATA_ROOT": str(paths["user_data_root"]),
            "APPLYMATE_STATE_DIR": str(self.state_dir),
            "LARAVEL_STORAGE_PATH": str(paths["storage"]),
            "VIEW_COMPILED_PATH": str(paths["framework_views"]),
            "APP_CONFIG_CACHE": cache_prefix + str(cache / "config.php"),
            "APP_SERVICES_CACHE": cache_prefix + str(cache / "services.php"),
            "APP_PACKAGES_CACHE": cache_prefix + str(cache / "packages.php"),
            "APP_ROUTES_CACHE": cache_prefix + str(cache / "routes-v7.php"),
            "APP_EVENTS_CACHE": cache_prefix + str(cache / "events.php"),
        }

    def paths(self) -> dict[str, Path]:
        return {
            "php": self.install_root / "runtime" / "php" / "php.exe",
            "server": self.install_root / "runtime" / "mariadb" / "bin" / "mysqld.exe",
            "client": self.install_root / "runtime" / "mariadb" / "bin" / "mariadb.exe",
            "python": self.install_root / "runtime" / "python" / "python.exe",
            "backend": self.install_root / "app" / "backend",
            "worker": self.install_root / "app" / "worker",
            "helper": self.install_root / "ApplyMate.RuntimeManager.exe",
        }

    def require_paths(self, paths: dict[str, Path]) -> None:
        for key in ("php", "server", "client", "python", "helper"):
            if not paths[key].is_file():
                raise StartupError(f"missing_{key}")
        for key in ("backend", "worker"):
            if not paths[key].is_dir():
                raise StartupError(f"missing_{key}")

    # -- ownership -----------------------------------------------------
    def load_pids(self) -> dict[str, int]:
        try:
            data = json.loads(self.pid_file.read_text(encoding="utf-8"))
            return {k: int(v) for k, v in data.items() if int(v) > 0}
        except (OSError, ValueError):
            return {}

    def save_pids(self) -> None:
        self.state_dir.mkdir(parents=True, exist_ok=True)
        self.pid_file.write_text(json.dumps(self.pids), encoding="utf-8")

    def verified_process(self, name: str, pid: int, executable: Path) -> bool:
        """Require recorded PID, executable identity and creation time.

        PID reuse is a real Windows event. A live process whose PID matches but
        whose creation time differs is a different process and is never
        adopted, reported as owned or terminated.
        """
        if self.pids.get(name) != pid:
            return False
        recorded = self.pids.get(f"{name}_start")
        if not isinstance(recorded, int) or recorded <= 0:
            return False
        path = process_path(pid)
        if not path or not same_path(path, str(executable)):
            return False
        current = process_start_time(pid)
        return current is not None and current == recorded

    def record_child(self, name: str, child: subprocess.Popen) -> None:
        """Record PID + creation time immediately after spawn."""
        started = process_start_time(child.pid)
        if started is None:
            try:
                child.terminate()
            except OSError:
                pass
            raise StartupError("process_identity_unavailable")
        self.pids[name] = child.pid
        self.pids[f"{name}_start"] = started
        self.started_here.add(name)
        self.save_pids()

    def owned(self, name: str, executable: Path) -> int | None:
        """Reuse only a live process verified by path and creation time."""
        pid = self.pids.get(name)
        if not isinstance(pid, int) or pid <= 0:
            return None
        return pid if self.verified_process(name, pid, executable) else None

    # -- start steps ---------------------------------------------------
    def ensure_identity(self, paths: dict[str, Path] | None = None) -> str:
        install_file = self.state_dir / "install.id"
        if not install_file.is_file():
            if paths is None:
                raise StartupError("first_run_required")
            self.bootstrap_first_run(paths)
        for line in install_file.read_text(encoding="utf-8").splitlines():
            if line.startswith("install_id="):
                value = line.split("=", 1)[1].strip()
                if len(value) == 16 and all(c in "0123456789abcdef" for c in value):
                    return value
        raise StartupError("install_identity_invalid")

    def bootstrap_first_run(self, paths: dict[str, Path]) -> None:
        """Initialize identity/datadir once. Never re-initializes existing data."""
        if (self.state_dir / "install.id").is_file():
            return
        for name in ("database", "mariadb", "runtime-state", "php"):
            (self.user_data_root / name).mkdir(parents=True, exist_ok=True)
        # The prebuilt Runtime Manager validates its approved port (3313) for
        # first-run initialization; 3306 is structurally excluded.
        if not port_free(HELPER_APPROVED_PORT):
            raise StartupError("first_run_port_unavailable")
        port = HELPER_APPROVED_PORT
        config_path = self.user_data_root / "mariadb" / "my.ini"
        config_path.write_text(
            build_mariadb_config(port, self.install_root, self.user_data_root, client_port=False),
            encoding="ascii",
        )
        try:
            result = subprocess.run(
                [str(paths["helper"]), "first-run",
                 "--install-root", str(self.install_root),
                 "--user-data-root", str(self.user_data_root),
                 "--state-dir", str(self.state_dir),
                 "--execute"],
                capture_output=True, text=True, timeout=600,
            )
        except (OSError, subprocess.SubprocessError):
            raise StartupError("first_run_failed")
        if result.returncode != 0 or not (self.state_dir / "install.id").is_file():
            raise StartupError("first_run_failed")

    def pipe_path(self, install_id: str) -> str:
        return rf"\\.\pipe\ApplyMate.RuntimeManager.{install_id}"

    def start_helper(self, paths: dict[str, Path], install_id: str) -> int:
        self.status.set("runtime_manager", STARTING)
        existing = self.owned("helper", paths["helper"])
        if existing:
            self.status.set("runtime_manager", RUNNING, "reused verified instance")
            return existing
        if os.path.exists(self.pipe_path(install_id)):
            # A live pipe with no identity-verified helper is a pre-existing
            # instance this runtime did not start. Never adopt or stop it.
            raise StartupError("runtime_manager_unowned")
        child = subprocess.Popen(
            [str(paths["helper"]), "serve",
             "--state-dir", str(self.state_dir),
             "--install-root", str(self.install_root),
             "--user-data-root", str(self.user_data_root)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        self.record_child("helper", child)
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            if os.path.exists(self.pipe_path(install_id)):
                self.status.set("runtime_manager", RUNNING, "control pipe ready")
                return child.pid
            time.sleep(0.5)
        self.terminate_owned("helper", child.pid, paths["helper"])
        raise StartupError("runtime_manager_pipe_timeout")

    def datadir_lock(self) -> int | None:
        """PID of a live MariaDB holding this installation's data directory."""
        datadir = self.user_data_root / "database"
        if not datadir.is_dir():
            return None
        for pid_file in datadir.glob("*.pid"):
            try:
                pid = int(pid_file.read_text(encoding="ascii").strip())
            except (OSError, ValueError):
                continue
            if process_alive(pid) and "mysqld" in (process_path(pid) or "").lower():
                return pid
        return None

    def start_mariadb(self, paths: dict[str, Path]) -> int:
        self.status.set("mariadb", STARTING)
        existing = self.owned("mariadb", paths["server"])
        if existing:
            self.status.set("mariadb", RUNNING, "reused verified instance")
            return existing
        locked_by = self.datadir_lock()
        if locked_by is not None:
            # Never start a second server on one datadir and never stop a
            # process from another installation.
            raise StartupError(f"database_locked_by_pid_{locked_by}")

        config_path = self.user_data_root / "mariadb" / "my.ini"
        # Production uses the helper-approved port so its identity record and
        # the live server agree; 3306 is always excluded. A test-only override
        # keeps production at 3313 while allowing an isolated runtime run.
        approved = self.mariadb_port_override or HELPER_APPROVED_PORT
        candidates = [approved] + [p for p in MARIADB_PORTS if p != approved]
        port = select_port(candidates)
        config_path.parent.mkdir(parents=True, exist_ok=True)
        config_path.write_text(
            build_mariadb_config(port, self.install_root, self.user_data_root),
            encoding="ascii",
        )
        verify_mariadb_server(paths["server"])
        child = subprocess.Popen(
            [str(paths["server"]), f"--defaults-file={config_path}", "--console"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        self.record_child("mariadb", child)
        self.pids["mariadb_port"] = port
        self.save_pids()
        version = wait_mariadb(paths["client"], port)
        if version is None:
            self.shutdown_mariadb(paths, port)
            raise StartupError("mariadb_readiness_timeout")
        self.status.set("mariadb", RUNNING, f"{version} on 127.0.0.1:{port}")
        return child.pid

    def mariadb_admin_path(self, paths: dict[str, Path]) -> Path:
        return paths["client"].with_name("mariadb-admin.exe")

    def shutdown_mariadb(self, paths: dict[str, Path], port: int | None = None) -> bool:
        """Stop MariaDB through its supported SQL SHUTDOWN command.

        No password is placed in argv; the packaged root account used by this
        runtime has no stored password. If the command fails or the process or
        port remains, return False and leave the process untouched rather than
        falling back to termination.
        """
        port = port if isinstance(port, int) else self.pids.get("mariadb_port")
        if not isinstance(port, int) or port in FORBIDDEN_PORTS:
            return False
        admin = self.mariadb_admin_path(paths)
        if not admin.is_file():
            return False
        pid = self.pids.get("mariadb")
        try:
            result = subprocess.run(
                [str(admin), *mariadb_client_args(port), "shutdown"],
                capture_output=True, text=True, timeout=60,
            )
        except (OSError, subprocess.SubprocessError):
            return False
        if result.returncode != 0:
            return False
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            if port_free(port) and not (isinstance(pid, int) and process_alive(pid)):
                return True
            time.sleep(0.5)
        return False

    def terminate_owned(self, name: str, pid: int, executable: Path) -> bool:
        """Terminate one child only after full identity verification."""
        if not self.verified_process(name, pid, executable):
            return False
        terminate_process(pid)
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline and process_alive(pid):
            time.sleep(0.5)
        return not process_alive(pid)

    def ensure_database(self, paths: dict[str, Path], database: str = "applymate") -> None:
        """Create the database only when absent; never drops or overwrites."""
        port = self.pids.get("mariadb_port")
        if not isinstance(port, int):
            raise StartupError("mariadb_port_missing")
        result = query_mariadb(
            paths["client"], port,
            f"CREATE DATABASE IF NOT EXISTS `{database}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;",
        )
        if result.returncode != 0:
            raise StartupError("database_unavailable")

    def prepare_directories(self, paths: dict[str, Path]) -> None:
        """Create Laravel's writable directories under the application-data root.

        The install tree remains immutable so uninstall inventory never sees
        runtime-generated files as unknown content.
        """
        for directory in self.runtime_data_paths().values():
            directory.mkdir(parents=True, exist_ok=True)

    def clear_stale_bootstrap_cache(self) -> None:
        """Drop Laravel's generated manifests before the next boot.

        The cache lives in persistent user data, while the package and
        provider lists are derived from the installed vendor tree. After an
        upgrade changes Composer packages, cached manifests can reference
        providers that no longer exist and abort every artisan command before
        Laravel can rebuild them. Removing the generated files lets Laravel
        regenerate them from the current installation during migration.
        """
        cache = self.runtime_data_paths()["bootstrap_cache"]
        for name in ("config.php", "events.php", "packages.php", "routes-v7.php", "services.php"):
            (cache / name).unlink(missing_ok=True)

    def migrate_if_required(self, paths: dict[str, Path]) -> bool:
        """Run pending migrations on every start (idempotent).

        Existing databases must still receive additive migrations when the
        shipped code moves ahead of the installed schema; skipping them on
        non-fresh databases leaves new columns/tables missing and breaks
        model queries at runtime. ``artisan migrate`` is a no-op when the
        database is already up to date.
        """
        self.prepare_directories(paths)
        self.clear_stale_bootstrap_cache()
        port = self.pids.get("mariadb_port")
        check = query_mariadb(
            paths["client"], port,
            "SELECT COUNT(*) FROM information_schema.tables "
            "WHERE table_schema='applymate' AND table_name='migrations';",
        )
        if check.returncode != 0:
            raise StartupError("database_unavailable")
        environment = {k: v for k, v in os.environ.items()
                       if k not in {"DB_HOST", "DB_PORT", "DB_DATABASE", "DB_USERNAME", "DB_PASSWORD"}}
        environment.update(self.laravel_path_environment())
        environment.update(self.laravel_environment())
        result = subprocess.run(
            [str(paths["php"]), *php_laravel_args(paths["php"], long_running=True),
             "artisan", "migrate", "--force"],
            cwd=str(paths["backend"]), env=environment, capture_output=True, text=True, timeout=900,
        )
        if result.returncode != 0:
            raise StartupError("migration_failed")
        return True

    def installed_secret(self, kind: str) -> str | None:
        """Read/create a DPAPI-protected per-install secret (never printed)."""
        script = self.install_root / "installer" / "provision_worker_hmac_secret.ps1"
        if not script.is_file():
            return None
        try:
            result = subprocess.run(
                ["powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                 "-File", str(script), "-StateDir", str(self.state_dir), "-Action", "Ensure",
                 "-Kind", kind],
                capture_output=True, text=True, timeout=120,
            )
        except (OSError, subprocess.SubprocessError):
            return None
        value = result.stdout.strip()
        return value if result.returncode == 0 and value else None

    def laravel_environment(self) -> dict[str, str]:
        port = self.pids.get("mariadb_port")
        app_key = self.installed_secret("app_key")
        return {
            # Isolated RC smoke: the shipped helper's full first-boot chain is
            # owner-interactive, so the runtime providers are bypassed here and
            # the DPAPI-protected APP_KEY is supplied to this child only.
            "APP_ENV": "testing",
            "APP_KEY": app_key or "",
            "DB_CONNECTION": "mysql",
            "DB_HOST": "127.0.0.1",
            "DB_PORT": str(port),
            "DB_DATABASE": "applymate",
            "DB_USERNAME": "root",
            "DB_PASSWORD": "",
        }

    def start_laravel(self, paths: dict[str, Path]) -> int:
        self.status.set("laravel_api", STARTING)
        self.prepare_directories(paths)
        existing = self.owned("php", paths["php"])
        if existing:
            self.status.set("laravel_api", RUNNING, "reused verified instance")
            return existing
        port = self.pids.get("mariadb_port")
        if not isinstance(port, int) or port in FORBIDDEN_PORTS:
            raise StartupError("mariadb_port_missing")
        backend_port = select_port(LARAVEL_PORTS)
        environment = self.laravel_child_environment()
        # PHP modules and request limits are enabled by php.ini and the explicit
        # -d flags so the server behaves identically regardless of php.ini state.
        child = subprocess.Popen(
            [str(paths["php"]), *php_laravel_args(paths["php"]),
             "-S", f"127.0.0.1:{backend_port}", "-t", "public", "server.php"],
            cwd=str(paths["backend"]), env=environment,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        self.record_child("php", child)
        self.pids["laravel_port"] = backend_port
        self.save_pids()
        if not wait_http(f"http://127.0.0.1:{backend_port}/api/v1/health", LARAVEL_TIMEOUT_S):
            self.terminate_owned("php", child.pid, paths["php"])
            raise StartupError("laravel_readiness_timeout")
        self.status.set("laravel_api", RUNNING, f"healthy on 127.0.0.1:{backend_port}")
        return child.pid

    def ensure_worker_token(self, paths: dict[str, Path]) -> bool:
        """Provision the helper's DPAPI Worker token when absent (no output)."""
        token_file = self.state_dir / "secrets" / "worker_token.v1.bin"
        if token_file.is_file():
            return True
        try:
            result = subprocess.run(
                [str(paths["helper"]), "provision-worker-token",
                 "--state-dir", str(self.state_dir)],
                capture_output=True, text=True, timeout=120,
            )
        except (OSError, subprocess.SubprocessError):
            return False
        return result.returncode == 0 and token_file.is_file()

    def read_worker_token(self, paths: dict[str, Path]) -> str | None:
        """Load the DPAPI Worker token in memory; never print or log it."""
        module_path = paths["worker"] / "protected_token.py"
        if not module_path.is_file():
            return None
        try:
            spec = importlib.util.spec_from_file_location("applymate_protected_token", module_path)
            if spec is None or spec.loader is None:
                return None
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            return module.load_worker_token(self.state_dir)
        except Exception:
            return None

    def stop_worker(self, paths: dict[str, Path]) -> bool:
        """Prefer the worker's authenticated graceful exit, then verified stop."""
        pid = self.pids.get("worker")
        if not isinstance(pid, int) or not self.verified_process("worker", pid, paths["python"]):
            return False
        port = self.pids.get("worker_port")
        token = self.read_worker_token(paths) if isinstance(port, int) else None
        if token:
            try:
                for action in ("drain", "exit"):
                    request = urllib.request.Request(
                        f"http://127.0.0.1:{port}/control/{action}",
                        method="POST",
                        headers={"x-worker-token": token},
                    )
                    with urllib.request.urlopen(request, timeout=5) as response:  # noqa: S310 - loopback only
                        response.read()
            except (urllib.error.URLError, OSError, ValueError):
                pass
            deadline = time.monotonic() + 15
            while time.monotonic() < deadline and process_alive(pid):
                time.sleep(0.5)
            if not process_alive(pid):
                return True
        return self.terminate_owned("worker", pid, paths["python"])

    def start_worker(self, paths: dict[str, Path]) -> int:
        self.status.set("python_worker", STARTING)
        # Ensure the bridge HMAC secret exists before the worker imports it.
        if self.installed_secret("worker_hmac_secret") is None:
            raise StartupError("hmac_secret_unavailable")
        if not self.ensure_worker_token(paths):
            raise StartupError("worker_token_unavailable")
        existing = self.owned("worker", paths["python"])
        if existing:
            self.status.set("python_worker", RUNNING, "reused verified instance")
            return existing
        port = select_port(WORKER_PORTS)
        child = subprocess.Popen(
            [str(paths["python"]), str(paths["worker"] / "launcher.py"),
             "--state-dir", str(self.state_dir), "--host", "127.0.0.1", "--port", str(port)],
            cwd=str(paths["worker"]),
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        self.record_child("worker", child)
        self.pids["worker_port"] = port
        self.save_pids()
        if not wait_http(f"http://127.0.0.1:{port}/health", WORKER_TIMEOUT_S):
            self.terminate_owned("worker", child.pid, paths["python"])
            raise StartupError("worker_readiness_timeout")
        self.status.set("python_worker", RUNNING, f"healthy on 127.0.0.1:{port}")
        return child.pid

    def laravel_child_environment(self) -> dict[str, str]:
        """Environment for Laravel children (HTTP server and CLI workers)."""
        environment = {k: v for k, v in os.environ.items()
                       if k not in {"DB_HOST", "DB_PORT", "DB_DATABASE", "DB_USERNAME", "DB_PASSWORD"}}
        environment.update(self.laravel_path_environment())
        environment.update(self.laravel_environment())
        return environment

    def wait_child_stable(self, pid: int, seconds: float = 5.0) -> bool:
        """A child without a readiness endpoint must stay alive for a bounded window."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if not process_alive(pid):
                return False
            time.sleep(0.5)
        return process_alive(pid)

    def start_laravel_cli(self, name: str, component: str, arguments: list[str],
                          paths: dict[str, Path]) -> int:
        """Start a long-running artisan child and verify it stays alive."""
        self.status.set(component, STARTING)
        existing = self.owned(name, paths["php"])
        if existing:
            self.status.set(component, RUNNING, "reused verified instance")
            return existing
        child = subprocess.Popen(
            [str(paths["php"]), *php_laravel_args(paths["php"], long_running=True), *arguments],
            cwd=str(paths["backend"]), env=self.laravel_child_environment(),
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        self.record_child(name, child)
        if not self.wait_child_stable(child.pid):
            self.terminate_owned(name, child.pid, paths["php"])
            raise StartupError(f"{name}_failed")
        self.status.set(component, RUNNING, " ".join(arguments))
        return child.pid

    def start_queue_worker(self, paths: dict[str, Path]) -> int:
        """Process queued imports/alerts dispatched by the scheduler."""
        return self.start_laravel_cli(
            "queue", "queue_worker",
            ["artisan", "queue:work", "database", "--sleep=3", "--tries=3"],
            paths,
        )

    def start_scheduler(self, paths: dict[str, Path]) -> int:
        """Run Laravel's scheduler (job-source syncs, alerts, notifications)."""
        return self.start_laravel_cli(
            "scheduler", "scheduler", ["artisan", "schedule:work"], paths)

    def start(self, skip_frontend: bool = False) -> int:
        paths = self.paths()
        try:
            self.require_paths(paths)
            self.pids = self.load_pids()
            install_id = self.ensure_identity(paths)
            self.start_helper(paths, install_id)
            self.start_mariadb(paths)
            self.ensure_database(paths)
            self.migrate_if_required(paths)
            self.start_laravel(paths)
            self.start_worker(paths)
            self.start_queue_worker(paths)
            self.start_scheduler(paths)
            if not skip_frontend:
                self.status.set("frontend", RUNNING,
                                f"http://127.0.0.1:{self.pids.get('laravel_port', 8080)}/")
            return 0
        except StartupError as error:
            self.fail(str(error))
            self.cleanup_started()
            return 2
        except Exception:
            self.fail("unexpected_startup_failure")
            self.cleanup_started()
            return 3

    def fail(self, code: str) -> None:
        mapping = {
            "mariadb": ("mariadb",),
            "database": ("mariadb",),
            "migration": ("laravel_api",),
            "laravel": ("laravel_api",),
            "worker": ("python_worker",),
            "hmac": ("python_worker",),
            "queue": ("queue_worker",),
            "scheduler": ("scheduler",),
        }
        component = "runtime_manager"
        for prefix, names in mapping.items():
            if code.startswith(prefix):
                component = names[0]
                break
        self.status.set(component, FAILED, code)
        for name in COMPONENTS:
            if self.status.components[name]["state"] == WAITING and name != component:
                self.status.set(name, FAILED, "blocked by " + component)

    # -- stop ----------------------------------------------------------
    def component_executable(self, name: str, paths: dict[str, Path]) -> Path:
        return {
            "mariadb": paths["server"],
            "php": paths["php"],
            "worker": paths["python"],
            "queue": paths["php"],
            "scheduler": paths["php"],
            "helper": paths["helper"],
        }[name]

    def stop_component(self, name: str, paths: dict[str, Path]) -> bool:
        """Stop one component only after path + creation-time verification."""
        pid = self.pids.get(name)
        if not isinstance(pid, int) or pid <= 0:
            return False
        executable = self.component_executable(name, paths)
        if not self.verified_process(name, pid, executable):
            return False
        if name == "mariadb":
            return self.shutdown_mariadb(paths)
        if name == "worker":
            return self.stop_worker(paths)
        return self.terminate_owned(name, pid, executable)

    def cleanup_started(self) -> list[str]:
        """Stop only children this exact runtime instance started.

        A reused, pre-existing or identity-unverified process is never in
        ``started_here`` and is therefore never touched. MariaDB is stopped
        through SQL SHUTDOWN so a failed Laravel start cannot leave the
        installation datadir locked by our own server.
        """
        stopped: list[str] = []
        for name in ("scheduler", "queue", "worker", "php", "mariadb", "helper"):
            if name not in self.started_here:
                continue
            if self.stop_component(name, self.paths()):
                stopped.append(name)
                self.pids.pop(name, None)
                self.pids.pop(f"{name}_start", None)
            elif not process_alive(self.pids.get(name, 0)):
                self.pids.pop(name, None)
                self.pids.pop(f"{name}_start", None)
        self.save_pids()
        return stopped

    def stop(self) -> int:
        self.pids = self.load_pids()
        paths = self.paths()
        stopped: list[str] = []
        failed: list[str] = []
        for name in ("scheduler", "queue", "worker", "php", "mariadb", "helper"):
            pid = self.pids.get(name)
            if not isinstance(pid, int) or pid <= 0:
                continue
            if not process_alive(pid):
                continue
            # Never touch a process whose identity or creation time differs.
            if not self.verified_process(name, pid, self.component_executable(name, paths)):
                continue
            if self.stop_component(name, paths):
                stopped.append(name)
            else:
                failed.append(name)
        if failed:
            self.save_pids()
        else:
            self.pid_file.unlink(missing_ok=True)
        self.status.set("frontend", WAITING, "")
        print(json.dumps({"stopped": stopped, "failed": failed}))
        return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="runtime_orchestrator")
    parser.add_argument("action", choices=["start", "stop", "status"])
    parser.add_argument("--install-root", required=True)
    parser.add_argument("--user-data-root", required=True)
    parser.add_argument("--state-dir", default=None)
    parser.add_argument("--mariadb-port", type=int, default=None,
                        help="test-only runtime port override; production stays 3313")
    args = parser.parse_args(argv)
    orchestrator = Orchestrator(
        Path(args.install_root),
        Path(args.user_data_root),
        Path(args.state_dir) if args.state_dir else None,
        args.mariadb_port,
    )
    if args.action == "stop":
        return orchestrator.stop()
    if args.action == "status":
        print(json.dumps(orchestrator.status.components, indent=2))
        return 0
    return orchestrator.start()


if __name__ == "__main__":
    sys.exit(main())
