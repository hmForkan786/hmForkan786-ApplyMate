//! Focused offline tests for generic first-run provisioning.
//!
//! Every fixture is a unique temporary directory. No real user state, protected
//! token, database, database port, named pipe, R16/R11/R8 resource, or packaged
//! executable is accessed. Process and state boundaries are mocked.

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use applymate_runtime_manager::diagnostics::InitDiagnostic;
use applymate_runtime_manager::first_run::{
    self, DatadirInitializer, FirstRunCoordinator, FirstRunFailure, FirstRunLayout,
    FirstRunRequest, FirstRunStage, FirstRunState, FirstRunStatus, IdentityClass, StateClass,
    StateProvisioner,
};
use applymate_runtime_manager::first_run_cli::{
    self, CliCategory, FilesystemRequestValidator, FirstRunCommand, RequestValidator, EXIT_OK,
    EXIT_PREFLIGHT_BLOCKED,
};
use applymate_runtime_manager::install_layout::{
    user_data_root_from_values, InstallLayout, InstallLayoutError, DEFAULT_INSTALL_ROOT,
};
use applymate_runtime_manager::mariadb_bootstrap::EXPECTED_SERVER_VERSION;
use applymate_runtime_manager::mariadb_identity::{MariaDbIdentity, IDENTITY_FILE};
use applymate_runtime_manager::mariadb_init::{
    build_args, ArtifactVerifier, DataDirClass, InitError, InitRequest, InitSuccess, APPROVED_PORT,
    INIT_EXE_SHA256,
};
use applymate_runtime_manager::state;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn unique_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let seq = COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "applymate-generic-first-run-{}-{}-{}",
        std::process::id(),
        nanos,
        seq
    ))
}

struct Fixture {
    install_root: PathBuf,
    user_data_root: PathBuf,
    state_dir: PathBuf,
    config_path: PathBuf,
    data_dir: PathBuf,
    verifier_path: PathBuf,
    request: FirstRunRequest,
}

impl Fixture {
    fn new() -> Self {
        let root = unique_dir();
        let install_root = root.join("install");
        let user_data_root = root.join("user-data");
        let basedir = install_root.join("runtime").join("mariadb");

        for dir in [
            install_root.join("runtime"),
            basedir.clone(),
            basedir.join("bin"),
            install_root.join("runtime").join("php"),
            install_root.join("runtime").join("python"),
            install_root.join("app"),
            install_root.join("app").join("backend"),
            install_root.join("app").join("worker"),
            user_data_root.join("runtime-state"),
            user_data_root.join("mariadb"),
            user_data_root.join("database"),
        ] {
            fs::create_dir_all(dir).expect("fixture directory");
        }
        for executable in [
            basedir.join("bin").join("mysqld.exe"),
            install_root.join("runtime").join("php").join("php.exe"),
            install_root
                .join("runtime")
                .join("python")
                .join("python.exe"),
            basedir.join("bin").join("mariadb-install-db.exe"),
        ] {
            fs::write(executable, b"mock").expect("fixture executable");
        }

        let state_dir = user_data_root.join("runtime-state");
        let config_path = user_data_root.join("mariadb").join("my.ini");
        let data_dir = user_data_root.join("database");
        write_config(&config_path, &data_dir, &basedir);

        let layout = InstallLayout::from_roots(install_root.clone(), user_data_root.clone())
            .expect("valid generic layout");
        let verifier_path = basedir.join("bin").join("verified-install-db.exe");
        let request = FirstRunRequest::for_install_layout(&layout);

        Self {
            install_root,
            user_data_root,
            state_dir,
            config_path,
            data_dir,
            verifier_path,
            request,
        }
    }

    fn args(&self, execute: bool) -> Vec<String> {
        let mut args = vec![
            "--install-root".to_string(),
            self.install_root.to_string_lossy().into_owned(),
            "--user-data-root".to_string(),
            self.user_data_root.to_string_lossy().into_owned(),
        ];
        if execute {
            args.push("--execute".to_string());
        }
        args
    }
}

