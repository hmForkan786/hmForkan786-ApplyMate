//! Explicit CLI entrypoint for the internal first-run coordinator.
//!
//! This module is a thin interface layer. All installation identity, path,
//! state, artifact and datadir checks remain in `first_run`, `state` and
//! `mariadb_init`. Preflight is the default and is read-only. Mutation requires
//! the explicit `--execute` opt-in.

use std::path::{Component, Path, PathBuf};

use crate::first_run::{
    self, FirstRunCoordinator, FirstRunFailure, FirstRunRequest, FirstRunStage, FirstRunState,
    FirstRunStatus,
};
use crate::install_layout::{self, InstallLayout, InstallLayoutError};

pub const EXIT_OK: i32 = 0;
pub const EXIT_INVALID_ARGUMENTS: i32 = 2;
pub const EXIT_INVALID_IDENTITY: i32 = 3;
pub const EXIT_UNSAFE_PATH: i32 = 4;
pub const EXIT_STATE_CONFLICT: i32 = 5;
pub const EXIT_PREFLIGHT_BLOCKED: i32 = 6;
pub const EXIT_EXECUTION_FAILED: i32 = 7;

/// Stable result class for status reporting. No secret value is included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliCategory {
    PreflightPassed,
    PreflightBlocked,
    ExecutionCompleted,
    ExecutionFailed,
    InvalidArguments,
    InvalidIdentity,
    UnsafePath,
    StateConflict,
}

impl CliCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreflightPassed => "preflight_passed",
            Self::PreflightBlocked => "preflight_blocked",
            Self::ExecutionCompleted => "execution_completed",
            Self::ExecutionFailed => "execution_failed",
            Self::InvalidArguments => "invalid_arguments",
            Self::InvalidIdentity => "invalid_installation_identity",
            Self::UnsafePath => "unsafe_path",
            Self::StateConflict => "state_conflict",
        }
    }
}

/// Fixed argument-validation error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliErrorCode {
    MissingInstallRoot,
    MissingValue,
    DuplicateInstallRoot,
    DuplicateUserDataRoot,
    DuplicateStateDir,
    DuplicateMariadbConfig,
    DuplicateMariadbData,
    DuplicateExecute,
    UnknownArgument,
    UnexpectedPositional,
    MalformedInstallRoot,
    MalformedUserDataRoot,
    MalformedStateDir,
    MalformedMariadbConfig,
    MalformedMariadbData,
}

impl CliErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingInstallRoot => "missing_install_root",
            Self::MissingValue => "missing_path_value",
            Self::DuplicateInstallRoot => "duplicate_install_root",
            Self::DuplicateUserDataRoot => "duplicate_user_data_root",
            Self::DuplicateStateDir => "duplicate_state_dir",
            Self::DuplicateMariadbConfig => "duplicate_mariadb_config",
            Self::DuplicateMariadbData => "duplicate_mariadb_data",
            Self::DuplicateExecute => "duplicate_execute",
            Self::UnknownArgument => "unknown_argument",
            Self::UnexpectedPositional => "unexpected_positional_argument",
            Self::MalformedInstallRoot => "malformed_install_root",
            Self::MalformedUserDataRoot => "malformed_user_data_root",
            Self::MalformedStateDir => "malformed_state_dir",
            Self::MalformedMariadbConfig => "malformed_mariadb_config",
            Self::MalformedMariadbData => "malformed_mariadb_data",
        }
    }
}

/// Parsed first-run command. `execute` is false unless `--execute` is present.
/// All path overrides are non-secret; no credential is accepted on argv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstRunCommand {
    pub install_root: PathBuf,
    pub user_data_root: Option<PathBuf>,
    pub state_dir: Option<PathBuf>,
    pub mariadb_config: Option<PathBuf>,
    pub mariadb_data: Option<PathBuf>,
    pub execute: bool,
}

fn parse_path_value(value: &str, malformed: CliErrorCode) -> Result<PathBuf, CliErrorCode> {
    let path = Path::new(value);
    if value.is_empty()
        || value.contains('\0')
        || value.starts_with("\\\\")
        || !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(malformed);
    }
    Ok(path.to_path_buf())
}

fn take_path_arg(
    args: &[String],
    index: &mut usize,
    key: &str,
    slot: &mut Option<PathBuf>,
    duplicate: CliErrorCode,
    malformed: CliErrorCode,
) -> Result<(), CliErrorCode> {
    if slot.is_some() {
        return Err(duplicate);
    }
    let value = args.get(*index + 1).ok_or(CliErrorCode::MissingValue)?;
    if value.starts_with("--") {
        return Err(CliErrorCode::MissingValue);
    }
    *slot = Some(parse_path_value(value, malformed)?);
    *index += 2;
    let _ = key;
    Ok(())
}

