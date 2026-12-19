//! Internal first-run provisioning coordinator.
//!
//! This module joins the R22 state-provisioning policy with the R23 isolated
//! MariaDB datadir initializer. The coordinator remains internal; the explicit
//! CLI route lives in `first_run_cli` and never runs during ordinary startup.
//! Preflight is read-only; explicit execution is injected through narrow seams
//! so tests can use temporary directories and mocked process boundaries.

use std::path::{Component, Path, PathBuf};

use crate::diagnostics::{FinalValidation, InitDiagnostic};
use crate::identity::canonicalize_path_string;
use crate::install_layout::{is_path_within, InstallLayout};
use crate::mariadb_bootstrap::EXPECTED_SERVER_VERSION;
use crate::mariadb_identity::{self, IDENTITY_SCHEMA};
use crate::mariadb_init::{
    self, ArtifactVerifier, CommandInitRunner, DataDirClass, InitError, InitLayout, InitRequest,
    InitSuccess, PackagedArtifactVerifier, APPROVED_PORT,
};
use crate::state::{self, FilesystemStateMetadataProbe, RecoveryStateClass};
use crate::win;

const INSTALL_RELATIVE: &str = "install";
const STATE_RELATIVE: &str = "state";
const APPDATA_RELATIVE: &str = "appdata";
const CONFIG_RELATIVE: &str = "appdata/mariadb/my.ini";
const DATA_RELATIVE: &str = "appdata/database";
const USER_STATE_RELATIVE: &str = "runtime-state";
const USER_CONFIG_RELATIVE: &str = "mariadb/my.ini";
const USER_DATA_RELATIVE: &str = "database";

/// Exact stage that failed. No secret value is ever included in a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstRunStage {
    InstallIdentity,
    StateDirectory,
    RuntimeConfig,
    ArtifactIdentity,
    DataDirEligibility,
    StateProvisioning,
    DatadirInitialization,
    PostInitializationVerification,
}

impl FirstRunStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InstallIdentity => "install_identity",
            Self::StateDirectory => "state_directory",
            Self::RuntimeConfig => "runtime_config",
            Self::ArtifactIdentity => "artifact_identity",
            Self::DataDirEligibility => "datadir_eligibility",
            Self::StateProvisioning => "state_provisioning",
            Self::DatadirInitialization => "datadir_initialization",
            Self::PostInitializationVerification => "post_initialization_verification",
        }
    }
}

/// Explicit first-run provisioning states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstRunState {
    NotProvisioned,
    PreflightPassed,
    InitializationEligible,
    InitializationCompleted,
    PartiallyProvisioned,
    Failed,
    AlreadyProvisioned,
}

impl FirstRunState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotProvisioned => "not_provisioned",
            Self::PreflightPassed => "preflight_passed",
            Self::InitializationEligible => "initialization_eligible",
            Self::InitializationCompleted => "initialization_completed",
            Self::PartiallyProvisioned => "partially_provisioned",
            Self::Failed => "failed",
            Self::AlreadyProvisioned => "already_provisioned",
        }
    }

    pub fn allowed_transitions(self) -> &'static [FirstRunState] {
        match self {
            Self::NotProvisioned => &[
                Self::PreflightPassed,
                Self::PartiallyProvisioned,
                Self::AlreadyProvisioned,
                Self::Failed,
            ],
            Self::PreflightPassed => &[
                Self::InitializationEligible,
                Self::PartiallyProvisioned,
                Self::AlreadyProvisioned,
                Self::Failed,
            ],
            Self::InitializationEligible => &[
                Self::InitializationCompleted,
                Self::PartiallyProvisioned,
                Self::Failed,
            ],
            Self::PartiallyProvisioned
            | Self::InitializationCompleted
            | Self::AlreadyProvisioned
            | Self::Failed => &[],
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        self.allowed_transitions().contains(&next)
    }
}

