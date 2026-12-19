//! Versioned, secret-free persistent runtime state with atomic replacement.
//!
//! Stage 2 uses a new file (`runtime-state.v2`) so the Stage 1 `runtime.json`
//! is never overwritten. Unknown future schema versions are never modified.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::identity::{ProcessIdentity, ServiceRole};

/// Current runtime-state schema version.
pub const RUNTIME_STATE_SCHEMA: u32 = 2;
const STATE_FILE: &str = "runtime-state.v2";
static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceState {
    Stopped,
    Starting,
    Running,
    Degraded,
    Unknown,
}

impl ServiceState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Degraded => "degraded",
            Self::Unknown => "unknown",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "stopped" => Some(Self::Stopped),
            "starting" => Some(Self::Starting),
            "running" => Some(Self::Running),
            "degraded" => Some(Self::Degraded),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceRecord {
    pub role: ServiceRole,
    pub state: ServiceState,
    pub expected_port: Option<u16>,
    pub identity: Option<ProcessIdentity>,
}

impl ServiceRecord {
    fn to_lines(&self) -> Vec<String> {
        let port = self
            .expected_port
            .map(|p| p.to_string())
            .unwrap_or_else(|| "-".to_string());
        let mut lines = vec![format!(
            "SVC|{}|{}|{}",
            self.role.as_str(),
            self.state.as_str(),
            port
        )];
        if let Some(identity) = &self.identity {
            // An identity belonging to a different role is invalid state.
            if identity.role == self.role {
                lines.push(identity.to_line());
            }
        }
        lines
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeState {
    pub schema_version: u32,
    pub generated_unix_ms: u64,
    pub generation: u64,
    pub services: Vec<ServiceRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    NotFound,
    Unreadable(String),
    Malformed(String),
    UnsupportedVersion(u32),
}

impl RuntimeState {
    pub fn new(generated_unix_ms: u64, generation: u64, services: Vec<ServiceRecord>) -> Self {
        Self {
            schema_version: RUNTIME_STATE_SCHEMA,
            generated_unix_ms,
            generation,
            services,
        }
    }

    /// Serialises state. Only typed fields are emitted; no secrets or env data.
    pub fn serialize(&self) -> String {
        let mut lines = vec![format!(
            "APPLYRM-STATE|v={}|ts={}|gen={}",
            self.schema_version, self.generated_unix_ms, self.generation
        )];
        for service in &self.services {
            lines.extend(service.to_lines());
        }
        format!("{}\n", lines.join("\n"))
    }

    /// Parses state, rejecting malformed or unsupported versions.
    pub fn deserialize(text: &str) -> Result<Self, StateError> {
        let mut lines = text.lines();
        let header = lines
            .next()
            .ok_or_else(|| StateError::Malformed("state is empty".to_string()))?;
        let fields: Vec<&str> = header.split('|').collect();
        if fields.len() != 4 || fields[0] != "APPLYRM-STATE" {
            return Err(StateError::Malformed("invalid state header".to_string()));
        }
        let version_value = fields[1]
            .strip_prefix("v=")
            .ok_or_else(|| StateError::Malformed("missing schema version".to_string()))?;
        let schema_version = version_value
            .parse::<u32>()
            .map_err(|_| StateError::Malformed("invalid schema version".to_string()))?;
        if schema_version != RUNTIME_STATE_SCHEMA {
            return Err(StateError::UnsupportedVersion(schema_version));
        }
        let generated_unix_ms = fields[2]
            .strip_prefix("ts=")
            .ok_or_else(|| StateError::Malformed("missing timestamp".to_string()))?
            .parse::<u64>()
            .map_err(|_| StateError::Malformed("invalid timestamp".to_string()))?;
        let generation = fields[3]
            .strip_prefix("gen=")
            .ok_or_else(|| StateError::Malformed("missing generation".to_string()))?
            .parse::<u64>()
            .map_err(|_| StateError::Malformed("invalid generation".to_string()))?;

        let mut services: Vec<ServiceRecord> = Vec::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("SVC|") {
                let fields: Vec<&str> = rest.split('|').collect();
                if fields.len() != 3 {
                    return Err(StateError::Malformed("invalid service line".to_string()));
                }
                let role = ServiceRole::parse(fields[0])
                    .ok_or_else(|| StateError::Malformed("invalid service role".to_string()))?;
                let service_state = ServiceState::parse(fields[1])
                    .ok_or_else(|| StateError::Malformed("invalid service state".to_string()))?;
                let expected_port = parse_port(fields[2])?;
                services.push(ServiceRecord {
                    role,
                    state: service_state,
                    expected_port,
                    identity: None,
                });
            } else if line.starts_with("ID|") {
                let identity = ProcessIdentity::from_line(line)
                    .map_err(|e| StateError::Malformed(format!("invalid identity: {}", e)))?;
                let last = services
                    .last_mut()
                    .ok_or_else(|| StateError::Malformed("identity without service".to_string()))?;
                if last.role != identity.role {
                    return Err(StateError::Malformed(
                        "identity role does not match service".to_string(),
                    ));
                }
                last.identity = Some(identity);
            } else {
                return Err(StateError::Malformed("unknown state line".to_string()));
            }
        }

        Ok(Self::new(generated_unix_ms, generation, services))
    }
}

fn parse_port(value: &str) -> Result<Option<u16>, StateError> {
    if value == "-" {
        Ok(None)
    } else {
        value
            .parse::<u16>()
            .map(Some)
            .map_err(|_| StateError::Malformed("invalid port".to_string()))
    }
}

pub fn state_path(state_dir: &Path) -> PathBuf {
    state_dir.join(STATE_FILE)
}

/// Loads the current state. Missing and malformed files are explicit errors.
pub fn load_state(state_dir: &Path) -> Result<RuntimeState, StateError> {
    let path = state_path(state_dir);
    let mut file = File::open(&path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            StateError::NotFound
        } else {
            StateError::Unreadable(format!("state open failed: {}", error))
        }
    })?;
    let mut text = String::new();
    file.read_to_string(&mut text)
        .map_err(|e| StateError::Malformed(format!("state read failed: {}", e)))?;
    RuntimeState::deserialize(&text)
}

