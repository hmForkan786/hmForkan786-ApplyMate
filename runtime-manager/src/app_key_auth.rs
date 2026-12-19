//! D2 caller authorization for the dedicated APP_KEY named pipe.
//!
//! SID validation is mandatory. Process identity verification is attempted
//! when a registered Laravel identity exists; only genuine unavailability may
//! use the approved SID-only fallback.

use crate::auth::constant_time_eq;
use crate::identity::{path_eq, ProcessIdentity};
use crate::inspect::{inspect_process, InspectionError, LiveIdentity};
use crate::win::{self, OwnedHandle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerAuthorization {
    VerifiedProcess,
    VerifiedDescendant,
    SidFallback,
}

impl CallerAuthorization {
    pub fn safe_code(self) -> &'static str {
        match self {
            Self::VerifiedProcess => "caller_identity_verified",
            Self::VerifiedDescendant => "caller_descendant_verified",
            Self::SidFallback => "caller_identity_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerAuthorizationError {
    SidValidation,
    IdentityMismatch,
    ProcessGone,
}

impl CallerAuthorizationError {
    pub fn code(self) -> &'static str {
        match self {
            Self::SidValidation => "CALLER_UNAUTHORIZED",
            Self::IdentityMismatch => "CALLER_IDENTITY_MISMATCH",
            Self::ProcessGone => "CALLER_UNAUTHORIZED",
        }
    }
}

pub trait CallerAuthorizer {
    fn authorize(
        &self,
        pipe: &OwnedHandle,
        expected: Option<&ProcessIdentity>,
    ) -> Result<CallerAuthorization, CallerAuthorizationError>;

    /// Verifies a process spawned by a registered helper-owned PHP service.
    /// The Laravel scheduler launches `artisan schedule:run` through a shell
    /// every minute, so that child cannot match an exact recorded identity.
    fn authorize_descendant(
        &self,
        pipe: &OwnedHandle,
        registered: &[ProcessIdentity],
    ) -> Result<CallerAuthorization, CallerAuthorizationError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemCallerAuthorizer;

impl CallerAuthorizer for SystemCallerAuthorizer {
    fn authorize(
        &self,
        pipe: &OwnedHandle,
        expected: Option<&ProcessIdentity>,
    ) -> Result<CallerAuthorization, CallerAuthorizationError> {
        let pid = win::named_pipe_client_pid(pipe)
            .map_err(|_| CallerAuthorizationError::SidValidation)?;
        let caller_sid =
            win::process_user_sid(pid).map_err(|_| CallerAuthorizationError::SidValidation)?;
        let current_sid =
            win::current_user_sid().map_err(|_| CallerAuthorizationError::SidValidation)?;
        let inspection = inspect_process(pid);
        evaluate(&caller_sid, &current_sid, expected, inspection)
    }

    fn authorize_descendant(
        &self,
        pipe: &OwnedHandle,
        registered: &[ProcessIdentity],
    ) -> Result<CallerAuthorization, CallerAuthorizationError> {
        let pid = win::named_pipe_client_pid(pipe)
            .map_err(|_| CallerAuthorizationError::SidValidation)?;
        let caller_sid =
            win::process_user_sid(pid).map_err(|_| CallerAuthorizationError::SidValidation)?;
        let current_sid =
            win::current_user_sid().map_err(|_| CallerAuthorizationError::SidValidation)?;
        evaluate_descendant(&caller_sid, &current_sid, registered, pid, inspect_process)
    }
}

/// Pure authorization decision used by the production implementation and by
/// focused tests. SID validation is mandatory; identity mismatch and process
/// absence fail closed, while inspection unavailability permits SID fallback.
pub fn evaluate(
    caller_sid: &[u8],
    current_sid: &[u8],
    expected: Option<&ProcessIdentity>,
    inspection: Result<crate::inspect::LiveIdentity, InspectionError>,
) -> Result<CallerAuthorization, CallerAuthorizationError> {
    if !constant_time_eq(caller_sid, current_sid) {
        return Err(CallerAuthorizationError::SidValidation);
    }
    let Some(expected) = expected else {
        return Ok(CallerAuthorization::SidFallback);
    };
    match inspection {
        Ok(live) => {
            if live.pid == expected.pid
                && path_eq(&live.executable_path, &expected.executable_path)
                && live.start_filetime == expected.start_filetime
                && live
                    .command_line_hash
                    .eq_ignore_ascii_case(&expected.command_line_hash)
            {
                Ok(CallerAuthorization::VerifiedProcess)
            } else {
                Err(CallerAuthorizationError::IdentityMismatch)
            }
        }
        Err(InspectionError::NotFound) => Err(CallerAuthorizationError::ProcessGone),
        Err(InspectionError::AccessDenied | InspectionError::InspectionFailed(_)) => {
            Ok(CallerAuthorization::SidFallback)
        }
    }
}

/// Maximum wrapper depth accepted between a caller and its registered PHP
/// ancestor. `schedule:work` -> `cmd.exe` -> `schedule:run` is depth two;
/// scheduled artisan commands add one more layer.
const MAX_DESCENDANT_DEPTH: usize = 6;

/// Authorizes a process only when its live parent chain reaches a registered
/// helper-owned identity and that ancestor still matches its recorded PID,
/// image, start time and command line. The caller must be the same PHP image as
/// the ancestor, which permits the scheduler's per-minute `schedule:run` child
/// without admitting unrelated same-user processes.
pub fn evaluate_descendant(
    caller_sid: &[u8],
    current_sid: &[u8],
    registered: &[ProcessIdentity],
    caller_pid: u32,
    mut inspect: impl FnMut(u32) -> Result<LiveIdentity, InspectionError>,
) -> Result<CallerAuthorization, CallerAuthorizationError> {
    if !constant_time_eq(caller_sid, current_sid) {
        return Err(CallerAuthorizationError::SidValidation);
    }
    if registered.is_empty() {
        return Err(CallerAuthorizationError::IdentityMismatch);
    }
    let caller = match inspect(caller_pid) {
        Ok(live) => live,
        Err(InspectionError::NotFound) => return Err(CallerAuthorizationError::ProcessGone),
        Err(_) => return Err(CallerAuthorizationError::ProcessGone),
    };
    let shares_registered_image = registered
        .iter()
        .any(|identity| path_eq(&caller.executable_path, &identity.executable_path));
    if !shares_registered_image {
        return Err(CallerAuthorizationError::IdentityMismatch);
    }

    let mut parent_pid = caller.parent_pid;
    for _ in 0..MAX_DESCENDANT_DEPTH {
        if parent_pid == 0 {
            break;
        }
        if let Some(candidate) = registered
            .iter()
            .find(|identity| identity.pid == parent_pid)
        {
            let live = match inspect(parent_pid) {
                Ok(live) => live,
                Err(_) => return Err(CallerAuthorizationError::ProcessGone),
            };
            let ancestor_matches = live.pid == candidate.pid
                && path_eq(&live.executable_path, &candidate.executable_path)
                && live.start_filetime == candidate.start_filetime
                && live
                    .command_line_hash
                    .eq_ignore_ascii_case(&candidate.command_line_hash);
            if !ancestor_matches
                || caller.start_filetime <= candidate.start_filetime
                || !path_eq(&caller.executable_path, &candidate.executable_path)
            {
                return Err(CallerAuthorizationError::IdentityMismatch);
            }
            return Ok(CallerAuthorization::VerifiedDescendant);
        }
        parent_pid = match inspect(parent_pid) {
            Ok(live) => live.parent_pid,
            Err(_) => return Err(CallerAuthorizationError::ProcessGone),
        };
    }
    Err(CallerAuthorizationError::IdentityMismatch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::ServiceRole;

    fn identity() -> ProcessIdentity {
        ProcessIdentity::new(
            42,
            r"C:\Program Files\ApplyMate\app\backend\php.exe",
            123,
            &"ab".repeat(32),
            ServiceRole::LaravelListener,
            Some(8080),
            1,
            2,
        )
        .expect("identity")
    }

    fn live(pid: u32) -> crate::inspect::LiveIdentity {
        crate::inspect::LiveIdentity {
            pid,
            executable_path: r"C:\Program Files\ApplyMate\app\backend\php.exe".to_string(),
            start_filetime: 123,
            command_line_hash: "ab".repeat(32),
            parent_pid: 1,
        }
    }

    #[test]
    fn sid_validation_is_mandatory() {
        let result = evaluate(&[1, 2, 3], &[1, 2, 4], None, Ok(live(42)));
        assert_eq!(result, Err(CallerAuthorizationError::SidValidation));
    }

    #[test]
    fn matching_identity_is_verified() {
        let result = evaluate(&[1], &[1], Some(&identity()), Ok(live(42)));
        assert_eq!(result, Ok(CallerAuthorization::VerifiedProcess));
    }

    #[test]
    fn confirmed_mismatch_and_exit_fail_closed() {
        assert_eq!(
            evaluate(&[1], &[1], Some(&identity()), Ok(live(99))),
            Err(CallerAuthorizationError::IdentityMismatch)
        );
        assert_eq!(
            evaluate(
                &[1],
                &[1],
                Some(&identity()),
                Err(InspectionError::NotFound)
            ),
            Err(CallerAuthorizationError::ProcessGone)
        );
    }

    #[test]
    fn unavailable_identity_allows_sid_fallback() {
        assert_eq!(
            evaluate(&[1], &[1], None, Ok(live(42))),
            Ok(CallerAuthorization::SidFallback)
        );
        assert_eq!(
            evaluate(
                &[1],
                &[1],
                Some(&identity()),
                Err(InspectionError::AccessDenied)
            ),
            Ok(CallerAuthorization::SidFallback)
        );
    }

    fn php_identity(pid: u32, start: u64) -> ProcessIdentity {
        ProcessIdentity::new(
            pid,
            r"C:\Program Files\ApplyMate\runtime\php\php.exe",
            start,
            &"cd".repeat(32),
            ServiceRole::LaravelScheduler,
            None,
            1,
            2,
        )
        .expect("identity")
    }

    fn process(
        pid: u32,
        executable: &str,
        start: u64,
        hash: &str,
        parent_pid: u32,
    ) -> LiveIdentity {
        LiveIdentity {
            pid,
            executable_path: executable.to_string(),
            start_filetime: start,
            command_line_hash: hash.to_string(),
            parent_pid,
        }
    }

    const PHP: &str = r"C:\Program Files\ApplyMate\runtime\php\php.exe";
    const CMD: &str = r"C:\Windows\System32\cmd.exe";

    #[test]
    fn direct_child_of_registered_scheduler_is_verified() {
        let ancestor = php_identity(500, 100);
        let processes = [
            process(600, PHP, 200, &"11".repeat(32), 500),
            process(500, PHP, 100, &"cd".repeat(32), 1),
        ];
        let result = evaluate_descendant(&[1], &[1], &[ancestor], 600, |pid| {
            processes
                .iter()
                .find(|entry| entry.pid == pid)
                .cloned()
                .ok_or(InspectionError::NotFound)
        });
        assert_eq!(result, Ok(CallerAuthorization::VerifiedDescendant));
    }

    #[test]
    fn shell_wrapped_scheduler_child_is_verified() {
        let ancestor = php_identity(500, 100);
        let processes = [
            process(600, PHP, 200, &"11".repeat(32), 610),
            process(610, CMD, 150, &"22".repeat(32), 500),
            process(500, PHP, 100, &"cd".repeat(32), 1),
        ];
        let result = evaluate_descendant(&[1], &[1], &[ancestor], 600, |pid| {
            processes
                .iter()
                .find(|entry| entry.pid == pid)
                .cloned()
                .ok_or(InspectionError::NotFound)
        });
        assert_eq!(result, Ok(CallerAuthorization::VerifiedDescendant));
    }

    #[test]
    fn unrelated_same_user_process_is_rejected() {
        let ancestor = php_identity(500, 100);
        let processes = [
            process(600, PHP, 200, &"11".repeat(32), 610),
            process(610, CMD, 150, &"22".repeat(32), 701),
            process(701, r"C:\Windows\explorer.exe", 50, &"33".repeat(32), 0),
        ];
        let result = evaluate_descendant(&[1], &[1], &[ancestor], 600, |pid| {
            processes
                .iter()
                .find(|entry| entry.pid == pid)
                .cloned()
                .ok_or(InspectionError::NotFound)
        });
        assert_eq!(result, Err(CallerAuthorizationError::IdentityMismatch));
    }

    #[test]
    fn reused_ancestor_pid_is_rejected() {
        let ancestor = php_identity(500, 100);
        let processes = [
            process(600, PHP, 400, &"11".repeat(32), 500),
            process(500, PHP, 300, &"cd".repeat(32), 1),
        ];
        let result = evaluate_descendant(&[1], &[1], &[ancestor], 600, |pid| {
            processes
                .iter()
                .find(|entry| entry.pid == pid)
                .cloned()
                .ok_or(InspectionError::NotFound)
        });
        assert_eq!(result, Err(CallerAuthorizationError::IdentityMismatch));
    }

    #[test]
    fn descendant_with_foreign_executable_is_rejected() {
        let ancestor = php_identity(500, 100);
        let processes = [
            process(
                600,
                r"C:\Users\Admin\Downloads\unrelated.exe",
                200,
                &"11".repeat(32),
                500,
            ),
            process(500, PHP, 100, &"cd".repeat(32), 1),
        ];
        let result = evaluate_descendant(&[1], &[1], &[ancestor], 600, |pid| {
            processes
                .iter()
                .find(|entry| entry.pid == pid)
                .cloned()
                .ok_or(InspectionError::NotFound)
        });
        assert_eq!(result, Err(CallerAuthorizationError::IdentityMismatch));
    }

    #[test]
    fn migration_caller_uses_exact_identity_verification() {
        let migration = ProcessIdentity::new(
            731,
            PHP,
            456,
            &"cd".repeat(32),
            ServiceRole::Custom("migration_caller".to_string()),
            None,
            1,
            2,
        )
        .expect("migration identity");
        let live = crate::inspect::LiveIdentity {
            pid: 731,
            executable_path: PHP.to_string(),
            start_filetime: 456,
            command_line_hash: "CD".repeat(32),
            parent_pid: 1,
        };
        assert_eq!(
            evaluate(&[1], &[1], Some(&migration), Ok(live.clone())),
            Ok(CallerAuthorization::VerifiedProcess)
        );
        let unrelated = crate::inspect::LiveIdentity {
            pid: 999,
            ..live.clone()
        };
        assert_eq!(
            evaluate(&[1], &[1], Some(&migration), Ok(unrelated)),
            Err(CallerAuthorizationError::IdentityMismatch)
        );
        assert_eq!(
            evaluate(&[2], &[1], Some(&migration), Ok(live)),
            Err(CallerAuthorizationError::SidValidation)
        );
    }

    #[test]
    fn descendant_sid_and_inspection_fail_closed() {
        let ancestor = php_identity(500, 100);
        assert_eq!(
            evaluate_descendant(&[1], &[2], &[ancestor.clone()], 600, |_| {
                Err(InspectionError::AccessDenied)
            }),
            Err(CallerAuthorizationError::SidValidation)
        );
        assert_eq!(
            evaluate_descendant(&[1], &[1], &[ancestor], 600, |_| {
                Err(InspectionError::AccessDenied)
            }),
            Err(CallerAuthorizationError::ProcessGone)
        );
    }
}
