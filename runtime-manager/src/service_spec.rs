//! Stage 3C-5B: typed service launch specifications.
//!
//! A [`ServiceSpec`] is a validated, structured description of how one local
//! runtime service should be launched. It contains only non-secret arguments
//! and environment values: secrets stay in the DPAPI-backed providers and are
//! never passed through argv or environment variables.
//!
//! This module produces specifications only. It never creates a process, binds
//! a port, or touches runtime state. Ports are taken from the existing
//! [`PortAllocator`] reservations, never guessed here.

use std::fmt;
use std::net::IpAddr;
use std::path::PathBuf;

use crate::install_layout::{is_path_within, InstallLayout};
use crate::port_alloc::{PortAllocator, PortInspector, ReservationId, ServiceRole};

/// Loopback-only bind address required for every runtime service.
pub const LOOPBACK_HOST: &str = "127.0.0.1";

/// Structured validation failure for a service specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceSpecError {
    /// No reservation exists in the supplied allocator for this role.
    MissingReservation { role: &'static str },
    /// The supplied reservation belongs to a different service role.
    RoleMismatch { role: &'static str },
    /// The reserved port lies outside the role's approved range.
    PortOutOfRange { role: &'static str, port: u16 },
    /// A generated path escaped its approved root.
    PathOutsideRoot { field: &'static str, path: String },
    /// A service would not be bound to loopback only.
    NonLoopbackBind { role: &'static str },
    /// An argument or environment entry looks secret-like and was rejected.
    SecretLikeEntry { field: &'static str },
}

impl fmt::Display for ServiceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingReservation { role } => write!(f, "missing {} port reservation", role),
            Self::RoleMismatch { role } => write!(f, "reservation role mismatch for {}", role),
            Self::PortOutOfRange { role, port } => {
                write!(f, "port {} outside approved range for {}", port, role)
            }
            Self::PathOutsideRoot { field, .. } => {
                write!(f, "{} path outside approved root", field)
            }
            Self::NonLoopbackBind { role } => write!(f, "{} is not loopback-only", role),
            Self::SecretLikeEntry { field } => write!(f, "secret-like {} entry rejected", field),
        }
    }
}

impl std::error::Error for ServiceSpecError {}

/// The three managed local services.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKind {
    MariaDb,
    Laravel,
    PythonWorker,
    QueueWorker,
    Scheduler,
}

impl ServiceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MariaDb => "mariadb",
            Self::Laravel => "laravel",
            Self::PythonWorker => "python-worker",
            Self::QueueWorker => "queue-worker",
            Self::Scheduler => "scheduler",
        }
    }
}

/// A non-secret environment variable for a future launch.
///
/// Keys containing secret-like words are rejected. The value is deliberately
/// omitted from `Debug` output so a future accidental log statement cannot
/// reveal even a non-secret value.
#[derive(Clone, PartialEq, Eq)]
pub struct EnvVar {
    pub key: String,
    pub value: String,
}

impl EnvVar {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Result<Self, ServiceSpecError> {
        let key = key.into();
        let value = value.into();
        if key.is_empty()
            || key.len() > 64
            || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || key.as_bytes()[0].is_ascii_digit()
        {
            return Err(ServiceSpecError::SecretLikeEntry {
                field: "environment key",
            });
        }
        if is_secret_like(&key) || is_secret_like(&value) {
            return Err(ServiceSpecError::SecretLikeEntry {
                field: "environment",
            });
        }
        Ok(Self { key, value })
    }
}

impl fmt::Debug for EnvVar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnvVar")
            .field("key", &self.key)
            .field("value", &"<non-secret value omitted>")
            .finish()
    }
}

/// One validated, structured launch specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceSpec {
    pub kind: ServiceKind,
    /// The authoritative port-allocation role for this service.
    pub role: ServiceRole,
    pub executable: PathBuf,
    pub working_directory: PathBuf,
    /// Structured argument array. Never a shell command string.
    pub arguments: Vec<String>,
    /// Non-secret environment additions. Empty for all three services.
    pub environment: Vec<EnvVar>,
    pub expected_port: u16,
    pub bind_address: IpAddr,
}