fn write_config(path: &Path, data_dir: &Path, basedir: &Path) {
    let parent = path.parent().expect("config parent");
    let text = format!(
        "# Generic first-run non-secret fixture.\n\
         [mysqld]\n\
         bind-address=127.0.0.1\n\
         port={}\n\
         basedir={}\n\
         datadir={}\n\
         character-set-server=utf8mb4\n\
         collation-server=utf8mb4_unicode_ci\n\
         default-storage-engine=InnoDB\n\
         innodb_buffer_pool_size=64M\n\
         log-error={}\n\
         pid-file={}\n\
         skip-name-resolve\n",
        APPROVED_PORT,
        basedir.to_string_lossy(),
        data_dir.to_string_lossy(),
        parent.join("mariadb-error.log").to_string_lossy(),
        parent.join("mariadb.pid").to_string_lossy()
    );
    fs::write(path, text).expect("write config");
}

fn write_install_id(state_dir: &Path) {
    fs::write(
        state_dir.join("install.id"),
        b"install_id=0123456789abcdef\n",
    )
    .expect("write install id");
}

fn write_valid_state(state_dir: &Path) {
    write_install_id(state_dir);
    fs::write(
        state_dir.join("runtime.json"),
        b"{\"schema\":1,\"runtime_state\":\"stopped\"}\n",
    )
    .expect("write runtime state");
    fs::write(state_dir.join("helper.log"), b"").expect("write helper log");
    fs::write(
        state_dir.join("control.token"),
        b"v=1\ntoken_hex=0000000000000000000000000000000000000000000000000000000000000000\nissued_unix_ms=1\nexpires_unix_ms=4102444800000\n",
    )
    .expect("write dummy token fixture");
}

fn write_initialized_datadir(data_dir: &Path) {
    fs::write(data_dir.join("my.ini"), b"[mysqld]\n").expect("config copy");
    fs::create_dir_all(data_dir.join("mysql")).expect("system tables");
    fs::write(data_dir.join("mysql").join("user.frm"), b"table").expect("system table");
    fs::write(data_dir.join("aria_log_control"), b"aria").expect("storage marker");
}

#[derive(Clone)]
struct MockVerifier {
    path: PathBuf,
}

impl ArtifactVerifier for MockVerifier {
    fn verify(&self, _request: &InitRequest) -> Result<PathBuf, InitError> {
        Ok(self.path.clone())
    }
}

struct MockStateProvisioner {
    calls: Rc<RefCell<usize>>,
}

impl StateProvisioner for MockStateProvisioner {
    fn provision(&self, state_dir: &Path) -> Result<(), FirstRunFailure> {
        *self.calls.borrow_mut() += 1;
        if state_dir.join("install.id").exists() {
            fs::write(
                state_dir.join("runtime.json"),
                b"{\"schema\":1,\"runtime_state\":\"stopped\"}\n",
            )
            .expect("runtime state");
            fs::write(state_dir.join("helper.log"), b"").expect("helper log");
            fs::write(
                state_dir.join("control.token"),
                b"v=1\ntoken_hex=0000000000000000000000000000000000000000000000000000000000000000\nissued_unix_ms=1\nexpires_unix_ms=4102444800000\n",
            )
            .expect("dummy token");
        } else {
            write_valid_state(state_dir);
        }
        Ok(())
    }
}

struct MockInitializer {
    calls: Rc<RefCell<usize>>,
}

impl DatadirInitializer for MockInitializer {
    fn initialize(&self, request: &InitRequest) -> Result<InitSuccess, InitError> {
        *self.calls.borrow_mut() += 1;
        write_initialized_datadir(&request.data_dir);
        Ok(InitSuccess {
            executable: PathBuf::from("mock-mariadb-install-db.exe"),
            args: build_args(&request.config_path, &request.data_dir),
            data_dir: request.data_dir.clone(),
            diagnostic: InitDiagnostic::success(
                Path::new("mock-mariadb-install-db.exe"),
                Some(0),
                true,
                &[],
                0,
                &[],
                0,
                None,
                INIT_EXE_SHA256,
            ),
        })
    }
}

