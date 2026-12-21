"""Mocked tests for single-click runtime orchestration.

No real MariaDB, Laravel, worker or port 3306 connection is used.
"""

import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import runtime_orchestrator as ro


class FakeProcess:
    counter = 4000

    def __init__(self):
        FakeProcess.counter += 1
        self.pid = FakeProcess.counter

    def terminate(self):
        return None


def make_orchestrator(root: Path) -> ro.Orchestrator:
    orchestrator = ro.Orchestrator(root / "install", root / "userdata")
    return orchestrator


class RuntimeDataSeparationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.orchestrator = make_orchestrator(self.root)

    def tearDown(self):
        self.temp.cleanup()

    def test_runtime_paths_are_under_user_data_not_install(self):
        paths = self.orchestrator.runtime_data_paths()
        for name, path in paths.items():
            self.assertTrue(path.is_absolute(), name)
            self.assertTrue(str(path).startswith(str(self.orchestrator.user_data_root)), name)
            self.assertFalse(str(path).startswith(str(self.orchestrator.install_root)), name)

    def test_prepare_directories_writes_only_outside_install_root(self):
        paths = self.orchestrator.paths()
        self.orchestrator.prepare_directories(paths)
        for directory in self.orchestrator.runtime_data_paths().values():
            self.assertTrue(directory.is_dir(), str(directory))
        install_backend = self.orchestrator.install_root / "app" / "backend"
        self.assertFalse(install_backend.exists(), "install tree was mutated")
        self.assertFalse((install_backend / "storage").exists())
        self.assertFalse((install_backend / "bootstrap" / "cache").exists())

    def test_laravel_environment_contains_framework_path_overrides(self):
        env = self.orchestrator.laravel_path_environment()
        storage = str(self.orchestrator.user_data_root / "storage")
        self.assertEqual(env["LARAVEL_STORAGE_PATH"], storage)
        self.assertEqual(env["VIEW_COMPILED_PATH"], str(self.orchestrator.user_data_root / "storage" / "framework" / "views"))
        self.assertEqual(env["APPLYMATE_USER_DATA_ROOT"], str(self.orchestrator.user_data_root))
        for key in ("APP_CONFIG_CACHE", "APP_SERVICES_CACHE", "APP_PACKAGES_CACHE", "APP_ROUTES_CACHE", "APP_EVENTS_CACHE"):
            self.assertIn("bootstrap", env[key], key)
            self.assertTrue(env[key].endswith(".php"), key)

    def test_verbatim_roots_are_normalized_to_drive_paths(self):
        orchestrator = ro.Orchestrator(
            self.root / "install",
            Path(r"\\?\C:\Temp\ApplyMateData"),
            Path(r"\\?\C:\Temp\ApplyMateData\runtime-state"),
        )

        self.assertEqual(str(orchestrator.user_data_root), r"C:\Temp\ApplyMateData")
        self.assertEqual(str(orchestrator.state_dir), r"C:\Temp\ApplyMateData\runtime-state")

        env = orchestrator.laravel_path_environment()
        for key, value in env.items():
            self.assertFalse(value.startswith("\\\\?\\"), key)
        self.assertEqual(
            env["APP_PACKAGES_CACHE"],
            r"C:\Temp\ApplyMateData\bootstrap\cache\packages.php",
        )

    def test_path_environment_does_not_contain_secrets(self):
        env = self.orchestrator.laravel_path_environment()
        for key, value in env.items():
            self.assertNotIn("TOKEN", key.upper())
            self.assertNotIn("PASSWORD", key.upper())
            self.assertNotIn("SECRET", key.upper())
            for word in ("token", "password", "secret", "apikey"):
                self.assertNotIn(word, value.lower())


class PortSelectionTests(unittest.TestCase):
    def test_non_3306_port_selection(self):
        # Even if 3306 reports free, it must never be selected.
        port = ro.select_port(range(3300, 3310), is_free=lambda p: True)
        self.assertNotEqual(port, 3306)
        self.assertEqual(port, 3300)

    def test_port_collision_handling(self):
        busy = {3307, 3308}
        port = ro.select_port(ro.MARIADB_PORTS, is_free=lambda p: p not in busy)
        self.assertEqual(port, 3309)

    def test_no_free_port_is_bounded_failure(self):
        with self.assertRaises(ro.StartupError):
            ro.select_port(ro.MARIADB_PORTS, is_free=lambda p: False)

    def test_no_accidental_connection_to_3306(self):
        self.assertFalse(ro.port_free(3306))
        self.assertFalse(ro.port_listening(3306))
        with self.assertRaises(ro.StartupError):
            ro.mariadb_client_args(3306)

    def test_client_and_server_port_consistency(self):
        config = ro.build_mariadb_config(3313, Path(r"C:\app"), Path(r"C:\data"))
        server_section, client_section = config.split("[client]")
        self.assertIn("port=3313", server_section)
        self.assertIn("port=3313", client_section)
        self.assertIn("protocol=tcp", client_section)
        self.assertIn("host=127.0.0.1", client_section)
        self.assertIn("bind-address=127.0.0.1", server_section)
        args = ro.mariadb_client_args(3313)
        self.assertIn("--port=3313", args)
        self.assertIn("--host=127.0.0.1", args)
        self.assertIn("--protocol=tcp", args)

    def test_config_rejects_forbidden_or_foreign_port(self):
        for port in (3306, 8000, 3400):
            with self.assertRaises(ro.StartupError):
                ro.build_mariadb_config(port, Path(r"C:\app"), Path(r"C:\data"))


class StartupOrderTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.orchestrator = make_orchestrator(self.root)
        (self.orchestrator.state_dir).mkdir(parents=True, exist_ok=True)
        (self.orchestrator.state_dir / "install.id").write_text("install_id=0123456789abcdef\n")
        self.calls = []

    def tearDown(self):
        self.temp.cleanup()

    def _install_paths(self):
        for key, rel in {
            "php": "runtime/php/php.exe", "server": "runtime/mariadb/bin/mysqld.exe",
            "client": "runtime/mariadb/bin/mariadb.exe", "python": "runtime/python/python.exe",
            "helper": "ApplyMate.RuntimeManager.exe",
        }.items():
            target = self.orchestrator.install_root / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(b"x")
        for rel in ("app/backend", "app/worker"):
            (self.orchestrator.install_root / rel).mkdir(parents=True, exist_ok=True)

    def test_laravel_and_worker_startup_ordering(self):
        self._install_paths()

        def fake(component, fn):
            def wrapper(*args):
                self.calls.append(component)
                return fn(*args)
            return wrapper

        with mock.patch.object(self.orchestrator, "start_helper", side_effect=fake("helper", lambda *a: 0)), \
             mock.patch.object(self.orchestrator, "ensure_database"), \
             mock.patch.object(self.orchestrator, "migrate_if_required"), \
             mock.patch.object(self.orchestrator, "start_mariadb", side_effect=fake("mariadb", lambda *a: 1)), \
             mock.patch.object(self.orchestrator, "start_laravel", side_effect=fake("laravel", lambda *a: 2)), \
             mock.patch.object(self.orchestrator, "start_worker", side_effect=fake("worker", lambda *a: 3)), \
             mock.patch.object(self.orchestrator, "start_queue_worker", side_effect=fake("queue", lambda *a: 4)), \
             mock.patch.object(self.orchestrator, "start_scheduler", side_effect=fake("scheduler", lambda *a: 5)):
            self.assertEqual(self.orchestrator.start(skip_frontend=False), 0)
        self.assertEqual(self.calls, ["helper", "mariadb", "laravel", "worker", "queue", "scheduler"])

    def test_frontend_readiness_is_reported_after_all_components(self):
        self._install_paths()
        self.orchestrator.pids = {"laravel_port": 8085}
        self.orchestrator.save_pids()
        with mock.patch.object(self.orchestrator, "start_helper", return_value=0), \
             mock.patch.object(self.orchestrator, "ensure_database") as ensure_db, \
             mock.patch.object(self.orchestrator, "migrate_if_required"), \
             mock.patch.object(self.orchestrator, "start_mariadb", return_value=1), \
             mock.patch.object(self.orchestrator, "start_laravel", return_value=2), \
             mock.patch.object(self.orchestrator, "start_worker", return_value=3), \
             mock.patch.object(self.orchestrator, "start_queue_worker", return_value=4), \
             mock.patch.object(self.orchestrator, "start_scheduler", return_value=5):
            self.orchestrator.start()
        frontend = self.orchestrator.status.components["frontend"]
        self.assertEqual(frontend["state"], ro.RUNNING)
        self.assertIn("8085", frontend["message"])

    def test_failure_marks_blocked_components_without_infinite_loop(self):
        self._install_paths()
        with mock.patch.object(self.orchestrator, "start_helper", return_value=0), \
             mock.patch.object(self.orchestrator, "ensure_database") as ensure_db, \
             mock.patch.object(self.orchestrator, "migrate_if_required"), \
             mock.patch.object(self.orchestrator, "start_mariadb", return_value=1), \
             mock.patch.object(self.orchestrator, "start_laravel",
                               side_effect=ro.StartupError("laravel_readiness_timeout")), \
             mock.patch.object(self.orchestrator, "start_worker") as worker:
            self.assertEqual(self.orchestrator.start(), 2)
        worker.assert_not_called()
        queue = self.orchestrator.status.components["queue_worker"]
        self.assertEqual(queue["state"], ro.FAILED)
        components = self.orchestrator.status.components
        self.assertEqual(components["laravel_api"]["state"], ro.FAILED)
        self.assertEqual(components["python_worker"]["state"], ro.FAILED)

    def test_missing_runtime_directory_fails_closed(self):
        self.assertEqual(self.orchestrator.start(), 2)
        self.assertEqual(self.orchestrator.status.components["runtime_manager"]["state"], ro.FAILED)
        self.assertIn("missing_", self.orchestrator.status.components["runtime_manager"]["message"])

    def test_first_run_required_without_identity(self):
        (self.orchestrator.state_dir / "install.id").unlink()
        with self.assertRaises(ro.StartupError):
            self.orchestrator.ensure_identity()

    def test_first_run_bootstraps_once_and_never_reinitializes(self):
        self._install_paths()
        install_file = self.orchestrator.state_dir / "install.id"
        install_file.unlink()
        written = []

        def fake_run(command, **kwargs):
            written.append(command)
            install_file.write_text("install_id=0123456789abcdef\n")
            return mock.Mock(returncode=0)

        with mock.patch.object(ro.subprocess, "run", side_effect=fake_run), \
             mock.patch.object(ro, "port_free", return_value=True):
            identity = self.orchestrator.ensure_identity(self.orchestrator.paths())
        self.assertEqual(identity, "0123456789abcdef")
        self.assertEqual(len(written), 1)
        self.assertIn("first-run", written[0])
        self.assertIn("--execute", written[0])
        # First-run config must be helper-compatible: one `port` key only.
        config = (self.orchestrator.user_data_root / "mariadb" / "my.ini").read_text()
        self.assertIn("port=3313", config.split("[client]")[0])
        self.assertNotIn("port=", config.split("[client]")[1])
        # Runtime config pins both sections to the same explicit port.
        runtime = ro.build_mariadb_config(3313, self.orchestrator.install_root,
                                         self.orchestrator.user_data_root)
        self.assertIn("port=3313", runtime.split("[client]")[0])
        self.assertIn("port=3313", runtime.split("[client]")[1])

        # Second call is a pure read: the helper is never invoked again.
        with mock.patch.object(ro.subprocess, "run") as rerun:
            self.assertEqual(self.orchestrator.ensure_identity(self.orchestrator.paths()),
                             "0123456789abcdef")
        rerun.assert_not_called()