/// R22 state-bundle classification. `PreservableInstallId` is the normal
/// first-run case: a valid Install ID exists, but no guard file was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateClass {
    NotProvisioned,
    PreservableInstallId,
    AlreadyProvisioned,
    Partial,
    Invalid,
}

impl StateClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotProvisioned => "not_provisioned",
            Self::PreservableInstallId => "preservable_install_id",
            Self::AlreadyProvisioned => "already_provisioned",
            Self::Partial => "partial",
            Self::Invalid => "invalid",
        }
    }
}

/// Non-secret MariaDB identity-record classification. A first-run installation
/// has no identity record yet; that is deferred, not a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityClass {
    BindingValidated,
    RecordDeferred,
    RecordValidated,
    RecordConflict,
}

impl IdentityClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BindingValidated => "binding_validated",
            Self::RecordDeferred => "record_deferred",
            Self::RecordValidated => "record_validated",
            Self::RecordConflict => "record_conflict",
        }
    }
}

/// Stable, secret-free failure. `detail` contains only classified state codes
/// or bounded non-secret validator output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstRunFailure {
    pub stage: FirstRunStage,
    pub code: &'static str,
    pub detail: String,
    pub diagnostic: Option<InitDiagnostic>,
}

impl FirstRunFailure {
    pub fn new(stage: FirstRunStage, code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            stage,
            code,
            detail: detail.into(),
            diagnostic: None,
        }
    }

    pub fn with_diagnostic(mut self, diagnostic: Option<InitDiagnostic>) -> Self {
        self.diagnostic = diagnostic;
        self
    }
}

impl std::fmt::Display for FirstRunFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for FirstRunFailure {}

/// Secret-free status snapshot for first-run provisioning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstRunStatus {
    pub state: FirstRunState,
    pub state_class: StateClass,
    pub identity_class: IdentityClass,
    pub datadir_class: DataDirClass,
    pub blocker_stage: Option<FirstRunStage>,
    pub state_provision_invoked: bool,
    pub initializer_invoked: bool,
    pub initializer_diagnostic: Option<InitDiagnostic>,
}

impl FirstRunStatus {
    fn new(
        state: FirstRunState,
        state_class: StateClass,
        identity_class: IdentityClass,
        datadir_class: DataDirClass,
        blocker_stage: Option<FirstRunStage>,
        state_provision_invoked: bool,
        initializer_invoked: bool,
    ) -> Self {
        Self {
            state,
            state_class,
            identity_class,
            datadir_class,
            blocker_stage,
            state_provision_invoked,
            initializer_invoked,
            initializer_diagnostic: None,
        }
    }

    pub fn with_diagnostic(mut self, diagnostic: InitDiagnostic) -> Self {
        self.initializer_diagnostic = Some(diagnostic);
        self
    }

    pub fn datadir_initialized(&self) -> bool {
        self.datadir_class.is_initialized() && self.state == FirstRunState::InitializationCompleted
    }
}

/// Fixed, secret-free status line.
pub fn format_status(status: &FirstRunStatus) -> String {
    let mut output = format!(
        "state={} state_class={} identity={} datadir={} blocker={} state_provision={} initializer={}",
        status.state.as_str(),
        status.state_class.as_str(),
        status.identity_class.as_str(),
        status.datadir_class.as_str(),
        status
            .blocker_stage
            .map(FirstRunStage::as_str)
            .unwrap_or("none"),
        status.state_provision_invoked,
        status.initializer_invoked
    );
    match &status.initializer_diagnostic {
        Some(diagnostic) => {
            output.push_str(" diag_present=true init_diag={");
            output.push_str(&diagnostic.report_fields());
            output.push('}');
        }
        None => output.push_str(" diag_present=false diag_missing_reason=no_process_operation"),
    }
    output
}

