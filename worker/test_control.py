"""Focused, dependency-free tests for Worker lifecycle control state.

The real third-party modules are stubbed so these tests can run without
installing FastAPI/Uvicorn/Playwright and without launching any service.
Synchronization uses Events and bounded joins, never sleep-only timing.
"""
import os
import sys
import threading
import types
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

TOKEN = "url_safe_test_token_0123456789abcdef"


class FakeHTTPException(Exception):
    def __init__(self, status_code, detail):
        super().__init__(detail)
        self.status_code = status_code
        self.detail = detail


class FakeApp:
    def get(self, *_args, **_kwargs):
        return lambda fn: fn

    def post(self, *_args, **_kwargs):
        return lambda fn: fn


fastapi = types.ModuleType("fastapi")
fastapi.FastAPI = lambda *_a, **_k: FakeApp()
fastapi.Header = lambda default="": default
fastapi.HTTPException = FakeHTTPException
fastapi.BackgroundTasks = type("BackgroundTasks", (), {"add_task": lambda self, fn: None})
sys.modules.setdefault("fastapi", fastapi)

dotenv = types.ModuleType("dotenv")
dotenv.load_dotenv = lambda: None
sys.modules.setdefault("dotenv", dotenv)

pydantic = types.ModuleType("pydantic")


class _BaseModelStub:
    def __init__(self, **kwargs):
        self.__dict__.update(kwargs)


pydantic.BaseModel = _BaseModelStub
sys.modules.setdefault("pydantic", pydantic)

playwright = types.ModuleType("playwright")
sync_api = types.ModuleType("playwright.sync_api")
sync_api.Error = type("Error", (Exception,), {})
sync_api.TimeoutError = type("TimeoutError", (Exception,), {})
sync_api.sync_playwright = lambda: None
playwright.sync_api = sync_api
sys.modules.setdefault("playwright", playwright)
sys.modules.setdefault("playwright.sync_api", sync_api)

protected_token = types.ModuleType("protected_token")
protected_token.load_worker_token = lambda: TOKEN
protected_token.state_dir_from_argv = lambda *_a, **_k: "C:\\state"
sys.modules.setdefault("protected_token", protected_token)

import main as worker  # noqa: E402


