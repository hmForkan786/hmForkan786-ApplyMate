//! R23 focused offline tests for isolated MariaDB datadir initialization.
//!
//! All fixtures live in unique process/timestamp temporary directories. The
//! real R20 installation is never referenced. Process execution is mocked; the
//! packaged initialization utility is never run.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use applymate_runtime_manager::diagnostics::{
    DiagnosticCategory, FinalValidation, InitDiagnostic, MAX_DIAGNOSTIC_BYTES,
};
use applymate_runtime_manager::mariadb_init::{
    build_args, expected_package_version, initialize_datadir, package_version, ArtifactVerifier,
    InitError, InitLayout, InitOutput, InitRequest, InitRunner, PackagedArtifactVerifier,
    APPROVED_PORT, INIT_EXE_SHA256,
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    request: InitRequest,
    root: PathBuf,
    install_root: PathBuf,
    basedir: PathBuf,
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
        "applymate-r23-init-{}-{}-{}",
        std::process::id(),
        nanos,
        seq
    ))
}

fn fixture() -> Fixture {
    let root = unique_dir();
    let isolated = root.join("isolated");
    let install = isolated.join("install");
    let basedir = install.join("runtime").join("mariadb");
    let appdata = isolated.join("appdata");
    let config_path = appdata.join("mariadb").join("my.ini");
    let data_dir = appdata.join("database");
    for dir in [
        &install,
        &basedir,
        config_path.parent().expect("config parent"),
        &data_dir,
    ] {
        fs::create_dir_all(dir).expect("fixture dir");
    }
    write_config(&config_path, APPROVED_PORT, &data_dir, &basedir);

    Fixture {
        request: InitRequest {
            layout: InitLayout::Isolated,
            isolated_root: isolated,
            install_root: install.clone(),
            config_path: config_path.clone(),
            data_dir: data_dir.clone(),
        },
        root,
        install_root: install,
        basedir,
        config_path,
        data_dir,
    }
}

