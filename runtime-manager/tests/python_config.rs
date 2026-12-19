//! Stage 3C-5E focused tests: Python runtime configuration and Worker preflight.
//! Temporary fixtures only; no process is launched, no server started.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use applymate_runtime_manager::install_layout::InstallLayout;
use applymate_runtime_manager::port::ListenerInfo;
use applymate_runtime_manager::port_alloc::{PortAllocator, PortInspector, ServiceRole};
use applymate_runtime_manager::preflight::PreflightStatus;
use applymate_runtime_manager::python_config::{
    all_pins_present, paths_from_layout, python_preflight, validate_config, NoPythonProbe,
    PythonConfig, PythonConfigError, PythonPackage, PythonProbe, PythonProbeError, PythonVersion,
    REQUIRED_PYTHON_PACKAGES,
};
use applymate_runtime_manager::runtime_secrets::RuntimeSecrets;
use applymate_runtime_manager::worker_secret_provider::ProtectedWorkerSecrets;
const INSTALL: &str = "0123456789abcdef";
const TOKEN: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    root: PathBuf,
    user_data: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let seq = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("applymate-5e-root-{}-{}", std::process::id(), seq));
        let user_data =
            std::env::temp_dir().join(format!("applymate-5e-data-{}-{}", std::process::id(), seq));
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&user_data);
        for d in [
            "runtime/python",
            "runtime/mariadb/bin",
            "runtime/php",
            "app/backend",
            "app/worker",
        ] {
            fs::create_dir_all(root.join(d)).expect("fixture dir");
        }
        for f in [
            "runtime/python/python.exe",
            "runtime/mariadb/bin/mysqld.exe",
            "runtime/php/php.exe",
        ] {
            fs::write(root.join(f), b"").expect("fixture exe");
        }
        fs::write(root.join("app/worker/main.py"), b"").expect("main.py");
        fs::write(root.join("app/worker/launcher.py"), b"").expect("launcher.py");
        fs::create_dir_all(&user_data).expect("user data");
        Self { root, user_data }
    }

    fn layout(&self) -> InstallLayout {
        InstallLayout::from_roots(self.root.clone(), self.user_data.clone()).expect("layout")
    }

    fn config(&self) -> PythonConfig {
        paths_from_layout(&self.layout())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
        let _ = fs::remove_dir_all(&self.user_data);
    }
}

struct EmptyInspector;
impl PortInspector for EmptyInspector {
    fn listeners(
        &self,
        _port: u16,
    ) -> Result<Vec<ListenerInfo>, applymate_runtime_manager::port::PortInspectionError> {
        Ok(Vec::new())
    }
}

struct FakeProbe {
    version: Option<PythonVersion>,
    packages: Option<Vec<PythonPackage>>,
}

impl PythonProbe for FakeProbe {
    fn version(
        &self,
        _py: &std::path::Path,
        _rs: Option<&std::path::Path>,
    ) -> Result<PythonVersion, PythonProbeError> {
        self.version.clone().ok_or(PythonProbeError::Unavailable)
    }
    fn packages(
        &self,
        _py: &std::path::Path,
        _rs: Option<&std::path::Path>,
    ) -> Result<Vec<PythonPackage>, PythonProbeError> {
        self.packages.clone().ok_or(PythonProbeError::Unavailable)
    }
}

#[test]
fn python_executable_path_resolution() {
    let fixture = Fixture::new();
    let config = fixture.config();
    assert_eq!(
        config.python_executable,
        fixture.root.join("runtime/python/python.exe")
    );
    assert!(config.python_executable.is_absolute());
}

#[test]
fn worker_directory_and_launcher_resolution() {
    let fixture = Fixture::new();
    let config = fixture.config();
    assert_eq!(config.worker_dir, fixture.root.join("app/worker"));
    assert_eq!(config.launcher, fixture.root.join("app/worker/launcher.py"));
    assert!(config.launcher.is_file());
}

#[test]
fn runtime_state_dir_resolution() {
    let fixture = Fixture::new();
    let config = fixture.config();
    assert_eq!(
        config.runtime_state_dir,
        fixture.user_data.join("runtime-state")
    );
    assert!(config.runtime_state_dir.starts_with(&fixture.user_data));
}

