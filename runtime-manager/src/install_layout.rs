//! Stage 3C-5B: validated owner-local install layout.
//!
//! This module resolves the immutable application root from the Helper
//! executable (or an explicit, non-secret `--install-root` override), validates
//! that the expected runtime payload exists, and computes the separate
//! user-data root. It performs **no** process operations: it never launches,
//! stops, adopts or terminates anything, and it never creates directories or
//! installs runtime binaries.
//!
//! The immutable install root and the mutable user-data root are deliberately
//! distinct. `%APPDATA%\ApplyMate\` is user data and is never treated as part
//! of the installation payload.

use std::ffi::OsString;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use crate::identity::canonicalize_path_string;
use crate::win;

/// Default approved install location (a policy value, not a discovered path).
pub const DEFAULT_INSTALL_ROOT: &str = r"C:\Program Files\ApplyMate";
/// Name of the per-user data directory beneath `%APPDATA%`.
pub const USER_DATA_DIR_NAME: &str = "ApplyMate";
/// Non-secret CLI override for the install root.
pub const INSTALL_ROOT_ARG: &str = "--install-root";
/// Non-secret CLI override for the user-data root.
pub const USER_DATA_ROOT_ARG: &str = "--user-data-root";
/// Non-secret CLI override for the runtime state directory.
pub const STATE_DIR_ARG: &str = "--state-dir";
/// Non-secret CLI override for the MariaDB runtime root (basedir).
pub const MARIADB_RUNTIME_ARG: &str = "--mariadb-runtime";
/// Non-secret CLI override for the MariaDB config file path.
pub const MARIADB_CONFIG_ARG: &str = "--mariadb-config";
/// Non-secret CLI override for the MariaDB data directory.
pub const MARIADB_DATA_ARG: &str = "--mariadb-data";

/// MariaDB server executable, relative to the install root.
pub const MARIADB_EXECUTABLE_REL: &str = r"runtime\mariadb\bin\mysqld.exe";
/// MariaDB working directory, relative to the install root.
pub const MARIADB_WORKDIR_REL: &str = r"runtime\mariadb";
/// Packaged PHP executable, relative to the install root.
pub const PHP_EXECUTABLE_REL: &str = r"runtime\php\php.exe";
/// Laravel backend working directory, relative to the install root.
pub const LARAVEL_WORKDIR_REL: &str = r"app\backend";
/// Packaged Python executable, relative to the install root.
pub const PYTHON_EXECUTABLE_REL: &str = r"runtime\python\python.exe";
/// Worker working directory, relative to the install root.
pub const WORKER_WORKDIR_REL: &str = r"app\worker";

/// Runtime-state directory name beneath the user-data root.
pub const RUNTIME_STATE_DIR_NAME: &str = "runtime-state";
/// Non-secret MariaDB defaults file, relative to the user-data root.
pub const MARIADB_DEFAULTS_REL: &str = r"mariadb\my.ini";
/// MariaDB datadir name beneath the user-data root.
pub const MARIADB_DATA_DIR_NAME: &str = "database";

const REQUIRED_DIRECTORIES: [&str; 8] = [
    "runtime",
    r"runtime\mariadb",
    r"runtime\mariadb\bin",
    r"runtime\php",
    r"runtime\python",
    "app",
    r"app\backend",
    r"app\worker",
];
const REQUIRED_EXECUTABLES: [&str; 3] = [
    MARIADB_EXECUTABLE_REL,
    PHP_EXECUTABLE_REL,
    PYTHON_EXECUTABLE_REL,
];

/// Structured install-layout validation failure. Messages never contain
/// secret material: this module only handles paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallLayoutError {
    /// The Helper executable path or its parent could not be determined.
    InstallRootUnavailable,
    /// A relative install/user-data root was supplied.
    RelativeInstallRoot { value: String },
    /// A UNC or otherwise unsupported root was supplied.
    UnsupportedInstallRoot { value: String },
    /// A `..` component was supplied (path traversal is never resolved).
    PathTraversal { value: String },
    /// The `--install-root` override was malformed.
    InvalidOverride { reason: String },
    /// The immutable root overlaps the mutable user-data root.
    UserDataOverlap {
        install_root: String,
        user_data_root: String,
    },
    /// A path is a reparse point (junction/symlink).
    ReparsePoint { path: String },
    /// The install root is not a usable directory.
    InvalidInstallRoot { path: String },
    /// Neither APPDATA nor USERPROFILE is available to resolve user data.
    UserDataRootUnavailable,
    /// A required payload directory is absent.
    MissingPayloadDirectory { path: String },
    /// A required executable file is absent.
    MissingExecutable { path: String },
    /// A generated payload path escaped its approved root.
    PayloadPathEscape { path: String },
}