fn write_config(path: &Path, port: u16, data_dir: &Path, basedir: &Path) {
    let log_error = path
        .parent()
        .expect("config parent")
        .join("mariadb-error.log");
    let pid_file = path.parent().expect("config parent").join("mariadb.pid");
    let text = format!(
        "# Isolated MariaDB configuration fixture; non-secret.\n\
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
        port,
        basedir.to_string_lossy(),
        data_dir.to_string_lossy(),
        log_error.to_string_lossy(),
        pid_file.to_string_lossy()
    );
    fs::write(path, text).expect("write config");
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

struct RecordingRunner {
    outcome: InitOutput,
    calls: RefCell<Vec<(PathBuf, Vec<OsString>)>>,
    side_effect: Option<PathBuf>,
}

impl RecordingRunner {
    fn outcome(
        success: bool,
        status: Option<i32>,
        normal_exit: bool,
        stdout: &[u8],
        stderr: &[u8],
        side_effect: Option<PathBuf>,
    ) -> Self {
        Self {
            outcome: InitOutput {
                success,
                status,
                normal_exit,
                stdout: stdout.to_vec(),
                stdout_original_bytes: stdout.len(),
                stderr: stderr.to_vec(),
                stderr_original_bytes: stderr.len(),
            },
            calls: RefCell::new(Vec::new()),
            side_effect,
        }
    }

    fn success() -> Self {
        Self::outcome(true, Some(0), true, &[], &[], None)
    }

    fn failure(status: i32, stderr: &str, side_effect: Option<PathBuf>) -> Self {
        Self::outcome(
            false,
            Some(status),
            true,
            &[],
            stderr.as_bytes(),
            side_effect,
        )
    }

    fn failure_bytes(stderr: Vec<u8>) -> Self {
        Self::outcome(false, Some(9), true, &[], &stderr, None)
    }

    fn abnormal_exit(status: Option<i32>) -> Self {
        Self::outcome(false, status, false, &[], &[], None)
    }
}

impl InitRunner for RecordingRunner {
    fn run(&self, executable: &Path, args: &[OsString]) -> Result<InitOutput, InitError> {
        self.calls
            .borrow_mut()
            .push((executable.to_path_buf(), args.to_vec()));
        if let Some(path) = &self.side_effect {
            fs::write(path, b"partial initialization output").expect("side effect");
        }
        Ok(self.outcome.clone())
    }
}

struct SpawnErrorRunner;

impl InitRunner for SpawnErrorRunner {
    fn run(&self, executable: &Path, _args: &[OsString]) -> Result<InitOutput, InitError> {
        Err(InitError::SpawnFailed {
            diagnostic: InitDiagnostic::spawn_failed(
                executable,
                &io::Error::from(io::ErrorKind::NotFound),
                INIT_EXE_SHA256,
            ),
        })
    }
}

struct ObservationErrorRunner;

impl InitRunner for ObservationErrorRunner {
    fn run(&self, executable: &Path, _args: &[OsString]) -> Result<InitOutput, InitError> {
        Err(InitError::ProcessObservationFailed {
            diagnostic: InitDiagnostic::observation_failed(
                executable,
                &io::Error::from(io::ErrorKind::BrokenPipe),
                INIT_EXE_SHA256,
            ),
        })
    }
}

fn mock_verifier(fixture: &Fixture) -> MockVerifier {
    MockVerifier {
        result: Ok(fixture.install_root.join("verified-install-db.exe")),
    }
}

fn flag(prefix: &str, path: &Path) -> OsString {
    let mut value = OsString::from(prefix);
    value.push(path.as_os_str());
    value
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
fn approved_isolated_path_is_accepted_with_fixed_args() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();

    let result = initialize_datadir(&fixture.request, &verifier, &runner).expect("initialize");

    let expected = vec![
        flag("--config=", &fixture.config_path),
        flag("--datadir=", &fixture.data_dir),
        OsString::from(format!("--port={}", APPROVED_PORT)),
    ];
    assert_eq!(result.args, expected);
    assert_eq!(result.data_dir, fixture.data_dir);
    assert_eq!(runner.calls.borrow().len(), 1);
    let (exe, used_args) = &runner.calls.borrow()[0];
    assert_eq!(exe, &fixture.install_root.join("verified-install-db.exe"));
    assert_eq!(used_args, &expected);
    assert_eq!(
        build_args(&fixture.config_path, &fixture.data_dir),
        expected
    );
}

#[test]
fn non_packaged_basedir_is_rejected() {
    let fixture = fixture();
    write_config(
        &fixture.config_path,
        APPROVED_PORT,
        &fixture.data_dir,
        &fixture.install_root,
    );
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("basedir must be install/runtime/mariadb");

    assert_eq!(error, InitError::ConfigConflict { field: "basedir" });
    assert!(runner.calls.borrow().is_empty());
}

#[test]
fn xampp_path_is_rejected_before_runner_invocation() {
    for foreign in [r"C:\xampp", r"C:\xampp\mysql"] {
        let mut fixture = fixture();
        fixture.request.install_root = PathBuf::from(foreign);
        let verifier = mock_verifier(&fixture);
        let runner = RecordingRunner::success();

        let error = initialize_datadir(&fixture.request, &verifier, &runner)
            .expect_err("xampp must be rejected");

        assert_eq!(error, InitError::XamppPath);
        assert!(runner.calls.borrow().is_empty());
    }
}

#[test]
fn ports_3306_and_3307_are_rejected() {
    for port in [3306_u16, 3307] {
        let fixture = fixture();
        write_config(
            &fixture.config_path,
            port,
            &fixture.data_dir,
            &fixture.basedir,
        );
        let verifier = mock_verifier(&fixture);
        let runner = RecordingRunner::success();

        let error = initialize_datadir(&fixture.request, &verifier, &runner)
            .expect_err("xampp/P2 port must be rejected");

        assert_eq!(error, InitError::PortRejected { port });
        assert!(runner.calls.borrow().is_empty());
    }
}

#[test]
fn approved_port_3313_is_accepted() {
    assert_eq!(APPROVED_PORT, 3313);
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();

    assert!(initialize_datadir(&fixture.request, &verifier, &runner).is_ok());
}

#[test]
fn wrong_version_is_rejected_before_runner_invocation() {
    let fixture = fixture();
    let verifier = MockVerifier {
        result: Err(InitError::WrongVersion {
            found: "10.6.21".to_string(),
        }),
    };
    let runner = RecordingRunner::success();

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("wrong version must be rejected");

    assert_eq!(
        error,
        InitError::WrongVersion {
            found: "10.6.21".to_string()
        }
    );
    assert!(runner.calls.borrow().is_empty());
}

#[test]
fn package_version_metadata_is_read_without_execution() {
    let fixture = fixture();
    let version_file = fixture.basedir.join("bin/mysql_config.pl");
    fs::create_dir_all(version_file.parent().expect("version parent")).expect("version dir");
    fs::write(&version_file, "my $version = '10.11.20';\n").expect("version file");

    assert_eq!(
        package_version(&fixture.install_root).expect("version"),
        "10.11.20"
    );
    assert_eq!(expected_package_version(), "10.11.20");
}

#[test]
fn missing_initialization_utility_fails_before_mutation() {
    let fixture = fixture();
    let runner = RecordingRunner::success();
    let before = snapshot_tree(&fixture.root);

    let error = initialize_datadir(&fixture.request, &PackagedArtifactVerifier, &runner)
        .expect_err("missing utility must fail");

    assert_eq!(error, InitError::MissingUtility);
    assert!(runner.calls.borrow().is_empty());
    assert_eq!(snapshot_tree(&fixture.root), before);
}

#[test]
fn populated_datadir_is_rejected() {
    let fixture = fixture();
    fs::write(fixture.data_dir.join("unexpected.txt"), b"junk").expect("populate");
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("populated datadir must be rejected");

    assert_eq!(error, InitError::DataDirPopulated);
    assert!(runner.calls.borrow().is_empty());
}

#[test]
fn already_initialized_datadir_is_rejected() {
    let fixture = fixture();
    fs::create_dir(fixture.data_dir.join("mysql")).expect("mysql marker");
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("initialized datadir must be rejected");

    assert_eq!(error, InitError::DataDirAlreadyInitialized);
    assert!(runner.calls.borrow().is_empty());
}

#[test]
fn path_traversal_is_rejected() {
    let mut fixture = fixture();
    fixture.request.install_root = fixture
        .request
        .isolated_root
        .join("install")
        .join("..")
        .join("..")
        .join("xampp");
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();
    let before = snapshot_tree(&fixture.root);

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("traversal must be rejected");

    assert_eq!(
        error,
        InitError::PathTraversal {
            field: "install root"
        }
    );
    assert!(runner.calls.borrow().is_empty());
    assert_eq!(snapshot_tree(&fixture.root), before);
}

#[test]
fn config_datadir_traversal_is_rejected() {
    let fixture = fixture();
    let escaping = fixture
        .data_dir
        .join("..")
        .join("..")
        .join("outside")
        .join("data");
    write_config(
        &fixture.config_path,
        APPROVED_PORT,
        &escaping,
        &fixture.basedir,
    );
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("config traversal must be rejected");

    assert_eq!(error, InitError::PathTraversal { field: "datadir" });
    assert!(runner.calls.borrow().is_empty());
}

#[test]
fn reparse_point_in_datadir_chain_is_rejected_when_creatable() {
    let mut fixture = fixture();
    let outside = fixture.root.join("outside-target");
    fs::create_dir_all(&outside).expect("outside dir");
    let link = fixture
        .request
        .isolated_root
        .join("appdata")
        .join("database-link");
    if std::os::windows::fs::symlink_dir(&outside, &link).is_err() {
        eprintln!("skipping reparse test: symlink creation is not permitted here");
        return;
    }
    fixture.request.data_dir = link.clone();
    write_config(&fixture.config_path, APPROVED_PORT, &link, &fixture.basedir);
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("reparse point must be rejected");

    assert_eq!(
        error,
        InitError::ReparsePoint {
            field: "data directory"
        }
    );
    assert!(runner.calls.borrow().is_empty());
}

#[test]
fn preflight_failure_creates_no_files() {
    let mut fixture = fixture();
    fixture.request.install_root = PathBuf::from(r"C:\xampp\mysql");
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();
    let before = snapshot_tree(&fixture.root);

    assert!(initialize_datadir(&fixture.request, &verifier, &runner).is_err());

    assert_eq!(snapshot_tree(&fixture.root), before);
    assert!(runner.calls.borrow().is_empty());
}

#[test]
fn process_failure_reports_status_and_preserves_partial_files() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let partial = fixture.data_dir.join("partial.bin");
    let runner = RecordingRunner::failure(7, "bootstrap failed: status=7", Some(partial.clone()));

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("process failure must be reported");

    match error {
        InitError::ProcessFailed { status, diagnostic } => {
            assert_eq!(status, Some(7));
            assert_eq!(diagnostic.child_exit_code, Some(7));
            assert_eq!(
                diagnostic.category,
                DiagnosticCategory::InitializerNonzeroExit
            );
            assert_eq!(diagnostic.final_validation, FinalValidation::NotEvaluated);
            assert!(diagnostic.stderr.text.contains("bootstrap failed"));
            assert!(diagnostic.report_fields().contains("child_exit=7"));
        }
        other => panic!("unexpected error: {:?}", other),
    }
    assert!(partial.is_file(), "partial output must be preserved");
    assert_eq!(runner.calls.borrow().len(), 1);
}