impl ServiceSpec {
    /// Validates path containment, loopback binding, port range, and the
    /// absence of secret-like argument/environment entries.
    pub fn validate(&self, layout: &InstallLayout) -> Result<(), ServiceSpecError> {
        if !is_path_within(layout.install_root(), &self.executable) {
            return Err(ServiceSpecError::PathOutsideRoot {
                field: "executable",
                path: self.executable.to_string_lossy().into_owned(),
            });
        }
        let approved_root = layout
            .install_root()
            .parent()
            .unwrap_or(layout.install_root());
        if !is_path_within(layout.install_root(), &self.working_directory)
            && !is_path_within(approved_root, &self.working_directory)
        {
            return Err(ServiceSpecError::PathOutsideRoot {
                field: "working directory",
                path: self.working_directory.to_string_lossy().into_owned(),
            });
        }
        // Command-based services do not bind a loopback port.
        if !matches!(self.kind, ServiceKind::QueueWorker | ServiceKind::Scheduler) {
            if !self.bind_address.is_loopback() {
                return Err(ServiceSpecError::NonLoopbackBind {
                    role: self.kind.as_str(),
                });
            }
            if !self.role.port_range().contains(&self.expected_port) {
                return Err(ServiceSpecError::PortOutOfRange {
                    role: self.kind.as_str(),
                    port: self.expected_port,
                });
            }
        }
        for argument in &self.arguments {
            if is_secret_like(argument) {
                return Err(ServiceSpecError::SecretLikeEntry { field: "argument" });
            }
        }
        for entry in &self.environment {
            if is_secret_like(&entry.key) || is_secret_like(&entry.value) {
                return Err(ServiceSpecError::SecretLikeEntry {
                    field: "environment",
                });
            }
        }
        Ok(())
    }
}

/// Reservation identifiers for the three services, minted by one allocator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reservations {
    pub mariadb: ReservationId,
    pub laravel: ReservationId,
    pub python_worker: ReservationId,
}

/// Validated specifications for all three managed services.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceSpecs {
    pub mariadb: ServiceSpec,
    pub laravel: ServiceSpec,
    pub python_worker: ServiceSpec,
    pub queue_worker: ServiceSpec,
    pub scheduler: ServiceSpec,
}

impl ServiceSpecs {
    pub fn all(&self) -> [&ServiceSpec; 5] {
        [
            &self.mariadb,
            &self.laravel,
            &self.python_worker,
            &self.queue_worker,
            &self.scheduler,
        ]
    }

    pub fn validate_all(&self, layout: &InstallLayout) -> Result<(), ServiceSpecError> {
        for spec in self.all() {
            spec.validate(layout)?;
        }
        Ok(())
    }

    /// Adds the per-start admission generation to every Laravel-family
    /// service. MariaDB and Python never read the application activity store.
    pub fn apply_start_generation(
        &mut self,
        start_generation: &str,
    ) -> Result<(), ServiceSpecError> {
        for spec in [
            &mut self.laravel,
            &mut self.queue_worker,
            &mut self.scheduler,
        ] {
            spec.environment.push(EnvVar::new(
                "APPLYMATE_RUNTIME_START_GENERATION",
                start_generation,
            )?);
        }
        Ok(())
    }
}

/// Builds all three specifications from a validated layout and allocator-owned
/// reservations. No port is invented here; a missing, foreign-role or
/// out-of-range reservation fails closed.
pub fn build_service_specs<I: PortInspector>(
    layout: &InstallLayout,
    allocator: &PortAllocator<I>,
    reservations: &Reservations,
) -> Result<ServiceSpecs, ServiceSpecError> {
    let mariadb_port = reserved_port(
        allocator,
        reservations.mariadb,
        ServiceRole::MariaDb,
        "mariadb",
    )?;
    let laravel_port = reserved_port(
        allocator,
        reservations.laravel,
        ServiceRole::Laravel,
        "laravel",
    )?;
    let worker_port = reserved_port(
        allocator,
        reservations.python_worker,
        ServiceRole::PythonWorker,
        "python-worker",
    )?;

    service_specs_from_ports(layout, [mariadb_port, laravel_port, worker_port])
}

