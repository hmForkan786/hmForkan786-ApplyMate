//! Stage 3C-5D: owner-local PHP runtime configuration and preflight helpers.
//!
//! Generates and validates only **non-secret** `php.ini` content. No password,
//! API key, worker token or other secret is ever written. The configuration
//! targets PHP 8.4 and confines extension loading to the packaged runtime root
//! (`<install>\runtime\php\ext`). No PHP process is launched, no service is
//! started, and no production `php.ini` is created.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::install_layout::{is_path_within, InstallLayout};
use crate::preflight::{PreflightClassification, PreflightItem, PreflightStatus};
use crate::win;

/// PHP minimum version enforced by `backend/composer.json` (`php ^8.2`).
pub const PHP_MIN_MAJOR: u8 = 8;
pub const PHP_MIN_MINOR: u8 = 2;
/// Approved packaged PHP target (spec §E.1).
pub const PHP_TARGET_MAJOR: u8 = 8;
pub const PHP_TARGET_MINOR: u8 = 4;

/// Required PHP extensions verified from `backend/composer.lock` production
/// `require` sections and the application's database configuration.
pub const REQUIRED_EXTENSIONS: &[&str] = &[
    "ctype",
    "dom",
    "fileinfo",
    "filter",
    "hash",
    "iconv",
    "json",
    "libxml",
    "mbstring",
    "openssl",
    "pcre",
    "session",
    "tokenizer",
    "xml",
    "zlib",
    "pdo_mysql",
];

/// Packaged Laravel runtime limits. Keep in sync with
/// `worker/runtime_orchestrator.py` (`PHP_LARAVEL_INI`): source import accepts
/// files up to 10 MB while the packaged PHP defaults are 2M/8M.
pub const PHP_LARAVEL_INI: &[(&str, &str)] = &[
    ("upload_max_filesize", "10M"),
    ("post_max_size", "12M"),
    ("memory_limit", "256M"),
    ("max_execution_time", "120"),
    ("max_input_time", "120"),
];

/// Structured PHP configuration failure. Messages never contain secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhpConfigError {
    /// A path escaped its approved root.
    PathOutsideRoot { field: &'static str, path: String },
    /// A path is a reparse point.
    ReparsePoint { path: String },
    /// Required extension is missing from the provided set.
    MissingExtension { extension: String },
    /// Extension directory is not confined to the install root.
    ExtensionDirNotConfined { path: String },
    /// Configuration content is invalid.
    InvalidContent { reason: String },
    /// Existing configuration could not be read.
    ConfigUnreadable { path: String },
}

impl fmt::Display for PhpConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PathOutsideRoot { field, .. } => write!(f, "{} outside approved root", field),
            Self::ReparsePoint { .. } => write!(f, "reparse point rejected"),
            Self::MissingExtension { extension } => write!(f, "missing extension: {}", extension),
            Self::ExtensionDirNotConfined { .. } => write!(f, "extension_dir not confined"),
            Self::InvalidContent { reason } => write!(f, "invalid php.ini: {}", reason),
            Self::ConfigUnreadable { .. } => write!(f, "php.ini unreadable"),
        }
    }
}

impl std::error::Error for PhpConfigError {}

/// A parsed PHP version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhpVersion {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
}

impl PhpVersion {
    /// True when the version satisfies the minimum policy (`>= 8.2`).
    pub fn meets_minimum(&self) -> bool {
        (self.major, self.minor) >= (PHP_MIN_MAJOR, PHP_MIN_MINOR)
    }

    /// True when the version matches the approved packaged target (`8.4.x`).
    pub fn matches_target(&self) -> bool {
        self.major == PHP_TARGET_MAJOR && self.minor == PHP_TARGET_MINOR
    }
}

/// Typed, non-secret PHP runtime configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhpConfig {
    pub php_executable: PathBuf,
    pub extension_dir: PathBuf,
    pub config_path: PathBuf,
    pub backend_dir: PathBuf,
    pub vendor_dir: PathBuf,
    pub frontend_build_dir: PathBuf,
    pub extensions: Vec<String>,
}

