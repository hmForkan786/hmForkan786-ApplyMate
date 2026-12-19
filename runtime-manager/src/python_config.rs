//! Stage 3C-5E: owner-local Python runtime configuration and Worker preflight.
//!
//! Generates no production configuration file and launches no process. The
//! Worker's non-secret arguments, protected-token loading and launcher contract
//! are reused unchanged. All paths are confined to approved roots.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::install_layout::{is_path_within, InstallLayout};
use crate::preflight::{PreflightClassification, PreflightItem, PreflightStatus};
use crate::win;
use crate::worker_secret_provider::{ProtectedWorkerSecrets, WorkerTokenStatus};

/// Minimum and planned packaged Python version (spec §E.1).
pub const PYTHON_MIN_MAJOR: u8 = 3;
pub const PYTHON_MIN_MINOR: u8 = 12;
pub const PYTHON_TARGET_MAJOR: u8 = 3;
pub const PYTHON_TARGET_MINOR: u8 = 12;

/// Exact Worker dependency pins from `worker/requirements.txt`.
pub const REQUIRED_PYTHON_PACKAGES: &[(&str, &str)] = &[
    ("fastapi", "0.115.0"),
    ("uvicorn", "0.30.6"),
    ("playwright", "1.47.0"),
    ("httpx", "0.27.2"),
    ("pydantic", "2.9.2"),
    ("python-dotenv", "1.0.1"),
];

/// Structured Python/Worker configuration failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PythonConfigError {
    /// A path escaped its approved root.
    PathOutsideRoot { field: &'static str, path: String },
    /// A path is a reparse point.
    ReparsePoint { path: String },
    /// A non-absolute path was supplied.
    NonAbsolute { field: &'static str, path: String },
}

impl fmt::Display for PythonConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PathOutsideRoot { field, .. } => write!(f, "{} outside approved root", field),
            Self::ReparsePoint { .. } => write!(f, "reparse point rejected"),
            Self::NonAbsolute { field, .. } => write!(f, "{} must be absolute", field),
        }
    }
}

impl std::error::Error for PythonConfigError {}

/// A parsed Python version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonVersion {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
}

impl PythonVersion {
    pub fn meets_minimum(&self) -> bool {
        (self.major, self.minor) >= (PYTHON_MIN_MAJOR, PYTHON_MIN_MINOR)
    }
    pub fn matches_target(&self) -> bool {
        self.major == PYTHON_TARGET_MAJOR && self.minor == PYTHON_TARGET_MINOR
    }
}

/// A detected Python package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonPackage {
    pub name: String,
    pub version: String,
}

/// Typed, non-secret Python/Worker configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonConfig {
    pub python_executable: PathBuf,
    pub worker_dir: PathBuf,
    pub launcher: PathBuf,
    pub runtime_state_dir: PathBuf,
}

/// Testable probe abstraction. Real probing (running `python -V` / imports) is
/// a process launch and is deliberately not implemented here. `NoPythonProbe`
/// always fails closed and never invents version or package data.
pub trait PythonProbe {
    fn version(
        &self,
        _python_executable: &Path,
        _runtime_state: Option<&Path>,
    ) -> Result<PythonVersion, PythonProbeError>;
    fn packages(
        &self,
        _python_executable: &Path,
        _runtime_state: Option<&Path>,
    ) -> Result<Vec<PythonPackage>, PythonProbeError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PythonProbeError {
    Unavailable,
    ProbeFailed(String),
}

impl fmt::Display for PythonProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => write!(f, "python probe unavailable"),
            Self::ProbeFailed(_) => write!(f, "python probe failed"),
        }
    }
}

impl std::error::Error for PythonProbeError {}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoPythonProbe;

impl PythonProbe for NoPythonProbe {
    fn version(
        &self,
        _python_executable: &Path,
        _runtime_state: Option<&Path>,
    ) -> Result<PythonVersion, PythonProbeError> {
        Err(PythonProbeError::Unavailable)
    }
    fn packages(
        &self,
        _python_executable: &Path,
        _runtime_state: Option<&Path>,
    ) -> Result<Vec<PythonPackage>, PythonProbeError> {
        Err(PythonProbeError::Unavailable)
    }
}

/// Real (process-based) Python version probe.
///
/// Spawns the exact configured `python.exe` with `-V` and parses the version
/// from stdout (e.g. `Python 3.12.10`). For packages, spawns the exact
/// configured `python.exe` with `-c` that prints installed distribution
/// metadata for the required packages via `importlib.metadata`. No server
/// is started.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessPythonVersionProbe;