/// Strict parser. It accepts an explicit `--install-root <dir>`, optional
/// non-secret path overrides, and optional `--execute` in any order. Every
/// other token is rejected. There is no implicit or development root.
pub fn parse_args(args: &[String]) -> Result<FirstRunCommand, CliErrorCode> {
    let mut install_root = None;
    let mut user_data_root = None;
    let mut state_dir = None;
    let mut mariadb_config = None;
    let mut mariadb_data = None;
    let mut execute = false;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--install-root" => take_path_arg(
                args,
                &mut index,
                "--install-root",
                &mut install_root,
                CliErrorCode::DuplicateInstallRoot,
                CliErrorCode::MalformedInstallRoot,
            )?,
            "--user-data-root" => take_path_arg(
                args,
                &mut index,
                "--user-data-root",
                &mut user_data_root,
                CliErrorCode::DuplicateUserDataRoot,
                CliErrorCode::MalformedUserDataRoot,
            )?,
            "--state-dir" => take_path_arg(
                args,
                &mut index,
                "--state-dir",
                &mut state_dir,
                CliErrorCode::DuplicateStateDir,
                CliErrorCode::MalformedStateDir,
            )?,
            "--mariadb-config" => take_path_arg(
                args,
                &mut index,
                "--mariadb-config",
                &mut mariadb_config,
                CliErrorCode::DuplicateMariadbConfig,
                CliErrorCode::MalformedMariadbConfig,
            )?,
            "--mariadb-data" => take_path_arg(
                args,
                &mut index,
                "--mariadb-data",
                &mut mariadb_data,
                CliErrorCode::DuplicateMariadbData,
                CliErrorCode::MalformedMariadbData,
            )?,
            "--execute" => {
                if execute {
                    return Err(CliErrorCode::DuplicateExecute);
                }
                execute = true;
                index += 1;
            }
            token if token.starts_with('-') => return Err(CliErrorCode::UnknownArgument),
            _ => return Err(CliErrorCode::UnexpectedPositional),
        }
    }

    Ok(FirstRunCommand {
        install_root: install_root.ok_or(CliErrorCode::MissingInstallRoot)?,
        user_data_root,
        state_dir,
        mariadb_config,
        mariadb_data,
        execute,
    })
}

/// Canonicalization and shared request validation seam. Tests inject a mock so
/// invalid layouts can be tested without touching real installations.
pub trait RequestValidator {
    fn validate(&self, command: &FirstRunCommand) -> Result<FirstRunRequest, FirstRunFailure>;
}

/// Production validator. It delegates layout resolution and payload validation
/// to `InstallLayout`, then reuses the shared first-run request validation.
pub struct FilesystemRequestValidator;

fn layout_failure(error: &InstallLayoutError) -> FirstRunFailure {
    match error {
        InstallLayoutError::RelativeInstallRoot { value } => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "install_root_relative",
            format!("install root must be absolute: {}", value),
        ),
        InstallLayoutError::UnsupportedInstallRoot { value } => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "unsupported_install_root",
            format!("unsupported install root: {}", value),
        ),
        InstallLayoutError::PathTraversal { value } => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "path_traversal",
            format!("path traversal rejected: {}", value),
        ),
        InstallLayoutError::InvalidOverride { reason } => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "invalid_path_override",
            reason.clone(),
        ),
        InstallLayoutError::UserDataOverlap { .. } => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "install_user_data_overlap",
            "install root and user-data root overlap",
        ),
        InstallLayoutError::ReparsePoint { path } => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "reparse_point_rejected",
            format!("reparse point rejected: {}", path),
        ),
        InstallLayoutError::InstallRootUnavailable => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "install_root_unresolvable",
            "install root could not be resolved from the current executable",
        ),
        InstallLayoutError::InvalidInstallRoot { path } => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "install_root_unresolvable",
            format!("install root could not be resolved: {}", path),
        ),
        InstallLayoutError::UserDataRootUnavailable => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "user_data_root_unavailable",
            "APPDATA or USERPROFILE is required to resolve user data",
        ),
        InstallLayoutError::MissingPayloadDirectory { path } => FirstRunFailure::new(
            FirstRunStage::RuntimeConfig,
            "runtime_payload_missing",
            format!("missing runtime payload directory: {}", path),
        ),
        InstallLayoutError::MissingExecutable { path } => FirstRunFailure::new(
            FirstRunStage::RuntimeConfig,
            "runtime_payload_missing",
            format!("missing runtime executable: {}", path),
        ),
        InstallLayoutError::PayloadPathEscape { path } => FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "payload_path_escape",
            format!("path escapes the approved root: {}", path),
        ),
    }
}

fn reject_override_outside_user_data(
    field: &str,
    user_data_root: &Path,
    path: &Path,
) -> Result<(), FirstRunFailure> {
    if !install_layout::is_path_within(user_data_root, path) {
        return Err(FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "user_data_containment_failed",
            format!("{} must remain inside user data", field),
        ));
    }
    Ok(())
}