/// Layout family accepted by the shared first-run policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstRunLayout {
    /// Legacy isolated fixture layout (`<root>\install`, `<root>\appdata`).
    Isolated,
    /// Production layout: immutable install root plus `%APPDATA%\ApplyMate`.
    UserData,
}

impl FirstRunLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Isolated => "isolated",
            Self::UserData => "user_data",
        }
    }
}

/// Explicit, path-only first-run request. There is no port, password, service,
/// executable, or caller-supplied server identity field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstRunRequest {
    pub layout: FirstRunLayout,
    /// Legacy isolated root, or the user-data root in the production layout.
    pub isolated_root: PathBuf,
    /// True when a state/config/data path was explicitly overridden.
    pub path_overrides_used: bool,
    pub state_dir: PathBuf,
    pub install_root: PathBuf,
    pub config_path: PathBuf,
    pub data_dir: PathBuf,
}

impl FirstRunRequest {
    /// Derives the legacy isolated layout from an approved root. It remains as
    /// a test seam; production CLI requests use [`Self::for_install_layout`].
    pub fn for_isolated_root(isolated_root: PathBuf) -> Self {
        Self {
            layout: FirstRunLayout::Isolated,
            path_overrides_used: false,
            config_path: isolated_root.join(CONFIG_RELATIVE),
            data_dir: isolated_root.join(DATA_RELATIVE),
            state_dir: isolated_root.join(STATE_RELATIVE),
            install_root: isolated_root.join(INSTALL_RELATIVE),
            isolated_root,
        }
    }

    /// Derives the production request from a validated install layout. The
    /// install payload and user state stay separate; no profile path is
    /// hard-coded here.
    pub fn for_install_layout(layout: &InstallLayout) -> Self {
        let user_data_root = layout.user_data_root().to_path_buf();
        Self {
            layout: FirstRunLayout::UserData,
            isolated_root: user_data_root,
            path_overrides_used: layout.has_path_overrides(),
            state_dir: layout.runtime_state_dir(),
            install_root: layout.install_root().to_path_buf(),
            config_path: layout.mariadb_defaults_file(),
            data_dir: layout.mariadb_data_dir(),
        }
    }
}

#[derive(Debug, Clone)]
struct FirstRunStateMachine {
    state: FirstRunState,
}

impl FirstRunStateMachine {
    fn new() -> Self {
        Self {
            state: FirstRunState::NotProvisioned,
        }
    }

    fn from_state(state: FirstRunState) -> Self {
        Self { state }
    }

    fn transition(&mut self, next: FirstRunState) -> Result<(), FirstRunFailure> {
        if !self.state.can_transition_to(next) {
            return Err(FirstRunFailure::new(
                FirstRunStage::StateProvisioning,
                "first_run_invalid_transition",
                format!("{} -> {}", self.state.as_str(), next.as_str()),
            ));
        }
        self.state = next;
        Ok(())
    }
}

/// R22 state-provisioning seam. The production implementation calls the
/// `PreserveExisting` wrapper in `state.rs`; tests use a recorder.
pub trait StateProvisioner {
    fn provision(&self, state_dir: &Path) -> Result<(), FirstRunFailure>;
}

/// Production R22 state provisioner. It never overwrites an existing token or
/// Install ID.
pub struct R22StateProvisioner;

impl StateProvisioner for R22StateProvisioner {
    fn provision(&self, state_dir: &Path) -> Result<(), FirstRunFailure> {
        state::provision(state_dir).map(|_| ()).map_err(|detail| {
            FirstRunFailure::new(
                FirstRunStage::StateProvisioning,
                "state_provisioning_failed",
                detail,
            )
        })
    }
}

/// R23 datadir-initialization seam. Tests supply a mock and never start a
/// process.
pub trait DatadirInitializer {
    fn initialize(&self, request: &InitRequest) -> Result<InitSuccess, InitError>;
}

/// Production R23 initializer using the verified packaged artifact and the
/// fixed-argument command runner.
pub struct R23DatadirInitializer;