/// Builds the same three validated specifications from ports that were already
/// allocated by a `PlanManager`. No new allocation happens here: this is the
/// bridge used by the Start lifecycle, which must launch from the exact ports
/// held by its canonical startup plan.
/// Framework-supported Laravel path overrides for packaged children.
///
/// All generated Laravel data is placed under the authoritative user-data
/// root, never inside the immutable install tree. Keys are non-secret and
/// values are validated by EnvVar::new before any process is launched.
fn laravel_data_environment(
    layout: &InstallLayout,
    state_dir: &std::path::Path,
) -> Result<Vec<EnvVar>, ServiceSpecError> {
    let root = layout.user_data_root();
    let storage = root.join("storage");
    let cache = root.join("bootstrap").join("cache");
    // Normal drive paths: Laravel bootstrap registers the drive prefix as an
    // absolute cache prefix. Extended-length paths break PHP rename().
    let cache_prefix = "";
    let cache_path = |name: &str| {
        format!("{}{}", cache_prefix, cache.join(name).to_string_lossy())
    };
    Ok(vec![
        EnvVar::new("APPLYMATE_USER_DATA_ROOT", root.to_string_lossy().into_owned())?,
        EnvVar::new("APPLYMATE_STATE_DIR", state_dir.to_string_lossy().into_owned())?,
        EnvVar::new("LARAVEL_STORAGE_PATH", storage.to_string_lossy().into_owned())?,
        EnvVar::new("VIEW_COMPILED_PATH", storage.join("framework").join("views").to_string_lossy().into_owned())?,
        EnvVar::new("APP_CONFIG_CACHE", cache_path("config.php"))?,
        EnvVar::new("APP_SERVICES_CACHE", cache_path("services.php"))?,
        EnvVar::new("APP_PACKAGES_CACHE", cache_path("packages.php"))?,
        EnvVar::new("APP_ROUTES_CACHE", cache_path("routes-v7.php"))?,
        EnvVar::new("APP_EVENTS_CACHE", cache_path("events.php"))?,
    ])
}

pub fn service_specs_from_ports(
    layout: &InstallLayout,
    ports: [u16; 3],
) -> Result<ServiceSpecs, ServiceSpecError> {
    let state_dir = layout.runtime_state_dir();
    service_specs_from_ports_with_context(layout, ports, None, &state_dir)
}

/// Same validated specs, with the non-secret SHA-256 digest of the runtime
/// control credential supplied to Laravel as a non-secret environment value.
/// The plaintext credential is never passed to a child process.
pub fn service_specs_from_ports_with_control_hash(
    layout: &InstallLayout,
    ports: [u16; 3],
    control_hash: Option<&str>,
) -> Result<ServiceSpecs, ServiceSpecError> {
    let state_dir = layout.runtime_state_dir();
    service_specs_from_ports_with_context(layout, ports, control_hash, &state_dir)
}