#[test]
fn path_traversal_and_escape_rejected() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut config = fixture.config();
    config.python_executable = std::env::temp_dir().join("outside-python.exe");
    assert!(matches!(
        validate_config(&config, &layout),
        Err(PythonConfigError::PathOutsideRoot { .. }) | Err(PythonConfigError::NonAbsolute { .. })
    ));
    config = fixture.config();
    config.runtime_state_dir = std::env::temp_dir().join("outside-state");
    assert!(matches!(
        validate_config(&config, &layout),
        Err(PythonConfigError::PathOutsideRoot { .. })
    ));
}

#[test]
fn reparse_point_rejected() {
    use std::os::windows::fs::symlink_file;
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    let path = &config.python_executable;
    fs::remove_file(path).expect("remove");
    let target = fixture.root.join("harmless.exe");
    fs::write(&target, b"").expect("target");
    if symlink_file(&target, path).is_err() {
        eprintln!("SKIP: symlink_file requires elevated privileges");
        return;
    }
    assert!(matches!(
        validate_config(&config, &layout),
        Err(PythonConfigError::ReparsePoint { .. })
    ));
}

#[test]
fn python_version_policy() {
    let v = PythonVersion {
        major: 3,
        minor: 12,
        patch: 9,
    };
    assert!(v.meets_minimum());
    assert!(v.matches_target());
    let v2 = PythonVersion {
        major: 3,
        minor: 11,
        patch: 0,
    };
    assert!(!v2.meets_minimum());
    let v3 = PythonVersion {
        major: 3,
        minor: 14,
        patch: 0,
    };
    assert!(v3.meets_minimum());
    assert!(!v3.matches_target());
}

#[test]
fn exact_dependency_pin_validation() {
    let found = vec![
        PythonPackage {
            name: "fastapi".to_string(),
            version: "0.115.0".to_string(),
        },
        PythonPackage {
            name: "uvicorn".to_string(),
            version: "0.30.6".to_string(),
        },
        PythonPackage {
            name: "playwright".to_string(),
            version: "1.47.0".to_string(),
        },
        PythonPackage {
            name: "httpx".to_string(),
            version: "0.27.2".to_string(),
        },
        PythonPackage {
            name: "pydantic".to_string(),
            version: "2.9.2".to_string(),
        },
        PythonPackage {
            name: "python-dotenv".to_string(),
            version: "1.0.1".to_string(),
        },
    ];
    assert!(all_pins_present(&found));
    // Wrong version â†’ not all present.
    let wrong = vec![PythonPackage {
        name: "fastapi".to_string(),
        version: "9.9.9".to_string(),
    }];
    assert!(!all_pins_present(&wrong));
    // Exact pin list matches requirements.
    let pins: Vec<(&str, &str)> = REQUIRED_PYTHON_PACKAGES.to_vec();
    assert_eq!(pins.len(), 6);
}

#[test]
fn missing_executable_blocks_worker_only() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut config = fixture.config();
    config.python_executable = fixture.root.join("runtime/python/python.exe");
    fs::remove_file(&config.python_executable).expect("remove");
    let items = python_preflight(&layout, &config, &NoPythonProbe, None);
    let item = items
        .iter()
        .find(|i| i.component_id == "python.executable")
        .expect("item");
    assert_eq!(item.status, PreflightStatus::Missing);
    assert!(item.depends_on.contains(&"worker".to_string()));
    for i in &items {
        for dep in &i.depends_on {
            assert_eq!(dep, "worker");
        }
    }
}

#[test]
fn missing_launcher_blocks_worker_only() {
    let fixture = Fixture::new();
    fs::remove_file(fixture.root.join("app/worker/launcher.py")).expect("remove");
    let layout = fixture.layout();
    let config = fixture.config();
    let items = python_preflight(&layout, &config, &NoPythonProbe, None);
    let item = items
        .iter()
        .find(|i| i.component_id == "python.launcher")
        .expect("item");
    assert_eq!(item.status, PreflightStatus::Missing);
    assert!(item.depends_on.contains(&"worker".to_string()));
}