impl RequestValidator for FilesystemRequestValidator {
    fn validate(&self, command: &FirstRunCommand) -> Result<FirstRunRequest, FirstRunFailure> {
        let user_data_root = match &command.user_data_root {
            Some(root) => root.clone(),
            None => install_layout::user_data_root_from_env().map_err(|_| {
                FirstRunFailure::new(
                    FirstRunStage::InstallIdentity,
                    "user_data_root_unavailable",
                    "APPDATA or USERPROFILE is required to resolve user data",
                )
            })?,
        };
        for (field, path) in [
            ("state directory", &command.state_dir),
            ("config path", &command.mariadb_config),
            ("data directory", &command.mariadb_data),
        ] {
            if let Some(path) = path {
                reject_override_outside_user_data(field, &user_data_root, path)?;
            }
        }
        let layout = InstallLayout::from_roots_with_all_overrides(
            command.install_root.clone(),
            user_data_root,
            command.state_dir.clone(),
            None,
            command.mariadb_config.clone(),
            command.mariadb_data.clone(),
        )
        .map_err(|error| layout_failure(&error))?;
        let request = FirstRunRequest::for_install_layout(&layout);
        first_run::validate_request(&request)?;
        Ok(request)
    }
}

/// Coordinator seam used by the CLI. The production implementation delegates
/// to the existing packaged `FirstRunCoordinator`.
pub trait FirstRunCliCoordinator {
    fn preflight(&self, request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure>;
    fn execute(&self, request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure>;
}

/// Production coordinator adapter. It does not add checks or state.
pub struct PackagedFirstRunCoordinator;

impl FirstRunCliCoordinator for PackagedFirstRunCoordinator {
    fn preflight(&self, request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
        FirstRunCoordinator::packaged().preflight(request)
    }

    fn execute(&self, request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
        FirstRunCoordinator::packaged().execute(request)
    }
}

/// Secret-free CLI outcome. `output` contains only fixed codes and statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstRunOutcome {
    pub exit_code: i32,
    pub category: CliCategory,
    pub output: String,
}

/// Runs the parsed command through injected seams. No environment variable,
/// existing state, or other command can turn preflight into execution.
pub fn run<C: FirstRunCliCoordinator, V: RequestValidator>(
    args: &[String],
    coordinator: &C,
    validator: &V,
) -> FirstRunOutcome {
    let command = match parse_args(args) {
        Ok(command) => command,
        Err(code) => {
            return FirstRunOutcome {
                exit_code: EXIT_INVALID_ARGUMENTS,
                category: CliCategory::InvalidArguments,
                output: format!(
                    "first-run result={} code={}",
                    CliCategory::InvalidArguments.as_str(),
                    code.as_str()
                ),
            }
        }
    };

    let request = match validator.validate(&command) {
        Ok(request) => request,
        Err(failure) => return failure_outcome(command.execute, false, &failure),
    };

    let result = if command.execute {
        coordinator.execute(&request)
    } else {
        coordinator.preflight(&request)
    };

    match result {
        Ok(status) => status_outcome(command.execute, &status),
        Err(failure) => failure_outcome(command.execute, true, &failure),
    }
}

/// Production entry used by `main.rs`.
pub fn run_packaged(args: &[String]) -> FirstRunOutcome {
    run(
        args,
        &PackagedFirstRunCoordinator,
        &FilesystemRequestValidator,
    )
}

fn status_outcome(execute: bool, status: &FirstRunStatus) -> FirstRunOutcome {
    let details = first_run::format_status(status);
    if execute {
        match status.state {
            FirstRunState::InitializationCompleted => FirstRunOutcome {
                exit_code: EXIT_OK,
                category: CliCategory::ExecutionCompleted,
                output: format!(
                    "first-run mode=execute result={} {}",
                    CliCategory::ExecutionCompleted.as_str(),
                    details
                ),
            },
            FirstRunState::PartiallyProvisioned | FirstRunState::AlreadyProvisioned => {
                FirstRunOutcome {
                    exit_code: EXIT_STATE_CONFLICT,
                    category: CliCategory::StateConflict,
                    output: format!(
                        "first-run mode=execute result={} {}",
                        CliCategory::StateConflict.as_str(),
                        details
                    ),
                }
            }
            _ => FirstRunOutcome {
                exit_code: EXIT_EXECUTION_FAILED,
                category: CliCategory::ExecutionFailed,
                output: format!(
                    "first-run mode=execute result={} {}",
                    CliCategory::ExecutionFailed.as_str(),
                    details
                ),
            },
        }
    } else {
        match status.state {
            FirstRunState::InitializationEligible => FirstRunOutcome {
                exit_code: EXIT_OK,
                category: CliCategory::PreflightPassed,
                output: format!(
                    "first-run mode=preflight result={} {}",
                    CliCategory::PreflightPassed.as_str(),
                    details
                ),
            },
            FirstRunState::PartiallyProvisioned | FirstRunState::AlreadyProvisioned => {
                FirstRunOutcome {
                    exit_code: EXIT_STATE_CONFLICT,
                    category: CliCategory::StateConflict,
                    output: format!(
                        "first-run mode=preflight result={} {}",
                        CliCategory::StateConflict.as_str(),
                        details
                    ),
                }
            }
            _ => FirstRunOutcome {
                exit_code: EXIT_PREFLIGHT_BLOCKED,
                category: CliCategory::PreflightBlocked,
                output: format!(
                    "first-run mode=preflight result={} {}",
                    CliCategory::PreflightBlocked.as_str(),
                    details
                ),
            },
        }
    }
}

fn failure_outcome(
    execute: bool,
    reached_coordinator: bool,
    failure: &FirstRunFailure,
) -> FirstRunOutcome {
    let category = if reached_coordinator && execute {
        match failure.stage {
            FirstRunStage::StateProvisioning
            | FirstRunStage::DatadirInitialization
            | FirstRunStage::PostInitializationVerification => CliCategory::ExecutionFailed,
            _ => classify_failure(failure),
        }
    } else {
        classify_failure(failure)
    };
    let exit_code = match category {
        CliCategory::PreflightPassed | CliCategory::ExecutionCompleted => EXIT_OK,
        CliCategory::InvalidArguments => EXIT_INVALID_ARGUMENTS,
        CliCategory::InvalidIdentity => EXIT_INVALID_IDENTITY,
        CliCategory::UnsafePath => EXIT_UNSAFE_PATH,
        CliCategory::StateConflict => EXIT_STATE_CONFLICT,
        CliCategory::PreflightBlocked => EXIT_PREFLIGHT_BLOCKED,
        CliCategory::ExecutionFailed => EXIT_EXECUTION_FAILED,
    };
    let mut output = format!(
        "first-run mode={} result={} stage={} code={} cli_exit={}",
        if execute { "execute" } else { "preflight" },
        category.as_str(),
        failure.stage.as_str(),
        failure.code,
        exit_code
    );
    match &failure.diagnostic {
        Some(diagnostic) => {
            output.push_str(" diag_present=true diag={");
            output.push_str(&diagnostic.report_fields());
            output.push('}');
        }
        None => {
            output.push_str(" diag_present=false diag_missing_reason=");
            output.push_str(diag_missing_reason(failure));
        }
    }
    FirstRunOutcome {
        exit_code,
        category,
        output,
    }
}

/// Stable reason emitted when no diagnostic exists. This makes omission an
/// explicit reportable fact instead of a silent field absence.
fn diag_missing_reason(failure: &FirstRunFailure) -> &'static str {
    match failure.stage {
        FirstRunStage::InstallIdentity
        | FirstRunStage::StateDirectory
        | FirstRunStage::RuntimeConfig
        | FirstRunStage::ArtifactIdentity
        | FirstRunStage::DataDirEligibility
        | FirstRunStage::StateProvisioning => "pre_launch_or_non_process_failure",
        FirstRunStage::DatadirInitialization | FirstRunStage::PostInitializationVerification => {
            "diagnostic_unavailable"
        }
    }
}

