//! Offline, read-only contracts for controlled R34 datadir recovery.
//!
//! This module exists to close the R39 implementation gap without adding a
//! live recovery command. It separates datadir evidence from recovery
//! eligibility, requires an explicitly selected strategy, and validates only
//! typed targets beneath the approved isolated `appdata` root. It performs no
//! writes, launches no process, opens no database, and never reads
//! `control.token` contents.
//!
//! No option is selected here. Both B1 and B2 are represented as explicit
//! caller-supplied strategies; choosing either remains an owner decision.

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::first_run::{self, FirstRunFailure, FirstRunRequest};
use crate::install_layout::is_path_within;
use crate::mariadb_init::{self, DataDirClass, InitError, InitRequest};
use crate::state::{self, RecoveryStateClass, RecoveryStateEvidence};
use crate::win;

const APPDATA_RELATIVE: &str = "appdata";
const RECOVERY_DATADIR_PREFIX: &str = "recovery-";
const MAX_TARGET_NAME_BYTES: usize = 64;

/// Explicit datadir disposition. There is deliberately no `Default` and no
/// CLI parser for these values: a caller must choose a strategy by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryStrategy {
    /// B1: reinitialize the existing partial datadir. Eligibility is only
    /// conditional because the exact disposition of its `my.ini` remains an
    /// owner decision.
    ReinitializeExistingPartial,
    /// B2: initialize a separate, typed recovery target while preserving the
    /// existing partial datadir as evidence.
    SeparateRecoveryDataDir,
}

impl RecoveryStrategy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReinitializeExistingPartial => "existing_partial",
            Self::SeparateRecoveryDataDir => "separate_recovery_datadir",
        }
    }
}

/// Typed, bounded recovery target. The alternative target accepts only a safe
/// name component and is derived beneath `<isolated_root>\appdata`; callers
/// cannot supply an arbitrary datadir path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryTarget {
    pub data_dir: PathBuf,
    pub config_path: PathBuf,
}

impl RecoveryTarget {
    /// B1 target: the approved default `appdata\database` datadir.
    pub fn existing(request: &FirstRunRequest) -> Self {
        Self {
            data_dir: request.data_dir.clone(),
            config_path: request.config_path.clone(),
        }
    }

    /// B2 target: a derived `appdata\recovery-<name>` datadir. Only a single
    /// safe path component is accepted; separators, traversal and reserved
    /// Windows device names are rejected.
    pub fn named(request: &FirstRunRequest, name: &str) -> Result<Self, RecoveryError> {
        validate_target_name(name)?;
        let directory = format!("{}{}", RECOVERY_DATADIR_PREFIX, name.trim());
        Ok(Self {
            data_dir: request.isolated_root.join(APPDATA_RELATIVE).join(directory),
            config_path: request.config_path.clone(),
        })
    }
}

/// Read-only validation result for one explicit recovery target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryValidation {
    pub strategy: RecoveryStrategy,
    pub target: RecoveryTarget,
    pub source_datadir_class: DataDirClass,
    pub target_datadir_class: DataDirClass,
    pub config_binding: &'static str,
}

/// Recovery eligibility is separate from datadir classification. A conditional
/// result still requires explicit owner authorization and is not executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryEligibility {
    Conditional { reason: &'static str },
    NotEligible { reason: &'static str },
}

impl RecoveryEligibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Conditional { .. } => "conditional",
            Self::NotEligible { .. } => "not_eligible",
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            Self::Conditional { reason } | Self::NotEligible { reason } => reason,
        }
    }

    pub fn is_conditional(self) -> bool {
        matches!(self, Self::Conditional { .. })
    }
}

/// Non-secret state-preservation evidence. The token is represented only by
/// presence and byte length; its contents are never opened, hashed or copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservationEvidence {
    pub install_id: String,
    pub token_present: bool,
    pub token_bytes: u64,
    pub runtime_present: bool,
    pub log_present: bool,
}