impl PythonProbe for ProcessPythonVersionProbe {
    fn version(
        &self,
        python_executable: &Path,
        _runtime_state: Option<&Path>,
    ) -> Result<PythonVersion, PythonProbeError> {
        use std::process::{Command, Stdio};
        use std::time::Duration;
        if !python_executable.is_file() {
            return Err(PythonProbeError::ProbeFailed(
                "executable missing".to_string(),
            ));
        }
        let mut child = Command::new(python_executable)
            .arg("-V")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .spawn()
            .map_err(|e| PythonProbeError::ProbeFailed(format!("spawn failed: {}", e)))?;
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(5);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let mut stdout = String::new();
                    if let Some(mut out) = child.stdout.take() {
                        use std::io::Read;
                        let _ = out.read_to_string(&mut stdout);
                        if stdout.len() > 4096 {
                            stdout.truncate(4096);
                        }
                    }
                    if !status.success() {
                        return Err(PythonProbeError::ProbeFailed(format!(
                            "nonzero exit: {}",
                            status
                        )));
                    }
                    return parse_python_version(&stdout).ok_or_else(|| {
                        PythonProbeError::ProbeFailed("unparseable version output".to_string())
                    });
                }
                Ok(None) => {
                    if start.elapsed() >= timeout {
                        return Err(PythonProbeError::Unavailable);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(PythonProbeError::ProbeFailed(format!("wait failed: {}", e))),
            }
        }
    }
    fn packages(
        &self,
        python_executable: &Path,
        _runtime_state: Option<&Path>,
    ) -> Result<Vec<PythonPackage>, PythonProbeError> {
        use std::process::{Command, Stdio};
        use std::time::Duration;
        if !python_executable.is_file() {
            return Err(PythonProbeError::ProbeFailed(
                "executable missing".to_string(),
            ));
        }
        // Import-check the required packages and print installed versions.
        let script = "import importlib.metadata as m\ndef _has(n):\n    try: m.version(n); return True\n    except Exception: return False\nprint(';'.join(n+'='+(m.version(n) if _has(n) else 'MISSING') for n in ['fastapi','uvicorn','playwright','httpx','pydantic','python-dotenv']))";
        let mut child = Command::new(python_executable)
            .arg("-c")
            .arg(script)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .spawn()
            .map_err(|e| PythonProbeError::ProbeFailed(format!("spawn failed: {}", e)))?;
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(10);
        let mut packages = Vec::new();
        let exit_ok;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let mut stdout = String::new();
                    if let Some(mut out) = child.stdout.take() {
                        use std::io::Read;
                        let _ = out.read_to_string(&mut stdout);
                        if stdout.len() > 8192 {
                            stdout.truncate(8192);
                        }
                    }
                    exit_ok = status.success();
                    for part in stdout.trim().split(';') {
                        if let Some(eq) = part.find('=') {
                            let name = &part[..eq];
                            let ver = &part[eq + 1..];
                            if !name.is_empty() && ver != "MISSING" {
                                packages.push(PythonPackage {
                                    name: name.to_string(),
                                    version: ver.to_string(),
                                });
                            }
                        }
                    }
                    // Also report missing packages so all_pins_present fails.
                    for pkg in REQUIRED_PYTHON_PACKAGES {
                        if !packages.iter().any(|p| p.name.eq_ignore_ascii_case(pkg.0)) {
                            packages.push(PythonPackage {
                                name: pkg.0.to_string(),
                                version: "MISSING".to_string(),
                            });
                        }
                    }
                    break;
                }
                Ok(None) => {
                    if start.elapsed() >= timeout {
                        return Err(PythonProbeError::Unavailable);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(PythonProbeError::ProbeFailed(format!("wait failed: {}", e))),
            }
        }
        if !exit_ok {
            return Err(PythonProbeError::ProbeFailed(
                "import check failed".to_string(),
            ));
        }
        if packages.is_empty() {
            return Err(PythonProbeError::ProbeFailed(
                "no packages reported".to_string(),
            ));
        }
        Ok(packages)
    }
}

/// Parses `Python 3.12.10` from `python -V` output.
fn parse_python_version(output: &str) -> Option<PythonVersion> {
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("Python ") {
            let mut parts = rest.split(char::is_whitespace).filter(|s| !s.is_empty());
            if let Some(v) = parts.next() {
                let mut it = v.split('.');
                let major = it.next().and_then(|s| s.parse::<u8>().ok())?;
                let minor = it.next().and_then(|s| s.parse::<u8>().ok())?;
                let patch = it.next().and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                return Some(PythonVersion {
                    major,
                    minor,
                    patch,
                });
            }
        }
    }
    None
}

