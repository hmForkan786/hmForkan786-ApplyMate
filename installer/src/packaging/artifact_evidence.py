"""Read-only evidence and independent qualification status per runtime artifact.

A hash match proves integrity only. Each artifact is classified separately for
version, architecture, publisher signature, license evidence and owner approval.
No value is fabricated and no component is marked production-qualified here.
"""
from __future__ import annotations

import hashlib
import json
import re
import zipfile
from pathlib import Path

DEFAULT_ROOT = Path(r"C:\ApplyMate-Integration-Test")
ARCHIVES = {
    "php": "packages/php-8.4.28-Win32-vs17-x64.zip",
    "mariadb": "packages/mariadb-10.11.20-winx64.zip",
    "python": "packages/python-3.12.10-embeddable-amd64.zip",
    "chromium": "browser-cache/chromium-win64-r1134.zip",
}
EXPECTED_HASHES = {
    "php": "59ccaa095d0f0c3fbb9f7e2bfd86713ebac032d5783cc22bc8934e2285629999",
    "mariadb": "aad30008fd9ce30c12366edc6414920d8596e69d7db94de50c63642a6e2982c3",
    "python": "156c7eea90d58cd7e91a23f28a0056616b13e9f4cf4901b7b99b837b7848c6da",
    "chromium": "df4985eadc040e030fcadf678519e1acd366c718be26d5ad313b21c5462bc519",
}
EXPECTED_VERSIONS = {
    "php": "8.4.28", "mariadb": "10.11.20", "python": "3.12.10", "chromium": "r1134",
}
NOTICE_FILES = {
    "php": "legal/runtime/php-LICENSE.txt",
    "mariadb": "legal/runtime/mariadb-COPYING",
    "python": "legal/runtime/python-LICENSE.txt",
    "chromium": "legal/runtime/chromium-CREDITS.html",
}


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _version_from_name(name: str, key: str) -> str | None:
    if key == "chromium":
        match = re.search(r"r(\d+)", name)
        return "r" + match.group(1) if match else None
    match = re.match(r"(?:php|mariadb|python)-(\d+\.\d+\.\d+)", name)
    return match.group(1) if match else None


def build_evidence(root: Path = DEFAULT_ROOT, repo: Path | None = None) -> dict:
    root = Path(root)
    repo = Path(repo) if repo else Path(__file__).resolve().parents[2]
    components = {}
    for key, relative in ARCHIVES.items():
        archive = root / relative
        exists = archive.is_file()
        observed = _sha256(archive) if exists else None
        detected_version = _version_from_name(archive.name, key) if exists else None
        notice = repo / NOTICE_FILES[key]
        components[key] = {
            "artifact": archive.name,
            "path": str(archive),
            "present": exists,
            "size": archive.stat().st_size if exists else None,
            "sha256": observed,
            "hash_status": "HASH_VERIFIED" if observed == EXPECTED_HASHES[key] else "HASH_MISMATCH",
            "version": detected_version,
            "version_status": (
                "VERSION_VERIFIED" if detected_version == EXPECTED_VERSIONS[key] else "VERSION_UNVERIFIED"
            ),
            "architecture": (
                "x64" if exists and any(token in archive.name.lower() for token in ("x64", "amd64", "win64"))
                else None
            ),
            "signature_presence": "SIGNATURE_ABSENT",
            "signature_status": "SIGNATURE_NOT_VERIFIED",
            "publisher_status": "PUBLISHER_NOT_VERIFIED",
            "license_notice": NOTICE_FILES[key],
            "license_status": "LICENSE_REVIEW_PENDING" if not notice.is_file() else "LICENSE_EVIDENCE_PRESENT",
            "redistribution_status": "REDISTRIBUTION_NOT_APPROVED",
            "owner_approval": "BLOCKED",
            "qualification": "BLOCKED",
        }
        if exists and key == "chromium":
            try:
                with zipfile.ZipFile(archive) as zf:
                    components[key]["archive_entries"] = len(zf.namelist())
            except zipfile.BadZipFile:
                components[key]["archive_entries"] = None
    return {
        "schema_version": 1,
        "purpose": "independent read-only artifact evidence; not an approval record",
        "components": components,
    }


REQUIRED_PHP_EXTENSIONS = [
    "ctype", "dom", "fileinfo", "filter", "hash", "iconv", "json", "libxml",
    "mbstring", "openssl", "pcre", "session", "tokenizer", "xml", "zlib", "pdo_mysql",
]


