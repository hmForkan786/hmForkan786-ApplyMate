//! R24 focused offline tests for first-run provisioning coordination.
//!
//! Fixtures live in unique temporary directories. State provisioning and the
//! R23 process boundary are mocked; no real installation, token, database,
//! service, pipe, or MariaDB utility is touched or executed.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use applymate_runtime_manager::diagnostics::{DiagnosticCategory, FinalValidation, InitDiagnostic};
use applymate_runtime_manager::first_run::{
    DatadirInitializer, FirstRunCoordinator, FirstRunFailure, FirstRunRequest, FirstRunStage,
    FirstRunState, IdentityClass, StateClass, StateProvisioner,
};
use applymate_runtime_manager::mariadb_init::{
    build_args, ArtifactVerifier, DataDirClass, InitError, InitRequest, InitSuccess, APPROVED_PORT,
    INIT_EXE_SHA256,
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    root: PathBuf,
    request: FirstRunRequest,
    basedir: PathBuf,
    state_dir: PathBuf,
    config_path: PathBuf,
    data_dir: PathBuf,
}

fn unique_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let seq = COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "applymate-r24-first-run-{}-{}-{}",
        std::process::id(),
        nanos,
        seq
    ))
}

fn fixture() -> Fixture {
    let root = unique_dir();
    let request = FirstRunRequest::for_isolated_root(root.join("isolated"));
    let basedir = request.install_root.join("runtime").join("mariadb");
    for dir in [
        &request.isolated_root,
        &request.state_dir,
        &request.install_root,
        &basedir,
        request.config_path.parent().expect("config parent"),
        &request.data_dir,
    ] {
        fs::create_dir_all(dir).expect("fixture dir");
    }
    write_config(
        &request.config_path,
        APPROVED_PORT,
        &request.data_dir,
        &basedir,
        "utf8mb4",
    );

    Fixture {
        state_dir: request.state_dir.clone(),
        config_path: request.config_path.clone(),
        data_dir: request.data_dir.clone(),
        root,
        request,
        basedir,
    }
}

fn write_config(path: &Path, port: u16, data_dir: &Path, basedir: &Path, charset: &str) {
    let parent = path.parent().expect("config parent");
    let text = format!(
        "# Non-secret isolated MariaDB configuration fixture.\n\
         [mysqld]\n\
         bind-address=127.0.0.1\n\
         port={}\n\
         basedir={}\n\
         datadir={}\n\
         character-set-server={}\n\
         collation-server=utf8mb4_unicode_ci\n\
         default-storage-engine=InnoDB\n\
         innodb_buffer_pool_size=64M\n\
         log-error={}\n\
         pid-file={}\n\
         skip-name-resolve\n",
        port,
        basedir.to_string_lossy(),
        data_dir.to_string_lossy(),
        charset,
        parent.join("mariadb-error.log").to_string_lossy(),
        parent.join("mariadb.pid").to_string_lossy()
    );
    fs::write(path, text).expect("write config");
}

fn write_valid_state(state_dir: &Path) {
    let token_hex = "0".repeat(64);
    fs::write(
        state_dir.join("install.id"),
        b"install_id=0123456789abcdef\n",
    )
    .expect("install id");
    fs::write(
        state_dir.join("runtime.json"),
        b"{\"schema\":1,\"runtime_state\":\"stopped\"}\n",
    )
    .expect("runtime json");
    fs::write(state_dir.join("helper.log"), b"").expect("helper log");
    fs::write(
        state_dir.join("control.token"),
        format!(
            "v=1\ntoken_hex={}\nissued_unix_ms=1\nexpires_unix_ms=4102444800000\n",
            token_hex
        ),
    )
    .expect("dummy token");
}

fn write_initialized_datadir(data_dir: &Path) {
    fs::write(data_dir.join("my.ini"), b"[mysqld]\n").expect("config copy");
    fs::create_dir_all(data_dir.join("mysql")).expect("system tables");
    fs::write(data_dir.join("mysql").join("user.frm"), b"system table").expect("system table");
    fs::write(data_dir.join("aria_log_control"), b"aria").expect("aria marker");
}