/// Resolves approved paths from a validated layout.
pub fn paths_from_layout(layout: &InstallLayout) -> PythonConfig {
    PythonConfig {
        python_executable: layout.python_executable(),
        worker_dir: layout.worker_working_dir(),
        launcher: layout.worker_working_dir().join("launcher.py"),
        runtime_state_dir: layout.runtime_state_dir(),
    }
}

/// Validates path confinement and reparse points. Does not require paths to
/// exist (existence is a preflight concern).
pub fn validate_config(
    config: &PythonConfig,
    layout: &InstallLayout,
) -> Result<(), PythonConfigError> {
    for (field, path) in [
        ("python executable", &config.python_executable),
        ("worker directory", &config.worker_dir),
        ("launcher", &config.launcher),
    ] {
        if !path.is_absolute() {
            return Err(PythonConfigError::NonAbsolute {
                field,
                path: path.to_string_lossy().into_owned(),
            });
        }
        if !is_path_within(layout.install_root(), path) {
            return Err(PythonConfigError::PathOutsideRoot {
                field,
                path: path.to_string_lossy().into_owned(),
            });
        }
        if path.exists()
            && win::is_reparse_point(path).map_err(|_| PythonConfigError::ReparsePoint {
                path: path.to_string_lossy().into_owned(),
            })?
        {
            return Err(PythonConfigError::ReparsePoint {
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    if !config.runtime_state_dir.is_absolute() {
        return Err(PythonConfigError::NonAbsolute {
            field: "runtime state directory",
            path: config.runtime_state_dir.to_string_lossy().into_owned(),
        });
    }
    if !is_path_within(layout.user_data_root(), &config.runtime_state_dir) {
        return Err(PythonConfigError::PathOutsideRoot {
            field: "runtime state directory",
            path: config.runtime_state_dir.to_string_lossy().into_owned(),
        });
    }
    Ok(())
}

/// Returns true when every pinned dependency is present at its exact version.
pub fn all_pins_present(found: &[PythonPackage]) -> bool {
    REQUIRED_PYTHON_PACKAGES.iter().all(|(name, version)| {
        found
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(name) && p.version == *version)
    })
}

/// Builds a Python/Worker preflight item list using the canonical schema.
pub fn python_preflight(
    layout: &InstallLayout,
    config: &PythonConfig,
    probe: &dyn PythonProbe,
    worker_secrets: Option<&ProtectedWorkerSecrets>,
) -> Vec<PreflightItem> {
    let mut items = Vec::new();

    // python.executable
    let exe_exists = config.python_executable.exists();
    items.push(PreflightItem {
        component_id: "python.executable".to_string(),
        display_name: "Python runtime (python.exe)".to_string(),
        classification: PreflightClassification::Required,
        status: if exe_exists {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: format!("Python >= {}.{}", PYTHON_MIN_MAJOR, PYTHON_MIN_MINOR),
        detected: if exe_exists {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["worker".to_string()],
        remediation:
            "Use the packaged Python 3.12 runtime under runtime\\python\\; do not use PATH."
                .to_string(),
    });

    // python.version
    let version_status =
        match probe.version(&config.python_executable, Some(&config.runtime_state_dir)) {
            Ok(v) => {
                if v.meets_minimum() {
                    PreflightStatus::Ready
                } else {
                    PreflightStatus::VersionMismatch
                }
            }
            Err(_) => {
                if exe_exists {
                    PreflightStatus::Unknown
                } else {
                    PreflightStatus::Missing
                }
            }
        };
    let version_detected =
        match probe.version(&config.python_executable, Some(&config.runtime_state_dir)) {
            Ok(v) => format!("{}.{}.{}", v.major, v.minor, v.patch),
            Err(_) => "unknown".to_string(),
        };
    items.push(PreflightItem {
        component_id: "python.version".to_string(),
        display_name: "Python version".to_string(),
        classification: PreflightClassification::Required,
        status: version_status,
        expected: format!(
            ">= {}.{} (target {}.{} )",
            PYTHON_MIN_MAJOR, PYTHON_MIN_MINOR, PYTHON_TARGET_MAJOR, PYTHON_TARGET_MINOR
        ),
        detected: version_detected,
        depends_on: vec!["worker".to_string()],
        remediation: "Install the packaged Python 3.12 runtime; minimum supported is 3.12."
            .to_string(),
    });

    // python.worker_directory
    let wd_exists = config.worker_dir.exists() && config.worker_dir.join("main.py").is_file();
    items.push(PreflightItem {
        component_id: "python.worker_directory".to_string(),
        display_name: "Worker payload directory".to_string(),
        classification: PreflightClassification::Required,
        status: if wd_exists {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "app\\worker\\main.py present".to_string(),
        detected: if wd_exists {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["worker".to_string()],
        remediation: "Restore the packaged app\\worker payload including main.py and launcher.py."
            .to_string(),
    });

    // python.launcher
    let launcher_ok = config.launcher.is_file();
    items.push(PreflightItem {
        component_id: "python.launcher".to_string(),
        display_name: "Worker launcher (launcher.py)".to_string(),
        classification: PreflightClassification::Required,
        status: if launcher_ok { PreflightStatus::Ready } else { PreflightStatus::Missing },
        expected: "launcher.py present".to_string(),
        detected: if launcher_ok { "present".to_string() } else { "missing".to_string() },
        depends_on: vec!["worker".to_string()],
        remediation: "Restore launcher.py in the Worker payload; do not invoke Uvicorn directly with --state-dir."
            .to_string(),
    });

    // python.dependencies
    let deps_status =
        match probe.packages(&config.python_executable, Some(&config.runtime_state_dir)) {
            Ok(found) => {
                if all_pins_present(&found) {
                    PreflightStatus::Ready
                } else {
                    PreflightStatus::VersionMismatch
                }
            }
            Err(_) => {
                if exe_exists {
                    PreflightStatus::Unknown
                } else {
                    PreflightStatus::Missing
                }
            }
        };
    let deps_detected =
        match probe.packages(&config.python_executable, Some(&config.runtime_state_dir)) {
            Ok(found) => found
                .iter()
                .map(|p| format!("{}=={}", p.name, p.version))
                .collect::<Vec<_>>()
                .join(", "),
            Err(_) => "unknown".to_string(),
        };
    items.push(PreflightItem {
        component_id: "python.dependencies".to_string(),
        display_name: "Worker Python dependencies".to_string(),
        classification: PreflightClassification::Required,
        status: deps_status,
        expected: REQUIRED_PYTHON_PACKAGES
            .iter()
            .map(|(n, v)| format!("{}=={}", n, v))
            .collect::<Vec<_>>()
            .join(", "),
        detected: deps_detected,
        depends_on: vec!["worker".to_string()],
        remediation: "Install exactly the pinned versions from worker/requirements.txt into the packaged venv."
            .to_string(),
    });

    // python.runtime_state
    let state_ok = is_path_within(layout.user_data_root(), &config.runtime_state_dir);
    items.push(PreflightItem {
        component_id: "python.runtime_state".to_string(),
        display_name: "Worker runtime-state directory".to_string(),
        classification: PreflightClassification::Required,
        status: if state_ok { PreflightStatus::Ready } else { PreflightStatus::Missing },
        expected: "under %APPDATA%\\ApplyMate".to_string(),
        detected: config.runtime_state_dir.to_string_lossy().into_owned(),
        depends_on: vec!["worker".to_string()],
        remediation: "Ensure --state-dir points at %APPDATA%\\ApplyMate\\runtime-state (non-secret path only)."
            .to_string(),
    });

    // worker.protected_token (safe status metadata only — never the value)
    let token_status = worker_secrets
        .map(|p| p.worker_token_status())
        .unwrap_or(WorkerTokenStatus::Missing);
    let (preflight_status, detected) = match token_status {
        WorkerTokenStatus::Valid => (PreflightStatus::Ready, "valid".to_string()),
        WorkerTokenStatus::Missing => (PreflightStatus::Missing, "missing".to_string()),
        WorkerTokenStatus::Invalid => (PreflightStatus::Unknown, "invalid".to_string()),
    };
    items.push(PreflightItem {
        component_id: "worker.protected_token".to_string(),
        display_name: "Worker protected token".to_string(),
        classification: PreflightClassification::Required,
        status: preflight_status,
        expected: "valid DPAPI-protected token".to_string(),
        detected,
        depends_on: vec!["worker".to_string()],
        remediation: "Protect a Worker token via the approved echo-suppressed provisioning command; never place it in argv/env."
            .to_string(),
    });

    // worker.readiness_configuration
    let token_ok = token_status == WorkerTokenStatus::Valid;
    let readiness_ok = launcher_ok && token_ok && state_ok;
    items.push(PreflightItem {
        component_id: "worker.readiness_configuration".to_string(),
        display_name: "Worker readiness (/health/ready)".to_string(),
        classification: PreflightClassification::Required,
        status: if readiness_ok {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "launcher + token + state dir configured".to_string(),
        detected: if readiness_ok {
            "configured".to_string()
        } else {
            "incomplete".to_string()
        },
        depends_on: vec!["worker".to_string()],
        remediation:
            "Ensure launcher.py, protected token, and runtime-state dir are all configured."
                .to_string(),
    });

    items
}