class PhpExtensionArgsTests(unittest.TestCase):
    def test_helper_returns_only_extension_dir_to_avoid_duplicate_modules(self):
        php = Path(r"C:\ApplyMate\runtime\php\php.exe")
        args = ro.php_extension_args(php)
        self.assertEqual(args, ["-d", "extension_dir=" + str(php.parent / "ext")])
        self.assertIn("mbstring", ro.PHP_EXTERNAL_EXTENSIONS)
        self.assertIn("curl", ro.PHP_EXTERNAL_EXTENSIONS)

    def test_laravel_args_raise_upload_limits_for_source_import(self):
        php = Path(r"C:\ApplyMate\runtime\php\php.exe")
        args = ro.php_laravel_args(php)
        self.assertEqual(args[:2], ["-d", "opcache.enable_cli=0"])
        for key, value in [
            ("upload_max_filesize", "10M"),
            ("post_max_size", "12M"),
            ("memory_limit", "256M"),
            ("max_execution_time", "120"),
            ("max_input_time", "120"),
        ]:
            self.assertIn(f"{key}={value}", args)

    def test_long_running_cli_args_disable_execution_time_cap(self):
        php = Path(r"C:\ApplyMate\runtime\php\php.exe")
        args = ro.php_laravel_args(php, long_running=True)
        self.assertIn("max_execution_time=0", args)
        self.assertNotIn("max_execution_time=120", args)
        self.assertIn("max_input_time=120", args)


class LaravelLaunchTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.orchestrator = make_orchestrator(self.root)
        self.orchestrator.pids["mariadb_port"] = 3313
        self.paths = self.orchestrator.paths()
        self.paths["backend"].mkdir(parents=True, exist_ok=True)

    def tearDown(self):
        self.temp.cleanup()

    def test_launch_sets_extension_directory_and_limits(self):
        with mock.patch.object(self.orchestrator, "owned", return_value=None), \
             mock.patch.object(ro, "select_port", return_value=8080), \
             mock.patch.object(ro.subprocess, "Popen", return_value=FakeProcess()) as popen, \
             mock.patch.object(ro, "process_start_time", return_value=777000), \
             mock.patch.object(ro, "wait_http", return_value=True):
            self.orchestrator.start_laravel(self.paths)
        args = popen.call_args[0][0]
        self.assertEqual(args[0], str(self.paths["php"]))
        self.assertIn("extension_dir=" + str(self.paths["php"].parent / "ext"), args)
        self.assertNotIn("extension=mbstring", args)
        for key_value in ("upload_max_filesize=10M", "post_max_size=12M"):
            self.assertIn(key_value, args)
            self.assertLess(args.index(key_value), args.index("-S"))
        self.assertEqual(args[args.index("-S") + 1], "127.0.0.1:8080")


