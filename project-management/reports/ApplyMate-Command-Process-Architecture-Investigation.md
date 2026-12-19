# ApplyMate Command Process Architecture Investigation

## Verified project root

`C:\xampp\htdocs\Laravel\ApplyMate`

Verified with `git rev-parse --show-toplevel`.

## Files inspected

- `runtime-manager/src/server.rs`
- `runtime-manager/src/service_spec.rs`
- `runtime-manager/src/start_lifecycle.rs`
- `runtime-manager/src/stop_lifecycle.rs`
- `runtime-manager/src/orchestration.rs`
- `runtime-manager/src/readiness.rs`
- `runtime-manager/src/process_registry.rs`
- `runtime-manager/src/identity.rs`
- `runtime-manager/src/port_alloc.rs`
- `runtime-manager/src/startup_plan.rs`

## Existing lifecycle call path

`Runtime Start -> Service Plan -> Process Launcher -> Child Process -> Identity Registration -> Readiness -> Monitoring -> Shutdown`

For the three existing port-bound services, the path is:

1. `run_start_lifecycle_with_state_dir` in `runtime-manager/src/start_lifecycle.rs`.
2. `orchestrator.begin_startup(preferred_mariadb_port)` creates one plan.
3. `orchestrator.progress()` returns three services.
4. `service_specs_from_ports_with_context` builds `ServiceSpecs` in `runtime-manager/src/service_spec.rs`.
5. `launcher.launch(spec_for(&specs, index))` creates the child process.
6. `gate.register(identity)` and `gate.verify(identity_role(role))` register and verify process identity.
7. `orchestrator.advance_startup()` and readiness probes determine readiness.
8. `managed_children` retains child handles in `runtime-manager/src/server.rs`.
9. `run_stop_lifecycle` in `runtime-manager/src/stop_lifecycle.rs` coordinates shutdown.

## Three-service architecture

`runtime-manager/src/start_lifecycle.rs:58`

```rust
pub const STARTUP_SERVICES: [&str; 3] = ["mariadb", "laravel", "worker"];
```

`runtime-manager/src/startup_plan.rs:89`

```rust
pub const STARTUP_ROLE_ORDER: [ServiceRole; 3] = [
    ServiceRole::MariaDb,
    ServiceRole::Laravel,
    ServiceRole::PythonWorker,
];
```

`runtime-manager/src/orchestration.rs:179`

```rust
pub struct StartupProgress {
    services: [ServiceStatus; 3],
}
```

`runtime-manager/src/orchestration.rs:183`

```rust
impl StartupProgress {
    fn from_plan(plan: &StartupPlan) -> Self {
        let services = [
            ServiceStatus { role: STARTUP_ROLE_ORDER[0], port: plan.services[0].port, progress: ServiceProgress::Reserved },
            ServiceStatus { role: STARTUP_ROLE_ORDER[1], port: plan.services[1].port, progress: ServiceProgress::Reserved },
            ServiceStatus { role: STARTUP_ROLE_ORDER[2], port: plan.services[2].port, progress: ServiceProgress::Reserved },
        ];
        Self { services }
    }
```

## Restrictive interfaces and functions

### Service specification

`runtime-manager/src/service_spec.rs:124`

```rust
pub struct ServiceSpec {
    pub kind: ServiceKind,
    pub role: ServiceRole,
    pub executable: PathBuf,
    pub working_directory: PathBuf,
    pub arguments: Vec<String>,
    pub environment: Vec<EnvVar>,
    pub expected_port: u16,
    pub bind_address: IpAddr,
}
```

`runtime-manager/src/service_spec.rs:138`

```rust
pub fn validate(&self, layout: &InstallLayout) -> Result<(), ServiceSpecError> {
```

The specification requires a port and bind address. Command-based processes do not bind a port.

### Startup service list

`runtime-manager/src/start_lifecycle.rs:58`

```rust
pub const STARTUP_SERVICES: [&str; 3] = ["mariadb", "laravel", "worker"];
```

`runtime-manager/src/start_lifecycle.rs:655`

```rust
fn spec_for<'a>(specs: &'a ServiceSpecs, index: usize) -> &'a ServiceSpec {
    match index {
        0 => &specs.mariadb,
        1 => &specs.laravel,
        2 => &specs.python_worker,
        _ => unreachable!("only three managed services"),
    }
}
```

This function cannot return queue-worker or scheduler specifications.

### Process identity registry

`runtime-manager/src/process_registry.rs:33`

```rust
pub const REGISTRY_ROLES: [ServiceRole; 3] = [
    ServiceRole::MariaDbServer,
    ServiceRole::LaravelListener,
    ServiceRole::PythonWorker,
];
```

`runtime-manager/src/process_registry.rs:305`

```rust
pub fn verify_for_action(&self, role: ServiceRole) -> VerificationResult {
```

Identity verification requires a port and listener inspection. Command-based processes have no port.

### Port and role model

`runtime-manager/src/port_alloc.rs:24`

```rust
pub const MARIADB_PORTS: std::ops::RangeInclusive<u16> = 3307..=3317;
pub const LARAVEL_PORTS: std::ops::RangeInclusive<u16> = 8080..=8090;
pub const PYTHON_WORKER_PORTS: std::ops::RangeInclusive<u16> = 8100..=8110;
```