impl fmt::Display for InstallLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InstallRootUnavailable => write!(f, "helper executable location unavailable"),
            Self::RelativeInstallRoot { value } => {
                write!(f, "install root must be absolute: {}", value)
            }
            Self::UnsupportedInstallRoot { value } => {
                write!(f, "unsupported (UNC or prefixed) root: {}", value)
            }
            Self::PathTraversal { value } => write!(f, "path traversal rejected: {}", value),
            Self::InvalidOverride { reason } => {
                write!(f, "invalid install-root override: {}", reason)
            }
            Self::UserDataOverlap { .. } => write!(f, "install root and user-data root overlap"),
            Self::ReparsePoint { path } => write!(f, "reparse point rejected: {}", path),
            Self::InvalidInstallRoot { path } => write!(f, "invalid install root: {}", path),
            Self::UserDataRootUnavailable => {
                write!(f, "APPDATA or USERPROFILE is required to resolve user data")
            }
            Self::MissingPayloadDirectory { path } => {
                write!(f, "missing runtime payload directory: {}", path)
            }
            Self::MissingExecutable { path } => write!(f, "missing runtime executable: {}", path),
            Self::PayloadPathEscape { path } => write!(f, "payload path escapes root: {}", path),
        }
    }
}

impl std::error::Error for InstallLayoutError {}

/// Deterministically derives the install root from a Helper executable path.
///
/// Approved D-01 placement: the Helper executable sits directly in the install
/// root (`C:\Program Files\ApplyMate\`), so the root is exactly its parent.
/// A nested Helper does **not** trigger an upward search: the derived directory
/// is the nested parent and payload validation then fails closed. No PATH
/// lookup or current-working-directory resolution is performed.
pub fn install_root_from_executable(executable: &Path) -> Result<PathBuf, InstallLayoutError> {
    let parent = executable
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or(InstallLayoutError::InstallRootUnavailable)?;
    Ok(parent.to_path_buf())
}

/// Resolves the default install root from the running Helper executable.
///
/// The Helper is a separate dedicated process installed at the application
/// root, so its parent is the install root. The current working directory is
/// deliberately never consulted.
pub fn default_install_root() -> Result<PathBuf, InstallLayoutError> {
    let executable =
        std::env::current_exe().map_err(|_| InstallLayoutError::InstallRootUnavailable)?;
    install_root_from_executable(&executable)
}

/// Computes the per-user data root (`%APPDATA%\ApplyMate\`).
///
/// APPDATA is authoritative. USERPROFILE is accepted only as a portable
/// fallback for environments that expose it but not APPDATA. There is no
/// hard-coded user profile path and no current-working-directory lookup.
pub fn user_data_root_from_env() -> Result<PathBuf, InstallLayoutError> {
    user_data_root_from_values(std::env::var_os("APPDATA"), std::env::var_os("USERPROFILE"))
}

/// Pure resolution seam used by tests and by [`user_data_root_from_env`].
pub fn user_data_root_from_values(
    appdata: Option<OsString>,
    user_profile: Option<OsString>,
) -> Result<PathBuf, InstallLayoutError> {
    let base = appdata
        .map(PathBuf::from)
        .or_else(|| {
            user_profile.map(|profile| PathBuf::from(profile).join("AppData").join("Roaming"))
        })
        .ok_or(InstallLayoutError::UserDataRootUnavailable)?;
    Ok(base.join(USER_DATA_DIR_NAME))
}