class StatusMergeTests(unittest.TestCase):
    def test_partial_update_preserves_other_components(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "startup-status.json"
            first = ro.Status(path)
            first.set("laravel_api", ro.RUNNING, "healthy on 127.0.0.1:8080")
            first.set("mariadb", ro.RUNNING, "10.11.20-MariaDB on 127.0.0.1:3313")

            second = ro.Status(path)
            second.set("queue_worker", ro.RUNNING, "artisan queue:work")

            merged = ro.Status(path).components
            self.assertEqual(merged["queue_worker"]["state"], ro.RUNNING)
            self.assertEqual(merged["laravel_api"], {"state": ro.RUNNING, "message": "healthy on 127.0.0.1:8080"})
            self.assertEqual(merged["mariadb"]["state"], ro.RUNNING)
            self.assertEqual(merged["scheduler"]["state"], ro.WAITING)


class QueueAndSchedulerLaunchTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.orchestrator = make_orchestrator(self.root)
        self.orchestrator.pids["mariadb_port"] = 3313
        self.paths = self.orchestrator.paths()
        self.paths["backend"].mkdir(parents=True, exist_ok=True)

    def tearDown(self):
        self.temp.cleanup()

    def _launch(self, method):
        with mock.patch.object(self.orchestrator, "owned", return_value=None), \
             mock.patch.object(ro.subprocess, "Popen", return_value=FakeProcess()) as popen, \
             mock.patch.object(ro, "process_start_time", return_value=777000), \
             mock.patch.object(self.orchestrator, "wait_child_stable", return_value=True):
            method(self.paths)
        return popen

    def test_queue_worker_runs_artisan_queue_work_with_laravel_environment(self):
        popen = self._launch(self.orchestrator.start_queue_worker)
        args = popen.call_args[0][0]
        self.assertEqual(args[0], str(self.paths["php"]))
        self.assertIn("artisan", args)
        self.assertIn("queue:work", args)
        self.assertIn("database", args)
        self.assertIn("max_execution_time=0", args)
        self.assertIn("upload_max_filesize=10M", args)
        self.assertIn("post_max_size=12M", args)
        env = popen.call_args[1]["env"]
        self.assertEqual(env["DB_DATABASE"], "applymate")
        self.assertEqual(env["DB_PORT"], "3313")
        self.assertEqual(env["APPLYMATE_INSTALL_ROOT"], str(self.orchestrator.install_root))
        self.assertEqual(popen.call_args[1]["cwd"], str(self.paths["backend"]))
        self.assertEqual(self.orchestrator.status.components["queue_worker"]["state"], ro.RUNNING)

    def test_scheduler_runs_schedule_work(self):
        popen = self._launch(self.orchestrator.start_scheduler)
        args = popen.call_args[0][0]
        self.assertIn("artisan", args)
        self.assertIn("schedule:work", args)
        self.assertIn("max_execution_time=0", args)
        self.assertEqual(self.orchestrator.status.components["scheduler"]["state"], ro.RUNNING)

    def test_unstable_queue_worker_is_terminated_and_fails(self):
        with mock.patch.object(self.orchestrator, "owned", return_value=None), \
             mock.patch.object(ro.subprocess, "Popen", return_value=FakeProcess()), \
             mock.patch.object(ro, "process_start_time", return_value=777000), \
             mock.patch.object(self.orchestrator, "wait_child_stable", return_value=False), \
             mock.patch.object(self.orchestrator, "terminate_owned", return_value=True) as terminate:
            with self.assertRaises(ro.StartupError):
                self.orchestrator.start_queue_worker(self.paths)
        terminate.assert_called_once()


class LaravelMigrationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.orchestrator = make_orchestrator(self.root)
        self.orchestrator.pids["mariadb_port"] = 3313
        self.paths = self.orchestrator.paths()
        self.paths["backend"].mkdir(parents=True, exist_ok=True)

    def tearDown(self):
        self.temp.cleanup()

    def test_migration_uses_extension_dir_and_disables_execution_time_cap(self):
        check = mock.Mock(returncode=0, stdout="0\n")
        completed = mock.Mock(returncode=0, stdout="", stderr="")
        with mock.patch.object(ro, "query_mariadb", return_value=check), \
             mock.patch.object(ro.subprocess, "run", return_value=completed) as run:
            self.assertTrue(self.orchestrator.migrate_if_required(self.paths))
        args = run.call_args[0][0]
        self.assertEqual(args[0], str(self.paths["php"]))
        self.assertIn("extension_dir=" + str(self.paths["php"].parent / "ext"), args)
        self.assertNotIn("extension=mbstring", args)
        self.assertIn("max_execution_time=0", args)
        for key_value in ("upload_max_filesize=10M", "post_max_size=12M"):
            self.assertIn(key_value, args)
            self.assertLess(args.index(key_value), args.index("artisan"))
        self.assertEqual(run.call_args[1]["cwd"], str(self.paths["backend"]))

    def test_migration_runs_on_existing_database_too(self):
        # Regression: an existing database (migrations table present) must
        # still receive pending migrations, or new code queries columns
        # that do not exist yet (e.g. soft-delete deleted_at).
        check = mock.Mock(returncode=0, stdout="1\n")
        completed = mock.Mock(returncode=0, stdout="", stderr="")
        with mock.patch.object(ro, "query_mariadb", return_value=check), \
             mock.patch.object(ro.subprocess, "run", return_value=completed) as run:
            self.assertTrue(self.orchestrator.migrate_if_required(self.paths))
        args = run.call_args[0][0]
        self.assertIn("artisan", args)
        self.assertIn("migrate", args)

    def test_stale_bootstrap_cache_is_cleared_before_migration(self):
        # Regression: persistent user-data caches generated by an older
        # vendor tree must not break boot after an upgrade removes packages.
        cache = self.orchestrator.runtime_data_paths()["bootstrap_cache"]
        cache.mkdir(parents=True, exist_ok=True)
        stale = [cache / name for name in ("packages.php", "services.php", "config.php")]
        for path in stale:
            path.write_text("<?php return [];", encoding="utf-8")
        keep = cache / "unrelated.txt"
        keep.write_text("keep", encoding="utf-8")
        check = mock.Mock(returncode=0, stdout="1\n")
        completed = mock.Mock(returncode=0, stdout="", stderr="")
        with mock.patch.object(ro, "query_mariadb", return_value=check), \
             mock.patch.object(ro.subprocess, "run", return_value=completed):
            self.assertTrue(self.orchestrator.migrate_if_required(self.paths))
        for path in stale:
            self.assertFalse(path.exists(), path.name)
        self.assertTrue(keep.exists())


class MariaDbStartupTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.orchestrator = make_orchestrator(self.root)
        self.paths = {
            "server": self.orchestrator.install_root / "runtime/mariadb/bin/mysqld.exe",
            "client": self.orchestrator.install_root / "runtime/mariadb/bin/mariadb.exe",
        }

    def tearDown(self):
        self.temp.cleanup()

    def test_mariadb_automatic_startup(self):
        with mock.patch.object(ro, "select_port", return_value=3311), \
             mock.patch.object(ro, "verify_mariadb_server", return_value="10.11.20"), \
             mock.patch.object(ro.subprocess, "Popen", return_value=FakeProcess()) as popen, \
             mock.patch.object(ro, "process_start_time", return_value=777000), \
             mock.patch.object(ro, "wait_mariadb", return_value="10.11.20-MariaDB"):
            pid = self.orchestrator.start_mariadb(self.paths)
        self.assertGreater(pid, 0)
        args = popen.call_args[0][0]
        self.assertIn("--defaults-file=" + str(self.orchestrator.user_data_root / "mariadb" / "my.ini"), args)
        self.assertEqual(self.orchestrator.pids["mariadb_port"], 3311)
        self.assertEqual(self.orchestrator.pids["mariadb_start"], 777000)
        self.assertEqual(self.orchestrator.status.components["mariadb"]["state"], ro.RUNNING)

    def test_test_only_port_override_is_used_while_production_default_stays_3313(self):
        overridden = ro.Orchestrator(self.root / "install", self.root / "userdata", mariadb_port=3317)
        with mock.patch.object(ro, "verify_mariadb_server", return_value="10.11.20"), \
             mock.patch.object(ro.subprocess, "Popen", return_value=FakeProcess()), \
             mock.patch.object(ro, "process_start_time", return_value=777001), \
             mock.patch.object(ro, "wait_mariadb", return_value="10.11.20-MariaDB"):
            overridden.start_mariadb(self.paths)
        self.assertEqual(overridden.pids["mariadb_port"], 3317)
        config = (self.orchestrator.user_data_root / "mariadb" / "my.ini").read_text(encoding="ascii")
        self.assertIn("port=3317", config.split("[client]")[0])

    def test_database_readiness_timeout(self):
        with mock.patch.object(ro, "select_port", return_value=3311), \
             mock.patch.object(ro, "verify_mariadb_server", return_value="10.11.20"), \
             mock.patch.object(ro.subprocess, "Popen", return_value=FakeProcess()), \
             mock.patch.object(ro, "process_start_time", return_value=777002), \
             mock.patch.object(self.orchestrator, "shutdown_mariadb", return_value=True) as shutdown, \
             mock.patch.object(ro, "wait_mariadb", return_value=None):
            with self.assertRaises(ro.StartupError) as caught:
                self.orchestrator.start_mariadb(self.paths)
        self.assertEqual(str(caught.exception), "mariadb_readiness_timeout")
        shutdown.assert_called_once()

    def test_wait_mariadb_is_bounded(self):
        clock = {"now": 0.0}

        def fake_monotonic():
            return clock["now"]

        def fake_sleep(seconds):
            clock["now"] += seconds

        with mock.patch.object(ro.time, "monotonic", side_effect=fake_monotonic), \
             mock.patch.object(ro.time, "sleep", side_effect=fake_sleep), \
             mock.patch.object(ro, "query_mariadb", side_effect=OSError("not ready")):
            result = ro.wait_mariadb(Path("mariadb.exe"), 3313, timeout=5)
        self.assertIsNone(result)
        self.assertGreaterEqual(clock["now"], 5)

    def test_locked_datadir_fails_fast_without_spawning(self):
        datadir = self.orchestrator.user_data_root / "database"
        datadir.mkdir(parents=True, exist_ok=True)
        (datadir / "HOST.pid").write_text("4242")
        with mock.patch.object(ro, "process_alive", return_value=True), \
             mock.patch.object(ro, "process_path", return_value=r"C:\old\mysql\bin\mysqld.exe"), \
             mock.patch.object(ro.subprocess, "Popen") as popen:
            with self.assertRaises(ro.StartupError) as caught:
                self.orchestrator.start_mariadb(self.paths)
        self.assertIn("database_locked_by_pid_4242", str(caught.exception))
        popen.assert_not_called()

    def test_duplicate_process_prevention_reuses_verified_instance(self):
        self.orchestrator.pids = {"mariadb": 777, "mariadb_start": 424242}
        with mock.patch.object(ro, "process_path", return_value=str(self.paths["server"])), \
             mock.patch.object(ro, "process_start_time", return_value=424242):
            self.assertEqual(self.orchestrator.owned("mariadb", self.paths["server"]), 777)
        with mock.patch.object(ro, "process_path", return_value=r"C:\other\mysqld.exe"):
            self.assertIsNone(self.orchestrator.owned("mariadb", self.paths["server"]))

    def test_restart_persistence_reloads_pids(self):
        self.orchestrator.state_dir.mkdir(parents=True, exist_ok=True)
        (self.orchestrator.state_dir / "pids.json").write_text(json.dumps({"mariadb": 123, "mariadb_port": 3310}))
        fresh = make_orchestrator(self.root)
        self.assertEqual(fresh.load_pids(), {"mariadb": 123, "mariadb_port": 3310})


class ShutdownTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.orchestrator = make_orchestrator(self.root)
        self.orchestrator.state_dir.mkdir(parents=True, exist_ok=True)
        self.paths = self.orchestrator.paths()
        self.orchestrator.pids = {
            "mariadb": 501, "mariadb_start": 1001,
            "php": 502, "php_start": 1002,
            "worker": 503, "worker_start": 1003,
        }
        self.orchestrator.save_pids()

    def tearDown(self):
        self.temp.cleanup()

    def test_graceful_shutdown_stops_only_verified_processes(self):
        verified = {501: str(self.paths["server"]), 502: str(self.paths["php"]),
                    503: r"C:\unrelated\python.exe"}
        starts = {501: 1001, 502: 1002, 503: 1003}
        alive = {501, 502, 503}

        def fake_path(pid):
            return verified.get(pid)

        def fake_start(pid):
            return starts.get(pid)

        def fake_terminate(pid):
            alive.discard(pid)
            return True

        def fake_mariadb(paths, port=None):
            alive.discard(501)
            return True

        with mock.patch.object(ro, "process_path", side_effect=fake_path), \
             mock.patch.object(ro, "process_start_time", side_effect=fake_start), \
             mock.patch.object(ro, "process_alive", side_effect=lambda pid: pid in alive), \
             mock.patch.object(ro, "terminate_process", side_effect=fake_terminate) as terminate, \
             mock.patch.object(self.orchestrator, "shutdown_mariadb", side_effect=fake_mariadb) as shutdown, \
             mock.patch.object(ro.time, "sleep"):
            self.assertEqual(self.orchestrator.stop(), 0)
        self.assertNotIn(501, alive)
        self.assertNotIn(502, alive)
        self.assertIn(503, alive)  # unrelated process never terminated
        self.assertFalse(self.orchestrator.pid_file.exists())
        shutdown.assert_called_once()
        terminate.assert_called_once_with(502)

    def test_protected_process_isolation_on_stop(self):
        self.orchestrator.pids = {"mariadb": 999}
        self.orchestrator.save_pids()
        with mock.patch.object(ro, "process_path", return_value=r"C:\xampp\mysql\bin\mysqld.exe"), \
             mock.patch.object(ro, "process_start_time", return_value=1), \
             mock.patch.object(ro, "terminate_process") as terminate, \
             mock.patch.object(self.orchestrator, "shutdown_mariadb") as shutdown:
            self.orchestrator.stop()
        terminate.assert_not_called()
        shutdown.assert_not_called()

    def test_mariadb_shutdown_uses_sql_command_and_never_terminates(self):
        admin = self.paths["client"].with_name("mariadb-admin.exe")
        admin.parent.mkdir(parents=True, exist_ok=True)
        admin.write_bytes(b"x")
        self.orchestrator.pids["mariadb_port"] = 3313
        completed = mock.Mock(returncode=0, stdout="", stderr="")
        with mock.patch.object(ro.subprocess, "run", return_value=completed) as run, \
             mock.patch.object(ro, "process_alive", return_value=False), \
             mock.patch.object(ro, "port_free", return_value=True), \
             mock.patch.object(ro, "terminate_process") as terminate:
            self.assertTrue(self.orchestrator.shutdown_mariadb(self.paths, 3313))
        command = run.call_args[0][0]
        self.assertIn("shutdown", command)
        self.assertIn("--port=3313", command)
        self.assertNotIn("taskkill", command)
        terminate.assert_not_called()

    def test_worker_graceful_exit_uses_dpapi_token_and_skips_termination(self):
        self.orchestrator.pids = {"worker": 503, "worker_start": 1003, "worker_port": 8100}
        alive = {503}
        calls = []

        class Response:
            status = 200

            def read(self):
                return b"{}"

            def __enter__(self):
                return self

            def __exit__(self, *args):
                return False

        def fake_urlopen(request, timeout=0):
            calls.append((request.full_url, request.get_header("X-worker-token")))
            if request.full_url.endswith("/control/exit"):
                alive.clear()
            return Response()

        with mock.patch.object(ro, "process_path", return_value=str(self.paths["python"])), \
             mock.patch.object(ro, "process_start_time", return_value=1003), \
             mock.patch.object(ro, "process_alive", side_effect=lambda pid: pid in alive), \
             mock.patch.object(self.orchestrator, "read_worker_token", return_value="worker-token"), \
             mock.patch.object(ro.urllib.request, "urlopen", side_effect=fake_urlopen), \
             mock.patch.object(ro.time, "sleep"), \
             mock.patch.object(self.orchestrator, "terminate_owned") as terminate:
            self.assertTrue(self.orchestrator.stop_worker(self.paths))
        self.assertEqual(
            [url for url, _ in calls],
            ["http://127.0.0.1:8100/control/drain", "http://127.0.0.1:8100/control/exit"],
        )
        self.assertTrue(all(token == "worker-token" for _, token in calls))
        terminate.assert_not_called()


class OwnershipRegressionTests(unittest.TestCase):
    """Phase 4/6 controls: junction identity, PID reuse, scoped cleanup."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.orchestrator = make_orchestrator(self.root)
        self.paths = self.orchestrator.paths()

    def tearDown(self):
        self.temp.cleanup()

    def test_junction_exposes_the_same_file_identity(self):
        real = self.root / "real-tree"
        real.mkdir()
        target = real / "mysqld.exe"
        target.write_bytes(b"binary")
        junction = self.root / "junction-tree"
        result = subprocess.run(
            ["cmd", "/c", "mklink", "/J", str(junction), str(real)],
            capture_output=True, text=True, check=False,
        )
        if result.returncode != 0:
            self.skipTest("junction creation unavailable: " + (result.stdout + result.stderr).strip())
        self.assertTrue(ro.same_path(junction / "mysqld.exe", target))
        self.assertFalse(ro.same_path(junction / "other.exe", target))

    def test_foreign_executable_is_not_owned(self):
        self.orchestrator.pids = {"mariadb": 601, "mariadb_start": 9001}
        with mock.patch.object(ro, "process_path", return_value=r"C:\foreign\mysqld.exe"), \
             mock.patch.object(ro, "process_start_time", return_value=9001):
            self.assertIsNone(self.orchestrator.owned("mariadb", self.paths["server"]))

    def test_verified_owned_process_is_reused(self):
        self.orchestrator.pids = {"mariadb": 602, "mariadb_start": 9002}
        with mock.patch.object(ro, "process_path", return_value=str(self.paths["server"])), \
             mock.patch.object(ro, "process_start_time", return_value=9002):
            self.assertEqual(self.orchestrator.owned("mariadb", self.paths["server"]), 602)

    def test_reused_pid_is_not_owned_or_terminated(self):
        self.orchestrator.pids = {"mariadb": 603, "mariadb_start": 9003}
        with mock.patch.object(ro, "process_path", return_value=str(self.paths["server"])), \
             mock.patch.object(ro, "process_start_time", return_value=9999), \
             mock.patch.object(ro, "terminate_process") as terminate:
            self.assertIsNone(self.orchestrator.owned("mariadb", self.paths["server"]))
            self.assertFalse(self.orchestrator.terminate_owned("mariadb", 603, self.paths["server"]))
        terminate.assert_not_called()

    def test_stale_pid_without_creation_time_is_never_owned(self):
        self.orchestrator.pids = {"mariadb": 604}
        with mock.patch.object(ro, "process_path", return_value=str(self.paths["server"])):
            self.assertIsNone(self.orchestrator.owned("mariadb", self.paths["server"]))

    def test_cleanup_stops_owned_mariadb_after_failed_laravel_start(self):
        self.orchestrator.pids = {"mariadb": 605, "mariadb_start": 9005}
        self.orchestrator.started_here = {"mariadb"}
        with mock.patch.object(ro, "process_path", return_value=str(self.paths["server"])), \
             mock.patch.object(ro, "process_start_time", return_value=9005), \
             mock.patch.object(ro, "process_alive", return_value=False), \
             mock.patch.object(self.orchestrator, "shutdown_mariadb", return_value=True) as shutdown:
            stopped = self.orchestrator.cleanup_started()
        self.assertEqual(stopped, ["mariadb"])
        shutdown.assert_called_once()
        self.assertNotIn("mariadb", self.orchestrator.pids)
        self.assertNotIn("mariadb_start", self.orchestrator.pids)

    def test_cleanup_never_stops_a_reused_process(self):
        self.orchestrator.pids = {"mariadb": 606, "mariadb_start": 9006}
        self.orchestrator.started_here = set()
        with mock.patch.object(self.orchestrator, "shutdown_mariadb") as shutdown, \
             mock.patch.object(self.orchestrator, "terminate_owned") as terminate:
            self.assertEqual(self.orchestrator.cleanup_started(), [])
        shutdown.assert_not_called()
        terminate.assert_not_called()

    def test_start_failure_invokes_scoped_cleanup(self):
        for key, rel in {
            "php": "runtime/php/php.exe", "server": "runtime/mariadb/bin/mysqld.exe",
            "client": "runtime/mariadb/bin/mariadb.exe", "python": "runtime/python/python.exe",
            "helper": "ApplyMate.RuntimeManager.exe",
        }.items():
            target = self.orchestrator.install_root / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(b"x")
        for rel in ("app/backend", "app/worker"):
            (self.orchestrator.install_root / rel).mkdir(parents=True, exist_ok=True)
        (self.orchestrator.state_dir).mkdir(parents=True, exist_ok=True)
        (self.orchestrator.state_dir / "install.id").write_text("install_id=0123456789abcdef\n")
        with mock.patch.object(self.orchestrator, "start_helper", return_value=0), \
             mock.patch.object(self.orchestrator, "start_mariadb", side_effect=ro.StartupError("mariadb_readiness_timeout")), \
             mock.patch.object(self.orchestrator, "cleanup_started") as cleanup:
            self.assertEqual(self.orchestrator.start(), 2)
        cleanup.assert_called_once()


class HmacTests(unittest.TestCase):
    def test_worker_start_passes_state_dir_not_secret(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        orchestrator = make_orchestrator(root)
        paths = {"python": root / "python.exe", "worker": root / "worker",
                 "helper": root / "ApplyMate.RuntimeManager.exe"}
        paths["worker"].mkdir(parents=True)
        orchestrator.installed_secret = lambda kind: 'x'
        with mock.patch.object(orchestrator, "ensure_worker_token", return_value=True), \
             mock.patch.object(ro, "select_port", return_value=8101), \
             mock.patch.object(ro, "process_start_time", return_value=8801), \
             mock.patch.object(ro.subprocess, "Popen", return_value=FakeProcess()) as popen, \
             mock.patch.object(ro, "wait_http", return_value=True):
            orchestrator.start_worker(paths)
        args = popen.call_args[0][0]
        self.assertIn("--state-dir", args)
        self.assertIn(str(orchestrator.state_dir), args)
        self.assertFalse(any("secret" in str(a).lower() for a in args))


if __name__ == "__main__":
    unittest.main()