#[derive(Clone)]
struct MockVerifier {
    result: Result<PathBuf, InitError>,
}

impl ArtifactVerifier for MockVerifier {
    fn verify(&self, _request: &InitRequest) -> Result<PathBuf, InitError> {
        self.result.clone()
    }
}

fn mock_verifier(fixture: &Fixture) -> MockVerifier {
    MockVerifier {
        result: Ok(fixture.basedir.join("bin").join("verified-install-db.exe")),
    }
}

#[derive(Clone, Copy)]
enum InitEffect {
    None,
    Initialize,
}

struct RecordingStateProvisioner {
    calls: Rc<RefCell<usize>>,
}

impl StateProvisioner for RecordingStateProvisioner {
    fn provision(&self, state_dir: &Path) -> Result<(), FirstRunFailure> {
        *self.calls.borrow_mut() += 1;
        write_valid_state(state_dir);
        Ok(())
    }
}

struct RecordingInitializer {
    calls: Rc<RefCell<Vec<PathBuf>>>,
    effect: InitEffect,
    outcome: Result<(), InitError>,
}

impl DatadirInitializer for RecordingInitializer {
    fn initialize(&self, request: &InitRequest) -> Result<InitSuccess, InitError> {
        self.calls.borrow_mut().push(request.data_dir.clone());
        match self.effect {
            InitEffect::None => {}
            InitEffect::Initialize => write_initialized_datadir(&request.data_dir),
        }
        self.outcome.clone()?;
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
    _fixture: &Fixture,
    verifier: MockVerifier,
    effect: InitEffect,
) -> (
    FirstRunCoordinator<MockVerifier, RecordingStateProvisioner, RecordingInitializer>,
    Rc<RefCell<usize>>,
    Rc<RefCell<Vec<PathBuf>>>,
) {
    let state_calls = Rc::new(RefCell::new(0usize));
    let init_calls = Rc::new(RefCell::new(Vec::new()));
    let state_provisioner = RecordingStateProvisioner {
        calls: Rc::clone(&state_calls),
    };
    let initializer = RecordingInitializer {
        calls: Rc::clone(&init_calls),
        effect,
        outcome: Ok(()),
    };
    (
        FirstRunCoordinator::new(verifier, state_provisioner, initializer),
        state_calls,
        init_calls,
    )
}

fn snapshot_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read_dir") {
            let entry = entry.expect("entry");
            let path = entry.path();
            let rel = path
                .strip_prefix(base)
                .expect("prefix")
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                out.insert(format!("{}/", rel), Vec::new());
                walk(base, &path, out);
            } else {
                out.insert(rel, fs::read(&path).expect("read file"));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[test]
fn valid_r22_state_is_accepted() {
    let fixture = fixture();
    write_valid_state(&fixture.state_dir);
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::None);

    let status = coord.preflight(&fixture.request).expect("preflight");

    assert_eq!(status.state_class, StateClass::AlreadyProvisioned);
    assert_eq!(status.identity_class, IdentityClass::RecordDeferred);
    assert_eq!(status.state, FirstRunState::InitializationEligible);
    assert_eq!(status.blocker_stage, None);
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn existing_install_id_is_preserved() {
    let fixture = fixture();
    write_valid_state(&fixture.state_dir);
    let id_path = fixture.state_dir.join("install.id");
    let before = fs::read(&id_path).expect("install id before");
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

    let status = coord.execute(&fixture.request).expect("execute");

    assert_eq!(fs::read(&id_path).expect("install id after"), before);
    assert_eq!(
        *state_calls.borrow(),
        0,
        "valid R22 state must not be rewritten"
    );
    assert_eq!(init_calls.borrow().len(), 1);
    assert_eq!(status.state, FirstRunState::InitializationCompleted);
    assert!(status.datadir_initialized());
}

#[test]
fn malformed_state_blocks_the_workflow() {
    let fixture = fixture();
    fs::write(fixture.state_dir.join("install.id"), b"install_id=bad\n").expect("malformed id");
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

    let error = coord
        .execute(&fixture.request)
        .expect_err("malformed state must block");

    assert_eq!(error.stage, FirstRunStage::StateDirectory);
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn invalid_runtime_configuration_blocks_the_workflow() {
    let fixture = fixture();
    write_config(
        &fixture.config_path,
        APPROVED_PORT,
        &fixture.data_dir,
        &fixture.basedir,
        "latin1",
    );
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

    let error = coord
        .execute(&fixture.request)
        .expect_err("invalid config must block");

    assert_eq!(error.stage, FirstRunStage::RuntimeConfig);
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn wrong_mariadb_version_blocks_the_workflow() {
    let fixture = fixture();
    let verifier = MockVerifier {
        result: Err(InitError::WrongVersion {
            found: "10.6.21".to_string(),
        }),
    };
    let (coord, state_calls, init_calls) = coordinator(&fixture, verifier, InitEffect::Initialize);

    let error = coord
        .execute(&fixture.request)
        .expect_err("wrong version must block");

    assert_eq!(error.stage, FirstRunStage::ArtifactIdentity);
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn unsafe_mariadb_paths_block_the_workflow() {
    for foreign in [
        r"C:\xampp\mysql",
        r"C:\ApplyMate-Integration-Test\R11-Isolated\install",
        r"C:\ApplyMate-Integration-Test\R8-Isolated\install",
    ] {
        let mut fixture = fixture();
        fixture.request.install_root = PathBuf::from(foreign);
        let (coord, state_calls, init_calls) =
            coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

        let error = coord
            .execute(&fixture.request)
            .expect_err("foreign path must block");

        assert_eq!(error.stage, FirstRunStage::InstallIdentity);
        assert_eq!(*state_calls.borrow(), 0);
        assert!(init_calls.borrow().is_empty());
    }
}

#[test]
fn invalid_port_blocks_the_workflow() {
    for port in [3306_u16, 3307] {
        let fixture = fixture();
        write_config(
            &fixture.config_path,
            port,
            &fixture.data_dir,
            &fixture.basedir,
            "utf8mb4",
        );
        let (coord, state_calls, init_calls) =
            coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

        let error = coord
            .execute(&fixture.request)
            .expect_err("foreign port must block");

        assert_eq!(error.stage, FirstRunStage::RuntimeConfig);
        assert_eq!(error.code, "mariadb_init_port_rejected");
        assert_eq!(*state_calls.borrow(), 0);
        assert!(init_calls.borrow().is_empty());
    }
}

#[test]
fn existing_initialized_datadir_is_rejected() {
    let fixture = fixture();
    write_initialized_datadir(&fixture.data_dir);
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

    let status = coord.preflight(&fixture.request).expect("preflight");

    assert_eq!(status.state, FirstRunState::PartiallyProvisioned);
    assert_eq!(status.datadir_class, DataDirClass::Initialized);
    assert_eq!(
        status.blocker_stage,
        Some(FirstRunStage::DataDirEligibility)
    );
    assert!(!status.datadir_initialized());
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn partial_datadir_is_reported_without_cleanup() {
    let fixture = fixture();
    let partial = fixture.data_dir.join("ibdata1");
    fs::write(&partial, b"partial database file").expect("partial marker");
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

    let status = coord.preflight(&fixture.request).expect("preflight");

    assert_eq!(status.state, FirstRunState::PartiallyProvisioned);
    assert_eq!(status.datadir_class, DataDirClass::Partial);
    assert_eq!(
        status.blocker_stage,
        Some(FirstRunStage::DataDirEligibility)
    );
    assert!(partial.is_file(), "partial evidence must be preserved");
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn r23_initializer_is_reached_only_after_all_preflight_checks_pass() {
    let execute_fixture = fixture();
    let (coord, state_calls, init_calls) = coordinator(
        &execute_fixture,
        mock_verifier(&execute_fixture),
        InitEffect::Initialize,
    );

    let status = coord.execute(&execute_fixture.request).expect("execute");

    assert_eq!(status.state, FirstRunState::InitializationCompleted);
    assert_eq!(*state_calls.borrow(), 1);
    assert_eq!(init_calls.borrow().len(), 1);
    let diagnostic = status
        .initializer_diagnostic
        .as_ref()
        .expect("initializer diagnostic");
    assert_eq!(diagnostic.category, DiagnosticCategory::Success);
    assert_eq!(
        diagnostic.final_validation,
        FinalValidation::DatadirVerified
    );

    let preflight_fixture = fixture();
    let (preflight_coord, _, preflight_init_calls) = coordinator(
        &preflight_fixture,
        mock_verifier(&preflight_fixture),
        InitEffect::Initialize,
    );
    let _ = preflight_coord
        .preflight(&preflight_fixture.request)
        .expect("preflight");
    assert!(preflight_init_calls.borrow().is_empty());
}

#[test]
fn earlier_stage_failure_prevents_later_stage_invocation() {
    let fixture = fixture();
    fs::write(
        fixture.state_dir.join("runtime.json"),
        b"unexpected partial state",
    )
    .expect("partial state");
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

    let error = coord
        .execute(&fixture.request)
        .expect_err("partial state must block");

    assert_eq!(error.stage, FirstRunStage::StateDirectory);
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn preflight_does_not_mark_initialization_complete() {
    let fixture = fixture();
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

    let status = coord.preflight(&fixture.request).expect("preflight");

    assert_eq!(status.state, FirstRunState::InitializationEligible);
    assert_eq!(status.datadir_class, DataDirClass::Empty);
    assert!(!status.datadir_initialized());
    assert!(!status.initializer_invoked);
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn repeated_preflight_does_not_mutate_state() {
    let fixture = fixture();
    write_valid_state(&fixture.state_dir);
    let (coord, _, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);
    let before = snapshot_tree(&fixture.root);

    let first = coord.preflight(&fixture.request).expect("first preflight");
    let second = coord.preflight(&fixture.request).expect("second preflight");

    assert_eq!(first, second);
    assert_eq!(snapshot_tree(&fixture.root), before);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn preflight_generates_no_credentials() {
    let fixture = fixture();
    let (coord, state_calls, init_calls) =
        coordinator(&fixture, mock_verifier(&fixture), InitEffect::Initialize);

    let status = coord.preflight(&fixture.request).expect("preflight");

    assert_eq!(status.state, FirstRunState::InitializationEligible);
    assert!(!fixture.state_dir.join("control.token").exists());
    assert!(!fixture.state_dir.join("secrets").exists());
    assert_eq!(*state_calls.borrow(), 0);
    assert!(init_calls.borrow().is_empty());
}

#[test]
fn spawn_failure_maps_to_execution_stage_with_diagnostic() {
    let fixture = fixture();
    let state_calls = Rc::new(RefCell::new(0usize));
    let init_calls = Rc::new(RefCell::new(Vec::new()));
    let diagnostic = InitDiagnostic::spawn_failed(
        Path::new("mock-mariadb-install-db.exe"),
        &io::Error::from(io::ErrorKind::NotFound),
        INIT_EXE_SHA256,
    );
    let initializer = RecordingInitializer {
        calls: Rc::clone(&init_calls),
        effect: InitEffect::None,
        outcome: Err(InitError::SpawnFailed {
            diagnostic: diagnostic.clone(),
        }),
    };
    let coord = FirstRunCoordinator::new(
        mock_verifier(&fixture),
        RecordingStateProvisioner {
            calls: Rc::clone(&state_calls),
        },
        initializer,
    );

    let error = coord
        .execute(&fixture.request)
        .expect_err("spawn failure must propagate");

    assert_eq!(error.stage, FirstRunStage::DatadirInitialization);
    assert_eq!(error.code, "mariadb_init_spawn_failed");
    let carried = error.diagnostic.expect("carried diagnostic");
    assert_eq!(carried.category, DiagnosticCategory::ProcessSpawnFailed);
    assert_eq!(carried.child_exit_code, None);
    assert_eq!(carried.final_validation, FinalValidation::NotEvaluated);
}
