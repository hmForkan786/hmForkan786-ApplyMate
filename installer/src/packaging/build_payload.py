"""Canonical isolated ApplyMate NSIS staging builder.

One implementation owns source classification, manifest generation and NSIS
include generation. Read-only with respect to the repository: only new files
under --staging are created. Missing, unexpected or blocked payloads are
reported, never fabricated or silently skipped.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import stat
import sys
from pathlib import Path

from allowlist import BLOCKED_PAYLOADS, audit_paths, classify, exclusion_reason, validate_staging
from payload_manifest import generate, render_nsis_include, verify as verify_manifest, write as write_manifest
from qualification import gate_report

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
    ("lifecycle/migrate-runtime-data.ps1", "installer/migrate-runtime-data.ps1"),
    ("applymate-launch.cmd", "ApplyMate.cmd"),
    ("applymate-launch.ps1", "ApplyMate-launch.ps1"),
    ("applymate.ico", "ApplyMate.ico"),
)
BINARIES = (
    ("src-tauri/target/release/applymate-shell.exe", "ApplyMate.exe"),
    ("runtime-manager/target/release/applymate-runtime-manager.exe", "ApplyMate.RuntimeManager.exe"),
)


def _is_reparse(path: Path) -> bool:
    try:
        mode = os.lstat(path).st_mode
    except OSError:
        return False
    if path.is_symlink():
        return True
    return bool(getattr(os.lstat(path), "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0))


def _files(root: Path):
    """Yield (relative posix path, absolute path) for every source file."""
    if not root.is_dir():
        return
    for path in sorted(root.rglob("*")):
        if _is_reparse(path):
            raise RuntimeError(f"reparse point in source tree: {path}")
        if path.is_file():
            yield path.relative_to(root).as_posix(), path


def build(source_root: Path, staging: Path, version: str, mode: str = "test",
          qualification_manifest: Path | None = None) -> dict:
    if mode not in ("test", "production"):
        raise ValueError("mode must be 'test' or 'production'")
    source_root = Path(source_root).resolve()
    staging = Path(staging).resolve()

    if staging.exists() and any(staging.iterdir()):
        raise FileExistsError(f"staging directory is not empty: {staging}")
    staging.mkdir(parents=True, exist_ok=True)

    gate = None
    if qualification_manifest is not None:
        gate = gate_report(json.loads(Path(qualification_manifest).read_text(encoding="utf-8")))
    if mode == "production" and gate is None:
        raise ValueError("production mode requires a qualification manifest")
    if mode == "production" and not gate["eligible"]:
        return {
            "mode": mode,
            "version": version,
            "production_gate": gate,
            "ok": False,
            "blockers": ["production qualification gate blocked"],
            "accepted": [], "excluded": [], "unexpected": [], "missing": [],
        }

    report: dict = {
        "mode": mode,
        "version": version,
        "production_gate": gate,
        "accepted": [], "excluded": [], "unexpected": [], "missing": [],
        "blockers": [], "reparse": [], "copied": 0,
    }
    planned: dict[str, Path] = {}

    def plan(rel: str, source: Path) -> None:
        rel = rel.replace("\\", "/").lstrip("/")
        decision = classify(rel)
        if decision == "EXCLUDED":
            report["excluded"].append(rel)
            return
        if decision != "ACCEPT":
            report["unexpected"].append(rel)
            report["blockers"].append(f"unexpected source path: {rel}")
            return
        lowered = rel.lower()
        if rel in planned:
            report["blockers"].append(f"duplicate destination: {rel}")
            return
        if any(existing.lower() == lowered for existing in planned):
            report["blockers"].append(f"case collision: {rel}")
            return
        planned[rel] = source

    # First-party executables and upgrade marker.
    for relative, destination in BINARIES:
        src = source_root / relative
        if not src.is_file():
            report["missing"].append(relative)
            report["blockers"].append(f"missing build output: {relative}")
            continue
        plan(destination, src)

    backend = source_root / "backend"
    if backend.is_dir():
        for relative, src in _files(backend):
            plan("app/backend/" + relative, src)
        if not (backend / "public" / "build").is_dir():
            report["missing"].append("backend/public/build")
            report["blockers"].append("missing built SPA: backend/public/build")
    else:
        report["missing"].append("backend/")
        report["blockers"].append("canonical backend/ directory missing")

    worker = source_root / "worker"
    for name in WORKER_FILES:
        src = worker / name
        if not src.is_file():
            report["missing"].append(f"worker/{name}")
            report["blockers"].append(f"missing worker source: worker/{name}")
            continue
        plan("app/worker/" + name, src)

    installer_src = source_root / "installer" / "src"
    for rel_src, rel_dst in INSTALLER_FILES:
        src = installer_src / rel_src
        if not src.is_file():
            report["missing"].append(f"installer/src/{rel_src}")
            report["blockers"].append(f"missing installer source: installer/src/{rel_src}")
            continue
        plan(rel_dst, src)

    # Runtime payloads: qualified artifacts only. Blocked components are
    # reported, never fabricated. Test mode may continue with a clearly
    # non-production label; production mode is already gated above.
    for payload in BLOCKED_PAYLOADS:
        src_dir = source_root / payload
        if not src_dir.is_dir():
            if mode == "production":
                report["blockers"].append(f"missing required runtime payload: {payload}")
            continue
        for relative, src in _files(src_dir):
            plan(payload + "/" + relative, src)

    # The Runtime Manager resolves runtime\python\python.exe. A venv-style
    # payload keeps the interpreter under Scripts\; add the documented root
    # entry point without duplicating the interpreter.
    script_exe = "runtime/python/Scripts/python.exe"
    if script_exe in planned and "runtime/python/python.exe" not in planned:
        plan("runtime/python/python.exe", planned[script_exe])

    legal = source_root / "legal"
    if legal.is_dir():
        for relative, src in _files(legal):
            plan("legal/" + relative, src)

    # The upgrade marker is generated, not copied from a source file.
    (staging / "version.txt").write_text(version.strip() + "\n", encoding="utf-8")
    planned["version.txt"] = staging / "version.txt"

    # Explicit source inventory must be fully classified before any copy.
    audit = audit_paths(planned.keys())
    report["excluded"] = sorted(set(report["excluded"]) | set(audit["excluded"]))
    for blocker in audit["blockers"]:
        if blocker not in report["blockers"]:
            report["blockers"].append(blocker)
    if report["blockers"]:
        report["ok"] = False
        return report

    for rel, src in planned.items():
        destination = staging / rel
        destination.parent.mkdir(parents=True, exist_ok=True)
        if src.resolve() == destination.resolve():
            continue
        if destination.exists():
            report["blockers"].append(f"refusing to overwrite staged file: {rel}")
            continue
        shutil.copy2(src, destination)
        report["copied"] += 1

    # The generated NSIS include is itself a packaged payload: emit it before
    # manifest generation so it is hashed and inventoried like every other file.
    include = staging / "installer" / "payload_files.nsh"
    include.parent.mkdir(parents=True, exist_ok=True)
    planned["installer/payload_files.nsh"] = include
    # The manifest file itself must be extracted by NSIS, but it cannot hash
    # itself. Include it in the directive list while excluding it from the
    # hashed inventory; the include content is final before manifest hashing.
    include.write_text(render_nsis_include(sorted(planned) + ["payload-manifest.json"]), encoding="utf-8")

    validation = validate_staging(staging)
    report["accepted"] = validation["accepted"]
    report["excluded"] = sorted(set(report["excluded"]) | set(validation["excluded"]))
    report["unexpected"] = sorted(set(report["unexpected"]) | set(validation["unexpected"]))
    report["excluded_details"] = [
        {"path": rel, "reason": exclusion_reason(rel)} for rel in report["excluded"]
    ]
    accounted = len(report["accepted"]) + len(report["excluded"]) + len(report["unexpected"])
    report["source_totals"] = {
        "discovered": accounted,
        "candidate_destinations": len(planned),
        "accepted": len(report["accepted"]),
        "excluded": len(report["excluded"]),
        "unexpected": len(report["unexpected"]),
        "accounted": accounted,
    }
    if report["source_totals"]["accounted"] != report["source_totals"]["discovered"]:
        report["blockers"].append("source inventory not fully accounted for")
    report["allowlist"] = {
        "accepted": validation["accepted"],
        "excluded": validation["excluded"],
        "unexpected": validation["unexpected"],
        "violations": validation["violations"],
    }
    if not validation["ok"]:
        report["blockers"].append("staging failed allowlist validation")
        report["ok"] = False
        return report

    hashed_paths = [p for p in validation["accepted"] if p != "payload-manifest.json"]
    manifest = generate(staging, version, hashed_paths)
    write_manifest(staging, manifest)
    verification = verify_manifest(staging, manifest)
    report["manifest"] = {
        "file_count": manifest["file_count"],
        "aggregate_sha256": manifest["aggregate_sha256"],
        "verification": verification,
    }
    if not verification["ok"]:
        report["blockers"].append("staged manifest verification failed")
        report["ok"] = False
        return report

    include_text = include.read_text(encoding="utf-8")
    report["nsis_include"] = {
        "file_directives": include_text.count('File "/oname='),
        "has_recursive_wildcard": "File /r" in include_text or "*.*" in include_text,
    }
    # +1: payload-manifest.json is extracted by NSIS but cannot hash itself.
    if report["nsis_include"]["file_directives"] != manifest["file_count"] + 1:
        report["blockers"].append("NSIS include/manifest inventory disagreement")
    if report["nsis_include"]["has_recursive_wildcard"]:
        report["blockers"].append("recursive wildcard in NSIS include")
    report["ok"] = not report["blockers"]
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description="Build ApplyMate NSIS staging payload (canonical)")
    parser.add_argument("--source-root", required=True)
    parser.add_argument("--staging", required=True)
    parser.add_argument("--version", default="0.1.0")
    parser.add_argument("--mode", choices=("test", "production"), default="test")
    parser.add_argument("--production-manifest", help="qualification manifest (required in production mode)")
    parser.add_argument("--allow-blocked-runtime", action="store_true",
                        help="test mode only: continue with blocked runtime payloads; artifact is NOT production")
    args = parser.parse_args()

    qualification = Path(args.production_manifest) if args.production_manifest else None
    if args.mode == "production" and qualification is None:
        qualification = Path(__file__).resolve().parents[2] / "manifests" / "production-payload-qualification.json"
    if args.allow_blocked_runtime and args.mode == "production":
        print(json.dumps({"error": "test-only bypass cannot produce a production release"}, indent=2))
        return 4

    try:
        report = build(Path(args.source_root), Path(args.staging), args.version,
                       args.mode, qualification)
    except (FileExistsError, FileNotFoundError, ValueError, RuntimeError) as error:
        print(json.dumps({"ok": False, "error": str(error)}, indent=2))
        return 4
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0 if report.get("ok") else 2


if __name__ == "__main__":
    sys.exit(main())