impl DatadirInitializer for R23DatadirInitializer {
    fn initialize(&self, request: &InitRequest) -> Result<InitSuccess, InitError> {
        mariadb_init::initialize_datadir(request, &PackagedArtifactVerifier, &CommandInitRunner)
    }
}

/// Coordinates R22 and R23 without exposing a CLI execution path.
pub struct FirstRunCoordinator<V: ArtifactVerifier, S: StateProvisioner, I: DatadirInitializer> {
    verifier: V,
    state_provisioner: S,
    initializer: I,
}

impl FirstRunCoordinator<PackagedArtifactVerifier, R22StateProvisioner, R23DatadirInitializer> {
    pub fn packaged() -> Self {
        Self::new(
            PackagedArtifactVerifier,
            R22StateProvisioner,
            R23DatadirInitializer,
        )
    }
}

impl<V: ArtifactVerifier, S: StateProvisioner, I: DatadirInitializer> FirstRunCoordinator<V, S, I> {
    pub fn new(verifier: V, state_provisioner: S, initializer: I) -> Self {
        Self {
            verifier,
            state_provisioner,
            initializer,
        }
    }

    /// Read-only first-run preflight. It never writes state, creates secrets,
    /// starts a process, or marks initialization complete.
    pub fn preflight(&self, request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
        let mut machine = FirstRunStateMachine::new();
        validate_request(request)?;
        machine
            .transition(FirstRunState::PreflightPassed)
            .map_err(|_| {
                FirstRunFailure::new(
                    FirstRunStage::InstallIdentity,
                    "first_run_invalid_transition",
                    "not_provisioned -> preflight_passed",
                )
            })?;

        let identity_class = validate_identity_record(request)?;
        let state_class = classify_state(&request.state_dir)?;
        let datadir_class = mariadb_init::classify_data_dir(&request.data_dir)
            .map_err(|error| init_failure(FirstRunStage::DataDirEligibility, error))?;

        if state_class == StateClass::Invalid {
            return Err(FirstRunFailure::new(
                FirstRunStage::StateDirectory,
                "state_invalid",
                "state directory evidence is malformed or unreadable",
            ));
        }
        if state_class == StateClass::Partial {
            machine
                .transition(FirstRunState::PartiallyProvisioned)
                .map_err(|_| {
                    FirstRunFailure::new(
                        FirstRunStage::StateDirectory,
                        "first_run_invalid_transition",
                        "preflight_passed -> partially_provisioned",
                    )
                })?;
            return Ok(FirstRunStatus::new(
                machine.state,
                state_class,
                identity_class,
                datadir_class,
                Some(FirstRunStage::StateDirectory),
                false,
                false,
            ));
        }

        if state_class == StateClass::AlreadyProvisioned
            && datadir_class == DataDirClass::Initialized
        {
            machine
                .transition(FirstRunState::AlreadyProvisioned)
                .map_err(|_| {
                    FirstRunFailure::new(
                        FirstRunStage::DataDirEligibility,
                        "first_run_invalid_transition",
                        "preflight_passed -> already_provisioned",
                    )
                })?;
            return Ok(FirstRunStatus::new(
                machine.state,
                state_class,
                identity_class,
                datadir_class,
                Some(FirstRunStage::DataDirEligibility),
                false,
                false,
            ));
        }

        if datadir_class != DataDirClass::Empty {
            machine
                .transition(FirstRunState::PartiallyProvisioned)
                .map_err(|_| {
                    FirstRunFailure::new(
                        FirstRunStage::DataDirEligibility,
                        "first_run_invalid_transition",
                        "preflight_passed -> partially_provisioned",
                    )
                })?;
            return Ok(FirstRunStatus::new(
                machine.state,
                state_class,
                identity_class,
                datadir_class,
                Some(FirstRunStage::DataDirEligibility),
                false,
                false,
            ));
        }

        let init_request = init_request(request);
        if let Err(error) = mariadb_init::preflight_initialization(&init_request, &self.verifier) {
            if matches!(
                error,
                InitError::DataDirAlreadyInitialized | InitError::DataDirPopulated
            ) {
                machine
                    .transition(FirstRunState::PartiallyProvisioned)
                    .map_err(|_| {
                        FirstRunFailure::new(
                            FirstRunStage::DataDirEligibility,
                            "first_run_invalid_transition",
                            "preflight_passed -> partially_provisioned",
                        )
                    })?;
                return Ok(FirstRunStatus::new(
                    machine.state,
                    state_class,
                    identity_class,
                    datadir_class,
                    Some(FirstRunStage::DataDirEligibility),
                    false,
                    false,
                ));
            }
            return Err(init_failure(FirstRunStage::RuntimeConfig, error));
        }

        machine
            .transition(FirstRunState::InitializationEligible)
            .map_err(|_| {
                FirstRunFailure::new(
                    FirstRunStage::RuntimeConfig,
                    "first_run_invalid_transition",
                    "preflight_passed -> initialization_eligible",
                )
            })?;
        Ok(FirstRunStatus::new(
            machine.state,
            state_class,
            identity_class,
            datadir_class,
            None,
            false,
            false,
        ))
    }

