//! One-shot, non-secret registration of the migration process with the helper.
//!
//! The migration command is spawned by first-run, not by the helper's service
//! launcher, so it is not in the normal process registry. This record lets the
//! helper verify the exact child with the same SID + full process-identity
//! checks used for every other protected APP_KEY/config caller. No secret is
//! stored here; the record is bound to one install id and one process lifetime.

use std::path::{Path, PathBuf};

use crate::identity::{ProcessIdentity, ServiceRole};
use crate::win;

const RECORD_FILE: &str = "migration-caller.id";
const RECORD_ROLE: &str = "migration_caller";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationCallerError {
    InvalidRecord,
    Conflict,
    Unavailable,
}

fn path(state_dir: &Path) -> PathBuf {
    state_dir.join(RECORD_FILE)
}

/// Creates the one-shot record. An existing record is a conflict; it is never
/// overwritten so a stale identity cannot be silently replaced.
pub fn store(
    state_dir: &Path,
    install_id: &str,
    identity: &ProcessIdentity,
) -> Result<(), MigrationCallerError> {
    if install_id.is_empty()
        || identity.role != ServiceRole::Custom(RECORD_ROLE.to_string())
        || path(state_dir).exists()
    {
        return Err(MigrationCallerError::Conflict);
    }
    let dacl = win::CurrentUserDacl::new().map_err(|_| MigrationCallerError::Unavailable)?;
    let handle =
        win::create_private_file(&path(state_dir), &dacl).map_err(|_| MigrationCallerError::Unavailable)?;
    let contents = format!("v=1\ninstall_id={}\nidentity={}\n", install_id, identity.to_line());
    win::write_all_sync(&handle, contents.as_bytes()).map_err(|_| MigrationCallerError::Unavailable)
}

/// Reads the record only when it belongs to the current install and describes
/// exactly one migration-caller identity.
pub fn load(
    state_dir: &Path,
    install_id: &str,
) -> Result<Option<ProcessIdentity>, MigrationCallerError> {
    let text = match std::fs::read_to_string(path(state_dir)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(MigrationCallerError::Unavailable),
    };
    let mut version = None;
    let mut bound_install = None;
    let mut line = None;
    for entry in text.lines() {
        if let Some(value) = entry.strip_prefix("v=") {
            version = Some(value.trim().to_string());
        } else if let Some(value) = entry.strip_prefix("install_id=") {
            bound_install = Some(value.trim().to_string());
        } else if let Some(value) = entry.strip_prefix("identity=") {
            line = Some(value.trim().to_string());
        } else {
            return Err(MigrationCallerError::InvalidRecord);
        }
    }
    if version.as_deref() != Some("1")
        || bound_install.as_deref() != Some(install_id)
        || line.is_none()
    {
        return Err(MigrationCallerError::InvalidRecord);
    }
    let identity = ProcessIdentity::from_line(line.as_deref().unwrap_or(""))
        .map_err(|_| MigrationCallerError::InvalidRecord)?;
    if identity.role != ServiceRole::Custom(RECORD_ROLE.to_string()) {
        return Err(MigrationCallerError::InvalidRecord);
    }
    Ok(Some(identity))
}

/// Removes the one-shot record. A missing record is already clear.
pub fn clear(state_dir: &Path) -> Result<(), MigrationCallerError> {
    match std::fs::remove_file(path(state_dir)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(MigrationCallerError::Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> ProcessIdentity {
        ProcessIdentity::new(
            4242,
            r"C:\isolated\install\runtime\php\php.exe",
            123_456_789,
            &"ab".repeat(32),
            ServiceRole::Custom(RECORD_ROLE.to_string()),
            None,
            1,
            1_700_000_000_000,
        )
        .expect("identity")
    }

    #[test]
    fn one_shot_record_is_bound_to_install_and_process_identity() {
        let dir = std::env::temp_dir().join(format!("applymate-migration-caller-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let _ = clear(&dir);
        assert_eq!(load(&dir, "abc").expect("empty"), None);
        store(&dir, "abc", &identity()).expect("store");
        assert_eq!(load(&dir, "abc").expect("load"), Some(identity()));
        assert_eq!(load(&dir, "other").expect_err("wrong install"), MigrationCallerError::InvalidRecord);
        assert_eq!(store(&dir, "abc", &identity()).expect_err("one shot"), MigrationCallerError::Conflict);
        clear(&dir).expect("clear");
        assert_eq!(load(&dir, "abc").expect("cleared"), None);
    }

    #[test]
    fn tampered_record_is_rejected() {
        let dir = std::env::temp_dir().join(format!("applymate-migration-tamper-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(path(&dir), "v=1\ninstall_id=abc\nidentity=bogus\n").expect("write");
        assert_eq!(load(&dir, "abc").expect_err("tampered"), MigrationCallerError::InvalidRecord);
        std::fs::write(path(&dir), "v=1\ninstall_id=abc\n").expect("write");
        assert_eq!(load(&dir, "abc").expect_err("missing identity"), MigrationCallerError::InvalidRecord);
        let _ = clear(&dir);
    }
}
