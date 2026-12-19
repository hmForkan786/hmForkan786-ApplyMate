//! Stage 3C-5B focused tests for the validated install layout and the typed
//! service specifications. All fixtures are temporary files; no process is
//! launched, no port is bound, and no real ApplyMate/XAMPP state is touched.

use std::fs;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use applymate_runtime_manager::install_layout::{
    default_install_root, install_root_from_args, install_root_from_executable, is_path_within,
    user_data_root_from_env, InstallLayout, InstallLayoutError,
};
use applymate_runtime_manager::port::ListenerInfo;
use applymate_runtime_manager::port_alloc::{
    PortAllocationError, PortAllocator, PortInspector, ReservationId, ServiceRole,
};
use applymate_runtime_manager::service_spec::{
    build_service_specs, EnvVar, Reservations, ServiceKind, ServiceSpecError, LOOPBACK_HOST,
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    root: PathBuf,
    user_data: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let sequence = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!(
            "applymate-layout-{}-{}",
            std::process::id(),
            sequence
        ));
        let user_data = std::env::temp_dir().join(format!(
            "applymate-userdata-{}-{}",
            std::process::id(),
            sequence
        ));
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&user_data);
        for directory in [
            "runtime/mariadb/bin",
            "runtime/php",
            "runtime/python",
            "app/backend",
            "app/worker",
        ] {
            fs::create_dir_all(root.join(directory)).expect("fixture directory");
        }
        for file in [
            "runtime/mariadb/bin/mysqld.exe",
            "runtime/php/php.exe",
            "runtime/python/python.exe",
            "app/backend/artisan",
            "app/worker/main.py",
        ] {
            fs::write(root.join(file), b"").expect("fixture executable");
        }
        fs::create_dir_all(&user_data).expect("fixture user data");
        Self { root, user_data }
    }

    fn layout(&self) -> InstallLayout {
        InstallLayout::from_roots(self.root.clone(), self.user_data.clone()).expect("layout")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
        let _ = fs::remove_dir_all(&self.user_data);
    }
}

#[derive(Default)]
struct EmptyInspector;

impl PortInspector for EmptyInspector {
    fn listeners(
        &self,
        _port: u16,
    ) -> Result<Vec<ListenerInfo>, applymate_runtime_manager::port::PortInspectionError> {
        Ok(Vec::new())
    }
}

struct OccupiedInspector(Vec<u16>);

impl PortInspector for OccupiedInspector {
    fn listeners(
        &self,
        port: u16,
    ) -> Result<Vec<ListenerInfo>, applymate_runtime_manager::port::PortInspectionError> {
        if self.0.contains(&port) {
            Ok(vec![ListenerInfo {
                port,
                address: "127.0.0.1".parse().expect("loopback"),
                owning_pid: 4242,
            }])
        } else {
            Ok(Vec::new())
        }
    }
}

fn allocator() -> PortAllocator<EmptyInspector> {
    PortAllocator::new(EmptyInspector)
}

/// Allocates one reservation per role from the supplied allocator.
fn reserve_all<I: PortInspector>(alloc: &mut PortAllocator<I>) -> Reservations {
    Reservations {
        mariadb: alloc
            .allocate(ServiceRole::MariaDb, None)
            .expect("mariadb")
            .id,
        laravel: alloc
            .allocate(ServiceRole::Laravel, None)
            .expect("laravel")
            .id,
        python_worker: alloc
            .allocate(ServiceRole::PythonWorker, None)
            .expect("worker")
            .id,
    }
}

fn assert_no_shell_string(arguments: &[String]) {
    for argument in arguments {
        for meta in ["&&", "||", "|", ">", "<", ";"] {
            assert!(!argument.contains(meta), "shell metacharacter in argument");
        }
    }
}

#[test]
fn default_install_root_is_helper_executable_parent() {
    let executable = std::env::current_exe().expect("current exe");
    let parent = executable.parent().expect("parent");
    assert_eq!(default_install_root().expect("default root"), parent);
    assert_eq!(
        install_root_from_executable(&executable).expect("derived root"),
        parent
    );
}