    /// Explicit execution seam. It is not bound to any CLI command and is not
    /// invoked by this stage. Preflight must pass before either mutation runs.
    pub fn execute(&self, request: &FirstRunRequest) -> Result<FirstRunStatus, FirstRunFailure> {
        let preflight = self.preflight(request)?;
        if matches!(
            preflight.state,
            FirstRunState::AlreadyProvisioned | FirstRunState::PartiallyProvisioned
        ) {
            return Ok(preflight);
        }

        let mut state_provision_invoked = false;
        if preflight.state_class != StateClass::AlreadyProvisioned {
            self.state_provisioner.provision(&request.state_dir)?;
            state_provision_invoked = true;
        }

        let init_request = init_request(request);
        let init_success = self
            .initializer
            .initialize(&init_request)
            .map_err(|error| init_failure(FirstRunStage::DatadirInitialization, error))?;
        let mut diagnostic = init_success.diagnostic;

        let final_state_class = classify_state(&request.state_dir)?;
        if final_state_class != StateClass::AlreadyProvisioned {
            return Err(FirstRunFailure::new(
                FirstRunStage::PostInitializationVerification,
                "state_verification_incomplete",
                format!("state_class={}", final_state_class.as_str()),
            )
            .with_diagnostic(Some(
                diagnostic.with_final_validation(FinalValidation::Failed),
            )));
        }
        let datadir_class = mariadb_init::classify_data_dir(&request.data_dir)
            .map_err(|error| init_failure(FirstRunStage::PostInitializationVerification, error))?;
        if !datadir_class.is_initialized() {
            return Err(FirstRunFailure::new(
                FirstRunStage::PostInitializationVerification,
                "datadir_verification_incomplete",
                format!("datadir_class={}", datadir_class.as_str()),
            )
            .with_diagnostic(Some(
                diagnostic.with_final_validation(FinalValidation::Failed),
            )));
        }

        diagnostic = diagnostic.with_final_validation(FinalValidation::DatadirVerified);

        let mut machine = FirstRunStateMachine::from_state(FirstRunState::InitializationEligible);
        machine
            .transition(FirstRunState::InitializationCompleted)
            .map_err(|_| {
                FirstRunFailure::new(
                    FirstRunStage::PostInitializationVerification,
                    "first_run_invalid_transition",
                    "initialization_eligible -> initialization_completed",
                )
            })?;
        Ok(FirstRunStatus::new(
            machine.state,
            final_state_class,
            preflight.identity_class,
            datadir_class,
            None,
            state_provision_invoked,
            true,
        )
        .with_diagnostic(diagnostic))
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

/// Shared R24 request validation. The CLI validator reuses this check so the
/// isolation policy is not duplicated at the process boundary.
pub fn validate_request(request: &FirstRunRequest) -> Result<(), FirstRunFailure> {
    for (field, path) in [
        ("isolated root", &request.isolated_root),
        ("state directory", &request.state_dir),
        ("install root", &request.install_root),
        ("config path", &request.config_path),
        ("data directory", &request.data_dir),
    ] {
        if !path.is_absolute() {
            return Err(FirstRunFailure::new(
                FirstRunStage::InstallIdentity,
                "relative_isolated_path",
                format!("{} must be absolute", field),
            ));
        }
        reject_traversal(FirstRunStage::InstallIdentity, field, path)?;
        reject_foreign_path(field, path)?;
        reject_reparse_chain(field, path)?;
    }

    match request.layout {
        FirstRunLayout::Isolated => validate_isolated_request(request),
        FirstRunLayout::UserData => validate_user_data_request(request),
    }
}

fn validate_isolated_request(request: &FirstRunRequest) -> Result<(), FirstRunFailure> {
    let expected_install_root = request.isolated_root.join(INSTALL_RELATIVE);
    let expected_state_dir = request.isolated_root.join(STATE_RELATIVE);
    let expected_appdata_root = request.isolated_root.join(APPDATA_RELATIVE);
    let expected_config = request.isolated_root.join(CONFIG_RELATIVE);
    let expected_data = request.isolated_root.join(DATA_RELATIVE);

    for (field, actual, expected) in [
        (
            "install root",
            &request.install_root,
            &expected_install_root,
        ),
        ("state directory", &request.state_dir, &expected_state_dir),
        ("config path", &request.config_path, &expected_config),
        ("data directory", &request.data_dir, &expected_data),
    ] {
        if !paths_equal(actual, expected) {
            return Err(FirstRunFailure::new(
                FirstRunStage::InstallIdentity,
                "isolated_layout_conflict",
                format!("{} is not the approved isolated path", field),
            ));
        }
    }

    let within_install = is_path_within(&expected_install_root, &request.install_root);
    let within_appdata = is_path_within(&expected_appdata_root, &request.config_path)
        && is_path_within(&expected_appdata_root, &request.data_dir);
    if !within_install || !within_appdata {
        return Err(FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "isolated_containment_failed",
            "install or appdata path escaped the isolated root",
        ));
    }
    validate_config_filename(request)
}

fn validate_user_data_request(request: &FirstRunRequest) -> Result<(), FirstRunFailure> {
    let user_data_root = &request.isolated_root;
    let overlap = is_path_within(user_data_root, &request.install_root)
        || is_path_within(&request.install_root, user_data_root);
    if overlap {
        return Err(FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "user_data_containment_failed",
            "install root and user-data paths must remain separate",
        ));
    }