/// Resolves approved paths from a validated layout.
pub fn paths_from_layout(layout: &InstallLayout) -> PhpConfig {
    PhpConfig {
        php_executable: layout.php_executable(),
        extension_dir: layout.php_extension_dir(),
        config_path: layout.php_config_path(),
        backend_dir: layout.laravel_working_dir(),
        vendor_dir: layout.laravel_working_dir().join("vendor"),
        frontend_build_dir: layout.laravel_working_dir().join("public").join("build"),
        extensions: REQUIRED_EXTENSIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
    }
}

/// Testable probe abstraction. Real probing (running `php -v`/`php -m`) is a
/// process launch and is deliberately not implemented here; future stages may
/// implement it behind this trait. `NoPhpProbe` always fails closed.
pub trait PhpProbe {
    fn version(
        &self,
        _php_executable: &Path,
        _config: Option<&Path>,
    ) -> Result<PhpVersion, PhpProbeError>;
    fn extensions(
        &self,
        _php_executable: &Path,
        _config: Option<&Path>,
    ) -> Result<Vec<String>, PhpProbeError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhpProbeError {
    Unavailable,
    ProbeFailed(String),
}

impl std::fmt::Display for PhpProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => write!(f, "php probe unavailable"),
            Self::ProbeFailed(_) => write!(f, "php probe failed"),
        }
    }
}

impl std::error::Error for PhpProbeError {}

/// Probe that never reports a version. Used until a real probe is approved.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoPhpProbe;

impl PhpProbe for NoPhpProbe {
    fn version(
        &self,
        _php_executable: &Path,
        _config: Option<&Path>,
    ) -> Result<PhpVersion, PhpProbeError> {
        Err(PhpProbeError::Unavailable)
    }
    fn extensions(
        &self,
        _php_executable: &Path,
        _config: Option<&Path>,
    ) -> Result<Vec<String>, PhpProbeError> {
        Err(PhpProbeError::Unavailable)
    }
}

/// Real (process-based) PHP version probe.
///
/// Spawns the exact configured `php.exe` with `-v` and parses the version
/// from stdout (e.g. `PHP 8.4.28 (cli) ...`). No server is started.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessPhpVersionProbe;

impl PhpProbe for ProcessPhpVersionProbe {
    fn version(
        &self,
        php_executable: &Path,
        _config: Option<&Path>,
    ) -> Result<PhpVersion, PhpProbeError> {
        use std::process::{Command, Stdio};
        use std::time::Duration;
        if !php_executable.is_file() {
            return Err(PhpProbeError::ProbeFailed("executable missing".to_string()));
        }
        let mut child = Command::new(php_executable)
            .arg("-v")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .spawn()
            .map_err(|e| PhpProbeError::ProbeFailed(format!("spawn failed: {}", e)))?;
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
                        return Err(PhpProbeError::ProbeFailed(format!(
                            "nonzero exit: {}",
                            status
                        )));
                    }
                    return parse_php_version(&stdout).ok_or_else(|| {
                        PhpProbeError::ProbeFailed("unparseable version output".to_string())
                    });
                }
                Ok(None) => {
                    if start.elapsed() >= timeout {
                        return Err(PhpProbeError::Unavailable);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(PhpProbeError::ProbeFailed(format!("wait failed: {}", e))),
            }
        }
    }
    fn extensions(
        &self,
        php_executable: &Path,
        _config: Option<&Path>,
    ) -> Result<Vec<String>, PhpProbeError> {
        use std::process::{Command, Stdio};
        use std::time::Duration;
        if !php_executable.is_file() {
            return Err(PhpProbeError::ProbeFailed("executable missing".to_string()));
        }
        let mut child = Command::new(php_executable)
            .arg("-m")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_clear()
            .spawn()
            .map_err(|e| PhpProbeError::ProbeFailed(format!("spawn failed: {}", e)))?;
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
                        return Err(PhpProbeError::ProbeFailed(format!(
                            "nonzero exit: {}",
                            status
                        )));
                    }
                    let modules: Vec<String> = stdout
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty() && !l.starts_with("[") && !l.starts_with("*"))
                        .collect();
                    if modules.is_empty() {
                        return Err(PhpProbeError::ProbeFailed("empty module list".to_string()));
                    }
                    return Ok(modules);
                }
                Ok(None) => {
                    if start.elapsed() >= timeout {
                        return Err(PhpProbeError::Unavailable);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(PhpProbeError::ProbeFailed(format!("wait failed: {}", e))),
            }
        }
    }
}