class WorkerControlTest(unittest.TestCase):
    def setUp(self):
        with worker._CONTROL_LOCK:
            worker._WORKER_STATE = "accepting"
            worker._IN_FLIGHT = 0
            worker._CONTROL_SERVER = None
        self._baseline_threads = set(t.ident for t in threading.enumerate())

    def tearDown(self):
        # No test may leave a background thread running.
        self.assertEqual(
            set(t.ident for t in threading.enumerate()),
            self._baseline_threads,
            "test left a background thread running",
        )

    def _task(self):
        return worker.TaskRequest(url="https://example.test")

    def test_exit_before_drain_is_rejected(self):
        with self.assertRaises(FakeHTTPException) as ctx:
            worker.control_exit(fastapi.BackgroundTasks(), TOKEN)
        self.assertEqual(ctx.exception.status_code, 409)

    def test_unauthorized_exit_is_rejected(self):
        with worker._CONTROL_LOCK:
            worker._WORKER_STATE = "drained"
        with self.assertRaises(FakeHTTPException) as ctx:
            worker.control_exit(fastapi.BackgroundTasks(), "wrong-token")
        self.assertEqual(ctx.exception.status_code, 401)

    def test_drain_closes_admission_without_hanging(self):
        result = worker.control_drain(TOKEN)
        self.assertEqual(result["state"], "drained")
        self.assertFalse(result["admission_open"])
        with self.assertRaises(FakeHTTPException) as ctx:
            worker.run_task(self._task(), TOKEN)
        self.assertEqual(ctx.exception.status_code, 503)

    def test_status_responsive_during_and_after_drain(self):
        with worker._CONTROL_LOCK:
            worker._WORKER_STATE = "draining"
            worker._IN_FLIGHT = 1
        during = worker.control_snapshot()
        self.assertEqual(during["state"], "draining")
        self.assertEqual(during["in_flight"], 1)
        with worker._CONTROL_LOCK:
            worker._IN_FLIGHT = 0
        after = worker.control_drain(TOKEN)
        self.assertEqual(after["state"], "drained")
        self.assertEqual(worker.control_snapshot()["state"], "drained")

    def test_repeated_drain_requests_are_idempotent(self):
        first = worker.control_drain(TOKEN)
        second = worker.control_drain(TOKEN)
        self.assertEqual(first["state"], "drained")
        self.assertEqual(second["state"], "drained")
        self.assertEqual(worker.control_snapshot()["in_flight"], 0)

    def test_exit_after_drain_is_idempotent(self):
        with worker._CONTROL_LOCK:
            worker._WORKER_STATE = "drained"
        first = worker.control_exit(fastapi.BackgroundTasks(), TOKEN)
        second = worker.control_exit(fastapi.BackgroundTasks(), TOKEN)
        self.assertEqual(first["status"], "exiting")
        self.assertEqual(second["status"], "exiting")
        self.assertTrue(second["idempotent"])
        self.assertEqual(worker.control_snapshot()["state"], "exit_requested")

    def test_exit_before_in_flight_tasks_finish_is_rejected(self):
        with worker._CONTROL_LOCK:
            worker._WORKER_STATE = "draining"
            worker._IN_FLIGHT = 1
        with self.assertRaises(FakeHTTPException) as ctx:
            worker.control_exit(fastapi.BackgroundTasks(), TOKEN)
        self.assertEqual(ctx.exception.status_code, 409)

    def test_successful_task_increments_and_decrements_once(self):
        observed = []
        original = worker._execute_task

        def observe(_req):
            observed.append(worker._IN_FLIGHT)
            return "ok"

        worker._execute_task = observe
        try:
            result = worker.run_task(self._task(), TOKEN)
            self.assertEqual(result, "ok")
            self.assertEqual(observed, [1])
            self.assertEqual(worker._IN_FLIGHT, 0)
        finally:
            worker._execute_task = original

    def test_task_exception_decrements_exactly_once(self):
        original = worker._execute_task
        worker._execute_task = lambda _req: (_ for _ in ()).throw(RuntimeError("boom"))
        try:
            with self.assertRaises(RuntimeError):
                worker.run_task(self._task(), TOKEN)
            self.assertEqual(worker._IN_FLIGHT, 0)
            # A second forced release would make it negative; verify it does not
            # occur naturally by running a successful task afterwards.
            worker._execute_task = lambda _req: "ok"
            worker.run_task(self._task(), TOKEN)
            self.assertEqual(worker._IN_FLIGHT, 0)
        finally:
            worker._execute_task = original

    def test_concurrent_status_and_drain_do_not_deadlock(self):
        gate = threading.Event()
        errors = []

        def status_reader():
            gate.wait(2)
            try:
                for _ in range(50):
                    worker.control_snapshot()
            except Exception as exc:  # pragma: no cover - failure evidence
                errors.append(exc)

        thread = threading.Thread(target=status_reader, name="status-reader")
        thread.start()
        gate.set()
        result = worker.control_drain(TOKEN)
        thread.join(timeout=2)
        self.assertFalse(thread.is_alive())
        self.assertEqual(errors, [])
        self.assertEqual(result["state"], "drained")

    def test_concurrent_admission_and_drain_cannot_admit_after_drain(self):
        admitted = []
        errors = []
        gate = threading.Event()
        original = worker._execute_task

        def task(_req):
            gate.wait(2)
            admitted.append(True)
            return "ok"

        worker._execute_task = task
        thread = None
        try:
            thread = threading.Thread(
                target=lambda: worker.run_task(self._task(), TOKEN),
                name="task",
            )
            thread.start()
            worker.control_drain(TOKEN)  # closes admission while task waits
            gate.set()
            thread.join(timeout=2)
            self.assertFalse(thread.is_alive())
            self.assertEqual(admitted, [True], "admitted before drain may finish")
            with self.assertRaises(FakeHTTPException) as ctx:
                worker.run_task(self._task(), TOKEN)
            self.assertEqual(ctx.exception.status_code, 503)
        finally:
            gate.set()
            if thread is not None and thread.is_alive():
                thread.join(timeout=2)
            worker._execute_task = original
            self.assertEqual(errors, [])

    def test_diagnostic_echo_requires_auth(self):
        req = worker.DiagnosticEchoRequest(marker="phase2g", nonce="n1")
        with self.assertRaises(FakeHTTPException) as ctx:
            worker.diagnostic_echo(req, "wrong-token")
        self.assertEqual(ctx.exception.status_code, 401)

    def test_diagnostic_echo_rejects_invalid_marker(self):
        req = worker.DiagnosticEchoRequest(marker="../bad", nonce="n1")
        with self.assertRaises(FakeHTTPException) as ctx:
            worker.diagnostic_echo(req, TOKEN)
        self.assertEqual(ctx.exception.status_code, 400)

    def test_diagnostic_echo_returns_validated_marker(self):
        req = worker.DiagnosticEchoRequest(marker="phase2g-marker_1:ok", nonce="nonce-1")
        res = worker.diagnostic_echo(req, TOKEN)
        self.assertEqual(res["status"], "ok")
        self.assertEqual(res["marker"], "phase2g-marker_1:ok")
        self.assertEqual(res["nonce"], "nonce-1")
        self.assertEqual(res["worker"], worker.WORKER_NAME)
        self.assertEqual(res["version"], worker.WORKER_VERSION)
        self.assertIsInstance(res["pid"], int)
        self.assertIsInstance(res["ts"], int)

    def test_diagnostic_echo_does_not_change_drain_state(self):
        with worker._CONTROL_LOCK:
            worker._WORKER_STATE = "drained"
            worker._IN_FLIGHT = 0
        req = worker.DiagnosticEchoRequest(marker="m1", nonce="n1")
        res = worker.diagnostic_echo(req, TOKEN)
        self.assertEqual(res["status"], "ok")
        snap = worker.control_snapshot()
        self.assertEqual(snap["state"], "drained")
        self.assertEqual(snap["in_flight"], 0)


if __name__ == "__main__":
    unittest.main()