/// Stable, secret-free recovery errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryError {
    InvalidTargetName,
    RelativePath { field: &'static str },
    PathTraversal { field: &'static str },
    TargetOutsideApprovedRoot { field: &'static str },
    ReparsePoint { field: &'static str },
    ForeignPath { field: &'static str },
    ConfigUnreadable,
    ConfigConflict { field: &'static str },
    DatadirUnavailable,
    StateConflict,
    StateUnsupported,
    StrategyTargetConflict,
    RequestRejected { code: &'static str },
}

impl RecoveryError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidTargetName => "recovery_invalid_target_name",
            Self::RelativePath { .. } => "recovery_relative_path",
            Self::PathTraversal { .. } => "recovery_path_traversal",
            Self::TargetOutsideApprovedRoot { .. } => "recovery_target_outside_approved_root",
            Self::ReparsePoint { .. } => "recovery_reparse_point",
            Self::ForeignPath { .. } => "recovery_foreign_path",
            Self::ConfigUnreadable => "recovery_config_unreadable",
            Self::ConfigConflict { .. } => "recovery_config_conflict",
            Self::DatadirUnavailable => "recovery_datadir_unavailable",
            Self::StateConflict => "recovery_state_conflict",
            Self::StateUnsupported => "recovery_state_unsupported",
            Self::StrategyTargetConflict => "recovery_strategy_target_conflict",
            Self::RequestRejected { .. } => "recovery_request_rejected",
        }
    }
}

impl std::fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.code())
    }
}

impl std::error::Error for RecoveryError {}

/// Read-only seam for checking reparse state. Production uses the Windows
/// metadata check; offline tests can inject a deterministic fixture probe.
pub trait RecoveryPathProbe {
    fn is_reparse_point(&self, path: &Path) -> Result<bool, ()>;
}

/// Production reparse probe.
#[derive(Debug, Clone, Copy, Default)]
pub struct FilesystemRecoveryPathProbe;

impl RecoveryPathProbe for FilesystemRecoveryPathProbe {
    fn is_reparse_point(&self, path: &Path) -> Result<bool, ()> {
        win::is_reparse_point(path).map_err(|_| ())
    }
}

/// Validates the approved request, target containment, reparse safety, config
/// binding and datadir evidence. This function is read-only.
pub fn validate_target(
    request: &FirstRunRequest,
    strategy: RecoveryStrategy,
    target: &RecoveryTarget,
) -> Result<RecoveryValidation, RecoveryError> {
    validate_target_with_probe(request, strategy, target, &FilesystemRecoveryPathProbe)
}

/// Validation variant with an injected reparse probe. It is intended for
/// offline fixtures; it still performs no writes and launches no process.
pub fn validate_target_with_probe<P: RecoveryPathProbe>(
    request: &FirstRunRequest,
    strategy: RecoveryStrategy,
    target: &RecoveryTarget,
    probe: &P,
) -> Result<RecoveryValidation, RecoveryError> {
    first_run::validate_request(request).map_err(map_request_failure)?;

    if !target.data_dir.is_absolute() {
        return Err(RecoveryError::RelativePath {
            field: "recovery data directory",
        });
    }
    reject_traversal("recovery data directory", &target.data_dir)?;
    reject_foreign_path(&target.data_dir)?;

    let approved_appdata = request.isolated_root.join(APPDATA_RELATIVE);
    if !is_path_within(&approved_appdata, &target.data_dir)
        || !is_path_within(&request.isolated_root, &target.data_dir)
    {
        return Err(RecoveryError::TargetOutsideApprovedRoot {
            field: "recovery data directory",
        });
    }
    reject_reparse_chain(&target.data_dir, probe)?;

    if !paths_equal(&target.config_path, &request.config_path) {
        return Err(RecoveryError::ConfigConflict {
            field: "config_path",
        });
    }
    let config_text =
        fs::read_to_string(&target.config_path).map_err(|_| RecoveryError::ConfigUnreadable)?;
    let init_request = InitRequest {
        layout: match request.layout {
            crate::first_run::FirstRunLayout::Isolated => crate::mariadb_init::InitLayout::Isolated,
            crate::first_run::FirstRunLayout::UserData => crate::mariadb_init::InitLayout::UserData,
        },
        isolated_root: request.isolated_root.clone(),
        install_root: request.install_root.clone(),
        config_path: target.config_path.clone(),
        data_dir: target.data_dir.clone(),
    };
    mariadb_init::validate_config(&config_text, &init_request).map_err(map_init_failure)?;

    let source_datadir_class = classify_recovery_datadir(&request.data_dir)?;
    let target_datadir_class = classify_recovery_datadir(&target.data_dir)?;

    match strategy {
        RecoveryStrategy::ReinitializeExistingPartial => {
            if !paths_equal(&target.data_dir, &request.data_dir) {
                return Err(RecoveryError::StrategyTargetConflict);
            }
        }
        RecoveryStrategy::SeparateRecoveryDataDir => {
            if paths_equal(&target.data_dir, &request.data_dir) {
                return Err(RecoveryError::StrategyTargetConflict);
            }
            let is_named_target = target
                .data_dir
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.starts_with(RECOVERY_DATADIR_PREFIX)
                        && name.len() > RECOVERY_DATADIR_PREFIX.len()
                });
            if !is_named_target {
                return Err(RecoveryError::StrategyTargetConflict);
            }
        }
    }

    Ok(RecoveryValidation {
        strategy,
        target: target.clone(),
        source_datadir_class,
        target_datadir_class,
        config_binding: "approved_config_bound_to_target",
    })
}