#[allow(clippy::type_complexity)]
fn coordinator(
    fixture: &Fixture,
) -> (
    FirstRunCoordinator<MockVerifier, MockStateProvisioner, MockInitializer>,
    Rc<RefCell<usize>>,
    Rc<RefCell<usize>>,
) {
    let state_calls = Rc::new(RefCell::new(0usize));
    let init_calls = Rc::new(RefCell::new(0usize));
    let coordinator = FirstRunCoordinator::new(
        MockVerifier {
            path: fixture.verifier_path.clone(),
        },
        MockStateProvisioner {
            calls: Rc::clone(&state_calls),
        },
        MockInitializer {
            calls: Rc::clone(&init_calls),
        },
    );
    (coordinator, state_calls, init_calls)
}

struct FixedCoordinator {
    status: FirstRunStatus,
    preflight_calls: Rc<RefCell<usize>>,
    execute_calls: Rc<RefCell<usize>>,
}

impl first_run_cli::FirstRunCliCoordinator for FixedCoordinator {
    fn preflight(&self, _request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
        *self.preflight_calls.borrow_mut() += 1;
        Ok(self.status.clone())
    }

    fn execute(&self, _request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
        *self.execute_calls.borrow_mut() += 1;
        Ok(self.status.clone())
    }
}

fn cli_status(state: FirstRunState) -> FirstRunStatus {
    FirstRunStatus {
        state,
        state_class: StateClass::PreservableInstallId,
        identity_class: IdentityClass::RecordDeferred,
        datadir_class: DataDirClass::Empty,
        blocker_stage: None,
        state_provision_invoked: false,
        initializer_invoked: false,
        initializer_diagnostic: None,
    }
}

fn fixed_coordinator(
    state: FirstRunState,
) -> (FixedCoordinator, Rc<RefCell<usize>>, Rc<RefCell<usize>>) {
    let preflight_calls = Rc::new(RefCell::new(0usize));
    let execute_calls = Rc::new(RefCell::new(0usize));
    (
        FixedCoordinator {
            status: cli_status(state),
            preflight_calls: Rc::clone(&preflight_calls),
            execute_calls: Rc::clone(&execute_calls),
        },
        preflight_calls,
        execute_calls,
    )
}

#[test]
fn generic_install_root_is_accepted_with_separate_user_state() {
    let fixture = Fixture::new();
    let (coordinator, preflight_calls, execute_calls) =
        fixed_coordinator(FirstRunState::InitializationEligible);

    let outcome = first_run_cli::run(
        &fixture.args(false),
        &coordinator,
        &FilesystemRequestValidator,
    );

    assert_eq!(outcome.exit_code, EXIT_OK);
    assert_eq!(outcome.category, CliCategory::PreflightPassed);
    assert_eq!(fixture.request.layout, FirstRunLayout::UserData);
    assert_eq!(fixture.request.install_root, fixture.install_root);
    assert_eq!(fixture.request.state_dir, fixture.state_dir);
    assert_eq!(fixture.request.config_path, fixture.config_path);
    assert_eq!(fixture.request.data_dir, fixture.data_dir);
    assert!(!fixture
        .request
        .isolated_root
        .starts_with(&fixture.install_root));
    assert_eq!(*preflight_calls.borrow(), 1);
    assert_eq!(*execute_calls.borrow(), 0);
}

#[test]
fn contained_user_data_path_overrides_are_accepted() {
    let fixture = Fixture::new();
    let state_dir = fixture.user_data_root.join("custom-state");
    let config_path = fixture.user_data_root.join("custom-mariadb").join("my.ini");
    let data_dir = fixture.user_data_root.join("custom-database");
    fs::create_dir_all(&state_dir).expect("state override");
    fs::create_dir_all(config_path.parent().expect("config parent")).expect("config override");
    fs::create_dir_all(&data_dir).expect("data override");
    write_config(
        &config_path,
        &data_dir,
        &fixture.install_root.join("runtime").join("mariadb"),
    );

    let mut args = fixture.args(false);
    args.extend([
        "--state-dir".to_string(),
        state_dir.to_string_lossy().into_owned(),
        "--mariadb-config".to_string(),
        config_path.to_string_lossy().into_owned(),
        "--mariadb-data".to_string(),
        data_dir.to_string_lossy().into_owned(),
    ]);
    let command = first_run_cli::parse_args(&args).expect("override arguments");
    let request = FilesystemRequestValidator
        .validate(&command)
        .expect("contained overrides");

    assert!(request.path_overrides_used);
    assert_eq!(request.state_dir, state_dir);
    assert_eq!(request.config_path, config_path);
    assert_eq!(request.data_dir, data_dir);
    assert!(first_run::validate_request(&request).is_ok());
}

