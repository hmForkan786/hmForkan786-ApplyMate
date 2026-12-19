//! Strict server-side caller authorization for the Runtime Manager control pipe.
//!
//! The control pipe has no registered caller process identity, unlike the
//! dedicated APP_KEY pipe. It therefore requires all of the following for every
//! connection, before any IPC command is parsed or dispatched:
//!
//! * a kernel-reported client PID from the connected named pipe;
//! * a live process inspection for that PID (process exit is not tolerated);
//! * a token-derived caller SID matching the helper's explicitly authorized SID;
//! * a second PID/identity sample that agrees with the first, so process-exit
//!   and PID-reuse races fail closed.
//!
//! No identity value supplied by the client is trusted. This module never
//! terminates or modifies a process; it only performs read-only inspection.

use crate::auth::constant_time_eq;
use crate::inspect::{inspect_process, InspectionError, LiveIdentity};
use crate::win::{self, OwnedHandle};

/// Successful strict authorization of one control-pipe connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlCallerVerified;

/// Explicit, fail-closed authorization failures.
///
/// All variants return the same client-visible code so a caller cannot probe
/// which identity check failed. The reason is logged locally without secrets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlCallerError {
    ClientPidUnavailable,
    ClientSidUnavailable,
    SidMismatch,
    ProcessExited,
    ProcessInspectionFailed,
    IdentityMismatch,
    PidReuse,
}

impl ControlCallerError {
    pub fn code(self) -> &'static str {
        "CALLER_UNAUTHORIZED"
    }

    pub fn reason(self) -> &'static str {
        match self {
            Self::ClientPidUnavailable => "client_pid_unavailable",
            Self::ClientSidUnavailable => "client_sid_unavailable",
            Self::SidMismatch => "authorized_sid_mismatch",
            Self::ProcessExited => "caller_process_exited",
            Self::ProcessInspectionFailed => "caller_inspection_unavailable",
            Self::IdentityMismatch => "caller_identity_mismatch",
            Self::PidReuse => "caller_pid_reuse",
        }
    }
}

/// Source of the kernel-reported client PID. Test doubles implement this trait.
pub trait ClientIdentitySource {
    fn client_pid(&self) -> Result<u32, String>;
}

/// Production source backed by a connected named-pipe server instance.
pub struct NamedPipeClientIdentitySource<'a> {
    handle: &'a OwnedHandle,
}

impl<'a> NamedPipeClientIdentitySource<'a> {
    pub fn new(handle: &'a OwnedHandle) -> Self {
        Self { handle }
    }
}

impl ClientIdentitySource for NamedPipeClientIdentitySource<'_> {
    fn client_pid(&self) -> Result<u32, String> {
        win::named_pipe_client_pid(self.handle)
    }
}

/// Strict control-pipe caller authorizer seam.
pub trait ControlCallerAuthorizer {
    fn authorize(
        &self,
        source: &dyn ClientIdentitySource,
        authorized_sid: &[u8],
    ) -> Result<ControlCallerVerified, ControlCallerError>;
}

/// Production authorizer using `GetNamedPipeClientProcessId`, limited process
/// inspection, and `TOKEN_QUERY` SID extraction only.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemControlCallerAuthorizer;

impl ControlCallerAuthorizer for SystemControlCallerAuthorizer {
    fn authorize(
        &self,
        source: &dyn ClientIdentitySource,
        authorized_sid: &[u8],
    ) -> Result<ControlCallerVerified, ControlCallerError> {
        let first_pid = source.client_pid().map_err(|_| {
            log_local("client_pid_unavailable");
            ControlCallerError::ClientPidUnavailable
        })?;
        let first = capture(first_pid)?;

        let second_pid = source.client_pid().map_err(|_| {
            log_local("client_pid_unavailable");
            ControlCallerError::ClientPidUnavailable
        })?;
        let second = capture(second_pid)?;

        evaluate(&first, &second, authorized_sid)
    }
}

/// One read-only identity sample for a kernel-reported client PID.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CallerSnapshot {
    pid: u32,
    sid: Vec<u8>,
    live: LiveIdentity,
}

/// Captures PID, token SID and live process identity for one sample.
///
/// `capture_with` is the pure seam used by offline tests; it accepts the two
/// read-only results so failure modes can be simulated without a live process.
fn capture(pid: u32) -> Result<CallerSnapshot, ControlCallerError> {
    capture_with(
        pid,
        inspect_process(pid),
        win::process_user_sid(pid).map_err(|_| ()),
    )
}

fn capture_with(
    pid: u32,
    inspection: Result<LiveIdentity, InspectionError>,
    sid: Result<Vec<u8>, ()>,
) -> Result<CallerSnapshot, ControlCallerError> {
    if pid == 0 {
        return Err(ControlCallerError::ClientPidUnavailable);
    }
    let live = inspection.map_err(map_inspection_error)?;
    if live.pid != pid {
        return Err(ControlCallerError::IdentityMismatch);
    }
    let sid = sid.map_err(|_| {
        log_local("client_sid_unavailable");
        ControlCallerError::ClientSidUnavailable
    })?;
    if sid.is_empty() {
        return Err(ControlCallerError::ClientSidUnavailable);
    }
    Ok(CallerSnapshot { pid, sid, live })
}

fn map_inspection_error(error: InspectionError) -> ControlCallerError {
    match error {
        InspectionError::NotFound => {
            log_local("caller_process_exited");
            ControlCallerError::ProcessExited
        }
        InspectionError::AccessDenied | InspectionError::InspectionFailed(_) => {
            log_local("caller_inspection_unavailable");
            ControlCallerError::ProcessInspectionFailed
        }
    }
}

