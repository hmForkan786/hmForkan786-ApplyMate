# ApplyMate Browser Worker (development notes)

FastAPI + Playwright worker for read-only job extraction and form analysis.
It is normally run by the Runtime Manager from the packaged embeddable
Python — never from a system interpreter directly.

## Python version pin

The worker is pinned to **Python 3.12** (see `.python-version` in this
directory; the production payload is the official 3.12.10 embeddable
distribution with the exact pins in `requirements.txt`).

A `worker/.venv` created with a different interpreter (e.g. 3.14) is a
development convenience only: it drifts from the pinned wheels and its
results do not qualify the packaged runtime. Recreate it from 3.12 before
trusting local runs:

```powershell
py -3.12 -m venv .venv
.venv\Scripts\python -m pip install -r requirements.txt
```

## Tests

```powershell
.venv\Scripts\python -m unittest discover -s tests -v
```

## Operational notes

- Control endpoints (`/control/*`, `/diagnostic/echo`, `/tasks`) require
  the DPAPI-provisioned worker token (`X-Worker-Token`); there is no
  environment-token fallback.
- Set `APPLYMATE_WORKER_DISABLE_DIAGNOSTIC_ECHO=1` to remove the
  diagnostic echo endpoint entirely (returns 404).
- Logs are single-line JSON on stdout (request id, task id, duration,
  outcome); secrets are never logged. Cumulative task counters
  (processed/failed/retries) are exposed on the auth-guarded
  `/control/status` snapshot.
