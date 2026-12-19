"""Build an isolated ApplyMate NSIS staging tree from authoritative sources.

Read-only with respect to the repository: only new files under --staging are
created. Missing or blocked payloads are reported, never fabricated.
"""
from __future__ import annotations

import argparse
import json
import shutil
import sys
from pathlib import Path

from allowlist import BLOCKED_PAYLOADS, blocked_payload_report, classify, validate_staging
from payload_manifest import generate, render_nsis_include, write as write_manifest

CANONICAL = ("backend", "frontend", "src-tauri", "runtime-manager", "worker")
WORKER_FILES = ("main.py", "launcher.py", "protected_token.py", "source_extract.py",
                "runtime_orchestrator.py", "requirements.txt")
INSTALLER_FILES = (
    ("ApplyMate-Installer.nsi", "installer/ApplyMate-Installer.nsi"),
    ("packaging/verify_payload.ps1", "installer/verify_payload.ps1"),
    ("hooks.nsh", "installer/hooks.nsh"),
    ("lifecycle/first_run.ps1", "installer/lifecycle/first_run.ps1"),
    ("lifecycle/repair.ps1", "installer/lifecycle/repair.ps1"),
    ("lifecycle/upgrade.ps1", "installer/lifecycle/upgrade.ps1"),
    ("lifecycle/uninstall.ps1", "installer/lifecycle/uninstall.ps1"),
    ("lifecycle/provision_worker_hmac_secret.ps1", "installer/provision_worker_hmac_secret.ps1"),
    ("lifecycle/uninstall_cleanup.ps1", "installer/uninstall_cleanup.ps1"),
    ("lifecycle/upgrade-transaction.ps1", "installer/upgrade-transaction.ps1"),
    ("applymate-launch.cmd", "ApplyMate.cmd"),
    ("applymate-launch.ps1", "ApplyMate-launch.ps1"),
    ("applymate.ico", "ApplyMate.ico"),
)


def _copy(src: Path, dst: Path) -> str:
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.exists():
        raise FileExistsError(f"refusing to overwrite staged file: {dst}")
    shutil.copy2(src, dst)
    return str(dst)