    if request.path_overrides_used {
        let paths = [
            ("state directory", &request.state_dir),
            ("config path", &request.config_path),
            ("data directory", &request.data_dir),
        ];
        for (field, path) in paths {
            if !is_path_within(user_data_root, path) || is_path_within(&request.install_root, path)
            {
                return Err(FirstRunFailure::new(
                    FirstRunStage::InstallIdentity,
                    "user_data_containment_failed",
                    format!("{} must remain inside user data", field),
                ));
            }
        }
        if paths_equal(&request.state_dir, &request.config_path)
            || paths_equal(&request.state_dir, &request.data_dir)
            || paths_equal(&request.config_path, &request.data_dir)
        {
            return Err(FirstRunFailure::new(
                FirstRunStage::InstallIdentity,
                "user_data_layout_conflict",
                "state, config and data paths must be distinct",
            ));
        }
    } else {
        let expected_state_dir = user_data_root.join(USER_STATE_RELATIVE);
        let expected_config = user_data_root.join(USER_CONFIG_RELATIVE);
        let expected_data = user_data_root.join(USER_DATA_RELATIVE);

        for (field, actual, expected) in [
            ("state directory", &request.state_dir, &expected_state_dir),
            ("config path", &request.config_path, &expected_config),
            ("data directory", &request.data_dir, &expected_data),
        ] {
            if !paths_equal(actual, expected) {
                return Err(FirstRunFailure::new(
                    FirstRunStage::InstallIdentity,
                    "user_data_layout_conflict",
                    format!("{} is not the approved user-data path", field),
                ));
            }
        }

        let within_user_data = is_path_within(user_data_root, &request.state_dir)
            && is_path_within(user_data_root, &request.config_path)
            && is_path_within(user_data_root, &request.data_dir);
        if !within_user_data {
            return Err(FirstRunFailure::new(
                FirstRunStage::InstallIdentity,
                "user_data_containment_failed",
                "user-data paths escaped the approved root",
            ));
        }
    }

