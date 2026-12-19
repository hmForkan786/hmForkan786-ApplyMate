//! Typed process identity and canonical path handling.
//!
//! Ownership is never inferred from PID, executable name or parent PID.
//! Every identity record carries all fields required for a full comparison.

use crate::auth::{hex_encode, is_hex};

/// Current identity record schema version.
// Bumped from 2 to 3: command-line hashes now use exact UTF-16LE bytes
// instead of a whitespace-normalised UTF-8 string.
pub const IDENTITY_SCHEMA_VERSION: u32 = 3;

/// Service roles that may be registered with the Runtime Manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceRole {
    LaravelWrapper,
    LaravelListener,
    MariaDbServer,
    PythonWorker,
    LaravelQueue,
    LaravelScheduler,
    WorkerBrowserChild,
    /// Future explicitly registered child process, e.g. `custom:playwright_helper`.
    Custom(String),
}

impl ServiceRole {
    /// Stable token used in persisted state and logs.
    pub fn as_str(&self) -> String {
        match self {
            Self::LaravelWrapper => "laravel_wrapper".to_string(),
            Self::LaravelListener => "laravel_listener".to_string(),
            Self::MariaDbServer => "mariadb_server".to_string(),
            Self::PythonWorker => "python_worker".to_string(),
            Self::LaravelQueue => "laravel_queue".to_string(),
            Self::LaravelScheduler => "laravel_scheduler".to_string(),
            Self::WorkerBrowserChild => "worker_browser_child".to_string(),
            Self::Custom(name) => format!("custom:{}", name),
        }
    }

    /// Parses a role token, rejecting secrets-like custom names.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "laravel_wrapper" => Some(Self::LaravelWrapper),
            "laravel_listener" => Some(Self::LaravelListener),
            "mariadb_server" => Some(Self::MariaDbServer),
            "python_worker" => Some(Self::PythonWorker),
            "laravel_queue" => Some(Self::LaravelQueue),
            "laravel_scheduler" => Some(Self::LaravelScheduler),
            "worker_browser_child" => Some(Self::WorkerBrowserChild),
            _ => {
                let name = value.strip_prefix("custom:")?;
                if name.is_empty() || name.len() > 48 {
                    return None;
                }
                let lower = name.to_ascii_lowercase();
                let forbidden = ["token", "password", "secret", "key", "cookie", "env"];
                if forbidden.iter().any(|word| lower.contains(word)) {
                    return None;
                }
                if !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                {
                    return None;
                }
                Some(Self::Custom(name.to_string()))
            }
        }
    }
}

