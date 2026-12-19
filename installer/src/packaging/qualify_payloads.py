"""Generate the production payload qualification manifest (read-only)."""
from __future__ import annotations

import argparse
import json
from pathlib import Path

from qualification import build_manifest, gate_report, load_manifest, write_manifest


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate or check the ApplyMate production payload qualification manifest")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--output", help="write a generated qualification manifest to this path")
    group.add_argument("--check", help="evaluate an existing qualification manifest without writing anything")
    parser.add_argument("--artifact", action="append", default=[], help="key=absolute/path/to/artifact (with --output)")
    parser.add_argument("--trust", help="optional JSON release-trust blocker list from the signing stage")
    parser.add_argument("--evidence", help="optional JSON runtime artifact evidence report")
    args = parser.parse_args()

    trust = []
    if args.evidence:
        from artifact_evidence import artifact_blockers
        evidence = json.loads(Path(args.evidence).read_text(encoding="utf-8-sig"))
        trust.extend(artifact_blockers(evidence))
    if args.trust:
        loaded = json.loads(Path(args.trust).read_text(encoding="utf-8-sig"))
        extra = loaded.get("blockers", []) if isinstance(loaded, dict) else list(loaded)
        trust.extend(extra)
    trust = trust or None

    if args.check:
        report = gate_report(load_manifest(Path(args.check)), release_trust=trust)
        print(json.dumps(report, indent=2, sort_keys=True))
        return 0 if report["eligible"] else 3

    artifacts: dict[str, Path] = {}
    for item in args.artifact:
        if "=" not in item:
            parser.error(f"invalid --artifact: {item}")
        key, path = item.split("=", 1)
        artifacts[key] = Path(path)

    manifest = build_manifest(artifacts)
    write_manifest(Path(args.output), manifest)
    report = gate_report(manifest)
    print(json.dumps({
        "output": str(args.output),
        "components": len(manifest["components"]),
        "gate": report,
    }, indent=2, sort_keys=True))
    return 0 if report["eligible"] else 3


if __name__ == "__main__":
    raise SystemExit(main())