#[test]
fn spawn_failure_has_no_fabricated_child_exit_code() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let runner = SpawnErrorRunner;

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("spawn failure must be reported");
    let error_code = error.code();

    match error {
        InitError::SpawnFailed { diagnostic } => {
            assert_eq!(diagnostic.category, DiagnosticCategory::ProcessSpawnFailed);
            assert_eq!(diagnostic.child_exit_code, None);
            assert!(!diagnostic.normal_exit);
            assert_eq!(diagnostic.os_error.expect("os error").class, "not_found");
            assert_eq!(error_code, "mariadb_init_spawn_failed");
            assert_eq!(diagnostic.code(), "process_spawn_failed");
            assert!(diagnostic.report_fields().contains("child_exit=none"));
        }
        other => panic!("unexpected error: {:?}", other),
    }
}

#[test]
fn observation_failure_has_no_fabricated_child_exit_code() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let runner = ObservationErrorRunner;

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("observation failure must be reported");
    let error_code = error.code();

    match error {
        InitError::ProcessObservationFailed { diagnostic } => {
            assert_eq!(
                diagnostic.category,
                DiagnosticCategory::ProcessObservationFailed
            );
            assert_eq!(diagnostic.child_exit_code, None);
            assert!(!diagnostic.normal_exit);
            assert_eq!(diagnostic.os_error.expect("os error").class, "broken_pipe");
            assert_eq!(error_code, "mariadb_init_process_observation_failed");
            assert_eq!(diagnostic.code(), "process_observation_failed");
            assert!(diagnostic.report_fields().contains("child_exit=none"));
        }
        other => panic!("unexpected error: {:?}", other),
    }
}