/// Lexically canonicalises a Windows path string.
///
/// This is intentionally independent of filesystem existence so synthetic
/// records can be normalised in tests. It strips Win32 extended prefixes,
/// converts separators, resolves `.`/`..` lexically and uppercases the drive
/// letter. Case is preserved elsewhere; comparisons use `eq_ignore_ascii_case`.
pub fn canonicalize_path_string(input: &str) -> String {
    let mut value = input.trim().replace('/', "\\");
    if let Some(rest) = value.strip_prefix("\\\\?\\UNC\\") {
        value = format!("\\\\{}", rest);
    } else if let Some(rest) = value.strip_prefix("\\\\?\\") {
        value = rest.to_string();
    } else if let Some(rest) = value.strip_prefix("\\\\.\\") {
        value = rest.to_string();
    }

    let is_unc = value.starts_with("\\\\");
    let is_drive = {
        let bytes = value.as_bytes();
        bytes.len() >= 2 && bytes[1] == b':'
    };
    let absolute = is_unc || is_drive;
    let mut parts: Vec<&str> = Vec::new();
    for part in value.split('\\') {
        match part {
            "" | "." => continue,
            ".." => {
                if !parts.is_empty() && parts.last() != Some(&"..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }

    let mut out = parts.join("\\");
    if is_unc {
        out = format!("\\\\{}", out);
    }
    // Uppercase a single leading drive letter (C:\...).
    if out.len() >= 3 {
        let bytes = out.as_bytes();
        if bytes[1] == b':' && bytes[2] == b'\\' && bytes[0].is_ascii_lowercase() {
            out.replace_range(0..1, &(bytes[0] as char).to_ascii_uppercase().to_string());
        }
    }
    if out.is_empty() {
        "\\".to_string()
    } else {
        out
    }
}

/// Returns true when two canonical paths denote the same Windows path.
pub fn path_eq(a: &str, b: &str) -> bool {
    canonicalize_path_string(a).eq_ignore_ascii_case(&canonicalize_path_string(b))
}

/// A recorded identity for one process. Parent PID is advisory only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessIdentity {
    pub schema_version: u32,
    pub pid: u32,
    pub executable_path: String,
    /// Windows FILETIME (100 ns intervals since 1601-01-01 UTC).
    pub start_filetime: u64,
    /// Lowercase hex SHA-256 of the normalised command line.
    pub command_line_hash: String,
    pub role: ServiceRole,
    pub expected_port: Option<u16>,
    pub parent_pid: u32,
    pub observed_unix_ms: u64,
}

impl ProcessIdentity {
    // All identity fields are security-relevant and intentionally mandatory.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pid: u32,
        executable_path: &str,
        start_filetime: u64,
        command_line_hash: &str,
        role: ServiceRole,
        expected_port: Option<u16>,
        parent_pid: u32,
        observed_unix_ms: u64,
    ) -> Result<Self, String> {
        if pid == 0 {
            return Err("pid must be non-zero".to_string());
        }
        if start_filetime == 0 {
            return Err("start time must be non-zero".to_string());
        }
        if command_line_hash.len() != 64 || !is_hex(command_line_hash) {
            return Err("command line hash must be 64 hex characters".to_string());
        }
        Ok(Self {
            schema_version: IDENTITY_SCHEMA_VERSION,
            pid,
            executable_path: canonicalize_path_string(executable_path),
            start_filetime,
            command_line_hash: command_line_hash.to_ascii_lowercase(),
            role,
            expected_port,
            parent_pid,
            observed_unix_ms,
        })
    }

    /// Serialises one identity as a single `|`-delimited line.
    /// Paths are hex-encoded so spaces and separators cannot break parsing.
    pub fn to_line(&self) -> String {
        let port = self
            .expected_port
            .map(|p| p.to_string())
            .unwrap_or_else(|| "-".to_string());
        format!(
            "ID|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.schema_version,
            self.pid,
            hex_encode(self.executable_path.as_bytes()),
            self.start_filetime,
            self.command_line_hash,
            self.role.as_str(),
            port,
            self.parent_pid,
            self.observed_unix_ms
        )
    }

    /// Parses an identity line produced by `to_line`.
    pub fn from_line(line: &str) -> Result<Self, String> {
        let fields: Vec<&str> = line.split('|').collect();
        if fields.len() != 10 || fields[0] != "ID" {
            return Err("invalid identity line".to_string());
        }
        let schema_version = fields[1]
            .parse::<u32>()
            .map_err(|_| "invalid identity schema".to_string())?;
        if schema_version != IDENTITY_SCHEMA_VERSION {
            return Err(format!("unsupported identity schema {}", schema_version));
        }
        let pid = fields[2]
            .parse::<u32>()
            .map_err(|_| "invalid pid".to_string())?;
        let path_bytes = crate::auth::hex_decode(fields[3])
            .ok_or_else(|| "invalid path encoding".to_string())?;
        let executable_path =
            String::from_utf8(path_bytes).map_err(|_| "invalid path encoding".to_string())?;
        let start_filetime = fields[4]
            .parse::<u64>()
            .map_err(|_| "invalid start time".to_string())?;
        let command_line_hash = fields[5].to_string();
        let role = ServiceRole::parse(fields[6]).ok_or_else(|| "invalid role".to_string())?;
        let expected_port = if fields[7] == "-" {
            None
        } else {
            Some(
                fields[7]
                    .parse::<u16>()
                    .map_err(|_| "invalid port".to_string())?,
            )
        };
        let parent_pid = fields[8]
            .parse::<u32>()
            .map_err(|_| "invalid parent pid".to_string())?;
        let observed_unix_ms = fields[9]
            .parse::<u64>()
            .map_err(|_| "invalid observation time".to_string())?;

        Self::new(
            pid,
            &executable_path,
            start_filetime,
            &command_line_hash,
            role,
            expected_port,
            parent_pid,
            observed_unix_ms,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ProcessIdentity {
        ProcessIdentity::new(
            4242,
            r"c:\program files\applymate\runtime\php\php.exe",
            134_000_000_000_000_000,
            &"ab".repeat(32),
            ServiceRole::LaravelListener,
            Some(8080),
            100,
            1_700_000_000_000,
        )
        .expect("identity")
    }

    #[test]
    fn path_normalization_is_lexical_and_stable() {
        let input = r"\\?\c:\program files\applymate\.\runtime\..\php\php.exe";
        assert_eq!(
            canonicalize_path_string(input),
            r"C:\program files\applymate\php\php.exe"
        );
    }

    #[test]
    fn identity_line_roundtrip() {
        let original = sample();
        let line = original.to_line();
        let parsed = ProcessIdentity::from_line(&line).expect("parse");
        assert_eq!(parsed, original);
    }

    #[test]
    fn custom_role_rejects_secret_like_names() {
        assert!(ServiceRole::parse("custom:token_store").is_none());
        assert!(ServiceRole::parse("custom:playwright_helper").is_some());
    }

    #[test]
    fn path_comparison_is_case_insensitive() {
        assert!(path_eq(r"C:\Foo\Bar.exe", r"c:\foo\bar.exe"));
    }
}