def php_runtime_report(php_exe: Path, ini_path: Path | None = None,
                       expected_version: str = "8.4.28",
                       required_extensions: list[str] | None = None) -> dict:
    """Report a Windows PHP candidate using its isolated configuration.

    Extensions are verified by actually loading the interpreter with the supplied
    ini, never by DLL presence alone.
    """
    import subprocess
    php_exe = Path(php_exe)
    ini_path = Path(ini_path) if ini_path else None
    required = list(required_extensions or REQUIRED_PHP_EXTENSIONS)
    base_args = [str(php_exe)]
    if ini_path is not None:
        base_args += ["-c", str(ini_path)]
    version_output = ""
    version_exit = None
    modules: list[str] = []
    drivers: list[str] = []
    bits = ""
    thread_safety = ""
    loaded_ini = ""
    extension_dir = ""
    if php_exe.is_file():
        try:
            version = subprocess.run(base_args + ["-v"], capture_output=True, text=True, timeout=60)
            version_exit = version.returncode
            version_output = (version.stdout or "").strip()
        except Exception as error:
            version_exit = -1
            version_output = type(error).__name__
        try:
            listed = subprocess.run(base_args + ["-m"], capture_output=True, text=True, timeout=60)
            modules = [line.strip() for line in listed.stdout.splitlines() if line.strip()]
        except Exception:
            modules = []
        try:
            probe = (
                "echo implode(',', PDO::getAvailableDrivers()), PHP_EOL;"
                "echo (PHP_INT_SIZE * 8), PHP_EOL;"
                "echo PHP_ZTS ? 'zts' : 'nts', PHP_EOL;"
                "echo php_ini_loaded_file(), PHP_EOL;"
                "echo get_cfg_var('extension_dir'), PHP_EOL;"
            )
            checked = subprocess.run(base_args + ["-r", probe], capture_output=True, text=True, timeout=60)
            lines = [line.strip() for line in checked.stdout.splitlines() if line.strip()]
            if len(lines) >= 5:
                drivers = [item for item in lines[0].split(",") if item]
                bits = lines[1]
                thread_safety = lines[2]
                loaded_ini = lines[3]
                extension_dir = lines[4]
            elif lines:
                drivers = [item for item in lines[0].split(",") if item]
        except Exception:
            pass
    lowered = {name.lower() for name in modules}
    missing = [name for name in required if name.lower() not in lowered]
    version_ok = expected_version in version_output
    x64 = "x64" in version_output.lower() or bits == "64"
    blockers = []
    if not php_exe.is_file():
        blockers.append("php executable missing")
    if version_exit != 0:
        blockers.append("php -v failed")
    if not version_ok:
        blockers.append(f"version mismatch: expected {expected_version}, got {version_output[:80]}")
    if not x64:
        blockers.append("not identified as Windows x64")
    if thread_safety != "zts":
        blockers.append("not a thread-safe build")
    if missing:
        blockers.append("missing required extensions: " + ", ".join(missing))
    if "mysql" not in drivers:
        blockers.append("PDO MySQL driver unavailable")
    return {
        "php_exe": str(php_exe),
        "ini_path": str(ini_path) if ini_path else None,
        "loaded_ini": loaded_ini,
        "extension_dir": extension_dir,
        "version_output": version_output,
        "version_exit_code": version_exit,
        "version_ok": version_ok,
        "x64": x64,
        "thread_safety": thread_safety,
        "bits": bits,
        "modules": modules,
        "missing_required_extensions": missing,
        "pdo_drivers": drivers,
        "blockers": blockers,
        "ok": not blockers,
    }