/// Atomically replaces the state file.
///
/// A temporary file is fully written and flushed before rename. If rename
/// fails, the temporary file is removed and the previous valid state remains.
pub fn save_state(state_dir: &Path, state: &RuntimeState) -> Result<(), StateError> {
    if state.schema_version != RUNTIME_STATE_SCHEMA {
        return Err(StateError::UnsupportedVersion(state.schema_version));
    }

    // Never overwrite unknown future versions or malformed evidence.
    match load_state(state_dir) {
        Ok(existing) if existing.schema_version > RUNTIME_STATE_SCHEMA => {
            return Err(StateError::UnsupportedVersion(existing.schema_version));
        }
        Ok(_) => {}
        Err(StateError::NotFound) => {}
        Err(StateError::UnsupportedVersion(version)) => {
            return Err(StateError::UnsupportedVersion(version));
        }
        Err(StateError::Unreadable(reason)) => {
            return Err(StateError::Malformed(format!(
                "refusing to overwrite unreadable state: {}",
                reason
            )));
        }
        Err(StateError::Malformed(reason)) => {
            return Err(StateError::Malformed(format!(
                "refusing to overwrite malformed state: {}",
                reason
            )));
        }
    }

    let final_path = state_path(state_dir);
    let nonce = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let temp_path = state_dir.join(format!(
        "{}.tmp-{}-{}",
        STATE_FILE,
        std::process::id(),
        nonce
    ));

    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|e| StateError::Malformed(format!("temp create failed: {}", e)))?;
        file.write_all(state.serialize().as_bytes())
            .map_err(|e| StateError::Malformed(format!("temp write failed: {}", e)))?;
        file.flush()
            .map_err(|e| StateError::Malformed(format!("temp flush failed: {}", e)))?;
        file.sync_all()
            .map_err(|e| StateError::Malformed(format!("temp sync failed: {}", e)))?;
    }

    if std::fs::rename(&temp_path, &final_path).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(StateError::Malformed(
            "atomic state replacement failed; previous state preserved".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialized_state_contains_no_secret_names() {
        let state = RuntimeState::new(1, 1, vec![]);
        let text = state.serialize();
        for secret in ["token", "password", "APP_KEY", "cookie", "secret"] {
            assert!(!text.contains(secret), "state leaked {}", secret);
        }
    }

    #[test]
    fn malformed_state_is_rejected() {
        assert!(matches!(
            RuntimeState::deserialize("garbage"),
            Err(StateError::Malformed(_))
        ));
    }

    #[test]
    fn future_version_is_rejected() {
        let text = "APPLYRM-STATE|v=999|ts=1|gen=1\n";
        assert_eq!(
            RuntimeState::deserialize(text),
            Err(StateError::UnsupportedVersion(999))
        );
    }

    #[test]
    fn missing_state_is_explicit() {
        let dir =
            std::env::temp_dir().join(format!("applymate-state-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        assert_eq!(load_state(&dir), Err(StateError::NotFound));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