/// Parses the non-secret `--install-root` override using the same convention
/// as the existing CLI options (`--install-root=<path>` or `--install-root <path>`).
pub fn install_root_from_args(args: &[String]) -> Result<Option<PathBuf>, InstallLayoutError> {
    let attached = format!("{}=", INSTALL_ROOT_ARG);
    let mut index = 0;
    while index < args.len() {
        if let Some(value) = args[index].strip_prefix(&attached) {
            if value.is_empty() {
                return Err(InstallLayoutError::InvalidOverride {
                    reason: "empty value".to_string(),
                });
            }
            return Ok(Some(PathBuf::from(value)));
        }
        if args[index] == INSTALL_ROOT_ARG {
            let value = args
                .get(index + 1)
                .ok_or_else(|| InstallLayoutError::InvalidOverride {
                    reason: "missing value".to_string(),
                })?;
            if value.is_empty() || value.starts_with("--") {
                return Err(InstallLayoutError::InvalidOverride {
                    reason: "missing value".to_string(),
                });
            }
            return Ok(Some(PathBuf::from(value)));
        }
        index += 1;
    }
    Ok(None)
}

/// Parses the non-secret `--user-data-root` override.
pub fn user_data_root_from_args(args: &[String]) -> Result<Option<PathBuf>, InstallLayoutError> {
    parse_path_arg(args, USER_DATA_ROOT_ARG)
}

/// Parses the non-secret `--state-dir` override.
pub fn state_dir_from_args(args: &[String]) -> Result<Option<PathBuf>, InstallLayoutError> {
    parse_path_arg(args, STATE_DIR_ARG)
}

/// Parses the non-secret `--mariadb-runtime` override.
pub fn mariadb_runtime_from_args(args: &[String]) -> Result<Option<PathBuf>, InstallLayoutError> {
    parse_path_arg(args, MARIADB_RUNTIME_ARG)
}

/// Parses the non-secret `--mariadb-config` override.
pub fn mariadb_config_from_args(args: &[String]) -> Result<Option<PathBuf>, InstallLayoutError> {
    parse_path_arg(args, MARIADB_CONFIG_ARG)
}

/// Parses the non-secret `--mariadb-data` override.
pub fn mariadb_data_from_args(args: &[String]) -> Result<Option<PathBuf>, InstallLayoutError> {
    parse_path_arg(args, MARIADB_DATA_ARG)
}

/// Shared parser for a single path-valued CLI option.
fn parse_path_arg(args: &[String], key: &str) -> Result<Option<PathBuf>, InstallLayoutError> {
    let attached = format!("{}=", key);
    let mut index = 0;
    while index < args.len() {
        if let Some(value) = args[index].strip_prefix(&attached) {
            if value.is_empty() {
                return Err(InstallLayoutError::InvalidOverride {
                    reason: format!("empty value for {}", key),
                });
            }
            return Ok(Some(PathBuf::from(value)));
        }
        if args[index] == key {
            let value = args
                .get(index + 1)
                .ok_or_else(|| InstallLayoutError::InvalidOverride {
                    reason: format!("missing value for {}", key),
                })?;
            if value.is_empty() || value.starts_with("--") {
                return Err(InstallLayoutError::InvalidOverride {
                    reason: format!("missing value for {}", key),
                });
            }
            return Ok(Some(PathBuf::from(value)));
        }
        index += 1;
    }
    Ok(None)
}

/// A validated, immutable install root paired with the separate user-data root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallLayout {
    install_root: PathBuf,
    user_data_root: PathBuf,
    /// Optional override for the runtime state directory.
    state_dir_override: Option<PathBuf>,
    /// Optional override for the MariaDB runtime (basedir) root. When set,
    /// MariaDB executable/working-dir resolve beneath this path instead of
    /// `<install_root>\runtime\mariadb`.
    mariadb_runtime_override: Option<PathBuf>,
    /// Optional override for the MariaDB config file path.
    mariadb_config_override: Option<PathBuf>,
    /// Optional override for the MariaDB data directory.
    mariadb_data_override: Option<PathBuf>,
}

impl InstallLayout {
    /// Resolves and validates the layout from CLI arguments. With no override,
    /// the install root comes from the Helper executable's parent and the
    /// user-data root comes from the environment.
    pub fn from_args(args: &[String]) -> Result<Self, InstallLayoutError> {
        let install_root = match install_root_from_args(args)? {
            Some(root) => root,
            None => default_install_root()?,
        };
        let user_data_root = match user_data_root_from_args(args)? {
            Some(root) => root,
            None => user_data_root_from_env()?,
        };
        let state_dir = state_dir_from_args(args)?;
        let mariadb_runtime = mariadb_runtime_from_args(args)?;
        let mariadb_config = mariadb_config_from_args(args)?;
        let mariadb_data = mariadb_data_from_args(args)?;
        Self::from_roots_with_all_overrides(
            install_root,
            user_data_root,
            state_dir,
            mariadb_runtime,
            mariadb_config,
            mariadb_data,
        )
    }