/// Builds validated specs against the helper's authoritative state directory.
///
/// The helper loads the Worker token and the Stop credentials from `--state-dir`.
/// The Worker must therefore receive that exact directory in its own
/// `--state-dir` argument; deriving a different directory from `user_data_root`
/// makes the readiness probe present a different token than the Worker accepts
/// and makes Stop unable to use the same credential. In the normal packaged
/// layout the two paths coincide, but the `--state-dir` override is part of the
/// supported CLI and must work end to end.
pub fn service_specs_from_ports_with_context(
    layout: &InstallLayout,
    ports: [u16; 3],
    control_hash: Option<&str>,
    state_dir: &std::path::Path,
) -> Result<ServiceSpecs, ServiceSpecError> {
    let [mariadb_port, laravel_port, worker_port] = ports;
    // PHP children (the scheduler's per-minute `schedule:run`, queued process
    // jobs) are launched without `-c`. PHPRC makes every PHP child load the
    // packaged ini, including mbstring and pdo_mysql.
    let php_config_dir = layout
        .php_config_path()
        .parent()
        .map(|path| path.to_path_buf())
        .unwrap_or_else(|| layout.php_config_path())
        .to_string_lossy()
        .into_owned();
    let specs = ServiceSpecs {
        mariadb: ServiceSpec {
            kind: ServiceKind::MariaDb,
            role: ServiceRole::MariaDb,
            executable: layout.mariadb_executable(),
            working_directory: layout.mariadb_cwd(),
            // One structured argument; the defaults file is non-secret and
            // carries the bind address, data directory and allocated port.
            // --console keeps mysqld in the foreground on Windows so the
            // Runtime Manager can track the exact process it launched.
            arguments: vec![format!(
                "--defaults-file={}",
                layout
                    .mariadb_defaults_file()
                    .to_string_lossy()
                    .replace('\\', "/")
            )],
            environment: Vec::new(),
            expected_port: mariadb_port,
            bind_address: LOOPBACK_HOST.parse().expect("loopback literal"),
        },
        laravel: ServiceSpec {
            kind: ServiceKind::Laravel,
            role: ServiceRole::Laravel,
            executable: layout.php_executable(),
            working_directory: layout.laravel_working_dir(),
            // PHP configuration is explicitly selected with the verified PHP 8.4
            // CLI option (-c <file>). Arguments remain structured; no shell string.
            arguments: vec![
                "-c".to_string(),
                layout.php_config_path().to_string_lossy().into_owned(),
                "-S".to_string(),
                format!("{}:{}", LOOPBACK_HOST, laravel_port),
                "-t".to_string(),
                "public".to_string(),
                layout
                    .laravel_working_dir()
                    .join("server.php")
                    .to_string_lossy()
                    .into_owned(),
            ],
            environment: {
                let mut env = laravel_data_environment(layout, state_dir)?;
                if let Some(hash) = control_hash {
                    env.push(EnvVar::new("APPLYMATE_RUNTIME_CONTROL_HASH", hash)?);
                }
                env.push(EnvVar::new("PHPRC", php_config_dir.clone())?);
                env
            },
            expected_port: laravel_port,
            bind_address: LOOPBACK_HOST.parse().expect("loopback literal"),
        },
        python_worker: ServiceSpec {
            kind: ServiceKind::PythonWorker,
            role: ServiceRole::PythonWorker,
            executable: layout.python_executable(),
            working_directory: layout.worker_working_dir(),
            // Uvicorn's CLI does not accept --state-dir. The Worker's own
            // launcher parses this non-secret argument and calls uvicorn.run()
            // programmatically; main.py still reads --state-dir from argv.
            // Pass the launcher by absolute path: the packaged embedded
            // Python has `#import site` in python312._pth, so `-m launcher`
            // cannot resolve a module from the working directory. Running the
            // script file puts its directory on sys.path for `main` and
            // `protected_token` imports without changing the runtime layout.
            arguments: vec![
                layout
                    .worker_working_dir()
                    .join("launcher.py")
                    .to_string_lossy()
                    .into_owned(),
                "--state-dir".to_string(),
                state_dir.to_string_lossy().into_owned(),
                "--host".to_string(),
                LOOPBACK_HOST.to_string(),
                "--port".to_string(),
                worker_port.to_string(),
            ],
            environment: Vec::new(),
            expected_port: worker_port,
            bind_address: LOOPBACK_HOST.parse().expect("loopback literal"),
        },
        queue_worker: ServiceSpec {
            kind: ServiceKind::QueueWorker,
            role: ServiceRole::QueueWorker,
            executable: layout.php_executable(),
            working_directory: layout.laravel_working_dir(),
            arguments: vec![
                "-c".to_string(),
                layout.php_config_path().to_string_lossy().into_owned(),
                "artisan".to_string(),
                "queue:work".to_string(),
                "database".to_string(),
                "--sleep=3".to_string(),
                "--tries=3".to_string(),
            ],
            environment: {
                let mut env = laravel_data_environment(layout, state_dir)?;
                env.push(EnvVar::new("PHPRC", php_config_dir.clone())?);
                env
            },
            expected_port: 0,
            bind_address: LOOPBACK_HOST.parse().expect("loopback literal"),
        },
        scheduler: ServiceSpec {
            kind: ServiceKind::Scheduler,
            role: ServiceRole::Scheduler,
            executable: layout.php_executable(),
            working_directory: layout.laravel_working_dir(),
            arguments: vec![
                "-c".to_string(),
                layout.php_config_path().to_string_lossy().into_owned(),
                "artisan".to_string(),
                "schedule:work".to_string(),
            ],
            environment: {
                let mut env = laravel_data_environment(layout, state_dir)?;
                env.push(EnvVar::new("PHPRC", php_config_dir)?);
                env
            },
            expected_port: 0,
            bind_address: LOOPBACK_HOST.parse().expect("loopback literal"),
        },
    };
    specs.validate_all(layout)?;
    Ok(specs)
}

