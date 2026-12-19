# Stage G — IPC Remediation

Date: 2026-11-29

## Verified defect

`runtime_config_dispatch()` in `runtime-manager/src/server.rs` called
`current_ports(config)` solely to build the optional `worker_url`. That helper
takes `config.orchestrator.lock()`, which the Start coordinator holds while
performing blocking readiness probes. The managed Laravel bootstrap therefore
waited on the lifecycle lock during its protected-pipe requests; PHP's
`readExact` loop had no bound, so it spun until `max_execution_time` and
returned a 500. See `Stage-G-Blocker-Root-Cause-Analysis.md`.

## Source changes (project root only)

### `runtime-manager/src/server.rs`

- Added `registered_worker_url(config: &WorkerConfig) -> String`, which derives
  the loopback worker URL from `config.registry.registered_identity(
  &IdentityRole::PythonWorker).expected_port`.
- `runtime_config_dispatch` now uses that function instead of
  `current_ports(config)`. The control pipe, authorization, challenge handling,
  replay cache and DPAPI delivery are unchanged.
- Cold-start semantics preserved: before the Python worker is registered the
  URL is empty; `RuntimeConfigClient::validate` treats an empty worker pair as
  absent.
- Added unit test
  `registered_worker_url_uses_registry_without_orchestrator_lock`, which also
  holds the orchestrator mutex while calling the function.

Reason for each change: remove the only lock dependency from the protected
config path; do not weaken SID/process authorization; do not invent a worker
port.

### `backend/app/Services/RuntimeConfigClient.php`

- `readExact` now has a bounded 5-second deadline. A silent stream retries with
  a 10 ms pause and fails with fixed code `RUNTIME_CONFIG_TIMEOUT`; a stream
  timeout also maps to that code; a genuine EOF keeps the original
  `RUNTIME_CONFIG_UNAVAILABLE` code; a failed `fread` keeps that code too.
- The earlier cold-start fix remains: empty `worker_url`/`worker_token` are
  normalised to `null` instead of being validated as a malformed non-empty
  pair.

Reason: prevent an unbounded `fread` spin from hiding the real latency as an
opaque readiness timeout, while preserving fixed, log-safe failure codes.

### `backend/tests/Unit/RuntimeDatabaseConfigTest.php`

Added:
- `test_empty_worker_pair_is_treated_as_absent`
- `test_partial_worker_pair_is_treated_as_absent`
- `test_invalid_non_empty_worker_pair_still_fails_closed`
- `test_read_exact_fails_closed_on_stalled_pipe`

No expected behavior was relaxed: a non-empty invalid worker pair still throws
`RUNTIME_CONFIG_INVALID`.

## Test results

```
cargo test --release --lib
test result: ok. 582 passed; 0 failed; 0 ignored; 0 measured
focused: server::tests::registered_worker_url_uses_registry_without_orchestrator_lock ... ok

php -d opcache.enable_cli=0 vendor/bin/phpunit --filter RuntimeDatabaseConfigTest
OK (12 tests, 36 assertions)
```

Full Rust lib suite and the focused PHP suite were run after the final edits.

## Compatibility / security

- APPLYRM2 wire format unchanged; no stale response reuse introduced.
- SID and process-identity authorization on the AppKey pipe unchanged.
- No secret is written to logs; all diagnostic codes are fixed identifiers.
- No dependency added; no arbitrary timeout extension used to mask failure.

---

## Addendum — remaining cold-start fixes (same date)

- untime-manager/src/laravel_probe.rs: a zero-byte Vite CSS entry is now
  accepted (with correct content type), while an empty JavaScript entry still
  fails with laravel_asset_invalid. Tests: empty_css_entry_is_accepted,
  empty_javascript_entry_is_rejected.
- untime-manager/src/server.rs: pp_key_caller_identities() now returns
  LaravelListener, LaravelQueue and LaravelScheduler identities; every
  authorization still runs the mandatory SID check. Test:
  pp_key_caller_identities_include_all_supervised_php_roles.
- untime-manager/src/start_lifecycle.rs: identity is registered before
  identity_settle_ms so a supervised PHP child fetching protected config is
  not rejected as unregistered.
- untime-manager/src/service_spec.rs: Python worker is launched with the
  absolute launcher.py path instead of -m launcher. Test:
  worker_launcher_is_referenced_by_absolute_script_path.
- worker/launcher.py: inserts its own directory into sys.path because the
  packaged embedded Python has `#import site` in python312._pth.

Final cargo test --release --lib: **586 passed, 0 failed**.
