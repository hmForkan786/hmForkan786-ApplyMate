//! R40 focused offline tests for controlled-recovery engineering.
//!
//! Every path is a unique temporary fixture. No R16 installation, token,
//! database, server, initializer artifact, protected resource or live CLI path
//! is accessed. The process boundary is mocked; no process is started.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use applymate_runtime_manager::diagnostics::{
    DiagnosticCategory, FinalValidation, InitDiagnostic, MAX_DIAGNOSTIC_BYTES,
};
use applymate_runtime_manager::first_run::{
    self, FirstRunFailure, FirstRunLayout, FirstRunRequest, FirstRunStage, FirstRunState,
    FirstRunStatus, IdentityClass, StateClass,
};
use applymate_runtime_manager::first_run_cli::{
    self, FirstRunCliCoordinator, RequestValidator, EXIT_INVALID_ARGUMENTS,
};
use applymate_runtime_manager::mariadb_init::{
    initialize_datadir, ArtifactVerifier, DataDirClass, InitError, InitLayout, InitOutput,
    InitRequest, InitRunner, APPROVED_PORT, INIT_EXE_SHA256,
};
use applymate_runtime_manager::recovery::{
    classify_recovery_datadir, evaluate_eligibility, validate_target, validate_target_with_probe,
    PreservationEvidence, RecoveryEligibility, RecoveryError, RecoveryPathProbe, RecoveryStrategy,
    RecoveryTarget,
};
use applymate_runtime_manager::state::{
    classify_recovery_state, EntryMetadata, FilesystemStateMetadataProbe, RecoveryStateClass,
    StateMetadataProbe,
};

const EXPECTED_INSTALL_ID: &str = "45f25f78443b8524";
const SENTINEL_TOKEN: &[u8] = b"deliberately-invalid-token-content";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    root: PathBuf,
    request: FirstRunRequest,
    basedir: PathBuf,
    state_dir: PathBuf,
    config_path: PathBuf,
    source_data_dir: PathBuf,
}

fn unique_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let seq = COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "applymate-r40-recovery-{}-{}-{}",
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
    write_config(&request.config_path, &request.data_dir, &basedir);
    let state_dir = request.state_dir.clone();
    let config_path = request.config_path.clone();
    let source_data_dir = request.data_dir.clone();
    Fixture {
        root,
        request,
        basedir,
        state_dir,
        config_path,
        source_data_dir,
    }
}

fn init_request(request: &FirstRunRequest) -> InitRequest {
    InitRequest {
        layout: match request.layout {
            FirstRunLayout::Isolated => InitLayout::Isolated,
            FirstRunLayout::UserData => InitLayout::UserData,
        },
        isolated_root: request.isolated_root.clone(),
        install_root: request.install_root.clone(),
        config_path: request.config_path.clone(),
        data_dir: request.data_dir.clone(),
    }
}