fn reserved_port<I: PortInspector>(
    allocator: &PortAllocator<I>,
    id: ReservationId,
    expected: ServiceRole,
    label: &'static str,
) -> Result<u16, ServiceSpecError> {
    let reservation = allocator
        .reservation(id)
        .ok_or(ServiceSpecError::MissingReservation { role: label })?;
    if reservation.role != expected {
        return Err(ServiceSpecError::RoleMismatch { role: label });
    }
    if !expected.port_range().contains(&reservation.port) {
        return Err(ServiceSpecError::PortOutOfRange {
            role: label,
            port: reservation.port,
        });
    }
    Ok(reservation.port)
}

fn is_secret_like(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "token",
        "password",
        "passwd",
        "secret",
        "credential",
        "cookie",
        "apikey",
        "api_key",
        "private_key",
        "authorization",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout_fixture() -> InstallLayout {
        let root = std::env::temp_dir().join(format!(
            "applymate-worker-state-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let install = root.join("install");
        for dir in [
            "runtime/mariadb/bin",
            "runtime/php",
            "runtime/python",
            "app/backend",
            "app/worker",
        ] {
            std::fs::create_dir_all(install.join(dir)).expect("dir");
        }
        for file in [
            "runtime/mariadb/bin/mysqld.exe",
            "runtime/php/php.exe",
            "runtime/python/python.exe",
        ] {
            std::fs::write(install.join(file), b"").expect("file");
        }
        InstallLayout::from_roots(install, root.join("data")).expect("layout")
    }

    fn worker_state_argument(spec: &ServiceSpec) -> Option<&str> {
        spec.arguments
            .windows(2)
            .find(|pair| pair[0] == "--state-dir")
            .map(|pair| pair[1].as_str())
    }

    #[test]
    fn worker_uses_the_helper_authoritative_state_directory() {
        let layout = layout_fixture();
        let derived = layout.runtime_state_dir();
        let authoritative = layout.user_data_root().join("custom-state");
        let specs = service_specs_from_ports_with_context(
            &layout,
            [3308, 8080, 8100],
            None,
            &authoritative,
        )
        .expect("specs");
        assert_eq!(
            worker_state_argument(&specs.python_worker),
            Some(authoritative.to_string_lossy().as_ref())
        );
        assert_ne!(
            worker_state_argument(&specs.python_worker),
            Some(derived.to_string_lossy().as_ref())
        );
    }

    #[test]
    fn worker_launcher_is_referenced_by_absolute_script_path() {
        let layout = layout_fixture();
        let specs = service_specs_from_ports(&layout, [3308, 8080, 8100]).expect("specs");
        let args = &specs.python_worker.arguments;
        assert_eq!(
            args[0],
            layout
                .worker_working_dir()
                .join("launcher.py")
                .to_string_lossy()
                .into_owned()
        );
        // Embedded Python does not add the working directory to sys.path.
        assert!(!args.iter().any(|arg| arg == "-m"));
        assert!(!args.iter().any(|arg| arg == "launcher"));
    }

    #[test]
    fn laravel_children_use_user_data_paths_not_install_paths() {
        let layout = layout_fixture();
        let specs = service_specs_from_ports(&layout, [3308, 8080, 8100]).expect("specs");
        let storage = layout.user_data_root().join("storage");
        for spec in [&specs.laravel, &specs.queue_worker, &specs.scheduler] {
            let env = |key: &str| {
                spec.environment
                    .iter()
                    .find(|entry| entry.key == key)
                    .map(|entry| entry.value.clone())
                    .expect("env var")
            };
            assert_eq!(env("LARAVEL_STORAGE_PATH"), storage.to_string_lossy().into_owned());
            assert_eq!(env("APPLYMATE_USER_DATA_ROOT"), layout.user_data_root().to_string_lossy().into_owned());
            for key in [
                "APP_CONFIG_CACHE",
                "APP_SERVICES_CACHE",
                "APP_PACKAGES_CACHE",
                "APP_ROUTES_CACHE",
                "APP_EVENTS_CACHE",
            ] {
                assert!(env(key).contains("bootstrap"), "{}", key);
                assert!(
                    env(key).contains(&layout.user_data_root().to_string_lossy().into_owned()),
                    "{}",
                    key
                );
            }
            assert!(!env("LARAVEL_STORAGE_PATH").starts_with(layout.install_root().to_string_lossy().as_ref()));
        }
        // MariaDB and the Worker keep their own established state contracts.
        assert!(specs.mariadb.environment.is_empty());
        assert!(specs.python_worker.environment.is_empty());
    }

    #[test]
    fn default_specs_keep_the_packaged_layout_state_directory() {
        let layout = layout_fixture();
        let derived = layout.runtime_state_dir();
        let specs = service_specs_from_ports(&layout, [3308, 8080, 8100]).expect("specs");
        assert_eq!(
            worker_state_argument(&specs.python_worker),
            Some(derived.to_string_lossy().as_ref())
        );
    }

    #[test]
    fn command_specs_use_authoritative_state_dir_and_protected_php_config() {
        let layout = layout_fixture();
        let authoritative = layout.user_data_root().join("authoritative-state");
        let specs = service_specs_from_ports_with_context(
            &layout,
            [3308, 8080, 8100],
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"),
            &authoritative,
        )
        .expect("specs");

        for spec in [&specs.queue_worker, &specs.scheduler] {
            assert_eq!(spec.executable, layout.php_executable());
            assert_eq!(spec.working_directory, layout.laravel_working_dir());
            assert_eq!(spec.expected_port, 0);
            assert_eq!(spec.arguments[0], "-c");
            assert_eq!(
                spec.arguments[1],
                layout.php_config_path().to_string_lossy().into_owned()
            );
            assert_eq!(spec.environment.len(), 10); // 9 data-path vars + PHPRC
            let state = spec
                .environment
                .iter()
                .find(|entry| entry.key == "APPLYMATE_STATE_DIR")
                .expect("state dir env");
            assert_eq!(state.value, authoritative.to_string_lossy().into_owned());
            let php_rc = spec
                .environment
                .iter()
                .find(|entry| entry.key == "PHPRC")
                .expect("php config env");
            assert_eq!(
                php_rc.value,
                layout
                    .php_config_path()
                    .parent()
                    .expect("php config parent")
                    .to_string_lossy()
                    .into_owned()
            );
            assert!(!spec
                .arguments
                .iter()
                .any(|arg| arg.contains("0123456789abcdef")));
            assert!(!spec
                .environment
                .iter()
                .any(|entry| entry.value.contains("0123456789abcdef")));
        }
        assert!(specs.queue_worker.arguments.windows(4).any(|part| part
            == [
                "artisan".to_string(),
                "queue:work".to_string(),
                "database".to_string(),
                "--sleep=3".to_string()
            ]));
        assert!(specs
            .queue_worker
            .arguments
            .iter()
            .any(|arg| arg == "--tries=3"));
        assert!(specs
            .scheduler
            .arguments
            .windows(2)
            .any(|part| part == ["artisan".to_string(), "schedule:work".to_string()]));
        specs.validate_all(&layout).expect("valid command specs");
    }

    #[test]
    fn start_generation_is_scoped_to_laravel_family_services() {
        let layout = layout_fixture();
        let mut specs = service_specs_from_ports(&layout, [3308, 8080, 8100]).expect("specs");
        let generation = "00112233445566778899aabbccddeeff";
        specs
            .apply_start_generation(generation)
            .expect("start generation");

        let value = |spec: &ServiceSpec| {
            spec.environment
                .iter()
                .find(|entry| entry.key == "APPLYMATE_RUNTIME_START_GENERATION")
                .map(|entry| entry.value.clone())
        };
        assert_eq!(value(&specs.laravel).as_deref(), Some(generation));
        assert_eq!(value(&specs.queue_worker).as_deref(), Some(generation));
        assert_eq!(value(&specs.scheduler).as_deref(), Some(generation));
        assert_eq!(value(&specs.mariadb), None);
        assert_eq!(value(&specs.python_worker), None);
        specs.validate_all(&layout).expect("valid generation specs");
    }

    #[test]
    fn php_services_export_packaged_config_for_child_processes() {
        let layout = layout_fixture();
        let specs = service_specs_from_ports(&layout, [3308, 8080, 8100]).expect("specs");
        let expected = layout
            .php_config_path()
            .parent()
            .expect("php config parent")
            .to_string_lossy()
            .into_owned();
        for spec in [&specs.laravel, &specs.queue_worker, &specs.scheduler] {
            let php_rc = spec
                .environment
                .iter()
                .find(|entry| entry.key == "PHPRC")
                .expect("PHPRC on PHP service");
            assert_eq!(php_rc.value, expected);
        }
        for spec in [&specs.mariadb, &specs.python_worker] {
            assert!(!spec.environment.iter().any(|entry| entry.key == "PHPRC"));
        }
    }
}