#[test]
fn override_outside_user_data_is_rejected() {
    let fixture = Fixture::new();
    let outside_state = fixture
        .user_data_root
        .parent()
        .expect("fixture root")
        .join("outside-state");

    let mut args = fixture.args(false);
    args.extend([
        "--state-dir".to_string(),
        outside_state.to_string_lossy().into_owned(),
    ]);
    let command = first_run_cli::parse_args(&args).expect("override arguments");
    let failure = FilesystemRequestValidator
        .validate(&command)
        .expect_err("outside override must be rejected");

    assert_eq!(failure.code, "user_data_containment_failed");
}

#[test]
fn config_and_data_overrides_outside_user_data_are_rejected() {
    let fixture = Fixture::new();
    let outside = fixture
        .user_data_root
        .parent()
        .expect("fixture root")
        .join("outside-overrides");

    for option in ["--mariadb-config", "--mariadb-data"] {
        let mut args = fixture.args(false);
        args.extend([
            option.to_string(),
            outside.join("my.ini").to_string_lossy().into_owned(),
        ]);
        let command = first_run_cli::parse_args(&args).expect("override arguments");
        let failure = FilesystemRequestValidator
            .validate(&command)
            .expect_err("outside override must be rejected");

        assert_eq!(failure.code, "user_data_containment_failed");
    }
}

#[test]
fn equal_user_data_path_overrides_are_rejected() {
    let fixture = Fixture::new();
    let shared_path = fixture.user_data_root.join("shared");

    let mut args = fixture.args(false);
    args.extend([
        "--state-dir".to_string(),
        shared_path.to_string_lossy().into_owned(),
        "--mariadb-data".to_string(),
        shared_path.to_string_lossy().into_owned(),
    ]);
    let command = first_run_cli::parse_args(&args).expect("override arguments");
    let failure = FilesystemRequestValidator
        .validate(&command)
        .expect_err("equal state and data paths must be rejected");

    assert_eq!(failure.code, "user_data_layout_conflict");
}

#[test]
fn relative_install_root_is_rejected() {
    let error =
        first_run_cli::parse_args(&["--install-root".to_string(), r"relative\root".to_string()])
            .expect_err("relative root must be rejected");

    assert_eq!(error, first_run_cli::CliErrorCode::MalformedInstallRoot);
    assert_eq!(error.as_str(), "malformed_install_root");
}

#[test]
fn r16_hardcoding_is_absent_from_production_cli() {
    let source = include_str!("../src/first_run_cli.rs");
    assert!(!source.contains("EXPECTED_ISOLATED_ROOT"));
    assert!(!source.contains("EXPECTED_INSTALL_ID"));
    assert!(!source.contains("R16-Isolated"));
    assert!(!source.contains("--isolated-root"));
}

#[test]
fn development_and_production_roots_are_separate() {
    assert_eq!(DEFAULT_INSTALL_ROOT, r"C:\Program Files\ApplyMate");

    let fixture = Fixture::new();
    let request = FirstRunRequest {
        layout: FirstRunLayout::UserData,
        isolated_root: fixture.user_data_root.clone(),
        path_overrides_used: false,
        state_dir: fixture.state_dir.clone(),
        install_root: PathBuf::from(r"C:\xampp\htdocs\Laravel\ApplyMate"),
        config_path: fixture.config_path.clone(),
        data_dir: fixture.data_dir.clone(),
    };
    let error = first_run::validate_request(&request).expect_err("XAMPP root must be rejected");
    assert_eq!(error.code, "xampp_path_rejected");
}