#[test]
fn missing_dependencies_block_worker_only() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    let probe = FakeProbe {
        version: Some(PythonVersion {
            major: 3,
            minor: 12,
            patch: 9,
        }),
        packages: Some(vec![]),
    };
    let items = python_preflight(&layout, &config, &probe, None);
    let item = items
        .iter()
        .find(|i| i.component_id == "python.dependencies")
        .expect("item");
    assert_eq!(item.status, PreflightStatus::VersionMismatch);
    assert!(item.depends_on.contains(&"worker".to_string()));
}

#[test]
fn missing_protected_token_blocks_worker_only() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    let state_dir = fixture.user_data.join("runtime-state");
    fs::create_dir_all(&state_dir).expect("state dir");
    let items = python_preflight(&layout, &config, &NoPythonProbe, None);
    let item = items
        .iter()
        .find(|i| i.component_id == "worker.protected_token")
        .expect("item");
    assert_eq!(item.status, PreflightStatus::Missing);
    assert!(item.depends_on.contains(&"worker".to_string()));
}

#[test]
fn protected_token_present_reports_ready() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    let state_dir = fixture.user_data.join("runtime-state");
    fs::create_dir_all(&state_dir).expect("state dir");
    RuntimeSecrets::for_state_dir(&state_dir)
        .create_worker_token(INSTALL, 1, TOKEN)
        .expect("protect token");
    let secrets = ProtectedWorkerSecrets::new(
        std::sync::Arc::new(RuntimeSecrets::for_state_dir(&state_dir)),
        INSTALL.to_string(),
    );
    let items = python_preflight(&layout, &config, &NoPythonProbe, Some(&secrets));
    let item = items
        .iter()
        .find(|i| i.component_id == "worker.protected_token")
        .expect("item");
    assert_eq!(item.status, PreflightStatus::Ready);
}

#[test]
fn corrupt_protected_token_reports_non_ready() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    let state_dir = fixture.user_data.join("runtime-state");
    fs::create_dir_all(&state_dir).expect("state dir");
    RuntimeSecrets::for_state_dir(&state_dir)
        .create_worker_token(INSTALL, 1, TOKEN)
        .expect("protect token");

    // Corrupt the protected record (flip a ciphertext byte) without removing it.
    let path = state_dir.join("secrets").join("worker_token.v1.bin");
    let mut bytes = fs::read(&path).expect("read protected");
    let idx = bytes.len().saturating_sub(1);
    bytes[idx] ^= 0xff;
    fs::write(&path, bytes).expect("write corrupt");

    let secrets = ProtectedWorkerSecrets::new(
        std::sync::Arc::new(RuntimeSecrets::for_state_dir(&state_dir)),
        INSTALL.to_string(),
    );
    let items = python_preflight(&layout, &config, &NoPythonProbe, Some(&secrets));
    let item = items
        .iter()
        .find(|i| i.component_id == "worker.protected_token")
        .expect("item");
    assert_ne!(item.status, PreflightStatus::Ready);
    // Fail-closed: reported as non-ready without revealing the token.
    let debug = format!("{:?}", item);
    assert!(!debug.contains(TOKEN));
}

#[test]
fn unsupported_envelope_version_reports_non_ready() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    let state_dir = fixture.user_data.join("runtime-state");
    fs::create_dir_all(&state_dir).expect("state dir");
    RuntimeSecrets::for_state_dir(&state_dir)
        .create_worker_token(INSTALL, 1, TOKEN)
        .expect("protect token");

    // Tamper with the plaintext envelope version header (before the separator).
    let path = state_dir.join("secrets").join("worker_token.v1.bin");
    let data = fs::read(&path).expect("read");
    let marker = b"v=1\n";
    let pos = data
        .windows(marker.len())
        .position(|w| w == marker)
        .expect("marker");
    let mut tampered = data.clone();
    tampered[pos + 2] = b'9'; // v=9
    fs::write(&path, tampered).expect("write tampered");

    let secrets = ProtectedWorkerSecrets::new(
        std::sync::Arc::new(RuntimeSecrets::for_state_dir(&state_dir)),
        INSTALL.to_string(),
    );
    let items = python_preflight(&layout, &config, &NoPythonProbe, Some(&secrets));
    let item = items
        .iter()
        .find(|i| i.component_id == "worker.protected_token")
        .expect("item");
    assert_ne!(item.status, PreflightStatus::Ready);
}

