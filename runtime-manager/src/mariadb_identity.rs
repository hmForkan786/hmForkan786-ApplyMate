//! Canonical, non-secret identity record for the isolated ApplyMate MariaDB
//! instance (Stage 3C-5K-R1 finding 6.1).
//!
//! The record binds the expected server identity to the packaged install/data
//! layout, the non-secret config path and the allocated port. It contains no
//! password. The same record is written by provisioning and read by the helper
//! at startup, so shutdown validation and provisioning cannot disagree.

use std::fs;
use std::path::{Path, PathBuf};

use crate::install_layout::InstallLayout;
use crate::port_alloc::MARIADB_PORTS;

/// Schema version of the non-secret identity record.
pub const IDENTITY_SCHEMA: u32 = 1;
/// File name under the runtime state directory.
pub const IDENTITY_FILE: &str = "mariadb-identity.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityError {
    Missing,
    Malformed,
    SchemaMismatch,
    OutsideIsolatedLayout,
    InvalidPort,
    InvalidIdentity,
    InvalidUsername,
    IoFailed,
}

impl IdentityError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Missing => "mariadb_identity_missing",
            Self::Malformed => "mariadb_identity_malformed",
            Self::SchemaMismatch => "mariadb_identity_schema_mismatch",
            Self::OutsideIsolatedLayout => "mariadb_identity_layout_mismatch",
            Self::InvalidPort => "mariadb_identity_port_invalid",
            Self::InvalidIdentity => "mariadb_identity_invalid",
            Self::InvalidUsername => "mariadb_identity_username_invalid",
            Self::IoFailed => "mariadb_identity_io_failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MariaDbIdentity {
    pub schema: u32,
    /// Canonical absolute install root of the packaged runtime.
    pub install_root: String,
    /// Canonical absolute user-data root (`%APPDATA%\ApplyMate`).
    pub user_data_root: String,
    /// Non-secret defaults file path under the user-data root.
    pub config_path: String,
    /// Allocated port from the Runtime Manager allocator range.
    pub port: u16,
    /// Dedicated shutdown account (never the USAGE-only probe account).
    pub shutdown_username: String,
    /// Expected MariaDB server identity (e.g. VERSION() string).
    pub expected_server_identity: String,
    pub observed_unix_ms: u64,
}