#[test]
fn successful_child_exit_is_not_treated_as_datadir_validation() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::success();

    let success = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect("child success must be accepted for later validation");

    assert_eq!(success.diagnostic.category, DiagnosticCategory::Success);
    assert_eq!(success.diagnostic.child_exit_code, Some(0));
    assert!(success.diagnostic.normal_exit);
    assert_eq!(
        success.diagnostic.final_validation,
        FinalValidation::ProcessSucceeded
    );
    assert_ne!(
        success.diagnostic.final_validation,
        FinalValidation::DatadirVerified
    );
    assert!(success.diagnostic.report_fields().contains("category=none"));
}

#[test]
fn child_diagnostics_are_redacted_before_report_fields() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let secret = "ab".repeat(32);
    let stderr = format!(
        "password=hunter2\nAuthorization: Bearer abc123\ntoken={}\nC:\\Users\\SyntheticUser\\AppData\\my.ini\nkeep this context\n",
        secret
    );
    let runner = RecordingRunner::failure_bytes(stderr.into_bytes());

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("child failure must be reported");

    let diagnostic = error.diagnostic().expect("process diagnostic");
    let rendered = diagnostic.report_fields();
    assert!(!rendered.contains("hunter2"));
    assert!(!rendered.contains("abc123"));
    assert!(!rendered.contains(&secret));
    assert!(!rendered.contains("SyntheticUser"));
    assert!(rendered.contains("[REDACTED]"));
    assert!(rendered.contains("<redacted>"));
    assert!(rendered.contains("keep this context"));
    assert!(!rendered.contains('\n'));
}