#[test]
fn dpapi_unprotection_failure_reports_non_ready() {
    // Simulated by an install-id mismatch, which fails the envelope's
    // install-id check (equivalent fail-closed path) without touching DPAPI.
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    let state_dir = fixture.user_data.join("runtime-state");
    fs::create_dir_all(&state_dir).expect("state dir");
    RuntimeSecrets::for_state_dir(&state_dir)
        .create_worker_token(INSTALL, 1, TOKEN)
        .expect("protect token");

    let secrets = ProtectedWorkerSecrets::new(
        std::sync::Arc::new(RuntimeSecrets::for_state_dir(&state_dir)),
        "ffffffffffffffff".to_string(),
    );
    let items = python_preflight(&layout, &config, &NoPythonProbe, Some(&secrets));
    let item = items
        .iter()
        .find(|i| i.component_id == "worker.protected_token")
        .expect("item");
    assert_ne!(item.status, PreflightStatus::Ready);
    let debug = format!("{:?}", item);
    assert!(!debug.contains(TOKEN));
}

#[test]
fn no_secret_values_in_preflight_or_arguments() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    let items = python_preflight(&layout, &config, &NoPythonProbe, None);
    for item in &items {
        let combined = format!("{:?} {}", item.expected, item.detected);
        assert!(!combined.contains(TOKEN));
        assert!(!combined.to_ascii_lowercase().contains("password"));
        assert!(!combined.to_ascii_lowercase().contains("secret"));
    }
    // Worker ServiceSpec arguments must contain no secret.
    // (covered by install_layout tests; reassert launcher contract here)
    let mut alloc = PortAllocator::new(EmptyInspector);
    let mariadb = alloc.allocate(ServiceRole::MariaDb, None).expect("m").id;
    let laravel = alloc.allocate(ServiceRole::Laravel, None).expect("l").id;
    let python_worker = alloc
        .allocate(ServiceRole::PythonWorker, None)
        .expect("w")
        .id;
    let specs = applymate_runtime_manager::service_spec::build_service_specs(
        &layout,
        &alloc,
        &applymate_runtime_manager::service_spec::Reservations {
            mariadb,
            laravel,
            python_worker,
        },
    )
    .expect("specs");
    for arg in &specs.python_worker.arguments {
        assert!(!arg.contains(TOKEN));
    }
    assert!(specs.python_worker.arguments[0].ends_with("launcher.py"));
    assert_eq!(specs.python_worker.arguments[1], "--state-dir");
}

#[test]
fn worker_service_spec_argument_order_and_port() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut alloc = PortAllocator::new(EmptyInspector);
    let mariadb = alloc.allocate(ServiceRole::MariaDb, None).expect("m").id;
    let laravel = alloc.allocate(ServiceRole::Laravel, None).expect("l").id;
    let worker = alloc
        .allocate(ServiceRole::PythonWorker, None)
        .expect("w")
        .id;
    let specs = applymate_runtime_manager::service_spec::build_service_specs(
        &layout,
        &alloc,
        &applymate_runtime_manager::service_spec::Reservations {
            mariadb,
            laravel,
            python_worker: worker,
        },
    )
    .expect("specs");
    let spec = specs.python_worker;
    assert_eq!(spec.executable, layout.python_executable());
    assert_eq!(spec.working_directory, layout.worker_working_dir());
    assert_eq!(spec.expected_port, 8100);
    assert_eq!(
        spec.arguments,
        vec![
            layout
                .worker_working_dir()
                .join("launcher.py")
                .to_string_lossy()
                .into_owned(),
            "--state-dir".to_string(),
            layout.runtime_state_dir().to_string_lossy().into_owned(),
            "--host".to_string(),
            "127.0.0.1".to_string(),
            "--port".to_string(),
            "8100".to_string(),
        ]
    );
}