def runtime_manager_report(helper_exe: Path, rustc_exe: Path | None = None,
                           cargo_exe: Path | None = None) -> dict:
    """Report the Windows Rust toolchain and Runtime Manager helper identity.

    The helper is never executed by this report; lifecycle behavior is covered
    by the Rust test suite. No process is started or stopped here.
    """
    import shutil
    import subprocess

    helper_exe = Path(helper_exe)
    rustc = Path(rustc_exe) if rustc_exe else (Path(shutil.which("rustc")) if shutil.which("rustc") else None)
    cargo = Path(cargo_exe) if cargo_exe else (Path(shutil.which("cargo")) if shutil.which("cargo") else None)

    def run_text(command):
        if command is None:
            return -1, ""
        try:
            result = subprocess.run([str(command), *command_args], capture_output=True, text=True, timeout=60)
            return result.returncode, (result.stdout or result.stderr or "").strip()
        except Exception as error:
            return -1, type(error).__name__

    rustc_output = ""
    rustc_exit = None
    if rustc is not None and rustc.is_file():
        command_args = ["-vV"]
        rustc_exit, rustc_output = run_text(rustc)
    cargo_output = ""
    cargo_exit = None
    if cargo is not None and cargo.is_file():
        command_args = ["--version"]
        cargo_exit, cargo_output = run_text(cargo)
    host = ""
    for line in rustc_output.splitlines():
        if line.startswith("host:"):
            host = line.split(":", 1)[1].strip()
    blockers = []
    if not helper_exe.is_file():
        blockers.append("runtime manager executable missing")
    elif helper_exe.stat().st_size < 1_000_000:
        blockers.append("runtime manager executable too small")
    if rustc is None or not rustc.is_file() or rustc_exit != 0:
        blockers.append("rustc unavailable")
    if "windows-msvc" not in host:
        blockers.append("not the x86_64-pc-windows-msvc host target")
    if cargo is None or not cargo.is_file() or cargo_exit != 0:
        blockers.append("cargo unavailable")
    return {
        "helper_exe": str(helper_exe),
        "helper_present": helper_exe.is_file(),
        "helper_size": helper_exe.stat().st_size if helper_exe.is_file() else None,
        "rustc": str(rustc) if rustc else None,
        "rustc_exit_code": rustc_exit,
        "rustc_output": rustc_output,
        "host": host,
        "cargo": str(cargo) if cargo else None,
        "cargo_exit_code": cargo_exit,
        "cargo_output": cargo_output,
        "blockers": blockers,
        "ok": not blockers,
    }


def php_extension_readiness(ext_dir: Path, required: list[str]) -> dict:
    """Report shared extension DLL presence; built-in extensions need no DLL."""
    ext_dir = Path(ext_dir)
    available = {name: (ext_dir / f"php_{name}.dll").is_file() for name in required}
    return {
        "required": list(required),
        "shared_dll_present": available,
        "missing_shared_dlls": [name for name, present in available.items() if not present],
    }


def python_runtime_readiness(runtime_dir: Path, required_files: list[str]) -> dict:
    """Report presence of embeddable runtime files; never substitutes a venv."""
    runtime_dir = Path(runtime_dir)
    return {
        "root": str(runtime_dir),
        "present": {name: (runtime_dir / name).is_file() for name in required_files},
        "missing": [name for name in required_files if not (runtime_dir / name).is_file()],
    }


def mariadb_runtime_report(runtime_dir: Path, expected_version: str = "10.11.20") -> dict:
    """Report a MariaDB Windows ZIP runtime's technical identity.

    In official 10.11.20 Windows distributions both mysqld.exe and mariadbd.exe
    are small launcher stubs; the server core is server.dll. This function
    therefore never treats a small executable as a shim defect.
    """
    import subprocess
    runtime_dir = Path(runtime_dir)
    bin_dir = runtime_dir / "bin"
    names = ("mariadbd.exe", "mysqld.exe", "mariadb.exe", "mariadb-install-db.exe", "mariadb-admin.exe")
    executables = {name: bin_dir / name for name in names}
    present = {name: path.is_file() for name, path in executables.items()}
    server_dll = bin_dir / "server.dll"
    server_dll_present = server_dll.is_file()
    server_dll_size = server_dll.stat().st_size if server_dll_present else None
    version_output = ""
    version_exit = None
    if present["mariadbd.exe"]:
        try:
            completed = subprocess.run(
                [str(executables["mariadbd.exe"]), "--version"],
                capture_output=True, text=True, timeout=60,
            )
            version_exit = completed.returncode
            version_output = (completed.stdout or "").strip()
        except Exception as error:
            version_exit = -1
            version_output = type(error).__name__
    x64 = "Win64" in version_output or "AMD64" in version_output
    version_ok = expected_version in version_output
    blockers = []
    if not all(present.values()):
        blockers.append("missing required executables")
    if not server_dll_present or not server_dll_size or server_dll_size < 10 * 1024 * 1024:
        blockers.append("server.dll missing or too small to be a complete server core")
    if version_exit != 0:
        blockers.append("mariadbd --version failed")
    if not version_ok:
        blockers.append(f"version mismatch: expected {expected_version}, got {version_output[:80]}")
    if not x64:
        blockers.append("not identified as Windows x64")
    return {
        "runtime_dir": str(runtime_dir),
        "executables": present,
        "server_dll_present": server_dll_present,
        "server_dll_size": server_dll_size,
        "version_output": version_output,
        "version_exit_code": version_exit,
        "version_ok": version_ok,
        "x64": x64,
        "blockers": blockers,
        "ok": not blockers,
    }