/// Pure, fail-closed decision over two identity samples.
fn evaluate(
    first: &CallerSnapshot,
    second: &CallerSnapshot,
    authorized_sid: &[u8],
) -> Result<ControlCallerVerified, ControlCallerError> {
    if first.pid == 0 || second.pid == 0 || first.pid != second.pid {
        return Err(ControlCallerError::PidReuse);
    }
    if !constant_time_eq(&first.sid, authorized_sid)
        || !constant_time_eq(&second.sid, authorized_sid)
        || !constant_time_eq(&first.sid, &second.sid)
    {
        return Err(ControlCallerError::SidMismatch);
    }
    if first.live != second.live {
        return Err(ControlCallerError::PidReuse);
    }
    Ok(ControlCallerVerified)
}

fn log_local(reason: &str) {
    eprintln!(
        "control_pipe_auth reason={} (no identity values logged)",
        reason
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(pid: u32) -> LiveIdentity {
        LiveIdentity {
            pid,
            executable_path:
                r"C:\ApplyMate-Integration-Test\install\ApplyMate.RuntimeManager.R11.exe"
                    .to_string(),
            start_filetime: 1337,
            command_line_hash: "ab".repeat(32),
            parent_pid: 7,
        }
    }

    fn snapshot(pid: u32, sid: &[u8]) -> CallerSnapshot {
        CallerSnapshot {
            pid,
            sid: sid.to_vec(),
            live: live(pid),
        }
    }

    struct ScriptedSource {
        pids: Vec<Result<u32, String>>,
        index: std::sync::Mutex<usize>,
    }

    impl ScriptedSource {
        fn new(pids: Vec<Result<u32, String>>) -> Self {
            Self {
                pids,
                index: std::sync::Mutex::new(0),
            }
        }
    }

    impl ClientIdentitySource for ScriptedSource {
        fn client_pid(&self) -> Result<u32, String> {
            let mut index = self.index.lock().expect("script index");
            let value = self
                .pids
                .get(*index)
                .cloned()
                .unwrap_or_else(|| Err("script exhausted".to_string()));
            *index += 1;
            value
        }
    }

    fn authorized_sid() -> Vec<u8> {
        vec![1, 2, 3, 4, 5]
    }

    #[test]
    fn authorized_pid_and_sid_are_verified() {
        let sid = authorized_sid();
        let result = evaluate(&snapshot(42, &sid), &snapshot(42, &sid), &sid);
        assert_eq!(result, Ok(ControlCallerVerified));
    }

    #[test]
    fn unauthorized_sid_is_rejected() {
        let sid = authorized_sid();
        let result = evaluate(&snapshot(42, &[9, 9, 9]), &snapshot(42, &[9, 9, 9]), &sid);
        assert_eq!(result, Err(ControlCallerError::SidMismatch));
    }

    #[test]
    fn invalid_or_unavailable_client_pid_is_rejected() {
        assert_eq!(
            capture_with(0, Ok(live(0)), Ok(authorized_sid())),
            Err(ControlCallerError::ClientPidUnavailable)
        );
        let source = ScriptedSource::new(vec![Err("api failure".to_string())]);
        assert_eq!(
            SystemControlCallerAuthorizer.authorize(&source, &authorized_sid()),
            Err(ControlCallerError::ClientPidUnavailable)
        );
    }

    #[test]
    fn process_exit_during_verification_is_rejected() {
        let error =
            capture_with(42, Err(InspectionError::NotFound), Ok(authorized_sid())).unwrap_err();
        assert_eq!(error, ControlCallerError::ProcessExited);
    }

    #[test]
    fn pid_reuse_or_identity_mismatch_is_rejected() {
        let sid = authorized_sid();
        let reused = evaluate(&snapshot(42, &sid), &snapshot(99, &sid), &sid);
        assert_eq!(reused, Err(ControlCallerError::PidReuse));

        let mut changed = snapshot(42, &sid);
        changed.live.start_filetime += 1;
        let changed = evaluate(&snapshot(42, &sid), &changed, &sid);
        assert_eq!(changed, Err(ControlCallerError::PidReuse));

        let mismatched = capture_with(42, Ok(live(99)), Ok(sid.clone()));
        assert_eq!(mismatched, Err(ControlCallerError::IdentityMismatch));
    }

    #[test]
    fn token_access_failure_fails_closed() {
        let error = capture_with(42, Ok(live(42)), Err(())).unwrap_err();
        assert_eq!(error, ControlCallerError::ClientSidUnavailable);
    }

    #[test]
    fn sid_extraction_failure_fails_closed() {
        let error = capture_with(42, Ok(live(42)), Ok(Vec::new())).unwrap_err();
        assert_eq!(error, ControlCallerError::ClientSidUnavailable);
    }

    #[test]
    fn inspection_unavailability_fails_closed() {
        let error =
            capture_with(42, Err(InspectionError::AccessDenied), Ok(authorized_sid())).unwrap_err();
        assert_eq!(error, ControlCallerError::ProcessInspectionFailed);
    }

    #[test]
    fn client_visible_code_is_generic_and_reason_is_stable() {
        for error in [
            ControlCallerError::ClientPidUnavailable,
            ControlCallerError::ClientSidUnavailable,
            ControlCallerError::SidMismatch,
            ControlCallerError::ProcessExited,
            ControlCallerError::ProcessInspectionFailed,
            ControlCallerError::IdentityMismatch,
            ControlCallerError::PidReuse,
        ] {
            assert_eq!(error.code(), "CALLER_UNAUTHORIZED");
            assert!(!error.reason().is_empty());
        }
    }
}