    validate_config_filename(request)
}

fn validate_config_filename(request: &FirstRunRequest) -> Result<(), FirstRunFailure> {
    let config_filename = request
        .config_path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("my.ini"));
    if !config_filename {
        return Err(FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "config_filename_invalid",
            "authoritative config must be my.ini",
        ));
    }
    Ok(())
}

fn approved_user_data_root(request: &FirstRunRequest) -> PathBuf {
    match request.layout {
        FirstRunLayout::Isolated => request.isolated_root.join(APPDATA_RELATIVE),
        FirstRunLayout::UserData => request.isolated_root.clone(),
    }
}

fn validate_identity_record(request: &FirstRunRequest) -> Result<IdentityClass, FirstRunFailure> {
    let record = mariadb_identity::load(&request.state_dir).map_err(|_| {
        FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "identity_record_invalid",
            "existing MariaDB identity record is malformed or unreadable",
        )
    })?;
    let Some(identity) = record else {
        return Ok(IdentityClass::RecordDeferred);
    };

    let approved_user_data = approved_user_data_root(request);
    let binding_ok = identity.schema == IDENTITY_SCHEMA
        && identity.port == APPROVED_PORT
        && identity.expected_server_identity.trim() == EXPECTED_SERVER_VERSION
        && paths_equal(
            &PathBuf::from(&identity.install_root),
            &request.install_root,
        )
        && paths_equal(
            &PathBuf::from(&identity.user_data_root),
            &approved_user_data,
        )
        && paths_equal(&PathBuf::from(&identity.config_path), &request.config_path)
        && !identity.shutdown_username.is_empty();
    if !binding_ok {
        return Err(FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "identity_record_conflict",
            "existing MariaDB identity does not match the isolated binding",
        ));
    }
    for value in [
        &identity.install_root,
        &identity.user_data_root,
        &identity.config_path,
    ] {
        reject_foreign_string("identity binding", value)?;
    }
    Ok(IdentityClass::RecordValidated)
}

/// Maps metadata-only recovery evidence onto the existing first-run state
/// class. `control.token` is never opened by this path.
fn classify_state(state_dir: &Path) -> Result<StateClass, FirstRunFailure> {
    let evidence = state::classify_recovery_state(state_dir, None, &FilesystemStateMetadataProbe)
        .map_err(|detail| {
        let code = if detail.contains("reparse") || detail.contains("filesystem type") {
            "state_reparse_point"
        } else {
            "state_unreadable"
        };
        FirstRunFailure::new(FirstRunStage::StateDirectory, code, detail)
    })?;

    Ok(match evidence.class {
        RecoveryStateClass::NotProvisioned => StateClass::NotProvisioned,
        RecoveryStateClass::InstallIdOnly => StateClass::PreservableInstallId,
        RecoveryStateClass::PreservableBundle => StateClass::AlreadyProvisioned,
        RecoveryStateClass::Partial => StateClass::Partial,
        RecoveryStateClass::Conflict | RecoveryStateClass::Unsupported => StateClass::Invalid,
    })
}