    /// Validates an explicit pair of roots. This is the deterministic seam used
    /// by tests and by callers that already resolved the install location.
    pub fn from_roots(
        install_root: PathBuf,
        user_data_root: PathBuf,
    ) -> Result<Self, InstallLayoutError> {
        Self::from_roots_with_overrides(install_root, user_data_root, None, None, None)
    }

    /// Validates roots with optional MariaDB path overrides. When an override
    /// is `None`, the corresponding path falls back to the production default
    /// relative to the install/user-data root.
    pub fn from_roots_with_overrides(
        install_root: PathBuf,
        user_data_root: PathBuf,
        mariadb_runtime: Option<PathBuf>,
        mariadb_config: Option<PathBuf>,
        mariadb_data: Option<PathBuf>,
    ) -> Result<Self, InstallLayoutError> {
        Self::from_roots_with_all_overrides(
            install_root,
            user_data_root,
            None,
            mariadb_runtime,
            mariadb_config,
            mariadb_data,
        )
    }

    /// Validates roots with all supported non-secret path overrides.
    pub fn from_roots_with_all_overrides(
        install_root: PathBuf,
        user_data_root: PathBuf,
        state_dir: Option<PathBuf>,
        mariadb_runtime: Option<PathBuf>,
        mariadb_config: Option<PathBuf>,
        mariadb_data: Option<PathBuf>,
    ) -> Result<Self, InstallLayoutError> {
        let normalized_install = normalize_absolute(&install_root)?;
        let normalized_user_data = normalize_absolute(&user_data_root)?;
        reject_overlap(&normalized_install, &normalized_user_data)?;

        let canonical_install = canonicalize_install_root(&normalized_install)?;
        validate_payload(&canonical_install, mariadb_runtime.is_some())?;
        reject_overlap(&canonical_install, &normalized_user_data)?;

        if normalized_user_data.exists()
            && win::is_reparse_point(&normalized_user_data).map_err(|_| {
                InstallLayoutError::ReparsePoint {
                    path: normalized_user_data.to_string_lossy().into_owned(),
                }
            })?
        {
            return Err(InstallLayoutError::ReparsePoint {
                path: normalized_user_data.to_string_lossy().into_owned(),
            });
        }

        // Overrides are accepted beneath either the install payload's parent
        // (legacy staged/v2 layouts) or the mutable user-data root (generic
        // production layout). Foreign paths are never normalized into scope.
        let approved_root = canonical_install
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| canonical_install.clone());
        let override_allowed = |path: &Path| {
            is_path_within(&approved_root, path) || is_path_within(&normalized_user_data, path)
        };
        let validate_override = |path: PathBuf| -> Result<PathBuf, InstallLayoutError> {
            let normalized = normalize_absolute(&path)?;
            if !override_allowed(&normalized) {
                return Err(InstallLayoutError::PayloadPathEscape {
                    path: normalized.to_string_lossy().into_owned(),
                });
            }
            if normalized.exists()
                && win::is_reparse_point(&normalized).map_err(|_| {
                    InstallLayoutError::ReparsePoint {
                        path: normalized.to_string_lossy().into_owned(),
                    }
                })?
            {
                return Err(InstallLayoutError::ReparsePoint {
                    path: normalized.to_string_lossy().into_owned(),
                });
            }
            Ok(normalized)
        };

        let state_dir = state_dir.map(|path| validate_override(path)).transpose()?;

        let mariadb_runtime = match mariadb_runtime {
            Some(path) => {
                let normalized = validate_override(path)?;
                // Verify executable exists beneath the runtime root.
                let exe = normalized.join("bin").join("mysqld.exe");
                if !exe.is_file() {
                    return Err(InstallLayoutError::MissingExecutable {
                        path: exe.to_string_lossy().into_owned(),
                    });
                }
                Some(normalized)
            }
            None => None,
        };