impl MariaDbIdentity {
    /// Builds and validates an identity from the verified install layout.
    pub fn from_layout(
        layout: &InstallLayout,
        port: u16,
        shutdown_username: &str,
        expected_server_identity: &str,
    ) -> Result<Self, IdentityError> {
        if !MARIADB_PORTS.contains(&port) {
            return Err(IdentityError::InvalidPort);
        }
        if shutdown_username.is_empty()
            || shutdown_username == "applymate_probe"
            || !shutdown_username
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(IdentityError::InvalidUsername);
        }
        let expected = expected_server_identity.trim();
        if expected.is_empty() || expected == "unconfigured" {
            return Err(IdentityError::InvalidIdentity);
        }
        let install = canonical(layout.install_root());
        let user_data = canonical(layout.user_data_root());
        let config = canonical(&layout.mariadb_defaults_file());
        let lower = format!("{}|{}|{}", install, user_data, config).to_ascii_lowercase();
        if lower.contains("\\xampp\\") || !config.starts_with(&user_data) {
            return Err(IdentityError::OutsideIsolatedLayout);
        }
        Ok(Self {
            schema: IDENTITY_SCHEMA,
            install_root: install,
            user_data_root: user_data,
            config_path: config,
            port,
            shutdown_username: shutdown_username.to_string(),
            expected_server_identity: expected.to_string(),
            observed_unix_ms: crate::auth::now_unix_ms(),
        })
    }

    /// Builds an identity from explicit, owner-selected isolated paths and
    /// target. Never derives a port or path from machine-level defaults.
    pub fn from_explicit(
        host: &str,
        port: u16,
        install_root: &Path,
        user_data_root: &Path,
        isolated_root: &Path,
        config_path: &Path,
        data_dir: &Path,
        shutdown_username: &str,
        expected_server_identity: &str,
    ) -> Result<Self, IdentityError> {
        // Loopback-only, with the P2 and XAMPP ports explicitly excluded.
        if host != "127.0.0.1" || port == 3306 || port == 3307 || !(3308..=3317).contains(&port) {
            return Err(IdentityError::InvalidPort);
        }
        if shutdown_username.is_empty()
            || shutdown_username == "applymate_probe"
            || !shutdown_username
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(IdentityError::InvalidUsername);
        }
        let expected = expected_server_identity.trim();
        if expected.is_empty() || expected == "unconfigured" {
            return Err(IdentityError::InvalidIdentity);
        }

        let isolated = canonical(isolated_root);
        let install = canonical(install_root);
        let user_data = canonical(user_data_root);
        let config = canonical(config_path);
        let data = canonical(data_dir);
        let all = format!("{}|{}|{}|{}", isolated, install, user_data, config).to_ascii_lowercase();
        if all.contains("\\xampp\\") {
            return Err(IdentityError::OutsideIsolatedLayout);
        }
        for path in [&install, &user_data, &config, &data] {
            if !path_within(&isolated, path) {
                return Err(IdentityError::OutsideIsolatedLayout);
            }
        }
        if config.rsplit(['/', '\\']).next().unwrap_or("") != "my.ini" {
            return Err(IdentityError::Malformed);
        }

        Ok(Self {
            schema: IDENTITY_SCHEMA,
            install_root: install,
            user_data_root: user_data,
            config_path: config,
            port,
            shutdown_username: shutdown_username.to_string(),
            expected_server_identity: expected.to_string(),
            observed_unix_ms: crate::auth::now_unix_ms(),
        })
    }

    /// Verifies only the layout binding; the actual port is supplied later by
    /// the canonical startup plan and checked with `matches_layout`.
    pub fn matches_paths(&self, layout: &InstallLayout) -> bool {
        self.schema == IDENTITY_SCHEMA
            && self.install_root == canonical(layout.install_root())
            && self.user_data_root == canonical(layout.user_data_root())
            && self.config_path == canonical(&layout.mariadb_defaults_file())
            && !self.expected_server_identity.trim().is_empty()
            && self.expected_server_identity != "unconfigured"
    }

    /// Verifies the full binding, including the allocator-owned port.
    pub fn matches_layout(&self, layout: &InstallLayout, port: u16) -> bool {
        self.matches_paths(layout) && self.port == port && MARIADB_PORTS.contains(&port)
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"schema\":{},\"install_root\":\"{}\",\"user_data_root\":\"{}\",\"config_path\":\"{}\",\"port\":{},\"shutdown_username\":\"{}\",\"expected_server_identity\":\"{}\",\"observed_unix_ms\":{}}}",
            self.schema,
            escape(&self.install_root),
            escape(&self.user_data_root),
            escape(&self.config_path),
            self.port,
            escape(&self.shutdown_username),
            escape(&self.expected_server_identity),
            self.observed_unix_ms
        )
    }

    pub fn from_json(text: &str) -> Result<Self, IdentityError> {
        let schema = field_u32(text, "schema").ok_or(IdentityError::Malformed)?;
        if schema != IDENTITY_SCHEMA {
            return Err(IdentityError::SchemaMismatch);
        }
        let record = Self {
            schema,
            install_root: field_string(text, "install_root").ok_or(IdentityError::Malformed)?,
            user_data_root: field_string(text, "user_data_root").ok_or(IdentityError::Malformed)?,
            config_path: field_string(text, "config_path").ok_or(IdentityError::Malformed)?,
            port: field_u16(text, "port").ok_or(IdentityError::Malformed)?,
            shutdown_username: field_string(text, "shutdown_username")
                .ok_or(IdentityError::Malformed)?,
            expected_server_identity: field_string(text, "expected_server_identity")
                .ok_or(IdentityError::Malformed)?,
            observed_unix_ms: field_u64(text, "observed_unix_ms")
                .ok_or(IdentityError::Malformed)?,
        };
        if !MARIADB_PORTS.contains(&record.port)
            || record.expected_server_identity.trim().is_empty()
            || record.expected_server_identity == "unconfigured"
            || record.shutdown_username.is_empty()
        {
            return Err(IdentityError::InvalidIdentity);
        }
        Ok(record)
    }
}

pub fn path(state_dir: &Path) -> PathBuf {
    state_dir.join(IDENTITY_FILE)
}

pub fn load(state_dir: &Path) -> Result<Option<MariaDbIdentity>, IdentityError> {
    let file = path(state_dir);
    if !file.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(file).map_err(|_| IdentityError::IoFailed)?;
    MariaDbIdentity::from_json(&text).map(Some)
}

/// Writes the identity atomically under the state directory. The record is
/// non-secret; no password is ever included.
pub fn store(state_dir: &Path, identity: &MariaDbIdentity) -> Result<(), IdentityError> {
    fs::create_dir_all(state_dir).map_err(|_| IdentityError::IoFailed)?;
    let target = path(state_dir);
    let temp = target.with_extension("tmp");
    fs::write(&temp, identity.to_json()).map_err(|_| IdentityError::IoFailed)?;
    fs::rename(&temp, &target).map_err(|_| IdentityError::IoFailed)
}