fn classify_failure(failure: &FirstRunFailure) -> CliCategory {
    match failure.stage {
        FirstRunStage::InstallIdentity => {
            if is_unsafe_path_code(failure.code) {
                CliCategory::UnsafePath
            } else {
                CliCategory::InvalidIdentity
            }
        }
        FirstRunStage::StateDirectory | FirstRunStage::StateProvisioning => {
            CliCategory::StateConflict
        }
        FirstRunStage::RuntimeConfig
        | FirstRunStage::ArtifactIdentity
        | FirstRunStage::DataDirEligibility => CliCategory::PreflightBlocked,
        FirstRunStage::DatadirInitialization | FirstRunStage::PostInitializationVerification => {
            CliCategory::ExecutionFailed
        }
    }
}

fn is_unsafe_path_code(code: &str) -> bool {
    matches!(
        code,
        "relative_isolated_path"
            | "install_root_relative"
            | "unsupported_install_root"
            | "path_traversal"
            | "xampp_path_rejected"
            | "foreign_installation_path"
            | "reparse_point_rejected"
            | "isolated_root_reparse_point"
            | "isolated_root_outside_policy"
            | "isolated_layout_conflict"
            | "isolated_containment_failed"
            | "user_data_layout_conflict"
            | "user_data_containment_failed"
            | "install_user_data_overlap"
            | "payload_path_escape"
            | "invalid_path_override"
            | "config_filename_invalid"
            | "isolated_root_unresolvable"
            | "install_root_unresolvable"
    )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::diagnostics::{DiagnosticCategory, FinalValidation, InitDiagnostic};
    use crate::first_run::{IdentityClass, StateClass};
    use crate::mariadb_init::{DataDirClass, INIT_EXE_SHA256};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn unique_path() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let seq = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "applymate-r27-cli-{}-{}-{}",
            std::process::id(),
            nanos,
            seq
        ))
    }

    fn args(root: &Path, execute: bool) -> Vec<String> {
        let mut values = vec![
            "--install-root".to_string(),
            root.to_string_lossy().into_owned(),
            "--user-data-root".to_string(),
            root.join("user-data").to_string_lossy().into_owned(),
        ];
        if execute {
            values.push("--execute".to_string());
        }
        values
    }

    fn create_install_payload(root: &Path) {
        for dir in [
            root.join("runtime"),
            root.join("runtime").join("mariadb"),
            root.join("runtime").join("mariadb").join("bin"),
            root.join("runtime").join("php"),
            root.join("runtime").join("python"),
            root.join("app"),
            root.join("app").join("backend"),
            root.join("app").join("worker"),
        ] {
            fs::create_dir_all(dir).expect("payload directory");
        }
        for executable in [
            root.join("runtime")
                .join("mariadb")
                .join("bin")
                .join("mysqld.exe"),
            root.join("runtime").join("php").join("php.exe"),
            root.join("runtime").join("python").join("python.exe"),
        ] {
            fs::write(executable, b"mock").expect("payload executable");
        }
    }

    fn status(state: FirstRunState) -> FirstRunStatus {
        let (state_class, datadir_class, blocker) = match state {
            FirstRunState::InitializationEligible => {
                (StateClass::PreservableInstallId, DataDirClass::Empty, None)
            }
            FirstRunState::InitializationCompleted => (
                StateClass::AlreadyProvisioned,
                DataDirClass::Initialized,
                None,
            ),
            FirstRunState::PartiallyProvisioned => (
                StateClass::Partial,
                DataDirClass::Partial,
                Some(FirstRunStage::StateDirectory),
            ),
            _ => (
                StateClass::NotProvisioned,
                DataDirClass::Unavailable,
                Some(FirstRunStage::RuntimeConfig),
            ),
        };
        FirstRunStatus {
            state,
            state_class,
            identity_class: IdentityClass::RecordDeferred,
            datadir_class,
            blocker_stage: blocker,
            state_provision_invoked: false,
            initializer_invoked: false,
            initializer_diagnostic: None,
        }
    }

    struct MockValidator {
        result: Result<FirstRunRequest, FirstRunFailure>,
        calls: Rc<RefCell<usize>>,
    }

    impl RequestValidator for MockValidator {
        fn validate(&self, _command: &FirstRunCommand) -> Result<FirstRunRequest, FirstRunFailure> {
            *self.calls.borrow_mut() += 1;
            self.result.clone()
        }
    }

    fn valid_validator(root: &Path) -> (MockValidator, Rc<RefCell<usize>>) {
        let calls = Rc::new(RefCell::new(0usize));
        let validator = MockValidator {
            result: Ok(FirstRunRequest::for_isolated_root(root.to_path_buf())),
            calls: Rc::clone(&calls),
        };
        (validator, calls)
    }

    struct MockCoordinator {
        preflight: Result<FirstRunStatus, FirstRunFailure>,
        execute: Result<FirstRunStatus, FirstRunFailure>,
        preflight_calls: Rc<RefCell<usize>>,
        execute_calls: Rc<RefCell<usize>>,
    }

    impl FirstRunCliCoordinator for MockCoordinator {
        fn preflight(&self, _request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
            *self.preflight_calls.borrow_mut() += 1;
            self.preflight.clone()
        }

        fn execute(&self, _request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
            *self.execute_calls.borrow_mut() += 1;
            self.execute.clone()
        }
    }

    fn coordinator(
        preflight: Result<FirstRunStatus, FirstRunFailure>,
        execute: Result<FirstRunStatus, FirstRunFailure>,
    ) -> (MockCoordinator, Rc<RefCell<usize>>, Rc<RefCell<usize>>) {
        let preflight_calls = Rc::new(RefCell::new(0usize));
        let execute_calls = Rc::new(RefCell::new(0usize));
        let coordinator = MockCoordinator {
            preflight,
            execute,
            preflight_calls: Rc::clone(&preflight_calls),
            execute_calls: Rc::clone(&execute_calls),
        };
        (coordinator, preflight_calls, execute_calls)
    }

    #[test]
    fn missing_arguments_are_rejected() {
        let root = unique_path();
        let (validator, validator_calls) = valid_validator(&root);
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(&[], &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_INVALID_ARGUMENTS);
        assert_eq!(outcome.category, CliCategory::InvalidArguments);
        assert!(outcome.output.contains("code=missing_install_root"));
        assert_eq!(*validator_calls.borrow(), 0);
        assert_eq!(*preflight_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn missing_install_root_value_is_rejected() {
        let root = unique_path();
        let (validator, validator_calls) = valid_validator(&root);
        let (coordinator, _, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(
            &["--install-root".to_string(), "--execute".to_string()],
            &coordinator,
            &validator,
        );

        assert_eq!(outcome.exit_code, EXIT_INVALID_ARGUMENTS);
        assert!(outcome.output.contains("code=missing_path_value"));
        assert_eq!(*validator_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn duplicate_flags_are_rejected() {
        let root = unique_path();
        let path = root.to_string_lossy().into_owned();
        let (validator, validator_calls) = valid_validator(&root);
        let (coordinator, _, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let duplicate_root = run(
            &[
                "--install-root".to_string(),
                path.clone(),
                "--install-root".to_string(),
                path,
            ],
            &coordinator,
            &validator,
        );
        let duplicate_execute = run(
            &[
                "--install-root".to_string(),
                root.to_string_lossy().into_owned(),
                "--execute".to_string(),
                "--execute".to_string(),
            ],
            &coordinator,
            &validator,
        );

        assert_eq!(duplicate_root.exit_code, EXIT_INVALID_ARGUMENTS);
        assert!(duplicate_root
            .output
            .contains("code=duplicate_install_root"));
        assert_eq!(duplicate_execute.exit_code, EXIT_INVALID_ARGUMENTS);
        assert!(duplicate_execute.output.contains("code=duplicate_execute"));
        assert_eq!(*validator_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn unknown_arguments_are_rejected() {
        let root = unique_path();
        let (validator, validator_calls) = valid_validator(&root);
        let (coordinator, _, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(
            &[
                "--install-root".to_string(),
                root.to_string_lossy().into_owned(),
                "--execute=true".to_string(),
            ],
            &coordinator,
            &validator,
        );

        assert_eq!(outcome.exit_code, EXIT_INVALID_ARGUMENTS);
        assert!(outcome.output.contains("code=unknown_argument"));
        assert_eq!(*validator_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn unexpected_positional_arguments_are_rejected() {
        let root = unique_path();
        let (validator, validator_calls) = valid_validator(&root);
        let (coordinator, _, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(
            &[
                "--install-root".to_string(),
                root.to_string_lossy().into_owned(),
                "extra".to_string(),
            ],
            &coordinator,
            &validator,
        );

        assert_eq!(outcome.exit_code, EXIT_INVALID_ARGUMENTS);
        assert!(outcome
            .output
            .contains("code=unexpected_positional_argument"));
        assert_eq!(*validator_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn default_mode_selects_preflight_and_never_executes() {
        let root = unique_path();
        let (validator, validator_calls) = valid_validator(&root);
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(&args(&root, false), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_OK);
        assert_eq!(outcome.category, CliCategory::PreflightPassed);
        assert!(outcome.output.contains("mode=preflight"));
        assert!(outcome.output.contains("state=initialization_eligible"));
        assert_eq!(*validator_calls.borrow(), 1);
        assert_eq!(*preflight_calls.borrow(), 1);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn explicit_execute_selects_execution_only() {
        let root = unique_path();
        let (validator, validator_calls) = valid_validator(&root);
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_OK);
        assert_eq!(outcome.category, CliCategory::ExecutionCompleted);
        assert!(outcome.output.contains("mode=execute"));
        assert!(outcome.output.contains("state=initialization_completed"));
        assert_eq!(*validator_calls.borrow(), 1);
        assert_eq!(*preflight_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 1);
    }

    #[test]
    fn invalid_identity_prevents_coordinator_invocation() {
        let root = unique_path();
        let calls = Rc::new(RefCell::new(0usize));
        let validator = MockValidator {
            result: Err(FirstRunFailure::new(
                FirstRunStage::InstallIdentity,
                "install_id_mismatch",
                "install ID does not match",
            )),
            calls: Rc::clone(&calls),
        };
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(&args(&root, false), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_INVALID_IDENTITY);
        assert_eq!(outcome.category, CliCategory::InvalidIdentity);
        assert!(outcome.output.contains("code=install_id_mismatch"));
        assert_eq!(*calls.borrow(), 1);
        assert_eq!(*preflight_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn xampp_r11_r8_paths_are_rejected() {
        for (path, expected_code) in [
            (r"C:\xampp\mysql", "xampp_path_rejected"),
            (
                r"C:\ApplyMate-Integration-Test\R11-Isolated",
                "foreign_installation_path",
            ),
            (
                r"C:\ApplyMate-Integration-Test\R8-Isolated",
                "foreign_installation_path",
            ),
        ] {
            let request = FirstRunRequest::for_isolated_root(PathBuf::from(path));
            let error = first_run::validate_request(&request)
                .expect_err("foreign installation root must be rejected");
            assert_eq!(error.code, expected_code);
        }
    }

    #[test]
    fn path_traversal_is_rejected_before_validation() {
        let root = PathBuf::from(r"C:\ApplyMate-Integration-Test\..\xampp");
        let (validator, validator_calls) = valid_validator(&root);
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(&args(&root, false), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_INVALID_ARGUMENTS);
        assert!(outcome.output.contains("code=malformed_install_root"));
        assert_eq!(*validator_calls.borrow(), 0);
        assert_eq!(*preflight_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn reparse_point_escape_is_rejected_when_creatable() {
        let outside = unique_path();
        fs::create_dir_all(&outside).expect("reparse target");
        let link = unique_path();
        if std::os::windows::fs::symlink_dir(&outside, &link).is_err() {
            eprintln!("skipping reparse test: symlink creation is not permitted here");
            return;
        }

        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(
            &args(&link, false),
            &coordinator,
            &FilesystemRequestValidator,
        );

        assert_eq!(outcome.exit_code, EXIT_UNSAFE_PATH);
        assert_eq!(outcome.category, CliCategory::UnsafePath);
        assert!(outcome.output.contains("code=reparse_point_rejected"));
        assert_eq!(*preflight_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn generic_install_root_is_accepted_with_separate_user_state() {
        let root = unique_path();
        let user_data_root = unique_path();
        create_install_payload(&root);
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );
        let custom_args = vec![
            "--install-root".to_string(),
            root.to_string_lossy().into_owned(),
            "--user-data-root".to_string(),
            user_data_root.to_string_lossy().into_owned(),
        ];

        let outcome = run(&custom_args, &coordinator, &FilesystemRequestValidator);

        assert_eq!(outcome.exit_code, EXIT_OK);
        assert_eq!(outcome.category, CliCategory::PreflightPassed);
        assert_eq!(*preflight_calls.borrow(), 1);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn conflicting_state_is_distinguished() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::PartiallyProvisioned)),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(&args(&root, false), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_STATE_CONFLICT);
        assert_eq!(outcome.category, CliCategory::StateConflict);
        assert_eq!(*preflight_calls.borrow(), 1);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn preflight_failure_returns_nonzero_exit_status() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Err(FirstRunFailure::new(
                FirstRunStage::RuntimeConfig,
                "config_conflict",
                "approved config conflict",
            )),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(&args(&root, false), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_PREFLIGHT_BLOCKED);
        assert_eq!(outcome.category, CliCategory::PreflightBlocked);
        assert!(outcome.output.contains("stage=runtime_config"));
        assert_eq!(*preflight_calls.borrow(), 1);
        assert_eq!(*execute_calls.borrow(), 0);
    }

    #[test]
    fn execution_failure_returns_nonzero_exit_status() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let (coordinator, preflight_calls, execute_calls) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Err(FirstRunFailure::new(
                FirstRunStage::DatadirInitialization,
                "initialization_failed",
                "initializer reported failure",
            )),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_EXECUTION_FAILED);
        assert_eq!(outcome.category, CliCategory::ExecutionFailed);
        assert!(outcome.output.contains("stage=datadir_initialization"));
        assert_eq!(*preflight_calls.borrow(), 0);
        assert_eq!(*execute_calls.borrow(), 1);
    }

    #[test]
    fn output_never_exposes_secret_like_values() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let (coordinator, _, _) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Err(FirstRunFailure::new(
                FirstRunStage::StateProvisioning,
                "state_provisioning_failed",
                "password=hunter2 token_hex=abcdef dpapi_plaintext=secret",
            )),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert!(!outcome.output.contains("hunter2"));
        assert!(!outcome.output.contains("abcdef"));
        assert!(!outcome.output.contains("dpapi_plaintext"));
        assert!(!outcome.output.contains("secret"));
        assert!(outcome.output.contains("code=state_provisioning_failed"));
    }

    #[test]
    fn legacy_provision_command_whitelist_is_unchanged() {
        assert_eq!(crate::provisioning::PROVISION_COMMANDS.len(), 20);
        assert!(crate::provisioning::is_provision_command(
            "provision-status"
        ));
        assert!(!crate::provisioning::is_provision_command("first-run"));
    }

    fn child_failure(child_exit_code: Option<i32>, stderr: &[u8]) -> FirstRunFailure {
        FirstRunFailure::new(
            FirstRunStage::DatadirInitialization,
            "mariadb_init_process_failed",
            "initializer failed",
        )
        .with_diagnostic(Some(InitDiagnostic::nonzero_exit(
            Path::new("mock-mariadb-install-db.exe"),
            child_exit_code,
            true,
            &[],
            0,
            stderr,
            stderr.len(),
            None,
            INIT_EXE_SHA256,
        )))
    }

    #[test]
    fn child_exit_seven_is_reported_distinct_from_cli_exit() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let (coordinator, _, _) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Err(child_failure(Some(7), b"initializer failed")),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_EXECUTION_FAILED);
        assert_eq!(outcome.category, CliCategory::ExecutionFailed);
        assert!(outcome.output.contains("cli_exit=7"));
        assert!(outcome.output.contains("child_exit=7"));
        assert!(outcome.output.contains("category=initializer_nonzero_exit"));
        assert!(outcome.output.contains("diag={"));
    }

    #[test]
    fn nonzero_child_exit_can_differ_from_cli_exit() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let (coordinator, _, _) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Err(child_failure(Some(42), b"initializer failed")),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_EXECUTION_FAILED);
        assert!(outcome.output.contains("cli_exit=7"));
        assert!(outcome.output.contains("child_exit=42"));
    }

    #[test]
    fn spawn_failure_cli_output_has_no_fabricated_child_exit() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let failure = FirstRunFailure::new(
            FirstRunStage::DatadirInitialization,
            "mariadb_init_spawn_failed",
            "initializer did not start",
        )
        .with_diagnostic(Some(InitDiagnostic::spawn_failed(
            Path::new("mock-mariadb-install-db.exe"),
            &std::io::Error::from(std::io::ErrorKind::NotFound),
            INIT_EXE_SHA256,
        )));
        let (coordinator, _, _) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Err(failure),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_EXECUTION_FAILED);
        assert!(outcome.output.contains("category=process_spawn_failed"));
        assert!(outcome.output.contains("child_exit=none"));
    }

    #[test]
    fn observation_failure_cli_output_has_no_fabricated_child_exit() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let failure = FirstRunFailure::new(
            FirstRunStage::DatadirInitialization,
            "mariadb_init_process_observation_failed",
            "initializer status was not observable",
        )
        .with_diagnostic(Some(InitDiagnostic::observation_failed(
            Path::new("mock-mariadb-install-db.exe"),
            &std::io::Error::from(std::io::ErrorKind::BrokenPipe),
            INIT_EXE_SHA256,
        )));
        let (coordinator, _, _) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Err(failure),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_EXECUTION_FAILED);
        assert!(outcome
            .output
            .contains("category=process_observation_failed"));
        assert!(outcome.output.contains("child_exit=none"));
    }

    #[test]
    fn diagnostics_are_redacted_before_cli_display() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let secret = "cd".repeat(32);
        let stderr = format!(
            "password=hunter2\ntoken={}\nAuthorization: Bearer abc123\nkeep this context",
            secret
        );
        let (coordinator, _, _) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Err(child_failure(Some(9), stderr.as_bytes())),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert!(!outcome.output.contains("hunter2"));
        assert!(!outcome.output.contains(&secret));
        assert!(!outcome.output.contains("abc123"));
        assert!(outcome.output.contains("[REDACTED]"));
        assert!(outcome.output.contains("keep this context"));
    }

    #[test]
    fn success_output_includes_final_validation_only_after_verification() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let mut completed = status(FirstRunState::InitializationCompleted);
        completed.initializer_diagnostic = Some(
            InitDiagnostic::success(
                Path::new("mock-mariadb-install-db.exe"),
                Some(0),
                true,
                &[],
                0,
                &[],
                0,
                None,
                INIT_EXE_SHA256,
            )
            .with_final_validation(FinalValidation::DatadirVerified),
        );
        let (coordinator, _, _) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Ok(completed),
        );

        let outcome = run(&args(&root, true), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_OK);
        assert_eq!(outcome.category, CliCategory::ExecutionCompleted);
        assert!(outcome.output.contains("final_validation=datadir_verified"));
        assert!(outcome.output.contains("category=none"));
        assert_eq!(DiagnosticCategory::Success.as_str(), "none");
    }

    #[test]
    fn missing_diagnostic_is_reported_explicitly_for_status_and_failures() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let (coordinator, _, _) = coordinator(
            Ok(status(FirstRunState::InitializationEligible)),
            Err(FirstRunFailure::new(
                FirstRunStage::DatadirInitialization,
                "initialization_failed",
                "initializer reported failure",
            )),
        );

        let preflight = run(&args(&root, false), &coordinator, &validator);
        let execution = run(&args(&root, true), &coordinator, &validator);

        assert!(preflight
            .output
            .contains("diag_present=false diag_missing_reason=no_process_operation"));
        assert!(execution
            .output
            .contains("diag_present=false diag_missing_reason=diagnostic_unavailable"));
        assert!(!execution.output.contains("diag={"));
    }

    #[test]
    fn pre_launch_failure_has_explicit_missing_diagnostic_reason() {
        let root = unique_path();
        let (validator, _) = valid_validator(&root);
        let (coordinator, _, _) = coordinator(
            Err(FirstRunFailure::new(
                FirstRunStage::RuntimeConfig,
                "config_conflict",
                "approved config conflict",
            )),
            Ok(status(FirstRunState::InitializationCompleted)),
        );

        let outcome = run(&args(&root, false), &coordinator, &validator);

        assert_eq!(outcome.exit_code, EXIT_PREFLIGHT_BLOCKED);
        assert!(outcome
            .output
            .contains("diag_present=false diag_missing_reason=pre_launch_or_non_process_failure"));
    }
}
