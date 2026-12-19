"""Assemble a self-contained packaged Python runtime.

The worker virtualenv contains only site-packages and a ``pyvenv.cfg`` that
points at the build machine's base interpreter; it has no standard library.
Shipping that copy makes the installed application depend on a machine that
will not exist on a user's PC.

This assembler merges a local base interpreter (standard library, DLLs,
extension modules) with the worker's site-packages and deliberately omits
``pyvenv.cfg`` so the result is a regular runtime whose ``sys.prefix`` is its
own directory. Deterministic, allowlisted, and never modifies its inputs.
"""

from __future__ import annotations

import argparse
import shutil
import sys
from pathlib import Path

# Development/test-only content of a CPython install that is never needed at
# runtime. Everything else in the standard library is preserved.
EXCLUDED = (
    "Lib/test",
    "Lib/tests",
    "Lib/idlelib",
    "Lib/tkinter",
    "Lib/turtledemo",
    "Lib/ensurepip",
    "Lib/site-packages",
    "Lib/distutils",
    "include",
    "libs",
    "Doc",
    "docs",
    "Tools",
    "tcl",
    "Scripts",
    "pyvenv.cfg",
    "pythonw.exe",
    "python3.exe",
)

# Files required for a working runtime; absence fails closed.
REQUIRED = (
    "python.exe",
    "Lib/os.py",
    "Lib/encodings/__init__.py",
    "DLLs/_ssl.pyd",
)


def _excluded(relative: str) -> bool:
    normalized = relative.replace("\\", "/")
    for pattern in EXCLUDED:
        if normalized == pattern or normalized.startswith(pattern + "/"):
            return True
    return False


def assemble(base_python: Path, site_packages: Path, destination: Path) -> dict:
    base_python = Path(base_python).resolve()
    site_packages = Path(site_packages).resolve()
    destination = Path(destination).resolve()

    if not (base_python / "python.exe").is_file():
        raise SystemExit(f"base interpreter missing: {base_python}")
    if not (base_python / "Lib" / "os.py").is_file():
        raise SystemExit(f"base standard library missing: {base_python}")
    if not (site_packages / "site.py").is_file() and not site_packages.is_dir():
        raise SystemExit(f"site-packages missing: {site_packages}")
    if destination.exists() and any(destination.iterdir()):
        raise SystemExit(f"destination is not empty: {destination}")
    destination.mkdir(parents=True, exist_ok=True)

    copied = 0
    for path in sorted(base_python.rglob("*")):
        if not path.is_file():
            continue
        relative = path.relative_to(base_python).as_posix()
        if _excluded(relative):
            continue
        target = destination / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, target)
        copied += 1

    merged = 0
    for path in sorted(site_packages.rglob("*")):
        if not path.is_file():
            continue
        relative = path.relative_to(site_packages).as_posix()
        target = destination / "Lib" / "site-packages" / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, target)
        merged += 1

    # A stale venv marker would re-introduce the prefix mismatch.
    (destination / "pyvenv.cfg").unlink(missing_ok=True)

    # The packaging allowlist excludes caches; Python regenerates them.
    for cache in sorted(destination.rglob("__pycache__")):
        shutil.rmtree(cache, ignore_errors=True)
    for compiled in destination.rglob("*.pyc"):
        compiled.unlink(missing_ok=True)

    for relative in REQUIRED:
        if not (destination / relative).is_file():
            raise SystemExit(f"assembled runtime missing required file: {relative}")

    total = sum(p.stat().st_size for p in destination.rglob("*") if p.is_file())
    return {"base_files": copied, "site_package_files": merged,
            "total_files": copied + merged, "total_bytes": total}


def main() -> int:
    parser = argparse.ArgumentParser(description="Assemble a self-contained Python runtime")
    parser.add_argument("--base-python", required=True)
    parser.add_argument("--site-packages", required=True)
    parser.add_argument("--destination", required=True)
    args = parser.parse_args()
    result = assemble(Path(args.base_python), Path(args.site_packages), Path(args.destination))
    print(result)
    return 0


if __name__ == "__main__":
    sys.exit(main())