#[test]
fn oversized_child_output_is_bounded_and_marked_truncated() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let stderr = vec![b'x'; MAX_DIAGNOSTIC_BYTES + 500];
    let runner = RecordingRunner::failure_bytes(stderr);

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("child failure must be reported");

    let diagnostic = error.diagnostic().expect("process diagnostic");
    assert_eq!(diagnostic.stderr.original_bytes, MAX_DIAGNOSTIC_BYTES + 500);
    assert_eq!(diagnostic.stderr.text.len(), MAX_DIAGNOSTIC_BYTES);
    assert!(diagnostic.stderr.truncated);
    let rendered = diagnostic.report_fields();
    assert!(rendered.contains("stderr_truncated=true"));
    assert!(rendered.contains(&format!("stderr_bytes={}", MAX_DIAGNOSTIC_BYTES + 500)));
}

#[test]
fn invalid_utf8_and_empty_diagnostics_are_reported_explicitly() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::failure_bytes(vec![b'o', b'k', 0xFF]);
    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("child failure must be reported");
    let diagnostic = error.diagnostic().expect("process diagnostic");
    assert!(diagnostic.stderr.invalid_utf8);
    assert!(!diagnostic.stderr.truncated);
    assert!(diagnostic.stderr.text.contains("ok"));

    let empty_runner = RecordingRunner::failure_bytes(Vec::new());
    let empty_error = initialize_datadir(&fixture.request, &verifier, &empty_runner)
        .expect_err("child failure must be reported");
    let empty = empty_error.diagnostic().expect("process diagnostic");
    assert!(empty.stderr.empty);
    assert_eq!(empty.stderr.text, "");
    assert_ne!(empty.category, DiagnosticCategory::Success);
    assert!(empty.report_fields().contains("stderr_bytes=0"));
}

#[test]
fn abnormal_child_termination_is_not_reported_as_a_normal_exit() {
    let fixture = fixture();
    let verifier = mock_verifier(&fixture);
    let runner = RecordingRunner::abnormal_exit(None);

    let error = initialize_datadir(&fixture.request, &verifier, &runner)
        .expect_err("abnormal termination must be reported");

    let diagnostic = error.diagnostic().expect("process diagnostic");
    assert_eq!(
        diagnostic.category,
        DiagnosticCategory::InitializerNonzeroExit
    );
    assert_eq!(diagnostic.child_exit_code, None);
    assert!(!diagnostic.normal_exit);
    assert!(diagnostic.report_fields().contains("normal_exit=false"));
}