`runtime-manager/src/port_alloc.rs:93`

```rust
pub enum ServiceRole {
    MariaDb,
    Laravel,
    PythonWorker,
}
```

There is no queue-worker or scheduler port range in the port allocator.

### Readiness

`runtime-manager/src/readiness.rs:51`

```rust
fn identity_role(role: ServiceRole) -> IdentityRole {
    match role {
        ServiceRole::MariaDb => IdentityRole::MariaDbServer,
        ServiceRole::Laravel => IdentityRole::LaravelListener,
        ServiceRole::PythonWorker => IdentityRole::PythonWorker,
    }
}
```

Readiness and identity mapping are limited to the three port-bound services.

`runtime-manager/src/worker_probe.rs:346`

```rust
fn probe(&self, role: ServiceRole, port: u16) -> HealthEvidence {
    match role {
        ServiceRole::PythonWorker => self.worker.probe(role, port),
        ServiceRole::MariaDb => self.database.probe(role, port),
        ServiceRole::Laravel => self.laravel.probe(role, port),
    }
}
```

There is no command-process readiness probe.

### Shutdown

`runtime-manager/src/stop_lifecycle.rs:258`

```rust
fn identity_role(role: ServiceRole) -> IdentityRole {
    match role {
        ServiceRole::MariaDb => IdentityRole::MariaDbServer,
        ServiceRole::Laravel => IdentityRole::LaravelListener,
        ServiceRole::PythonWorker => IdentityRole::PythonWorker,
    }
}
```

`runtime-manager/src/stop_lifecycle.rs:23`

```rust
use crate::startup_plan::STARTUP_ROLE_ORDER;
```

Shutdown reverse ordering is based on the three-entry startup order.

### Child-process tracking

`runtime-manager/src/server.rs:135`

```rust
managed_children: Arc<Mutex<Vec<std::process::Child>>>,
```

The helper retains child handles, but stop coordination uses process identity and ports for the three core services.

## Queue Worker integration gap

Required executable: PHP runtime executable.

Required working directory: Laravel backend directory.

Required command:

```text
php artisan queue:work database --sleep=3 --tries=3
```

Required configuration:

- `APPLYMATE_STATE_DIR` for authoritative runtime state.
- Laravel database queue configuration.

Missing integration points:

- `STARTUP_SERVICES` only contains three services.
- `spec_for()` only returns three specifications.
- `StartupProgress` is fixed to three services.
- `ProcessRegistry` only registers three roles.
- Identity verification requires a port and listener.
- Readiness has no command-process probe.
- Shutdown has no queue-worker stop action.
- Status reporting only exposes the three core services.

## Scheduler integration gap

Required executable: PHP runtime executable.

Required working directory: Laravel backend directory.

Required command:

```text
php artisan schedule:work
```

Missing integration points are the same as Queue Worker:

- No scheduler entry in `STARTUP_SERVICES`.
- No scheduler entry in `STARTUP_ROLE_ORDER`.
- No scheduler role in the process registry.
- No scheduler identity mapping.
- No scheduler readiness probe.
- No scheduler shutdown action.
- No scheduler status entry.

## Proposed minimal source changes

1. Add `ServiceRole::LaravelQueue` and `ServiceRole::LaravelScheduler` to `runtime-manager/src/identity.rs`.
2. Add queue-worker and scheduler support to the process registry, including no-port identity verification.
3. Extend `ServiceSpec` and `ServiceSpecs` to represent command-based services.
4. Extend `STARTUP_SERVICES`, `STARTUP_ROLE_ORDER`, `StartupProgress`, and start/stop orchestration to include queue-worker and scheduler.
5. Add command-process readiness and failure reporting.
6. Add queue-worker and scheduler graceful shutdown.
7. Extend runtime status to report both command-based process states.
8. Add focused lifecycle tests.

## Regression risks

- Changing `StartupProgress` from three to five services affects orchestration tests and status DTOs.
- Extending process identity to no-port roles requires careful failure handling to avoid treating PID alone as ownership.
- Shutdown must not kill unrelated processes; only helper-owned, identity-verified child processes may be stopped.
- Queue worker shutdown must not interrupt active jobs unnecessarily; Laravel `queue:restart` or a bounded graceful stop should be used.
- Scheduler shutdown must avoid leaving overlapping scheduler processes.

## Required automated tests

- Queue Worker process launch.
- Queue Worker identity registration and verification.
- Queue Worker duplicate prevention.
- Queue Worker unexpected exit detection.
- Queue Worker graceful shutdown.
- Scheduler process launch.
- Scheduler identity registration and verification.
- Scheduler duplicate prevention.
- Scheduler unexpected exit detection.
- Scheduler graceful shutdown.
- Existing three port-bound services regression.

## Protected-resource confirmation

No protected resource was accessed or modified. This investigation used source-code inspection only. No R16, XAMPP, port 3306, R11, R8, or Git history operation was performed.

## Final recommendation

Implement Queue Worker and Scheduler supervision by extending the existing Runtime Manager process lifecycle rather than adding a second process manager. The smallest safe change is to make process identity, readiness, shutdown, and status reporting generic enough to handle both port-bound and command-based services while preserving the existing behavior of MariaDB, Laravel, and Python Worker.