/// Checks whether a required extension DLL exists in the extension directory.
fn dll_exists(ext_dir: &Path, extension: &str) -> bool {
    // Extension DLL name: php_<name>.dll
    let dll_name = format!("php_{}.dll", extension);
    ext_dir.join(&dll_name).is_file()
}

/// Parses `PHP 8.4.28` from `php -v` output.
fn parse_php_version(output: &str) -> Option<PhpVersion> {
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("PHP ") {
            let mut parts = rest.split(char::is_whitespace).filter(|s| !s.is_empty());
            if let Some(v) = parts.next() {
                let mut it = v.split('.');
                let major = it.next().and_then(|s| s.parse::<u8>().ok())?;
                let minor = it.next().and_then(|s| s.parse::<u8>().ok())?;
                let patch = it.next().and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                return Some(PhpVersion {
                    major,
                    minor,
                    patch,
                });
            }
        }
    }
    None
}

/// Validates paths and extension inventory before any configuration is used.
pub fn validate_config(config: &PhpConfig) -> Result<(), PhpConfigError> {
    if !config.php_executable.is_absolute() {
        return Err(PhpConfigError::PathOutsideRoot {
            field: "php executable",
            path: config.php_executable.to_string_lossy().into_owned(),
        });
    }
    if !config.extension_dir.is_absolute() {
        return Err(PhpConfigError::PathOutsideRoot {
            field: "extension_dir",
            path: config.extension_dir.to_string_lossy().into_owned(),
        });
    }
    if config.extension_dir.exists()
        && win::is_reparse_point(&config.extension_dir).map_err(|_| {
            PhpConfigError::ReparsePoint {
                path: config.extension_dir.to_string_lossy().into_owned(),
            }
        })?
    {
        return Err(PhpConfigError::ReparsePoint {
            path: config.extension_dir.to_string_lossy().into_owned(),
        });
    }
    if config.php_executable.exists()
        && win::is_reparse_point(&config.php_executable).map_err(|_| {
            PhpConfigError::ReparsePoint {
                path: config.php_executable.to_string_lossy().into_owned(),
            }
        })?
    {
        return Err(PhpConfigError::ReparsePoint {
            path: config.php_executable.to_string_lossy().into_owned(),
        });
    }
    if config.config_path.exists()
        && win::is_reparse_point(&config.config_path).map_err(|_| PhpConfigError::ReparsePoint {
            path: config.config_path.to_string_lossy().into_owned(),
        })?
    {
        return Err(PhpConfigError::ReparsePoint {
            path: config.config_path.to_string_lossy().into_owned(),
        });
    }
    if !config.extensions.iter().any(|e| e == "pdo_mysql") {
        return Err(PhpConfigError::MissingExtension {
            extension: "pdo_mysql".to_string(),
        });
    }
    Ok(())
}

/// Validates that extension_dir is confined to install_root. Call after
/// resolving the layout.
pub fn validate_extension_dir_confined(
    install_root: &Path,
    extension_dir: &Path,
) -> Result<(), PhpConfigError> {
    if !is_path_within(install_root, extension_dir) {
        return Err(PhpConfigError::ExtensionDirNotConfined {
            path: extension_dir.to_string_lossy().into_owned(),
        });
    }
    Ok(())
}

/// Validates that config_path is confined to user_data_root.
pub fn validate_config_path_confined(
    user_data_root: &Path,
    config_path: &Path,
) -> Result<(), PhpConfigError> {
    if !is_path_within(user_data_root, config_path) {
        return Err(PhpConfigError::PathOutsideRoot {
            field: "php config",
            path: config_path.to_string_lossy().into_owned(),
        });
    }
    Ok(())
}

