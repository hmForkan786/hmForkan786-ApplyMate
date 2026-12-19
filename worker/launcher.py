"""ApplyMate Worker entry point (Stage 3C-5B-R1).

Uvicorn's command-line parser does not accept ``--state-dir`` (verified against
the installed Uvicorn: its CLI has no such option; passing it yields
"Error: No such option '--state-dir'").  This launcher keeps the Worker's
existing non-secret ``--state-dir`` argv contract and starts Uvicorn through
its supported programmatic API instead.

The application module is unchanged: ``main.py`` still resolves the state
directory with ``protected_token.state_dir_from_argv()``.  The launcher parses
the same value with that exact function and normalises ``sys.argv`` before
importing the app, so the configured directory used by the launcher and the
directory used by the application cannot diverge.  No secret is passed in argv
or environment; there is no token environment variable.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

# Strict offline browser policy. The installation root is derived from this
# script's own location (app/worker/launcher.py -> install root), never from a
# build-machine path. Playwright must use the bundled browser tree or fail.
_INSTALL_ROOT = Path(__file__).resolve().parents[2]
_BUNDLED_BROWSERS = _INSTALL_ROOT / "runtime" / "chromium"
os.environ["PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD"] = "1"
if _BUNDLED_BROWSERS.is_dir():
    os.environ["PLAYWRIGHT_BROWSERS_PATH"] = str(_BUNDLED_BROWSERS)

import uvicorn

# The packaged embedded Python reads python312._pth with `#import site`, so it
# does not add the script directory to sys.path. Add it explicitly before the
# sibling-worker imports; this is path-only and carries no secret.
sys.path.insert(0, str(Path(__file__).resolve().parent))

import main as worker_app
from protected_token import state_dir_from_argv

APP_MODULE = "main:app"
LOOPBACK_HOST = "127.0.0.1"


def parse_launch_args(argv: list[str]) -> argparse.Namespace:
    """Parse only the non-secret launch arguments owned by Runtime Manager."""
    parser = argparse.ArgumentParser(prog="launcher", add_help=True)
    parser.add_argument("--state-dir", required=True)
    parser.add_argument("--host", default=LOOPBACK_HOST)
    parser.add_argument("--port", type=int, required=True)
    return parser.parse_args(argv)


def resolve_state_dir(value: str) -> Path:
    """Resolve --state-dir with the Worker's authoritative parser."""
    return state_dir_from_argv(["--state-dir", value])


def main(argv: list[str] | None = None) -> int:
    args = parse_launch_args(list(sys.argv[1:] if argv is None else argv))
    if args.host != LOOPBACK_HOST:
        raise SystemExit("worker host must be 127.0.0.1")
    if not 1 <= args.port <= 65535:
        raise SystemExit("worker port out of range")

    state_dir = resolve_state_dir(args.state_dir)
    # Uvicorn.run() imports the ASGI app in-process and does not parse argv.
    # Present exactly the Worker's --state-dir contract to the imported app.
    sys.argv = [sys.argv[0], "--state-dir", str(state_dir)]
    # Programmatic Server instance keeps a verifiable handle for the approved
    # graceful control endpoint (server.should_exit). No OS signal is used.
    config = uvicorn.Config(APP_MODULE, host=args.host, port=args.port, access_log=True)
    server = uvicorn.Server(config)
    worker_app.set_control_server(server)
    server.run()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