#[test]
fn intended_helper_placement_derives_the_install_root() {
    // Approved owner-local layout: the Helper sits directly in the install
    // root. The exact file name is installer-owned; only the parent matters.
    let helper = PathBuf::from(r"C:\Program Files\ApplyMate\ApplyMate.RuntimeManager.exe");
    let root = install_root_from_executable(&helper).expect("root");
    assert_eq!(root, PathBuf::from(r"C:\Program Files\ApplyMate"));
    assert_eq!(
        root.parent().expect("parent"),
        PathBuf::from(r"C:\Program Files")
    );
}

#[test]
fn nested_helper_does_not_walk_up_and_fails_closed() {
    let fixture = Fixture::new();
    let nested_dir = fixture.root.join("bin");
    fs::create_dir_all(&nested_dir).expect("nested bin");
    let helper = nested_dir.join("ApplyMate.RuntimeManager.exe");
    fs::write(&helper, b"").expect("helper placeholder");

    // Deterministic rule: the derived root is the immediate parent. No search
    // of ancestor directories and no PATH lookup is performed.
    let derived = install_root_from_executable(&helper).expect("derived root");
    assert_eq!(derived, nested_dir);
    assert_ne!(derived, fixture.root);

    // The nested directory lacks the runtime payload, so layout validation
    // fails closed instead of silently accepting an unexpected placement.
    let error = InstallLayout::from_roots(derived, fixture.user_data.clone())
        .expect_err("nested helper layout");
    assert!(
        matches!(error, InstallLayoutError::MissingPayloadDirectory { .. }),
        "{:?}",
        error
    );
}

#[test]
fn explicit_install_root_override_is_used() {
    let fixture = Fixture::new();
    let attached = format!("--install-root={}", fixture.root.to_string_lossy());
    let detached = vec![
        "--install-root".to_string(),
        fixture.root.to_string_lossy().into_owned(),
    ];
    for args in [vec![attached.clone()], detached] {
        let parsed = install_root_from_args(&args)
            .expect("parse")
            .expect("value");
        assert_eq!(parsed, fixture.root);
        let layout = InstallLayout::from_args(&args).expect("layout from override");
        assert_eq!(layout.install_root(), fixture.layout().install_root());
    }
}

