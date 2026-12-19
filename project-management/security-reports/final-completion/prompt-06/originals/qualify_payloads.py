"""Generate the production payload qualification manifest (read-only)."""
from __future__ import annotations

import argparse
import json
from pathlib import Path

from qualification import build_manifest, load_manifest, production_gate, write_manifest


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate ApplyMate production payload qualification manifest")
    parser.add_argument("--output", required=True)
    parser.add_argument("--artifact", action="append", default=[], help="key=absolute/path/to/artifact")
    args = parser.parse_args()

    artifacts: dict[str, Path] = {}
    for item in args.artifact:
        if "=" not in item:
            parser.error(f"invalid --artifact: {item}")
        key, path = item.split("=", 1)
        artifacts[key] = Path(path)

    manifest = build_manifest(artifacts)
    write_manifest(Path(args.output), manifest)
    errors = production_gate(manifest)
    print(json.dumps({
        "output": str(args.output),
        "components": len(manifest["components"]),
        "gate_errors": errors,
        "eligible": not errors,
    }, indent=2))
    return 0 if not errors else 3


if __name__ == "__main__":
    raise SystemExit(main())