        let mariadb_config = mariadb_config
            .map(|path| validate_override(path))
            .transpose()?;
        let mariadb_data = mariadb_data
            .map(|path| validate_override(path))
            .transpose()?;

        Ok(Self {
            install_root: canonical_install,
            user_data_root: normalized_user_data,
            state_dir_override: state_dir,
            mariadb_runtime_override: mariadb_runtime,
            mariadb_config_override: mariadb_config,
            mariadb_data_override: mariadb_data,
        })
    }

    pub fn install_root(&self) -> &Path {
        &self.install_root
    }

    pub fn user_data_root(&self) -> &Path {
        &self.user_data_root
    }

    pub fn mariadb_runtime_override(&self) -> Option<&Path> {
        self.mariadb_runtime_override.as_deref()
    }

    pub fn mariadb_config_override(&self) -> Option<&Path> {
        self.mariadb_config_override.as_deref()
    }

    pub fn mariadb_data_override(&self) -> Option<&Path> {
        self.mariadb_data_override.as_deref()
    }

    pub fn state_dir_override(&self) -> Option<&Path> {
        self.state_dir_override.as_deref()
    }

    /// True when any mutable first-run path was explicitly overridden. Default
    /// layouts keep the strict `%APPDATA%\ApplyMate` subpath contract.
    pub fn has_path_overrides(&self) -> bool {
        self.state_dir_override.is_some()
            || self.mariadb_config_override.is_some()
            || self.mariadb_data_override.is_some()
    }

    pub fn runtime_state_dir(&self) -> PathBuf {
        match &self.state_dir_override {
            Some(path) => path.clone(),
            None => self.user_data_root.join(RUNTIME_STATE_DIR_NAME),
        }
    }

    pub fn mariadb_defaults_file(&self) -> PathBuf {
        match &self.mariadb_config_override {
            Some(p) => p.clone(),
            None => self.user_data_root.join(MARIADB_DEFAULTS_REL),
        }
    }

    pub fn mariadb_data_dir(&self) -> PathBuf {
        match &self.mariadb_data_override {
            Some(p) => p.clone(),
            None => self.user_data_root.join(MARIADB_DATA_DIR_NAME),
        }
    }

    pub fn mariadb_executable(&self) -> PathBuf {
        match &self.mariadb_runtime_override {
            Some(p) => p.join("bin").join("mysqld.exe"),
            None => self.install_root.join(MARIADB_EXECUTABLE_REL),
        }
    }

    pub fn mariadb_working_dir(&self) -> PathBuf {
        match &self.mariadb_runtime_override {
            Some(p) => p.clone(),
            None => self.install_root.join(MARIADB_WORKDIR_REL),
        }
    }

    /// Working directory for the MariaDB process. When overrides are active,
    /// this is the data directory (so InnoDB relative paths resolve correctly).
    /// Otherwise, it is the runtime working directory (production default).
    pub fn mariadb_cwd(&self) -> PathBuf {
        match &self.mariadb_data_override {
            Some(p) => p.clone(),
            None => self.install_root.join(MARIADB_WORKDIR_REL),
        }
    }

    pub fn php_executable(&self) -> PathBuf {
        self.install_root.join(PHP_EXECUTABLE_REL)
    }

    pub fn laravel_working_dir(&self) -> PathBuf {
        self.install_root.join(LARAVEL_WORKDIR_REL)
    }

    pub fn python_executable(&self) -> PathBuf {
        self.install_root.join(PYTHON_EXECUTABLE_REL)
    }

    pub fn worker_working_dir(&self) -> PathBuf {
        self.install_root.join(WORKER_WORKDIR_REL)
    }

    /// Non-secret PHP configuration file, relative to the user-data root.
    pub fn php_config_path(&self) -> PathBuf {
        self.user_data_root.join("php").join("php.ini")
    }

    /// Packaged PHP extension directory, relative to the install root.
    pub fn php_extension_dir(&self) -> PathBuf {
        self.install_root.join("runtime").join("php").join("ext")
    }
}