fn canonical(path: &Path) -> String {
    crate::identity::canonicalize_path_string(&path.to_string_lossy())
}

/// Case-insensitive containment check using canonicalized, separator-normalized
/// strings. Used only for explicit isolated-layout validation.
fn path_within(root: &str, path: &str) -> bool {
    let root = root.trim_end_matches(['/', '\\']).to_ascii_lowercase();
    let path = path.to_ascii_lowercase();
    path == root
        || path.starts_with(&format!("{}\\", root))
        || path.starts_with(&format!("{}/", root))
}

fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\n', '\r'], " ")
}

fn field_string(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":\"", key);
    let offset = text.find(&needle)? + needle.len();
    let rest = &text[offset..];
    let end = rest.find('"')?;
    Some(rest[..end].replace("\\\\", "\\").replace("\\\"", "\""))
}

fn field_u32(text: &str, key: &str) -> Option<u32> {
    field_number(text, key)?.parse().ok()
}

fn field_u16(text: &str, key: &str) -> Option<u16> {
    field_number(text, key)?.parse().ok()
}

fn field_u64(text: &str, key: &str) -> Option<u64> {
    field_number(text, key)?.parse().ok()
}

fn field_number<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\":", key);
    let rest = &text[text.find(&needle)? + needle.len()..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit()))
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static FIXTURE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn fixture() -> (InstallLayout, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "applymate-identity-{}-{}-{}",
            std::process::id(),
            crate::auth::now_unix_ms(),
            FIXTURE_SEQUENCE.fetch_add(1, Ordering::SeqCst)
        ));
        let install = root.join("install");
        for dir in [
            "runtime/mariadb/bin",
            "runtime/php",
            "runtime/python",
            "app/backend",
            "app/worker",
        ] {
            fs::create_dir_all(install.join(dir)).expect("dir");
        }
        for file in [
            "runtime/mariadb/bin/mysqld.exe",
            "runtime/php/php.exe",
            "runtime/python/python.exe",
        ] {
            fs::write(install.join(file), b"").expect("file");
        }
        let data = root.join("data");
        fs::create_dir_all(&data).expect("data");
        let layout = InstallLayout::from_roots(install, data).expect("layout");
        (layout, root)
    }

    #[test]
    fn identity_roundtrip_and_layout_match() {
        let (layout, _root) = fixture();
        let identity =
            MariaDbIdentity::from_layout(&layout, 3307, "applymate_shutdown", "10.11.6-MariaDB")
                .expect("identity");
        let parsed = MariaDbIdentity::from_json(&identity.to_json()).expect("parse");
        assert_eq!(parsed, identity);
        assert!(parsed.matches_layout(&layout, 3307));
        assert!(!parsed.matches_layout(&layout, 3308));
        assert!(!format!("{:?}", parsed).contains("password"));
    }

    #[test]
    fn missing_malformed_and_unconfigured_identities_fail_closed() {
        let (layout, root) = fixture();
        assert!(load(&root).expect("load").is_none());
        assert!(
            MariaDbIdentity::from_layout(&layout, 3306, "applymate_shutdown", "10.11.6").is_err()
        );
        assert!(
            MariaDbIdentity::from_layout(&layout, 3307, "applymate_shutdown", "unconfigured")
                .is_err()
        );
        assert!(MariaDbIdentity::from_layout(&layout, 3307, "applymate_probe", "10.11.6").is_err());
        assert!(MariaDbIdentity::from_json("{}").is_err());
    }

    #[test]
    fn user_data_root_mismatch_disables_the_shutdown_plan() {
        let (layout, _root) = fixture();
        let mut identity =
            MariaDbIdentity::from_layout(&layout, 3308, "applymate_shutdown", "10.11.20-MariaDB")
                .expect("identity");
        assert!(identity.matches_paths(&layout));

        // The Stop lifecycle only builds a shutdown plan when the identity is
        // bound to the same user-data root that the helper was launched with.
        // A self-contained state dir recorded here must fail closed.
        identity.user_data_root = PathBuf::from(&identity.user_data_root)
            .join("mariadb-v2-state")
            .to_string_lossy()
            .into_owned();
        assert!(!identity.matches_paths(&layout));
        assert!(!identity.matches_layout(&layout, 3308));
    }

    #[test]
    fn persist_and_load_identity() {
        let (layout, root) = fixture();
        let identity =
            MariaDbIdentity::from_layout(&layout, 3307, "applymate_shutdown", "10.11.6-MariaDB")
                .expect("identity");
        store(&root, &identity).expect("store");
        let loaded = load(&root).expect("load").expect("present");
        assert_eq!(loaded, identity);
    }
}