#[test]
fn path_overrides_accept_valid_v2_layout() {
    let root = std::env::temp_dir().join("applymate-v2-test");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("install/runtime/mariadb-v2/bin")).unwrap();
    std::fs::write(root.join("install/runtime/mariadb-v2/bin/mysqld.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("install/app/backend")).unwrap();
    std::fs::create_dir_all(root.join("install/app/worker")).unwrap();
    std::fs::create_dir_all(root.join("install/runtime/php")).unwrap();
    std::fs::write(root.join("install/runtime/php/php.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("install/runtime/python")).unwrap();
    std::fs::write(root.join("install/runtime/python/python.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("appdata/ApplyMate")).unwrap();
    std::fs::create_dir_all(root.join("config/mariadb-v2")).unwrap();
    std::fs::write(root.join("config/mariadb-v2/my.ini"), b"").unwrap();
    std::fs::create_dir_all(root.join("data/mariadb-v2")).unwrap();

    let args = vec![
        "--install-root".to_string(),
        root.join("install").to_string_lossy().into_owned(),
        "--user-data-root".to_string(),
        root.join("appdata/ApplyMate")
            .to_string_lossy()
            .into_owned(),
        "--mariadb-runtime".to_string(),
        root.join("install/runtime/mariadb-v2")
            .to_string_lossy()
            .into_owned(),
        "--mariadb-config".to_string(),
        root.join("config/mariadb-v2/my.ini")
            .to_string_lossy()
            .into_owned(),
        "--mariadb-data".to_string(),
        root.join("data/mariadb-v2").to_string_lossy().into_owned(),
    ];
    let layout = InstallLayout::from_args(&args).expect("v2 layout");
    assert_eq!(
        layout.mariadb_executable(),
        root.join("install/runtime/mariadb-v2/bin/mysqld.exe")
    );
    assert_eq!(
        layout.mariadb_defaults_file(),
        root.join("config/mariadb-v2/my.ini")
    );
    assert_eq!(
        layout.mariadb_working_dir(),
        root.join("install/runtime/mariadb-v2")
    );
    assert_eq!(layout.user_data_root(), root.join("appdata/ApplyMate"));

    // Cleanup
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn path_override_rejects_runtime_outside_install_root() {
    let root = std::env::temp_dir().join("applymate-override-test");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("install/runtime/mariadb/bin")).unwrap();
    std::fs::write(root.join("install/runtime/mariadb/bin/mysqld.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("app/backend")).unwrap();
    std::fs::create_dir_all(root.join("app/worker")).unwrap();
    std::fs::create_dir_all(root.join("install/runtime/php")).unwrap();
    std::fs::write(root.join("install/runtime/php/php.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("install/runtime/python")).unwrap();
    std::fs::write(root.join("install/runtime/python/python.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("appdata/ApplyMate")).unwrap();

    let args = vec![
        "--install-root".to_string(),
        root.join("install").to_string_lossy().into_owned(),
        "--mariadb-runtime".to_string(),
        "C:\\Windows\\System32".to_string(),
    ];
    let result = InstallLayout::from_args(&args);
    assert!(result.is_err());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn path_override_rejects_traversal() {
    let root = std::env::temp_dir().join("applymate-traversal-test");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("install/runtime/mariadb/bin")).unwrap();
    std::fs::write(root.join("install/runtime/mariadb/bin/mysqld.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("app/backend")).unwrap();
    std::fs::create_dir_all(root.join("app/worker")).unwrap();
    std::fs::create_dir_all(root.join("install/runtime/php")).unwrap();
    std::fs::write(root.join("install/runtime/php/php.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("install/runtime/python")).unwrap();
    std::fs::write(root.join("install/runtime/python/python.exe"), b"").unwrap();
    std::fs::create_dir_all(root.join("appdata/ApplyMate")).unwrap();

    let args = vec![
        "--install-root".to_string(),
        root.join("install").to_string_lossy().into_owned(),
        "--mariadb-config".to_string(),
        root.join("install")
            .join("..")
            .join("..")
            .join("evil.ini")
            .to_string_lossy()
            .into_owned(),
    ];
    let result = InstallLayout::from_args(&args);
    assert!(result.is_err());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn user_data_root_is_separate_from_install_root() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    assert_eq!(layout.user_data_root(), fixture.user_data.as_path());
    assert!(!is_path_within(
        layout.install_root(),
        layout.user_data_root()
    ));
    assert!(!is_path_within(
        layout.user_data_root(),
        layout.install_root()
    ));
    assert_eq!(
        user_data_root_from_env()
            .expect("APPDATA or USERPROFILE must be available")
            .file_name()
            .and_then(|v| v.to_str()),
        Some("ApplyMate")
    );
}

#[test]
fn missing_payload_directory_is_rejected() {
    let fixture = Fixture::new();
    fs::remove_dir_all(fixture.root.join("runtime").join("php")).expect("remove php dir");
    let error = InstallLayout::from_roots(fixture.root.clone(), fixture.user_data.clone())
        .expect_err("invalid layout");
    assert!(
        matches!(error, InstallLayoutError::MissingPayloadDirectory { .. }),
        "{:?}",
        error
    );
}

#[test]
fn missing_executable_is_rejected() {
    let fixture = Fixture::new();
    fs::remove_file(
        fixture
            .root
            .join("runtime")
            .join("python")
            .join("python.exe"),
    )
    .expect("remove python.exe");
    let error = InstallLayout::from_roots(fixture.root.clone(), fixture.user_data.clone())
        .expect_err("invalid layout");
    assert!(
        matches!(error, InstallLayoutError::MissingExecutable { .. }),
        "{:?}",
        error
    );
}

#[test]
fn invalid_install_root_is_rejected() {
    let fixture = Fixture::new();
    let relative =
        InstallLayout::from_roots(PathBuf::from("relative-install"), fixture.user_data.clone())
            .expect_err("relative root");
    assert!(matches!(
        relative,
        InstallLayoutError::RelativeInstallRoot { .. }
    ));

    let missing = InstallLayout::from_roots(
        fixture.root.join("does-not-exist"),
        fixture.user_data.clone(),
    )
    .expect_err("missing root");
    assert!(matches!(
        missing,
        InstallLayoutError::InvalidInstallRoot { .. }
    ));
}

#[test]
fn path_traversal_and_path_escape_are_rejected() {
    let fixture = Fixture::new();
    let escaping = format!("{}\\..\\outside", fixture.root.to_string_lossy());
    let args = vec!["--install-root".to_string(), escaping];
    assert!(matches!(
        InstallLayout::from_args(&args),
        Err(InstallLayoutError::PathTraversal { .. })
    ));

    let outside = fixture.root.parent().expect("parent").join("outside");
    assert!(!is_path_within(fixture.layout().install_root(), &outside));
    assert!(is_path_within(
        fixture.layout().install_root(),
        &fixture.root.join("app").join("backend")
    ));
}

#[test]
fn overlapping_user_data_is_rejected() {
    let fixture = Fixture::new();
    let inside = fixture.root.join("user-data-inside");
    fs::create_dir_all(&inside).expect("inside dir");
    let error = InstallLayout::from_roots(fixture.root.clone(), inside).expect_err("overlap");
    assert!(
        matches!(error, InstallLayoutError::UserDataOverlap { .. }),
        "{:?}",
        error
    );
}

#[test]
#[cfg(windows)]
fn reparse_point_payload_is_rejected() {
    use std::os::windows::fs::symlink_dir;

    let fixture = Fixture::new();
    let outside = std::env::temp_dir().join(format!(
        "applymate-outside-{}",
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).expect("outside dir");

    let php_dir = fixture.root.join("runtime").join("php");
    fs::remove_dir_all(&php_dir).expect("remove php dir");
    if symlink_dir(&outside, &php_dir).is_err() {
        eprintln!("SKIP: symlink_dir requires elevated privileges on this host");
        let _ = fs::remove_dir_all(&outside);
        return;
    }
    let error = InstallLayout::from_roots(fixture.root.clone(), fixture.user_data.clone())
        .expect_err("reparse point layout");
    assert!(
        matches!(error, InstallLayoutError::ReparsePoint { .. }),
        "{:?}",
        error
    );
    let _ = fs::remove_dir_all(&outside);
}

#[test]
fn mariadb_spec_uses_exact_paths_structured_args_and_allocated_port() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut alloc = allocator();
    let reservations = reserve_all(&mut alloc);
    let specs = build_service_specs(&layout, &alloc, &reservations).expect("specs");
    let spec = specs.mariadb;

    assert_eq!(spec.kind, ServiceKind::MariaDb);
    assert_eq!(spec.role, ServiceRole::MariaDb);
    assert_eq!(
        spec.executable,
        layout.install_root().join("runtime/mariadb/bin/mysqld.exe")
    );
    assert_eq!(
        spec.working_directory,
        layout.install_root().join("runtime/mariadb")
    );
    assert_eq!(spec.expected_port, 3307);
    assert_eq!(
        spec.bind_address,
        LOOPBACK_HOST.parse::<IpAddr>().expect("loopback")
    );
    assert_eq!(
        spec.arguments,
        vec![format!(
            "--defaults-file={}",
            layout
                .mariadb_defaults_file()
                .to_string_lossy()
                .replace("\\", "/")
        ),]
    );
    assert!(is_path_within(
        layout.user_data_root(),
        &layout.mariadb_defaults_file()
    ));
    assert!(spec.environment.is_empty());
    assert_no_shell_string(&spec.arguments);
}

#[test]
fn laravel_spec_uses_exact_paths_structured_args_and_allocated_port() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut alloc = allocator();
    let reservations = reserve_all(&mut alloc);
    let specs = build_service_specs(&layout, &alloc, &reservations).expect("specs");
    let spec = specs.laravel;

    assert_eq!(spec.kind, ServiceKind::Laravel);
    assert_eq!(spec.role, ServiceRole::Laravel);
    assert_eq!(
        spec.executable,
        layout.install_root().join("runtime/php/php.exe")
    );
    assert_eq!(
        spec.working_directory,
        layout.install_root().join("app/backend")
    );
    assert_eq!(spec.expected_port, 8080);
    let config_path = layout.php_config_path().to_string_lossy().into_owned();
    assert_eq!(
        spec.arguments,
        vec![
            "-c".to_string(),
            config_path,
            "-S".to_string(),
            "127.0.0.1:8080".to_string(),
            "-t".to_string(),
            "public".to_string(),
            layout
                .laravel_working_dir()
                .join("server.php")
                .to_string_lossy()
                .into_owned(),
        ]
    );
    assert!(spec.bind_address.is_loopback());
    let keys: Vec<&str> = spec.environment.iter().map(|e| e.key.as_str()).collect();
    assert!(keys.contains(&"APPLYMATE_STATE_DIR"));
    assert!(keys.contains(&"PHPRC"));
    let state_dir_val = spec
        .environment
        .iter()
        .find(|e| e.key == "APPLYMATE_STATE_DIR")
        .expect("state dir env")
        .value
        .as_str();
    assert_eq!(
        state_dir_val,
        layout.runtime_state_dir().to_string_lossy()
    );
    assert_no_shell_string(&spec.arguments);
}

#[test]
fn worker_spec_uses_exact_paths_state_dir_and_allocated_port() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut alloc = allocator();
    let reservations = reserve_all(&mut alloc);
    let specs = build_service_specs(&layout, &alloc, &reservations).expect("specs");
    let spec = specs.python_worker;

    assert_eq!(spec.kind, ServiceKind::PythonWorker);
    assert_eq!(spec.role, ServiceRole::PythonWorker);
    assert_eq!(
        spec.executable,
        layout.install_root().join("runtime/python/python.exe")
    );
    assert_eq!(
        spec.working_directory,
        layout.install_root().join("app/worker")
    );
    assert_eq!(spec.expected_port, 8100);
    assert!(spec.bind_address.is_loopback());
    assert!(spec.environment.is_empty());

    let state_dir = layout.runtime_state_dir().to_string_lossy().into_owned();
    let launcher = layout
        .worker_working_dir()
        .join("launcher.py")
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        spec.arguments,
        vec![
            launcher,
            "--state-dir".to_string(),
            state_dir.clone(),
            "--host".to_string(),
            LOOPBACK_HOST.to_string(),
            "--port".to_string(),
            "8100".to_string(),
        ]
    );
    let state_index = spec
        .arguments
        .iter()
        .position(|arg| arg == "--state-dir")
        .expect("--state-dir");
    let propagated = PathBuf::from(&spec.arguments[state_index + 1]);
    assert_eq!(propagated, layout.runtime_state_dir());
    assert!(is_path_within(layout.user_data_root(), &propagated));
    assert!(!is_path_within(layout.install_root(), &propagated));
    assert_no_shell_string(&spec.arguments);
}

#[test]
fn ports_come_from_the_existing_allocator() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut alloc = PortAllocator::new(OccupiedInspector(vec![3307, 8080, 8100]));
    let reservations = reserve_all(&mut alloc);
    let specs = build_service_specs(&layout, &alloc, &reservations).expect("specs");
    assert_eq!(specs.mariadb.expected_port, 3308);
    assert_eq!(specs.laravel.expected_port, 8081);
    assert_eq!(specs.python_worker.expected_port, 8101);
    assert!(alloc.reservation_count() == 3);
}

#[test]
fn allocator_exhaustion_fails_closed() {
    let mut alloc = PortAllocator::new(OccupiedInspector((3307..=3317).collect()));
    assert!(matches!(
        alloc.allocate(ServiceRole::MariaDb, None),
        Err(PortAllocationError::RangeExhausted { .. })
    ));
    assert_eq!(alloc.reservation_count(), 0);
}

#[test]
fn foreign_and_missing_reservations_are_rejected() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut alloc = allocator();
    let reservations = reserve_all(&mut alloc);

    let mut other = allocator();
    let foreign: ReservationId = other
        .allocate(ServiceRole::MariaDb, None)
        .expect("foreign")
        .id;
    let swapped = Reservations {
        mariadb: reservations.mariadb,
        laravel: reservations.python_worker,
        python_worker: reservations.laravel,
    };
    assert!(matches!(
        build_service_specs(&layout, &alloc, &swapped),
        Err(ServiceSpecError::RoleMismatch { .. })
    ));
    let missing = Reservations {
        mariadb: foreign,
        ..reservations
    };
    assert!(matches!(
        build_service_specs(&layout, &alloc, &missing),
        Err(ServiceSpecError::MissingReservation { .. })
    ));
}

#[test]
fn no_secret_material_in_arguments_environment_or_debug() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut alloc = allocator();
    let reservations = reserve_all(&mut alloc);
    let specs = build_service_specs(&layout, &alloc, &reservations).expect("specs");
    for spec in specs.all() {
        if matches!(
            spec.kind,
            ServiceKind::Laravel | ServiceKind::QueueWorker | ServiceKind::Scheduler
        ) {
            let keys: Vec<&str> = spec.environment.iter().map(|e| e.key.as_str()).collect();
            assert!(keys.contains(&"APPLYMATE_STATE_DIR"));
            assert!(keys.contains(&"PHPRC"));
            for key in &keys {
                assert!(
                    *key == "APPLYMATE_STATE_DIR"
                        || *key == "PHPRC"
                        || *key == "APPLYMATE_RUNTIME_CONTROL_HASH"
                        || *key == "APPLYMATE_RUNTIME_START_GENERATION"
                        || *key == "APPLYMATE_USER_DATA_ROOT"
                        || *key == "LARAVEL_STORAGE_PATH"
                        || *key == "VIEW_COMPILED_PATH"
                        || *key == "APP_CONFIG_CACHE"
                        || *key == "APP_SERVICES_CACHE"
                        || *key == "APP_PACKAGES_CACHE"
                        || *key == "APP_ROUTES_CACHE"
                        || *key == "APP_EVENTS_CACHE"
                );
            }
        } else {
            assert!(spec.environment.is_empty());
        }
        for argument in &spec.arguments {
            assert!(!argument.to_ascii_lowercase().contains("token"));
            assert!(!argument.to_ascii_lowercase().contains("password"));
            assert!(!argument.to_ascii_lowercase().contains("secret"));
        }
        // Executables are absolute paths under the validated install root:
        // no PATH lookup and no current-working-directory resolution.
        assert!(spec.executable.is_absolute());
        assert!(is_path_within(layout.install_root(), &spec.executable));
        assert!(
            spec.executable
                .file_name()
                .and_then(|v| v.to_str())
                .expect("name")
                .len()
                > 3
        );
    }
    assert!(EnvVar::new("WORKER_TOKEN", "synthetic").is_err());
    assert!(EnvVar::new("PASSWORD", "synthetic").is_err());
    let safe = EnvVar::new("APP_ENV", "local").expect("safe env");
    assert!(!format!("{:?}", safe).contains("local"));
}

#[test]
fn unresolved_override_forms_are_rejected() {
    assert!(matches!(
        install_root_from_args(&["--install-root".to_string()]),
        Err(InstallLayoutError::InvalidOverride { .. })
    ));
    assert!(matches!(
        install_root_from_args(&["--install-root=".to_string()]),
        Err(InstallLayoutError::InvalidOverride { .. })
    ));
    assert!(matches!(
        install_root_from_args(&["--install-root".to_string(), "--other".to_string()]),
        Err(InstallLayoutError::InvalidOverride { .. })
    ));
    assert!(matches!(
        install_root_from_args(&["--other=value".to_string()]),
        Ok(None)
    ));
}