/// Returns true when `candidate` is `root` itself or lies beneath it.
/// Comparison is lexical (case-insensitive, separators normalised) so it works
/// for paths that do not yet exist, such as the user-data root.
pub fn is_path_within(root: &Path, candidate: &Path) -> bool {
    let root_text = canonicalize_path_string(&root.to_string_lossy())
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    let candidate_text =
        canonicalize_path_string(&candidate.to_string_lossy()).to_ascii_lowercase();
    if candidate_text == root_text {
        return true;
    }
    let prefix = format!("{}\\", root_text);
    candidate_text.starts_with(&prefix)
}

fn normalize_absolute(value: &Path) -> Result<PathBuf, InstallLayoutError> {
    let raw = value.to_string_lossy().into_owned();
    if raw.trim().is_empty() {
        return Err(InstallLayoutError::RelativeInstallRoot { value: raw });
    }
    if value
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(InstallLayoutError::PathTraversal { value: raw });
    }
    let normalized = canonicalize_path_string(&raw);
    if normalized.starts_with("\\\\") {
        return Err(InstallLayoutError::UnsupportedInstallRoot { value: normalized });
    }
    let path = PathBuf::from(&normalized);
    if !path.has_root() {
        return Err(InstallLayoutError::RelativeInstallRoot { value: raw });
    }
    Ok(path)
}

fn reject_overlap(install: &Path, user_data: &Path) -> Result<(), InstallLayoutError> {
    if is_path_within(install, user_data) || is_path_within(user_data, install) {
        return Err(InstallLayoutError::UserDataOverlap {
            install_root: canonicalize_path_string(&install.to_string_lossy()),
            user_data_root: canonicalize_path_string(&user_data.to_string_lossy()),
        });
    }
    Ok(())
}

fn canonicalize_install_root(root: &Path) -> Result<PathBuf, InstallLayoutError> {
    if !root.is_dir() {
        return Err(InstallLayoutError::InvalidInstallRoot {
            path: root.to_string_lossy().into_owned(),
        });
    }
    if win::is_reparse_point(root).map_err(|_| InstallLayoutError::InvalidInstallRoot {
        path: root.to_string_lossy().into_owned(),
    })? {
        return Err(InstallLayoutError::ReparsePoint {
            path: root.to_string_lossy().into_owned(),
        });
    }
    let canonical =
        std::fs::canonicalize(root).map_err(|_| InstallLayoutError::InvalidInstallRoot {
            path: root.to_string_lossy().into_owned(),
        })?;
    // Drop the Win32 extended-length prefix for launch arguments while keeping
    // the resolved (junction-free) location.
    Ok(PathBuf::from(canonicalize_path_string(
        &canonical.to_string_lossy(),
    )))
}

fn validate_payload(root: &Path, mariadb_override: bool) -> Result<(), InstallLayoutError> {
    for relative in REQUIRED_DIRECTORIES {
        // When a MariaDB runtime override is supplied, the standard
        // runtime\mariadb payload is not required.
        if mariadb_override && relative.starts_with("runtime\\mariadb") {
            continue;
        }
        let path = root.join(relative);
        if !is_path_within(root, &path) {
            return Err(InstallLayoutError::PayloadPathEscape {
                path: path.to_string_lossy().into_owned(),
            });
        }
        if !path.is_dir() {
            return Err(InstallLayoutError::MissingPayloadDirectory {
                path: path.to_string_lossy().into_owned(),
            });
        }
        if win::is_reparse_point(&path).map_err(|_| InstallLayoutError::InvalidInstallRoot {
            path: path.to_string_lossy().into_owned(),
        })? {
            return Err(InstallLayoutError::ReparsePoint {
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    for relative in REQUIRED_EXECUTABLES {
        if mariadb_override && relative == MARIADB_EXECUTABLE_REL {
            continue;
        }
        let path = root.join(relative);
        if !is_path_within(root, &path) {
            return Err(InstallLayoutError::PayloadPathEscape {
                path: path.to_string_lossy().into_owned(),
            });
        }
        if !path.is_file() {
            return Err(InstallLayoutError::MissingExecutable {
                path: path.to_string_lossy().into_owned(),
            });
        }
        if win::is_reparse_point(&path).map_err(|_| InstallLayoutError::InvalidInstallRoot {
            path: path.to_string_lossy().into_owned(),
        })? {
            return Err(InstallLayoutError::ReparsePoint {
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    Ok(())
}