fn write_config(path: &Path, data_dir: &Path, basedir: &Path) {
    let parent = path.parent().expect("config parent");
    let text = format!(
        "# R40 non-secret fixture config.\n\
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

fn write_preservable_state(state_dir: &Path) {
    fs::write(
        state_dir.join("install.id"),
        format!("install_id={}\n", EXPECTED_INSTALL_ID),
    )
    .expect("install id");
    fs::write(state_dir.join("control.token"), SENTINEL_TOKEN).expect("token sentinel");
    fs::write(
        state_dir.join("runtime.json"),
        b"{\"schema\":1,\"runtime_state\":\"stopped\"}\n",
    )
    .expect("runtime json");
    fs::write(state_dir.join("helper.log"), b"").expect("helper log");
}

fn write_partial_datadir(data_dir: &Path) {
    fs::create_dir_all(data_dir).expect("datadir");
    fs::write(data_dir.join("my.ini"), b"[mysqld]\n").expect("config copy");
}

fn write_initialized_datadir(data_dir: &Path) {
    fs::create_dir_all(data_dir).expect("datadir");
    fs::write(data_dir.join("my.ini"), b"[mysqld]\n").expect("config copy");
    fs::create_dir_all(data_dir.join("mysql")).expect("system tables");
    fs::write(data_dir.join("mysql/user.frm"), b"system table").expect("system table");
    fs::write(data_dir.join("aria_log_control"), b"aria").expect("storage marker");
}

/// Snapshot used only to prove read-only behavior. `control.token` is recorded
/// by metadata alone; its bytes are never opened, copied or hashed here.
fn snapshot_tree(root: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(dir).expect("read_dir") {
            let entry = entry.expect("entry");
            let path = entry.path();
            let rel = path
                .strip_prefix(base)
                .expect("prefix")
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                out.insert(format!("{}/", rel), "dir".to_string());
                walk(base, &path, out);
            } else if path.file_name().and_then(|name| name.to_str()) == Some("control.token") {
                let metadata = fs::symlink_metadata(&path).expect("token metadata");
                out.insert(rel, format!("metadata:{}", metadata.len()));
            } else {
                let bytes = fs::read(&path).expect("read file");
                out.insert(rel, String::from_utf8_lossy(&bytes).into_owned());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// Deterministic reparse fixture: no real symlink or privileged operation is
/// needed to prove that the full target/parent chain is checked.
struct NamedReparseProbe(&'static str);

impl RecoveryPathProbe for NamedReparseProbe {
    fn is_reparse_point(&self, path: &Path) -> Result<bool, ()> {
        Ok(path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(self.0)))
    }
}

struct TokenReadSpy {
    reads: Rc<RefCell<Vec<PathBuf>>>,
}

impl StateMetadataProbe for TokenReadSpy {
    fn inspect(&self, path: &Path) -> Result<EntryMetadata, String> {
        FilesystemStateMetadataProbe.inspect(path)
    }

    fn read_non_secret(&self, path: &Path) -> Result<Vec<u8>, String> {
        if path.file_name().and_then(|name| name.to_str()) == Some("control.token") {
            panic!("control.token contents were opened");
        }
        self.reads.borrow_mut().push(path.to_path_buf());
        FilesystemStateMetadataProbe.read_non_secret(path)
    }
}

fn cli_args(root: &Path, execute: bool) -> Vec<String> {
    let mut args = vec![
        "--install-root".to_string(),
        root.to_string_lossy().into_owned(),
    ];
    if execute {
        args.push("--execute".to_string());
    }
    args
}

struct FixedValidator(FirstRunRequest);

impl RequestValidator for FixedValidator {
    fn validate(
        &self,
        _command: &applymate_runtime_manager::first_run_cli::FirstRunCommand,
    ) -> Result<FirstRunRequest, FirstRunFailure> {
        Ok(self.0.clone())
    }
}

struct FixedCoordinator {
    status: FirstRunStatus,
    failure: Option<FirstRunFailure>,
}

impl FirstRunCliCoordinator for FixedCoordinator {
    fn preflight(&self, _request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
        match &self.failure {
            Some(failure) => Err(failure.clone()),
            None => Ok(self.status.clone()),
        }
    }

    fn execute(&self, _request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
        match &self.failure {
            Some(failure) => Err(failure.clone()),
            None => Ok(self.status.clone()),
        }
    }
}

struct FixtureVerifier(PathBuf);

impl ArtifactVerifier for FixtureVerifier {
    fn verify(&self, _request: &InitRequest) -> Result<PathBuf, InitError> {
        Ok(self.0.clone())
    }
}

struct NoRunRunner {
    calls: Rc<RefCell<usize>>,
}

impl InitRunner for NoRunRunner {
    fn run(&self, _executable: &Path, _args: &[OsString]) -> Result<InitOutput, InitError> {
        *self.calls.borrow_mut() += 1;
        panic!("initializer must not be called for a partial datadir");
    }
}

fn eligible_status() -> FirstRunStatus {
    FirstRunStatus {
        state: FirstRunState::InitializationEligible,
        state_class: StateClass::PreservableInstallId,
        identity_class: IdentityClass::RecordDeferred,
        datadir_class: DataDirClass::Empty,
        blocker_stage: None,
        state_provision_invoked: false,
        initializer_invoked: false,
        initializer_diagnostic: None,
    }
}

#[test]
fn metadata_classification_never_opens_control_token() {
    let fixture = fixture();
    write_preservable_state(&fixture.state_dir);
    let token_path = fixture.state_dir.join("control.token");
    let before = fs::symlink_metadata(&token_path).expect("token metadata before");
    let reads = Rc::new(RefCell::new(Vec::new()));
    let probe = TokenReadSpy {
        reads: Rc::clone(&reads),
    };

    let evidence = classify_recovery_state(&fixture.state_dir, None, &probe).expect("classify");

    assert_eq!(evidence.class, RecoveryStateClass::PreservableBundle);
    assert_eq!(evidence.token_present, true);
    assert_eq!(evidence.token_bytes, Some(SENTINEL_TOKEN.len() as u64));
    let opened = reads.borrow();
    assert_eq!(
        opened.len(),
        2,
        "only install.id and runtime.json may be read"
    );
    assert!(opened.iter().any(|path| path.ends_with("install.id")));
    assert!(opened.iter().any(|path| path.ends_with("runtime.json")));
    assert!(opened.iter().all(|path| !path.ends_with("control.token")));
    let after = fs::symlink_metadata(&token_path).expect("token metadata after");
    assert_eq!(after.len(), before.len());
    assert_eq!(after.modified().ok(), before.modified().ok());
}

#[test]
fn state_classes_cover_missing_valid_partial_conflict_and_unsupported() {
    let valid_fixture = fixture();
    let probe = FilesystemStateMetadataProbe;

    let missing = classify_recovery_state(&valid_fixture.state_dir, None, &probe).expect("missing");
    assert_eq!(missing.class, RecoveryStateClass::NotProvisioned);

    write_preservable_state(&valid_fixture.state_dir);
    let valid = classify_recovery_state(&valid_fixture.state_dir, None, &probe).expect("valid");
    assert_eq!(valid.class, RecoveryStateClass::PreservableBundle);

    let partial_fixture = fixture();
    fs::write(
        partial_fixture.state_dir.join("install.id"),
        format!("install_id={}\n", EXPECTED_INSTALL_ID),
    )
    .expect("install id");
    fs::write(
        partial_fixture.state_dir.join("control.token"),
        SENTINEL_TOKEN,
    )
    .expect("token");
    let partial =
        classify_recovery_state(&partial_fixture.state_dir, None, &probe).expect("partial");
    assert_eq!(partial.class, RecoveryStateClass::Partial);

    let conflict =
        classify_recovery_state(&valid_fixture.state_dir, Some("0123456789abcdef"), &probe)
            .expect("conflict");
    assert_eq!(conflict.class, RecoveryStateClass::Conflict);

    let unsupported_fixture = fixture();
    fs::write(
        unsupported_fixture.state_dir.join("install.id"),
        format!("install_id={}\n", EXPECTED_INSTALL_ID),
    )
    .expect("install id");
    fs::create_dir(unsupported_fixture.state_dir.join("control.token")).expect("token directory");
    let unsupported = classify_recovery_state(&unsupported_fixture.state_dir, None, &probe)
        .expect_err("directory in place of token must be unsupported");
    assert!(unsupported.contains("control.token"));
}

#[test]
fn install_id_is_preserved_and_conflict_is_rejected() {
    let fixture = fixture();
    write_preservable_state(&fixture.state_dir);
    let before = snapshot_tree(&fixture.root);

    let preserved: PreservationEvidence = applymate_runtime_manager::recovery::verify_preservation(
        &fixture.state_dir,
        EXPECTED_INSTALL_ID,
    )
    .expect("preservation");
    assert_eq!(preserved.install_id, EXPECTED_INSTALL_ID);
    assert_eq!(preserved.token_bytes, SENTINEL_TOKEN.len() as u64);
    assert!(preserved.token_present && preserved.runtime_present && preserved.log_present);

    let conflict = applymate_runtime_manager::recovery::verify_preservation(
        &fixture.state_dir,
        "0123456789abcdef",
    )
    .expect_err("different approved ID must conflict");
    assert_eq!(conflict, RecoveryError::StateConflict);
    assert_eq!(snapshot_tree(&fixture.root), before);
}

#[test]
fn datadir_states_are_distinguished_without_mutating_evidence() {
    let fixture = fixture();
    let empty = classify_recovery_datadir(&fixture.source_data_dir).expect("empty");
    assert_eq!(empty, DataDirClass::Empty);

    write_partial_datadir(&fixture.source_data_dir);
    let partial = classify_recovery_datadir(&fixture.source_data_dir).expect("partial");
    assert_eq!(partial, DataDirClass::Partial);

    let initialized_dir = fixture.root.join("initialized");
    write_initialized_datadir(&initialized_dir);
    assert_eq!(
        classify_recovery_datadir(&initialized_dir).expect("initialized"),
        DataDirClass::Initialized
    );

    let populated_dir = fixture.root.join("populated");
    fs::create_dir_all(&populated_dir).expect("populated dir");
    fs::write(populated_dir.join("unexpected.txt"), b"junk").expect("unexpected file");
    assert_eq!(
        classify_recovery_datadir(&populated_dir).expect("populated"),
        DataDirClass::Populated
    );

    let file_path = fixture.root.join("not-a-dir");
    fs::write(&file_path, b"x").expect("file path");
    assert_eq!(
        classify_recovery_datadir(&file_path).expect_err("file is not a datadir"),
        RecoveryError::DatadirUnavailable
    );
    assert!(fixture.source_data_dir.join("my.ini").is_file());
}

#[test]
fn normal_initializer_still_refuses_partial_datadir() {
    let fixture = fixture();
    write_partial_datadir(&fixture.source_data_dir);
    let calls = Rc::new(RefCell::new(0));
    let verifier = FixtureVerifier(fixture.basedir.join("bin").join("mock-init-db.exe"));
    let runner = NoRunRunner {
        calls: Rc::clone(&calls),
    };

    let error = initialize_datadir(&init_request(&fixture.request), &verifier, &runner)
        .expect_err("normal initializer must still refuse Partial");

    assert_eq!(error, InitError::DataDirAlreadyInitialized);
    assert_eq!(*calls.borrow(), 0);
    assert!(fixture.source_data_dir.join("my.ini").is_file());
}

#[test]
fn b1_eligibility_is_conditional_and_preserves_source_evidence() {
    let fixture = fixture();
    write_preservable_state(&fixture.state_dir);
    write_partial_datadir(&fixture.source_data_dir);
    let before = snapshot_tree(&fixture.root);
    let target = RecoveryTarget::existing(&fixture.request);

    let (validation, state, eligibility) = evaluate_eligibility(
        &fixture.request,
        RecoveryStrategy::ReinitializeExistingPartial,
        &target,
        EXPECTED_INSTALL_ID,
    )
    .expect("b1 evaluation");

    assert_eq!(state.class, RecoveryStateClass::PreservableBundle);
    assert_eq!(validation.source_datadir_class, DataDirClass::Partial);
    assert_eq!(validation.target_datadir_class, DataDirClass::Partial);
    assert_eq!(
        eligibility,
        RecoveryEligibility::Conditional {
            reason: "existing_partial_requires_owner_disposition"
        }
    );
    assert!(eligibility.is_conditional());
    assert_eq!(snapshot_tree(&fixture.root), before);
}

#[test]
fn b2_eligibility_is_conditional_for_an_explicit_named_target() {
    let fixture = fixture();
    write_preservable_state(&fixture.state_dir);
    write_partial_datadir(&fixture.source_data_dir);
    let target = RecoveryTarget::named(&fixture.request, "20261125").expect("named target");
    write_config(&fixture.config_path, &target.data_dir, &fixture.basedir);
    let before = snapshot_tree(&fixture.root);

    let (validation, state, eligibility) = evaluate_eligibility(
        &fixture.request,
        RecoveryStrategy::SeparateRecoveryDataDir,
        &target,
        EXPECTED_INSTALL_ID,
    )
    .expect("b2 evaluation");

    assert_eq!(state.class, RecoveryStateClass::PreservableBundle);
    assert_eq!(validation.source_datadir_class, DataDirClass::Partial);
    assert_eq!(validation.target_datadir_class, DataDirClass::Empty);
    assert_eq!(validation.config_binding, "approved_config_bound_to_target");
    assert_eq!(
        eligibility,
        RecoveryEligibility::Conditional {
            reason: "separate_target_requires_owner_approval"
        }
    );
    assert!(
        !target.data_dir.exists(),
        "target must not be created by preflight"
    );
    assert_eq!(snapshot_tree(&fixture.root), before);
}

#[test]
fn default_and_explicit_alternative_targets_are_strictly_bound() {
    let fixture = fixture();
    write_partial_datadir(&fixture.source_data_dir);
    let existing = RecoveryTarget::existing(&fixture.request);
    let named = RecoveryTarget::named(&fixture.request, "20261125").expect("named target");
    write_config(&fixture.config_path, &named.data_dir, &fixture.basedir);

    let b1 = validate_target(
        &fixture.request,
        RecoveryStrategy::ReinitializeExistingPartial,
        &existing,
    )
    .expect_err("B1 config now points at B2 target");
    assert_eq!(b1, RecoveryError::ConfigConflict { field: "datadir" });

    let b2 = validate_target(
        &fixture.request,
        RecoveryStrategy::SeparateRecoveryDataDir,
        &named,
    )
    .expect("B2 target");
    assert_eq!(b2.config_binding, "approved_config_bound_to_target");

    let b2_with_default_target = validate_target(
        &fixture.request,
        RecoveryStrategy::SeparateRecoveryDataDir,
        &existing,
    )
    .expect_err("B2 may not reuse the default datadir");
    assert_eq!(
        b2_with_default_target,
        RecoveryError::ConfigConflict { field: "datadir" }
    );

    for bad_name in ["", "..", "..\\escape", "sub\\dir", "CON", " bad"] {
        assert_eq!(
            RecoveryTarget::named(&fixture.request, bad_name).expect_err("unsafe name"),
            RecoveryError::InvalidTargetName,
            "name {:?} must be rejected",
            bad_name
        );
    }
}

#[test]
fn target_containment_traversal_and_reparse_points_are_rejected() {
    let fixture = fixture();
    let outside = RecoveryTarget {
        data_dir: fixture.root.join("outside").join("database"),
        config_path: fixture.config_path.clone(),
    };
    assert_eq!(
        validate_target(
            &fixture.request,
            RecoveryStrategy::SeparateRecoveryDataDir,
            &outside
        )
        .expect_err("outside target must be rejected"),
        RecoveryError::TargetOutsideApprovedRoot {
            field: "recovery data directory"
        }
    );

    let traversal = RecoveryTarget {
        data_dir: fixture
            .request
            .isolated_root
            .join("appdata")
            .join("..")
            .join("escape"),
        config_path: fixture.config_path.clone(),
    };
    assert_eq!(
        validate_target(
            &fixture.request,
            RecoveryStrategy::SeparateRecoveryDataDir,
            &traversal
        )
        .expect_err("parent traversal must be rejected"),
        RecoveryError::PathTraversal {
            field: "recovery data directory"
        }
    );

    let wrong_config = RecoveryTarget {
        data_dir: fixture
            .request
            .isolated_root
            .join("appdata")
            .join("recovery-ok"),
        config_path: fixture.root.join("not-my.ini"),
    };
    assert_eq!(
        validate_target(
            &fixture.request,
            RecoveryStrategy::SeparateRecoveryDataDir,
            &wrong_config
        )
        .expect_err("config path must be the pinned my.ini"),
        RecoveryError::ConfigConflict {
            field: "config_path"
        }
    );

    let external_root = PathBuf::from(r"C:\ApplyMate-Integration-Test\R11-Isolated");
    let foreign = RecoveryTarget {
        data_dir: external_root.join("appdata").join("recovery-foreign"),
        config_path: fixture.config_path.clone(),
    };
    assert!(matches!(
        validate_target(
            &fixture.request,
            RecoveryStrategy::SeparateRecoveryDataDir,
            &foreign
        )
        .expect_err("foreign target must be rejected"),
        RecoveryError::TargetOutsideApprovedRoot { .. } | RecoveryError::ForeignPath { .. }
    ));

    let link = fixture
        .request
        .isolated_root
        .join("appdata")
        .join("recovery-link");
    fs::create_dir_all(&link).expect("reparse target fixture");
    write_config(&fixture.config_path, &link, &fixture.basedir);
    let linked = RecoveryTarget {
        data_dir: link,
        config_path: fixture.config_path.clone(),
    };
    assert_eq!(
        validate_target_with_probe(
            &fixture.request,
            RecoveryStrategy::SeparateRecoveryDataDir,
            &linked,
            &NamedReparseProbe("recovery-link")
        )
        .expect_err("reparse target must be rejected"),
        RecoveryError::ReparsePoint {
            field: "recovery data directory"
        }
    );

    let parent_link = fixture
        .request
        .isolated_root
        .join("appdata")
        .join("recovery-parent");
    fs::create_dir_all(&parent_link).expect("reparse parent fixture");
    write_config(&fixture.config_path, &parent_link, &fixture.basedir);
    let parent_linked = RecoveryTarget {
        data_dir: parent_link,
        config_path: fixture.config_path.clone(),
    };
    assert_eq!(
        validate_target_with_probe(
            &fixture.request,
            RecoveryStrategy::SeparateRecoveryDataDir,
            &parent_linked,
            &NamedReparseProbe("appdata")
        )
        .expect_err("reparse ancestor must be rejected"),
        RecoveryError::ReparsePoint {
            field: "recovery data directory"
        }
    );
}

#[test]
fn classification_and_validation_are_read_only() {
    let fixture = fixture();
    write_preservable_state(&fixture.state_dir);
    write_partial_datadir(&fixture.source_data_dir);
    let target = RecoveryTarget::named(&fixture.request, "20261125").expect("named target");
    write_config(&fixture.config_path, &target.data_dir, &fixture.basedir);
    let before = snapshot_tree(&fixture.root);

    let _ = classify_recovery_state_default(&fixture.state_dir);
    let _ = verify_preservation_default(&fixture.state_dir);
    let _ = validate_target(
        &fixture.request,
        RecoveryStrategy::SeparateRecoveryDataDir,
        &target,
    );
    let _ = evaluate_eligibility(
        &fixture.request,
        RecoveryStrategy::SeparateRecoveryDataDir,
        &target,
        EXPECTED_INSTALL_ID,
    );

    assert_eq!(snapshot_tree(&fixture.root), before);
    assert!(fixture.source_data_dir.join("my.ini").is_file());
    assert!(!target.data_dir.exists());
}

fn classify_recovery_state_default(state_dir: &Path) {
    let _ = applymate_runtime_manager::state::classify_recovery_state_default(state_dir, None);
}

fn verify_preservation_default(state_dir: &Path) {
    let _ =
        applymate_runtime_manager::recovery::verify_preservation(state_dir, EXPECTED_INSTALL_ID);
}

#[test]
fn r36_diagnostics_remain_bounded_redacted_and_exit_separate() {
    let fixture = fixture();
    let secret = "ab".repeat(32);
    let stderr = format!(
        "password=hunter2 token={} Authorization: Bearer abc123 keep this context\n",
        secret
    );
    let oversized = vec![b'x'; MAX_DIAGNOSTIC_BYTES + 500];
    let diagnostic = InitDiagnostic::nonzero_exit(
        Path::new("mock-mariadb-install-db.exe"),
        Some(42),
        true,
        &oversized,
        oversized.len(),
        stderr.as_bytes(),
        stderr.len(),
        None,
        INIT_EXE_SHA256,
    )
    .with_final_validation(FinalValidation::Failed);
    let failure = FirstRunFailure::new(
        FirstRunStage::DatadirInitialization,
        "mariadb_init_process_failed",
        "initializer failed",
    )
    .with_diagnostic(Some(diagnostic));

    let outcome = first_run_cli::run(
        &cli_args(&fixture.request.isolated_root, true),
        &FixedCoordinator {
            status: eligible_status(),
            failure: Some(failure),
        },
        &FixedValidator(fixture.request.clone()),
    );

    assert_eq!(outcome.exit_code, 7);
    assert!(outcome.output.contains("cli_exit=7"));
    assert!(outcome.output.contains("child_exit=42"));
    assert!(outcome.output.contains("diag_present=true"));
    assert!(outcome.output.contains("category=initializer_nonzero_exit"));
    assert!(outcome.output.contains("final_validation=failed"));
    assert!(outcome.output.contains("stderr_truncated=false"));
    assert!(outcome.output.contains("stdout_truncated=true"));
    assert!(outcome
        .output
        .contains(&format!("stdout_bytes={}", MAX_DIAGNOSTIC_BYTES + 500)));
    assert!(outcome.output.contains("[REDACTED]"));
    assert!(outcome.output.contains("keep this context"));
    assert!(!outcome.output.contains("hunter2"));
    assert!(!outcome.output.contains(&secret));
    assert!(!outcome.output.contains("abc123"));
    assert!(!outcome.output.contains('\n'));
    assert_ne!(
        DiagnosticCategory::Success.as_str(),
        "initializer_nonzero_exit"
    );
    assert_eq!(first_run::validate_request(&fixture.request).is_ok(), true);
}

#[test]
fn no_live_recovery_route_is_exposed_through_the_cli() {
    let root = unique_dir();
    let args = vec![
        "--install-root".to_string(),
        root.to_string_lossy().into_owned(),
        "--recovery-strategy".to_string(),
        "separate_recovery_datadir".to_string(),
    ];

    assert_eq!(
        first_run_cli::parse_args(&args).expect_err("recovery flags must be rejected"),
        first_run_cli::CliErrorCode::UnknownArgument
    );

    let fixture = fixture();
    let outcome = first_run_cli::run(
        &args,
        &FixedCoordinator {
            status: eligible_status(),
            failure: None,
        },
        &FixedValidator(fixture.request.clone()),
    );
    assert_eq!(outcome.exit_code, EXIT_INVALID_ARGUMENTS);
    assert!(outcome.output.contains("code=unknown_argument"));
}