fn reject_traversal(
    stage: FirstRunStage,
    field: &'static str,
    path: &Path,
) -> Result<(), FirstRunFailure> {
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(FirstRunFailure::new(
            stage,
            "path_traversal",
            format!("{} contains parent traversal", field),
        ));
    }
    Ok(())
}

fn reject_foreign_path(field: &'static str, path: &Path) -> Result<(), FirstRunFailure> {
    reject_foreign_string(field, &path.to_string_lossy())
}

fn reject_foreign_string(field: &'static str, value: &str) -> Result<(), FirstRunFailure> {
    let normalized = canonicalize_path_string(value).to_ascii_lowercase();
    if normalized == "c:\\xampp" || normalized.starts_with("c:\\xampp\\") {
        return Err(FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "xampp_path_rejected",
            format!("{} references XAMPP", field),
        ));
    }
    if normalized.contains("\\r11\\")
        || normalized.contains("\\r8\\")
        || normalized.contains("\\r11-isolated\\")
        || normalized.contains("\\r8-isolated\\")
        || normalized.contains("applymate.runtimemanager.r11")
        || normalized.contains("applymate.runtimemanager.r8")
    {
        return Err(FirstRunFailure::new(
            FirstRunStage::InstallIdentity,
            "foreign_installation_path",
            format!("{} references an R11/R8 installation", field),
        ));
    }
    Ok(())
}

fn reject_reparse_chain(field: &'static str, path: &Path) -> Result<(), FirstRunFailure> {
    let mut current = Some(path);
    while let Some(candidate) = current {
        if candidate.as_os_str().is_empty() {
            break;
        }
        if candidate.exists()
            && win::is_reparse_point(candidate).map_err(|_| {
                FirstRunFailure::new(
                    FirstRunStage::InstallIdentity,
                    "reparse_point_rejected",
                    format!("{} contains a reparse point", field),
                )
            })?
        {
            return Err(FirstRunFailure::new(
                FirstRunStage::InstallIdentity,
                "reparse_point_rejected",
                format!("{} contains a reparse point", field),
            ));
        }
        current = candidate.parent();
    }
    Ok(())
}

fn init_failure(stage: FirstRunStage, error: InitError) -> FirstRunFailure {
    let mapped = match &error {
        InitError::InvalidLayout { .. }
        | InitError::XamppPath
        | InitError::PathTraversal { .. }
        | InitError::ReparsePoint { .. } => Some(FirstRunStage::InstallIdentity),
        InitError::ConfigUnreadable
        | InitError::ConfigMalformed { .. }
        | InitError::ConfigConflict { .. }
        | InitError::PortRejected { .. }
        | InitError::BindRejected => Some(FirstRunStage::RuntimeConfig),
        InitError::MissingUtility
        | InitError::ArtifactMismatch
        | InitError::WrongVersion { .. }
        | InitError::WrongArchitecture { .. } => Some(FirstRunStage::ArtifactIdentity),
        InitError::DataDirUnavailable if stage == FirstRunStage::PostInitializationVerification => {
            Some(stage)
        }
        InitError::DataDirUnavailable
        | InitError::DataDirPopulated
        | InitError::DataDirAlreadyInitialized => Some(FirstRunStage::DataDirEligibility),
        InitError::SpawnFailed { .. }
        | InitError::ProcessObservationFailed { .. }
        | InitError::ProcessFailed { .. } => None,
    };
    let diagnostic = error.diagnostic().cloned();
    FirstRunFailure::new(mapped.unwrap_or(stage), error.code(), error.to_string())
        .with_diagnostic(diagnostic)
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    canonicalize_path_string(&a.to_string_lossy())
        .eq_ignore_ascii_case(&canonicalize_path_string(&b.to_string_lossy()))
}