#[test]
fn user_state_resolves_from_appdata_without_profile_hardcoding() {
    let appdata = OsString::from(r"C:\Users\Test\AppData\Roaming");
    let expected = PathBuf::from(r"C:\Users\Test\AppData\Roaming\ApplyMate");

    assert_eq!(
        user_data_root_from_values(Some(appdata), None).expect("APPDATA resolution"),
        expected
    );
    let profile_fallback = user_data_root_from_values(None, Some(OsString::from(r"C:\Users\Test")))
        .expect("USERPROFILE fallback");
    assert_eq!(profile_fallback, expected);
    assert_eq!(
        user_data_root_from_values(None, None),
        Err(InstallLayoutError::UserDataRootUnavailable)
    );
}

#[test]
fn new_installation_provisions_state_and_datadir_once() {
    let fixture = Fixture::new();
    let (coordinator, state_calls, init_calls) = coordinator(&fixture);

    let status = coordinator
        .execute(&fixture.request)
        .expect("first-run execution");

    assert_eq!(status.state, FirstRunState::InitializationCompleted);
    assert_eq!(status.state_class, StateClass::AlreadyProvisioned);
    assert_eq!(*state_calls.borrow(), 1);
    assert_eq!(*init_calls.borrow(), 1);
}

#[test]
fn existing_install_id_is_preserved() {
    let fixture = Fixture::new();
    write_install_id(&fixture.state_dir);
    let before = fs::read(fixture.state_dir.join("install.id")).expect("install id before");
    let (coordinator, state_calls, init_calls) = coordinator(&fixture);

    let status = coordinator
        .execute(&fixture.request)
        .expect("first-run execution");

    let after = fs::read(fixture.state_dir.join("install.id")).expect("install id after");
    assert_eq!(before, after);
    assert_eq!(status.state, FirstRunState::InitializationCompleted);
    assert_eq!(*state_calls.borrow(), 1);
    assert_eq!(*init_calls.borrow(), 1);
}

#[test]
fn existing_control_token_is_never_overwritten() {
    let fixture = Fixture::new();
    write_valid_state(&fixture.state_dir);
    write_initialized_datadir(&fixture.data_dir);
    let token_path = fixture.state_dir.join("control.token");
    let before = fs::read(&token_path).expect("token before");
    let (coordinator, state_calls, init_calls) = coordinator(&fixture);

    let status = coordinator
        .execute(&fixture.request)
        .expect("already provisioned is a conflict status");

    let after = fs::read(&token_path).expect("token after");
    assert_eq!(before, after);
    assert_eq!(status.state, FirstRunState::AlreadyProvisioned);
    assert_eq!(*state_calls.borrow(), 0);
    assert_eq!(*init_calls.borrow(), 0);
}

#[test]
fn path_containment_and_reparse_boundaries_are_enforced() {
    let fixture = Fixture::new();
    let mut outside_request = fixture.request.clone();
    outside_request.config_path = fixture
        .user_data_root
        .join("..")
        .join("evil")
        .join("my.ini");
    let error = first_run::validate_request(&outside_request).expect_err("outside config rejected");
    assert_eq!(error.code, "path_traversal");

    let overlap = InstallLayout::from_roots(
        fixture.user_data_root.clone(),
        fixture.user_data_root.clone(),
    )
    .expect_err("root overlap must be rejected");
    assert!(matches!(
        overlap,
        InstallLayoutError::UserDataOverlap { .. }
    ));

    let outside = unique_dir();
    fs::create_dir_all(&outside).expect("reparse target");
    let link = unique_dir();
    if std::os::windows::fs::symlink_dir(&outside, &link).is_err() {
        eprintln!("skipping reparse assertion: symlink creation is not permitted here");
        return;
    }
    let command = FirstRunCommand {
        install_root: link,
        user_data_root: Some(fixture.user_data_root.clone()),
        state_dir: None,
        mariadb_config: None,
        mariadb_data: None,
        execute: false,
    };
    let failure = FilesystemRequestValidator
        .validate(&command)
        .expect_err("reparse install root must be rejected");
    assert_eq!(failure.code, "reparse_point_rejected");
}