/// Classifies datadir evidence for recovery without creating a missing target.
/// A missing directory is reported as `Empty` so an explicit B2 target can be
/// preflighted before any authorized creation.
pub fn classify_recovery_datadir(path: &Path) -> Result<DataDirClass, RecoveryError> {
    match mariadb_init::classify_data_dir(path) {
        Ok(class) => Ok(class),
        Err(InitError::DataDirUnavailable) if !path.exists() => Ok(DataDirClass::Empty),
        Err(_) => Err(RecoveryError::DatadirUnavailable),
    }
}

/// Evaluates eligibility from validated target and state evidence.
///
/// Both supported strategies return only `Conditional`: no result here
/// authorizes a file write, initializer execution, or server start.
pub fn evaluate_eligibility(
    request: &FirstRunRequest,
    strategy: RecoveryStrategy,
    target: &RecoveryTarget,
    expected_install_id: &str,
) -> Result<
    (
        RecoveryValidation,
        RecoveryStateEvidence,
        RecoveryEligibility,
    ),
    RecoveryError,
> {
    let state_evidence =
        state::classify_recovery_state_default(&request.state_dir, Some(expected_install_id))
            .map_err(|_| RecoveryError::StateUnsupported)?;
    if state_evidence.class != RecoveryStateClass::PreservableBundle {
        return Ok((
            validate_target(request, strategy, target)?,
            state_evidence,
            RecoveryEligibility::NotEligible {
                reason: "state_not_preservable",
            },
        ));
    }

    let validation = validate_target(request, strategy, target)?;
    let eligibility = match strategy {
        RecoveryStrategy::ReinitializeExistingPartial
            if validation.source_datadir_class == DataDirClass::Partial
                && validation.target_datadir_class == DataDirClass::Partial =>
        {
            RecoveryEligibility::Conditional {
                reason: "existing_partial_requires_owner_disposition",
            }
        }
        RecoveryStrategy::SeparateRecoveryDataDir
            if validation.source_datadir_class == DataDirClass::Partial
                && validation.target_datadir_class == DataDirClass::Empty =>
        {
            RecoveryEligibility::Conditional {
                reason: "separate_target_requires_owner_approval",
            }
        }
        _ => RecoveryEligibility::NotEligible {
            reason: "datadir_class_not_eligible_for_strategy",
        },
    };
    Ok((validation, state_evidence, eligibility))
}