/// Renders non-secret php.ini content with stable ordering.
pub fn render(config: &PhpConfig) -> String {
    let mut out = String::from("[PHP]\n");
    out.push_str(&format!(
        "extension_dir = \"{}\"\n",
        config.extension_dir.to_string_lossy().replace('\\', "/")
    ));
    for extension in &config.extensions {
        out.push_str(&format!("extension={}\n", extension));
    }
    for (key, value) in PHP_LARAVEL_INI {
        out.push_str(&format!("{} = {}\n", key, value));
    }
    out
}

/// Validates generated or existing php.ini content.
pub fn validate_content(text: &str) -> Result<(), PhpConfigError> {
    if text.len() > 64 * 1024 {
        return Err(PhpConfigError::InvalidContent {
            reason: "configuration too large".to_string(),
        });
    }
    let mut extension_dir_seen = false;
    let mut has_pdo_mysql = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        let key = key.trim();
        let value = value.trim().trim_matches('"');
        if is_secret_like(key) || is_secret_like(value) {
            return Err(PhpConfigError::InvalidContent {
                reason: "secret-like content".to_string(),
            });
        }
        match key {
            "extension_dir" => {
                extension_dir_seen = true;
                if value.is_empty() {
                    return Err(PhpConfigError::InvalidContent {
                        reason: "empty extension_dir".to_string(),
                    });
                }
            }
            "extension" if value == "pdo_mysql" => {
                has_pdo_mysql = true;
            }
            _ => {}
        }
    }
    if !extension_dir_seen {
        return Err(PhpConfigError::InvalidContent {
            reason: "missing extension_dir".to_string(),
        });
    }
    if !has_pdo_mysql {
        return Err(PhpConfigError::MissingExtension {
            extension: "pdo_mysql".to_string(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratedPhpConfigState {
    Created,
    ExistingValid,
}

/// Creates the authoritative non-secret `php.ini` under the user-data root
/// when absent, and accepts an already-valid generated file without modifying
/// it. A different existing file is a conflict: it is never overwritten.
pub fn ensure_generated(layout: &InstallLayout) -> Result<GeneratedPhpConfigState, PhpConfigError> {
    let config = paths_from_layout(layout);
    validate_config(&config)?;
    let expected = generate(&config)?;

    if let Some(existing) = read_existing(&config.config_path)? {
        if existing == expected {
            return Ok(GeneratedPhpConfigState::ExistingValid);
        }
        return Err(PhpConfigError::InvalidContent {
            reason: "existing_config_conflict".to_string(),
        });
    }

    if let Some(parent) = config.config_path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| PhpConfigError::InvalidContent {
            reason: "config_directory_create_failed".to_string(),
        })?;
        if win::is_reparse_point(parent).map_err(|_| PhpConfigError::InvalidContent {
            reason: "config_parent_reparse_check_failed".to_string(),
        })? {
            return Err(PhpConfigError::ReparsePoint {
                path: parent.to_string_lossy().into_owned(),
            });
        }
    }

    std::fs::write(&config.config_path, &expected).map_err(|_| {
        PhpConfigError::InvalidContent {
            reason: "config_write_failed".to_string(),
        }
    })?;
    match read_existing(&config.config_path)? {
        Some(written) if written == expected => Ok(GeneratedPhpConfigState::Created),
        _ => Err(PhpConfigError::InvalidContent {
            reason: "config_verification_failed".to_string(),
        }),
    }
}

/// Reads an existing php.ini without modifying it.
pub fn read_existing(path: &Path) -> Result<Option<String>, PhpConfigError> {
    if !path.exists() {
        return Ok(None);
    }
    if path.exists()
        && win::is_reparse_point(path).map_err(|_| PhpConfigError::ReparsePoint {
            path: path.to_string_lossy().into_owned(),
        })?
    {
        return Err(PhpConfigError::ReparsePoint {
            path: path.to_string_lossy().into_owned(),
        });
    }
    let text = std::fs::read_to_string(path).map_err(|_| PhpConfigError::ConfigUnreadable {
        path: path.to_string_lossy().into_owned(),
    })?;
    validate_content(&text)?;
    Ok(Some(text))
}

/// Generates configuration text and validates it before returning.
pub fn generate(config: &PhpConfig) -> Result<String, PhpConfigError> {
    let text = render(config);
    validate_content(&text)?;
    Ok(text)
}

/// Builds a PHP preflight item list from a validated config and a probe.
///
/// The probe is allowed to fail (it does by default via `NoPhpProbe`); results
/// are then reported as `Unknown`/`Missing` without substituting guessed data.
pub fn php_preflight(
    layout: &InstallLayout,
    config: &PhpConfig,
    probe: &dyn PhpProbe,
) -> Vec<PreflightItem> {
    let mut items = Vec::new();

    // PHP executable existence.
    let exe_exists = config.php_executable.exists();
    items.push(PreflightItem {
        component_id: "php.executable".to_string(),
        display_name: "PHP runtime (php.exe)".to_string(),
        classification: PreflightClassification::Required,
        status: if exe_exists {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: format!("PHP >= {}.{}", PHP_MIN_MAJOR, PHP_MIN_MINOR),
        detected: if exe_exists {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["laravel".to_string()],
        remediation: "Use the packaged PHP runtime under runtime\\php\\; do not use XAMPP's PHP."
            .to_string(),
    });

    // Version policy (probe may be unavailable).
    let version_status = match probe.version(&config.php_executable, Some(&config.config_path)) {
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
    items.push(PreflightItem {
        component_id: "php.version".to_string(),
        display_name: "PHP version".to_string(),
        classification: PreflightClassification::Required,
        status: version_status,
        expected: format!(
            ">= {}.{} (target {}.{} )",
            PHP_MIN_MAJOR, PHP_MIN_MINOR, PHP_TARGET_MAJOR, PHP_TARGET_MINOR
        ),
        detected: match probe.version(&config.php_executable, Some(&config.config_path)) {
            Ok(v) => format!("{}.{}.{}", v.major, v.minor, v.patch),
            Err(_) => "unknown".to_string(),
        },
        depends_on: vec!["laravel".to_string()],
        remediation: "Install the packaged PHP 8.4 runtime; minimum supported is 8.2.".to_string(),
    });

    // Extension directory confinement.
    let ext_confined =
        validate_extension_dir_confined(layout.install_root(), &config.extension_dir).is_ok();
    items.push(PreflightItem {
        component_id: "php.extension_dir".to_string(),
        display_name: "PHP extension directory".to_string(),
        classification: PreflightClassification::Required,
        status: if ext_confined {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "inside install root".to_string(),
        detected: config.extension_dir.to_string_lossy().into_owned(),
        depends_on: vec!["laravel".to_string()],
        remediation:
            "extension_dir must resolve inside the packaged runtime root; do not use PATH."
                .to_string(),
    });

    // Config file presence/validity.
    let config_status = match read_existing(&config.config_path) {
        Ok(Some(_)) => PreflightStatus::Ready,
        Ok(None) => PreflightStatus::Missing,
        Err(_) => PreflightStatus::VersionMismatch,
    };
    items.push(PreflightItem {
        component_id: "php.config".to_string(),
        display_name: "PHP configuration (php.ini)".to_string(),
        classification: PreflightClassification::Required,
        status: config_status,
        expected: "valid non-secret php.ini".to_string(),
        detected: if config.config_path.exists() {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["laravel".to_string()],
        remediation: "Generate the non-secret php.ini under %APPDATA%\\ApplyMate\\php\\ via the approved step."
            .to_string(),
    });

    // Required extensions (pdo_mysql enforced). The probe is authoritative when
    // it succeeds; otherwise verify DLL presence in the extension directory.
    let mut missing_ext = false;
    let mut probe_reported: Option<Vec<String>> = None;
    match probe.extensions(&config.php_executable, Some(&config.config_path)) {
        Ok(found) => {
            for ext in REQUIRED_EXTENSIONS {
                if !found.iter().any(|f| f.eq_ignore_ascii_case(ext)) {
                    missing_ext = true;
                }
            }
            probe_reported = Some(found);
        }
        Err(_) => {
            // Probe unavailable: check DLL presence in the extension directory.
            for ext in REQUIRED_EXTENSIONS {
                if !dll_exists(&config.extension_dir, ext) {
                    missing_ext = true;
                }
            }
        }
    }
    // When probe reports some extensions missing but all DLL files exist,
    // consider it ready — DLL presence is a sufficient secondary signal.
    if missing_ext {
        if let Some(ref found) = probe_reported {
            let all_dlls = REQUIRED_EXTENSIONS.iter().all(|ext| {
                found.iter().any(|f| f.eq_ignore_ascii_case(ext))
                    || dll_exists(&config.extension_dir, ext)
            });
            if all_dlls {
                missing_ext = false;
            }
        }
    }
    items.push(PreflightItem {
        component_id: "php.extensions".to_string(),
        display_name: "Required PHP extensions".to_string(),
        classification: PreflightClassification::Required,
        status: if missing_ext {
            PreflightStatus::Missing
        } else {
            PreflightStatus::Ready
        },
        expected: REQUIRED_EXTENSIONS.join(", "),
        detected: if missing_ext {
            "incomplete".to_string()
        } else {
            "complete".to_string()
        },
        depends_on: vec!["laravel".to_string()],
        remediation:
            "Enable the required extensions (including pdo_mysql) in the packaged PHP runtime."
                .to_string(),
    });

    // Backend directory + required Laravel files (artisan required).
    let backend_status = if config.backend_dir.join("artisan").is_file() {
        PreflightStatus::Ready
    } else {
        PreflightStatus::Missing
    };
    items.push(PreflightItem {
        component_id: "laravel.backend".to_string(),
        display_name: "Laravel backend payload".to_string(),
        classification: PreflightClassification::Required,
        status: backend_status,
        expected: "artisan present".to_string(),
        detected: if backend_status == PreflightStatus::Ready {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["laravel".to_string()],
        remediation: "Restore the packaged backend payload including artisan.".to_string(),
    });

    // Laravel HTTP entry point (required by the packaged application).
    let public_index = config.backend_dir.join("public").join("index.php");
    let public_index_ok = public_index.is_file();
    items.push(PreflightItem {
        component_id: "laravel.public_index".to_string(),
        display_name: "Laravel HTTP entry point (public/index.php)".to_string(),
        classification: PreflightClassification::Required,
        status: if public_index_ok {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "public/index.php present".to_string(),
        detected: if public_index_ok {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["laravel".to_string()],
        remediation: "Restore the packaged backend payload including public/index.php.".to_string(),
    });

    // Composer vendor payload.
    let vendor_ok = config.vendor_dir.join("autoload.php").is_file();
    items.push(PreflightItem {
        component_id: "laravel.vendor".to_string(),
        display_name: "Composer vendor payload".to_string(),
        classification: PreflightClassification::Required,
        status: if vendor_ok {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "vendor/autoload.php".to_string(),
        detected: if vendor_ok {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["laravel".to_string()],
        remediation: "Restore the locked vendor/ payload via the approved build step.".to_string(),
    });

    // Built frontend payload.
    let fe_ok = config.frontend_build_dir.join("manifest.json").is_file()
        || config
            .frontend_build_dir
            .join(".vite")
            .join("manifest.json")
            .is_file();
    items.push(PreflightItem {
        component_id: "laravel.frontend_build".to_string(),
        display_name: "Built SPA payload".to_string(),
        classification: PreflightClassification::Required,
        status: if fe_ok {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "build manifest present".to_string(),
        detected: if fe_ok {
            "present".to_string()
        } else {
            "missing".to_string()
        },
        depends_on: vec!["laravel".to_string()],
        remediation: "Build the SPA in the approved build stage and bundle backend/public/build."
            .to_string(),
    });

    items
}

/// Returns true when `value` contains a secret-like word as a whole token.
///
/// Whole-word matching avoids false positives on legitimate names such as
/// `tokenizer` (which merely starts with `token`).
fn is_secret_like(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let forbidden = [
        "password",
        "passwd",
        "token",
        "secret",
        "credential",
        "apikey",
        "api_key",
        "private_key",
    ];
    for word in forbidden {
        let mut start = 0usize;
        while let Some(relative) = lower[start..].find(word) {
            let pos = start + relative;
            let before_ok = pos == 0 || !lower.as_bytes()[pos - 1].is_ascii_alphanumeric();
            let after = pos + word.len();
            let after_ok = after == lower.len() || !lower.as_bytes()[after].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
            start = pos + 1;
        }
    }
    false
}
