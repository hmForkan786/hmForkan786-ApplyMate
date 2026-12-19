"""Isolated cross-language probe used by Rust integration tests.

No token is read from argv or environment; the expected synthetic token is
read from stdin only for the valid-scenario comparison. Output is fixed keys.
"""

import hmac
import sys
from pathlib import Path

WORKER_DIR = Path(__file__).resolve().parents[1]
if str(WORKER_DIR) not in sys.path:
    sys.path.insert(0, str(WORKER_DIR))

import main  # noqa: E402
import protected_token  # noqa: E402
from fastapi.testclient import TestClient  # noqa: E402


def emit(key, value):
    print(f"{key}={'true' if value else 'false'}")


def main_entry():
    args = sys.argv[1:]
    if len(args) != 4 or args[0] != "--state-dir" or args[2] != "--scenario":
        print("invalid_arguments=true")
        return
    state_dir = Path(args[1])
    scenario = args[3]

    resolved = protected_token.state_dir_from_argv(["--state-dir", str(state_dir)])
    emit("custom_state_dir", resolved == state_dir)

    token = protected_token.load_worker_token(resolved)
    emit("load_none", token is None)

    if scenario == "valid":
        expected = sys.stdin.read().strip()
        emit("token_matches", token is not None and hmac.compare_digest(token, expected))
        main.WORKER_TOKEN = token
        main._INITIALIZATION_OK = token is not None
        client = TestClient(main.app)
        try:
            ok = client.get("/health/ready", headers={"X-WORKER-TOKEN": token or ""})
            wrong = client.get("/health/ready", headers={"X-WORKER-TOKEN": "wrong-token"})
            missing = client.get("/health/ready")
            tasks = client.post(
                "/tasks",
                json={"url": "http://127.0.0.1/blocked"},
                headers={"X-WORKER-TOKEN": "wrong-token"},
            )
            emit("ready_ok", ok.status_code == 200 and ok.json().get("readiness") == "ready")
            emit("wrong_rejected", wrong.status_code == 401)
            emit("missing_rejected", missing.status_code == 401)
            emit("tasks_rejected", tasks.status_code == 401)
        finally:
            client.close()
    else:
        main.WORKER_TOKEN = None
        main._INITIALIZATION_OK = False
        client = TestClient(main.app)
        try:
            rejected = client.get(
                "/health/ready", headers={"X-WORKER-TOKEN": "any-token"}
            )
            emit("ready_rejected", rejected.status_code == 401)
        finally:
            client.close()


if __name__ == "__main__":
    main_entry()