/// Confirms that the four guard files are preservable and that the Install ID
/// matches the approved value. No token content is read or hashed.
pub fn verify_preservation(
    state_dir: &Path,
    expected_install_id: &str,
) -> Result<PreservationEvidence, RecoveryError> {
    let evidence = state::classify_recovery_state_default(state_dir, Some(expected_install_id))
        .map_err(|_| RecoveryError::StateUnsupported)?;
    if evidence.class == RecoveryStateClass::Conflict {
        return Err(RecoveryError::StateConflict);
    }
    if evidence.class != RecoveryStateClass::PreservableBundle {
        return Ok(PreservationEvidence {
            install_id: evidence.install_id.unwrap_or_default(),
            token_present: evidence.token_present,
            token_bytes: evidence.token_bytes.unwrap_or(0),
            runtime_present: evidence.runtime_present,
            log_present: evidence.log_present,
        });
    }
    Ok(PreservationEvidence {
        install_id: evidence.install_id.ok_or(RecoveryError::StateUnsupported)?,
        token_present: evidence.token_present,
        token_bytes: evidence
            .token_bytes
            .ok_or(RecoveryError::StateUnsupported)?,
        runtime_present: evidence.runtime_present,
        log_present: evidence.log_present,
    })
}

fn validate_target_name(name: &str) -> Result<(), RecoveryError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed != name
        || trimmed.len() > MAX_TARGET_NAME_BYTES
        || trimmed.starts_with('.')
        || trimmed.ends_with('.')
        || trimmed.contains("..")
        || trimmed
            .chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
    {
        return Err(RecoveryError::InvalidTargetName);
    }
    let upper = trimmed.to_ascii_uppercase();
    let reserved = upper == "CON"
        || upper == "PRN"
        || upper == "AUX"
        || upper == "NUL"
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit());
    if reserved {
        return Err(RecoveryError::InvalidTargetName);
    }
    Ok(())
}

fn reject_traversal(field: &'static str, path: &Path) -> Result<(), RecoveryError> {
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(RecoveryError::PathTraversal { field });
    }
    Ok(())
}

fn reject_foreign_path(path: &Path) -> Result<(), RecoveryError> {
    let normalized =
        crate::identity::canonicalize_path_string(&path.to_string_lossy()).to_ascii_lowercase();
    if normalized == "c:\\xampp" || normalized.starts_with("c:\\xampp\\") {
        return Err(RecoveryError::ForeignPath { field: "xampp" });
    }
    if normalized.contains("\\r11\\")
        || normalized.contains("\\r8\\")
        || normalized.contains("\\r11-isolated\\")
        || normalized.contains("\\r8-isolated\\")
    {
        return Err(RecoveryError::ForeignPath { field: "r11_or_r8" });
    }
    Ok(())
}

fn reject_reparse_chain<P: RecoveryPathProbe>(path: &Path, probe: &P) -> Result<(), RecoveryError> {
    let mut current = Some(path);
    while let Some(candidate) = current {
        if candidate.as_os_str().is_empty() {
            break;
        }
        if candidate.exists()
            && probe
                .is_reparse_point(candidate)
                .map_err(|_| RecoveryError::ReparsePoint {
                    field: "recovery data directory",
                })?
        {
            return Err(RecoveryError::ReparsePoint {
                field: "recovery data directory",
            });
        }
        current = candidate.parent();
    }
    Ok(())
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    crate::identity::canonicalize_path_string(&a.to_string_lossy()).eq_ignore_ascii_case(
        &crate::identity::canonicalize_path_string(&b.to_string_lossy()),
    )
}

fn map_request_failure(failure: FirstRunFailure) -> RecoveryError {
    match failure.code {
        "path_traversal" => RecoveryError::PathTraversal {
            field: "isolated layout",
        },
        "reparse_point_rejected" | "isolated_root_reparse_point" => RecoveryError::ReparsePoint {
            field: "isolated layout",
        },
        "xampp_path_rejected" | "foreign_installation_path" => RecoveryError::ForeignPath {
            field: "isolated layout",
        },
        code => RecoveryError::RequestRejected { code },
    }
}

fn map_init_failure(error: InitError) -> RecoveryError {
    match error {
        InitError::ConfigUnreadable => RecoveryError::ConfigUnreadable,
        InitError::ConfigMalformed { field } | InitError::ConfigConflict { field } => {
            RecoveryError::ConfigConflict { field }
        }
        InitError::PathTraversal { field } => RecoveryError::PathTraversal { field },
        InitError::ReparsePoint { field } => RecoveryError::ReparsePoint { field },
        InitError::XamppPath => RecoveryError::ForeignPath { field: "xampp" },
        _ => RecoveryError::ConfigConflict {
            field: "directives",
        },
    }
}