#[test]
fn partial_state_blocks_execution_until_it_is_repaired() {
    let partial = Fixture::new();
    write_install_id(&partial.state_dir);
    fs::write(
        partial.state_dir.join("runtime.json"),
        b"{\"schema\":1,\"runtime_state\":\"stopped\"}\n",
    )
    .expect("partial runtime state");
    let (partial_coordinator, state_calls, init_calls) = coordinator(&partial);
    let blocked = partial_coordinator
        .execute(&partial.request)
        .expect("conflict status");
    assert_eq!(blocked.state, FirstRunState::PartiallyProvisioned);
    assert_eq!(*state_calls.borrow(), 0);
    assert_eq!(*init_calls.borrow(), 0);

    let repaired = Fixture::new();
    write_install_id(&repaired.state_dir);
    let (retry_coordinator, state_calls, init_calls) = coordinator(&repaired);
    let retry = retry_coordinator
        .execute(&repaired.request)
        .expect("safe retry");
    assert_eq!(retry.state, FirstRunState::InitializationCompleted);
    assert_eq!(*state_calls.borrow(), 1);
    assert_eq!(*init_calls.borrow(), 1);
}

#[test]
fn conflicting_mariadb_identity_fails_before_mutation() {
    let fixture = Fixture::new();
    let layout =
        InstallLayout::from_roots(fixture.install_root.clone(), fixture.user_data_root.clone())
            .expect("layout");
    let mut identity = MariaDbIdentity::from_layout(
        &layout,
        APPROVED_PORT,
        "applymate_shutdown",
        EXPECTED_SERVER_VERSION,
    )
    .expect("identity");
    identity.install_root = r"C:\Program Files\WrongInstall".to_string();
    fs::write(fixture.state_dir.join(IDENTITY_FILE), identity.to_json()).expect("identity fixture");
    let (coordinator, state_calls, init_calls) = coordinator(&fixture);

    let failure = coordinator
        .preflight(&fixture.request)
        .expect_err("conflicting identity must fail closed");

    assert_eq!(failure.stage, FirstRunStage::InstallIdentity);
    assert_eq!(failure.code, "identity_record_conflict");
    assert_eq!(*state_calls.borrow(), 0);
    assert_eq!(*init_calls.borrow(), 0);
}

#[test]
fn missing_mariadb_payload_fails_before_coordinator() {
    let fixture = Fixture::new();
    let missing = fixture
        .install_root
        .join("runtime")
        .join("php")
        .join("php.exe");
    fs::write(&missing, b"mock").expect("precondition");
    fs::remove_file(&missing).expect("remove only this temporary fixture executable");
    let (coordinator, preflight_calls, execute_calls) =
        fixed_coordinator(FirstRunState::InitializationEligible);

    let outcome = first_run_cli::run(
        &fixture.args(false),
        &coordinator,
        &FilesystemRequestValidator,
    );

    assert_eq!(outcome.exit_code, EXIT_PREFLIGHT_BLOCKED);
    assert_eq!(outcome.category, CliCategory::PreflightBlocked);
    assert!(outcome.output.contains("code=runtime_payload_missing"));
    assert_eq!(*preflight_calls.borrow(), 0);
    assert_eq!(*execute_calls.borrow(), 0);
}

#[test]
fn helper_pipe_name_matches_laravel_client_contract() {
    let fixture = Fixture::new();
    write_install_id(&fixture.state_dir);
    let base_pipe = state::pipe_name(&fixture.state_dir).expect("pipe name");
    assert_eq!(
        base_pipe,
        r"\\.\pipe\ApplyMate.RuntimeManager.0123456789abcdef"
    );

    let marker = "ApplyMate.RuntimeManager.AppKey.";
    let helper_source = include_str!("../src/server.rs");
    let config_client = include_str!("../../backend/app/Services/RuntimeConfigClient.php");
    let key_client = include_str!("../../backend/app/Services/PipeRuntimeAppKeyClient.php");
    assert!(helper_source.contains(marker));
    assert!(config_client.contains(marker));
    assert!(key_client.contains(marker));
}