def build(source_root: Path, staging: Path, version: str) -> dict:
    source_root = Path(source_root).resolve()
    staging = Path(staging).resolve()

    if staging.exists() and any(staging.iterdir()):
        raise FileExistsError(f"staging directory is not empty: {staging}")
    staging.mkdir(parents=True, exist_ok=True)

    report: dict = {"version": version, "copied": 0, "skipped": 0, "blocked": [], "legal": []}

    # First-party executables from current build outputs.
    binaries = [
        (source_root / "src-tauri" / "target" / "release" / "applymate-shell.exe", "ApplyMate.exe"),
        (source_root / "runtime-manager" / "target" / "release" / "applymate-runtime-manager.exe", "ApplyMate.RuntimeManager.exe"),
    ]
    for src, rel in binaries:
        if not src.is_file():
            report["blocked"].append(f"missing build output: {src}")
            continue
        _copy(src, staging / rel)
        report["copied"] += 1

    # Upgrade detection marker (version.txt is in the allowlist).
    (staging / "version.txt").write_text(version.strip() + "\n", encoding="utf-8")

    # Authoritative backend tree (includes frontend production assets).
    backend = source_root / "backend"
    if backend.is_dir():
        for path in sorted(backend.rglob("*")):
            if not path.is_file():
                continue
            rel = "app/backend/" + path.relative_to(backend).as_posix()
            if classify(rel) != "ACCEPT":
                report["skipped"] += 1
                continue
            _copy(path, staging / rel)
            report["copied"] += 1
    else:
        report["blocked"].append("canonical backend/ directory missing")

    # Worker source (four files only).
    worker = source_root / "worker"
    for name in WORKER_FILES:
        src = worker / name
        if src.is_file():
            _copy(src, staging / "app" / "worker" / name)
            report["copied"] += 1
        else:
            report["blocked"].append(f"missing worker source: {src}")

    # Installer metadata and verification script.
    installer_src = source_root / "installer" / "src"
    for rel_src, rel_dst in INSTALLER_FILES:
        src = installer_src / rel_src
        if src.is_file():
            _copy(src, staging / rel_dst)
            report["copied"] += 1
        else:
            report["blocked"].append(f"missing installer source: {src}")

    # Runtime payloads: copy only if a qualified directory already exists.
    for payload in BLOCKED_PAYLOADS:
        src_dir = source_root / payload
        if not src_dir.is_dir():
            report["blocked"].append(f"payload unavailable or blocked: {payload}")
            continue
        for path in sorted(src_dir.rglob("*")):
            if not path.is_file():
                continue
            rel = path.relative_to(source_root).as_posix()
            if classify(rel) != "ACCEPT":
                report["skipped"] += 1
                continue
            _copy(path, staging / rel)
            report["copied"] += 1

    # The Runtime Manager resolves runtime\python\python.exe. A venv-style
    # payload keeps the interpreter under Scripts\; provide the documented
    # root-level entry point without duplicating the interpreter.
    python_root = staging / "runtime" / "python"
    root_exe = python_root / "python.exe"
    script_exe = python_root / "Scripts" / "python.exe"
    if python_root.is_dir() and not root_exe.is_file() and script_exe.is_file():
        _copy(script_exe, root_exe)
        report["copied"] += 1

    # D-09 approved for the unsigned RC: bundle third-party attribution.
    legal = source_root / "legal"
    if legal.is_dir():
        for path in sorted(legal.rglob("*")):
            if not path.is_file():
                continue
            rel = "legal/" + path.relative_to(legal).as_posix()
            if classify(rel) != "ACCEPT":
                report["skipped"] += 1
                continue
            _copy(path, staging / rel)
            report["copied"] += 1
            report["legal"].append(rel)
    else:
        report["legal"].append("license notices absent; D-09 redistribution not approved")

    validation = validate_staging(staging)
    report["allowlist"] = validation
    if not validation["ok"]:
        report["blocked"].append("staging failed allowlist validation")

    # The manifest is itself a packaged payload. Write a first pass, revalidate
    # so the manifest is accepted, then regenerate the final self-consistent
    # manifest and NSIS include from the final accepted path set.
    hashed_paths = [p for p in validation["accepted"] if p != "payload-manifest.json"]
    manifest = generate(staging, version, hashed_paths)
    write_manifest(staging, manifest)
    final_validation = validate_staging(staging)
    if not final_validation["ok"]:
        report["blocked"].append("staging failed final allowlist validation")
    hashed_paths = [p for p in final_validation["accepted"] if p != "payload-manifest.json"]
    manifest = generate(staging, version, hashed_paths)
    write_manifest(staging, manifest)
    include = staging / "installer" / "payload_files.nsh"
    include.parent.mkdir(parents=True, exist_ok=True)
    include.write_text(render_nsis_include(final_validation["accepted"]), encoding="utf-8")
    report["allowlist"] = final_validation
    report["manifest"] = {"file_count": manifest["file_count"], "aggregate_sha256": manifest["aggregate_sha256"]}
    report["payload_blocked"] = blocked_payload_report(staging)
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description="Build ApplyMate NSIS staging payload")
    parser.add_argument("--source-root", required=True)
    parser.add_argument("--staging", required=True)
    parser.add_argument("--version", default="0.1.0")
    parser.add_argument("--production-manifest", help="qualification manifest; production build fails closed if not eligible")
    args = parser.parse_args()

    if args.production_manifest:
        from qualification import load_manifest, production_gate

        gate_errors = production_gate(load_manifest(Path(args.production_manifest)))
        if gate_errors:
            print(json.dumps({"production_gate": "BLOCKED", "errors": gate_errors}, indent=2))
            return 3

    report = build(Path(args.source_root), Path(args.staging), args.version)
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0 if report["allowlist"]["ok"] and not report["payload_blocked"] else 2


if __name__ == "__main__":
    sys.exit(main())