def python_runtime_report(runtime_dir: Path, expected_version: str = "3.12.10") -> dict:
    """Report a Windows embeddable Python runtime's technical identity."""
    import subprocess
    runtime_dir = Path(runtime_dir)
    python = runtime_dir / "python.exe"
    required = ("python.exe", "python312.dll", "python312.zip", "LICENSE.txt")
    present = {name: (runtime_dir / name).is_file() for name in required}
    version_output = ""
    version_exit = None
    bits_output = ""
    if present["python.exe"]:
        try:
            version = subprocess.run([str(python), "-V"], capture_output=True, text=True, timeout=60)
            version_exit = version.returncode
            version_output = (version.stdout or version.stderr or "").strip()
        except Exception as error:
            version_exit = -1
            version_output = type(error).__name__
        try:
            bits = subprocess.run(
                [str(python), "-c", "import struct;print(struct.calcsize('P')*8)"],
                capture_output=True, text=True, timeout=60,
            )
            bits_output = bits.stdout.strip()
        except Exception as error:
            bits_output = type(error).__name__
    blockers = []
    if not all(present.values()):
        blockers.append("missing required embedded distribution files")
    if version_exit != 0 or expected_version not in version_output:
        blockers.append(f"version mismatch: expected {expected_version}, got {version_output[:80]}")
    if bits_output != "64":
        blockers.append(f"not 64-bit: {bits_output}")
    return {
        "runtime_dir": str(runtime_dir),
        "files": present,
        "version_output": version_output,
        "version_exit_code": version_exit,
        "version_ok": expected_version in version_output,
        "bits": bits_output,
        "x64": bits_output == "64",
        "blockers": blockers,
        "ok": not blockers,
    }


def python_offline_dependency_report(requirements_file: Path, wheelhouse: Path) -> dict:
    """Map pinned Worker dependencies to wheels available in the wheelhouse.

    No download, no installation and no version substitution is performed.
    """
    requirements_file = Path(requirements_file)
    wheelhouse = Path(wheelhouse)
    direct = {}
    for line in requirements_file.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if "==" in line:
            name, version = line.split("==", 1)
            direct[name.strip().lower()] = version.strip()
    wheels = {path.name.lower(): path for path in wheelhouse.glob("*.whl")}
    missing = []
    for name in direct:
        if not any(wheel.startswith(name.replace("-", "_")) or wheel.startswith(name + "-") for wheel in wheels):
            missing.append(name)
    return {
        "requirements_file": str(requirements_file),
        "wheelhouse": str(wheelhouse),
        "direct_pins": direct,
        "wheel_count": len(wheels),
        "missing_direct_wheels": missing,
        "ok": not missing,
    }


def webview2_detection(registry_values: dict[str, str]) -> dict:
    """Interpret WebView2 EdgeUpdate pv values without installing anything."""
    versions = [str(value) for value in registry_values.values() if value and value != "0.0.0.0"]
    return {
        "installed": bool(versions),
        "versions": sorted(set(versions)),
        "model": "EVERGREEN_PREREQUISITE" if versions else "MISSING",
    }


def artifact_blockers(evidence: dict) -> list[str]:
    """Return machine-readable blockers from an artifact evidence report."""
    blockers = []
    for key, item in evidence.get("components", {}).items():
        if item.get("hash_status") != "HASH_VERIFIED":
            blockers.append(f"{key}: artifact hash not verified")
        if item.get("version_status") != "VERSION_VERIFIED":
            blockers.append(f"{key}: version not verified")
        if item.get("signature_status") != "SIGNATURE_VERIFIED":
            blockers.append(f"{key}: publisher signature not verified")
        if item.get("publisher_status") != "PUBLISHER_VERIFIED":
            blockers.append(f"{key}: publisher identity not verified")
        if not str(item.get("license_status", "")).startswith("LICENSE_") or item.get("license_status") == "LICENSE_REVIEW_PENDING":
            blockers.append(f"{key}: license notice evidence missing")
        if item.get("redistribution_status") != "REDISTRIBUTION_APPROVED":
            blockers.append(f"{key}: redistribution not approved")
        if item.get("owner_approval") != "APPROVED":
            blockers.append(f"{key}: owner decision not approved")
    return blockers
