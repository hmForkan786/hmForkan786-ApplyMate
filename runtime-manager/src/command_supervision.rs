//! Command-based process supervision inside the existing Runtime Manager.
//!
//! This module does not create a second process manager. It reuses the one
//! launcher, identity registry, Job Object and quarantine registry owned by the
//! helper. It only adds the lifecycle behaviour required by long-lived Laravel
//! commands: unexpected-exit detection, bounded restart, identity-verified
//! graceful shutdown, and truthful runtime state.

use std::path::PathBuf;
use std::process::Child;
use std::thread;
use std::time::{Duration, Instant};

use crate::activity::{ActivitySnapshot, ActivitySource};
use crate::identity::ProcessIdentity;
use crate::job_object::JobAssigner;
use crate::logging;
use crate::port_alloc::ServiceRole;
use crate::quarantine::{QuarantineSink, QuarantineState, QuarantinedChild};
use crate::service_spec::ServiceSpec;
use crate::start_lifecycle::{identity_role, IdentityGate, ProcessLauncher};

pub const DEFAULT_MONITOR_INTERVAL_MS: u64 = 1_000;
pub const DEFAULT_STOP_TIMEOUT_MS: u64 = 5_000;
pub const DEFAULT_MAX_RESTARTS: u32 = 2;

/// Process-level state of one supervised command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandRuntimeState {
    Starting,
    Running,
    Restarting,
    UnexpectedExit,
    Degraded,
    Stopping,
    Stopped,
    Failed,
}

impl CommandRuntimeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Restarting => "restarting",
            Self::UnexpectedExit => "unexpected_exit",
            Self::Degraded => "degraded",
            Self::Stopping => "stopping",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }

    /// Application-level readiness is never inferred from a live command.
    pub fn ready(self) -> bool {
        false
    }
}

/// Outcome of the most recent shutdown attempt for one supervised command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandShutdownResult {
    NotAttempted,
    Graceful,
    Forced,
    BlockedActivity,
    IdentityUnverified,
    Failed,
}

impl CommandShutdownResult {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAttempted => "not_attempted",
            Self::Graceful => "graceful",
            Self::Forced => "forced",
            Self::BlockedActivity => "blocked_activity",
            Self::IdentityUnverified => "identity_unverified",
            Self::Failed => "failed",
        }
    }
}

fn optional_json_string(value: Option<&'static str>) -> String {
    match value {
        Some(value) => format!("\"{}\"", value),
        None => "null".to_string(),
    }
}

fn identity_verification_label(
    result: &crate::process_registry::VerificationResult,
) -> &'static str {
    use crate::process_registry::VerificationResult as V;

    match result {
        V::Verified { .. } => "verified",
        V::NotRegistered { .. } => "unknown",
        V::Stale { .. } => "stale",
        V::Mismatched { .. } => "mismatched",
        V::Ambiguous { .. } => "ambiguous",
    }
}

/// Identifier-free runtime snapshot suitable for IPC status JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandStatus {
    pub role: ServiceRole,
    pub service: &'static str,
    pub state: CommandRuntimeState,
    /// Number of bounded restarts already consumed by this process generation.
    pub restarts: u32,
    /// Monotonically increasing generation of the owned child process.
    pub generation: u64,
    /// Fresh identity verification state; never a PID, path, hash or timestamp.
    pub identity_verification: &'static str,
    /// Failure code when this command generation could not start.
    pub startup_failure: Option<&'static str>,
    /// Number of exits the supervisor had to observe and handle.
    pub unexpected_exits: u32,
    pub shutdown_result: CommandShutdownResult,
    /// Safe reason code for a blocked, unverified or incomplete shutdown.
    pub shutdown_reason: Option<&'static str>,
}

impl CommandStatus {
    pub fn to_json(&self) -> String {
        format!(
            concat!(
                "{{\"role\":\"{}\",\"service\":\"{}\",\"state\":\"{}\",\"restarts\":{},",
                "\"generation\":{},\"ready\":{},\"identity_verification\":\"{}\",",
                "\"startup_failure\":{},\"unexpected_exits\":{},",
                "\"shutdown_result\":\"{}\",\"shutdown_reason\":{}}}"
            ),
            self.role.as_str(),
            self.service,
            self.state.as_str(),
            self.restarts,
            self.generation,
            self.state.ready(),
            self.identity_verification,
            optional_json_string(self.startup_failure),
            self.unexpected_exits,
            self.shutdown_result.as_str(),
            optional_json_string(self.shutdown_reason)
        )
    }
}

/// One helper-owned command process and everything needed to restart or stop it
/// safely. Identity values are held in memory and never serialised.
pub struct SupervisedCommand {
    pub role: ServiceRole,
    pub service: &'static str,
    pub spec: ServiceSpec,
    pub identity: ProcessIdentity,
    pub child: Option<Child>,
    pub state: CommandRuntimeState,
    pub restarts: u32,
    pub generation: u64,
    pub identity_verification: &'static str,
    pub startup_failure: Option<&'static str>,
    pub unexpected_exits: u32,
    pub shutdown_result: CommandShutdownResult,
    pub shutdown_reason: Option<&'static str>,
    /// Controlled test seam for simulating an exited child without spawning a
    /// protected or unrelated process. Production always leaves this false.
    pub forced_exit: bool,
}

impl SupervisedCommand {
    pub fn new(
        role: ServiceRole,
        service: &'static str,
        spec: ServiceSpec,
        identity: ProcessIdentity,
        child: Option<Child>,
        generation: u64,
    ) -> Self {
        Self {
            role,
            service,
            spec,
            identity,
            child,
            state: CommandRuntimeState::Running,
            restarts: 0,
            generation,
            identity_verification: "verified",
            startup_failure: None,
            unexpected_exits: 0,
            shutdown_result: CommandShutdownResult::NotAttempted,
            shutdown_reason: None,
            forced_exit: false,
        }
    }

    /// Records a truthful failure code for a command generation that could not
    /// be established. The caller must not present the child as running.
    pub fn with_startup_failure(mut self, code: &'static str) -> Self {
        self.startup_failure = Some(code);
        self.state = CommandRuntimeState::Failed;
        self
    }

    pub fn snapshot(&self) -> CommandStatus {
        CommandStatus {
            role: self.role,
            service: self.service,
            state: self.state,
            restarts: self.restarts,
            generation: self.generation,
            identity_verification: self.identity_verification,
            startup_failure: self.startup_failure,
            unexpected_exits: self.unexpected_exits,
            shutdown_result: self.shutdown_result,
            shutdown_reason: self.shutdown_reason,
        }
    }
}

/// Bounded supervisor using the helper's existing seams. Every restart is
/// assigned to the same Job Object and identity registry as the original child.
pub struct CommandSupervisor<L: ProcessLauncher, G: IdentityGate, J: JobAssigner, Q: QuarantineSink>
{
    launcher: L,
    gate: G,
    job: J,
    quarantine: Q,
    max_restarts: u32,
    stop_timeout_ms: u64,
    log_path: PathBuf,
}

impl<L: ProcessLauncher, G: IdentityGate, J: JobAssigner, Q: QuarantineSink>
    CommandSupervisor<L, G, J, Q>
{
    pub fn new(launcher: L, gate: G, job: J, quarantine: Q, log_path: PathBuf) -> Self {
        Self {
            launcher,
            gate,
            job,
            quarantine,
            max_restarts: DEFAULT_MAX_RESTARTS,
            stop_timeout_ms: DEFAULT_STOP_TIMEOUT_MS,
            log_path,
        }
    }

    pub fn with_limits(mut self, max_restarts: u32, stop_timeout_ms: u64) -> Self {
        self.max_restarts = max_restarts;
        self.stop_timeout_ms = stop_timeout_ms;
        self
    }

    fn log(&self, level: &str, event: &str, command: &SupervisedCommand, code: &str) {
        logging::log(
            &self.log_path,
            level,
            event,
            &crate::start_lifecycle::lifecycle_log_fields(command.service, code, ""),
        );
    }

    /// Checks every command once. An exited or unidentifiable child is never
    /// trusted; it is either restarted within the bound or marked degraded.
    pub fn monitor_once(&self, commands: &mut [SupervisedCommand]) -> Vec<CommandStatus> {
        for command in commands.iter_mut() {
            let exited = command.forced_exit
                || command
                    .child
                    .as_mut()
                    .map(|child| !matches!(child.try_wait(), Ok(None)))
                    .unwrap_or(false);
            if exited && matches!(command.state, CommandRuntimeState::Running) {
                self.log(
                    "WARN",
                    "command_unexpected_exit",
                    command,
                    "unexpected_exit",
                );
                command.unexpected_exits += 1;
                command.state = CommandRuntimeState::UnexpectedExit;
                if command.restarts < self.max_restarts && self.restart(command).is_ok() {
                    self.log("INFO", "command_restarted", command, "bounded_restart");
                } else {
                    command.state = CommandRuntimeState::Degraded;
                    self.log(
                        "WARN",
                        "command_restart_exhausted",
                        command,
                        "restart_limit_reached",
                    );
                }
            }
        }
        commands.iter().map(SupervisedCommand::snapshot).collect()
    }

    fn restart(&self, command: &mut SupervisedCommand) -> Result<(), RestartError> {
        command.state = CommandRuntimeState::Restarting;
        let mut launched = self.launcher.launch(&command.spec).map_err(|_| {
            command.startup_failure = Some("restart_launch_failed");
            RestartError::Launch
        })?;
        if !launched.identity_captured {
            let code = launched
                .identity_failure
                .unwrap_or("identity_capture_failed");
            let handle = launched.process_handle();
            let child = launched.child.take();
            self.quarantine.quarantine(
                QuarantinedChild {
                    service: command.service,
                    pid: launched.pid,
                    executable_path: launched.executable_path.clone(),
                    start_filetime: launched.start_filetime,
                    state: QuarantineState::IdentityUnknown,
                    code,
                    observed_unix_ms: crate::auth::now_unix_ms(),
                },
                child,
                handle,
            );
            command.startup_failure = Some(code);
            command.state = CommandRuntimeState::Failed;
            return Err(RestartError::Identity);
        }
        let handle = launched.process_handle().ok_or_else(|| {
            command.startup_failure = Some("restart_handle_invalid");
            RestartError::InvalidHandle
        })?;
        self.job.assign_process(handle).map_err(|_| {
            command.startup_failure = Some("restart_job_assignment_failed");
            RestartError::JobAssignment
        })?;
        let identity = ProcessIdentity::new(
            launched.pid,
            &launched.executable_path,
            launched.start_filetime,
            &launched.command_line_hash,
            identity_role(command.role),
            None,
            launched.parent_pid,
            crate::auth::now_unix_ms(),
        )
        .map_err(|_| {
            command.startup_failure = Some("restart_identity_invalid");
            RestartError::Identity
        })?;
        match self.gate.registered_identity(identity_role(command.role)) {
            Some(existing) => self.gate.replace(existing, identity.clone()).map_err(|_| {
                command.startup_failure = Some("restart_identity_registration_failed");
                RestartError::Identity
            })?,
            None => self.gate.register(identity.clone()).map_err(|_| {
                command.startup_failure = Some("restart_identity_registration_failed");
                RestartError::Identity
            })?,
        }
        let verification = self.gate.verify(identity_role(command.role));
        command.identity_verification = identity_verification_label(&verification);
        if !verification.is_verified() {
            command.startup_failure = Some("restart_identity_verification_failed");
            command.state = CommandRuntimeState::Failed;
            return Err(RestartError::Identity);
        }
        command.child = launched.child;
        command.identity = identity;
        command.restarts += 1;
        command.generation += 1;
        command.startup_failure = None;
        command.shutdown_result = CommandShutdownResult::NotAttempted;
        command.shutdown_reason = None;
        command.forced_exit = false;
        command.state = CommandRuntimeState::Running;
        Ok(())
    }

    /// Activity-gated, identity-verified graceful shutdown.
    ///
    /// An unknown or active queue/scheduler source blocks the corresponding
    /// signal entirely. No identity, no signal; an unverifiable activity source
    /// is never treated as an idle command.
    pub fn stop_all(
        &self,
        activity: &dyn ActivitySource,
        commands: &mut [SupervisedCommand],
    ) -> Vec<CommandStatus> {
        let snapshot = match activity.observe() {
            Ok(observations) => ActivitySnapshot { observations },
            Err(error) => {
                for command in commands.iter_mut() {
                    let verification = self.gate.verify(identity_role(command.role));
                    command.identity_verification = identity_verification_label(&verification);
                    command.state = CommandRuntimeState::Degraded;
                    command.shutdown_result = CommandShutdownResult::BlockedActivity;
                    command.shutdown_reason = Some(error.code());
                }
                return commands.iter().map(SupervisedCommand::snapshot).collect();
            }
        };

        for command in commands.iter_mut() {
            let verification = self.gate.verify(identity_role(command.role));
            command.identity_verification = identity_verification_label(&verification);

            // Activity is checked before the identity gate so that an active
            // job can never be interrupted, even by an otherwise valid signal.
            if let Err(reasons) = snapshot.command_activity_clear(command.role) {
                command.state = CommandRuntimeState::Degraded;
                command.shutdown_result = CommandShutdownResult::BlockedActivity;
                command.shutdown_reason = reasons.first().copied();
                continue;
            }
            if !verification.is_verified() {
                // No identity, no signal. A skipped stop is not a successful
                // stop and must never be reported as one.
                command.state = CommandRuntimeState::Degraded;
                command.shutdown_result = CommandShutdownResult::IdentityUnverified;
                command.shutdown_reason = Some("identity_unverified");
                continue;
            }

            command.state = CommandRuntimeState::Stopping;
            let mut exited = true;
            let mut forced = false;
            if let Some(child) = command.child.as_mut() {
                let pid = child.id();
                // SAFETY: the command was launched with CREATE_NEW_PROCESS_GROUP,
                // so its PID is the process group targeted by this event.
                unsafe {
                    windows_sys::Win32::System::Console::GenerateConsoleCtrlEvent(1, pid);
                }
                let deadline = Instant::now() + Duration::from_millis(self.stop_timeout_ms);
                while Instant::now() < deadline {
                    if !matches!(child.try_wait(), Ok(None)) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                // Forced termination is permitted only after the graceful
                // window and only while the exact recorded identity verifies.
                if matches!(child.try_wait(), Ok(None)) {
                    let recheck = self.gate.verify(identity_role(command.role));
                    command.identity_verification = identity_verification_label(&recheck);
                    if recheck.is_verified() {
                        let _ = child.kill();
                        let _ = child.wait();
                        forced = true;
                    }
                }
                exited = !matches!(child.try_wait(), Ok(None));
            }
            command.shutdown_result = if !exited {
                CommandShutdownResult::Failed
            } else if forced {
                CommandShutdownResult::Forced
            } else {
                CommandShutdownResult::Graceful
            };
            command.shutdown_reason = if exited {
                None
            } else {
                Some("shutdown_timeout")
            };
            command.state = if exited {
                CommandRuntimeState::Stopped
            } else {
                CommandRuntimeState::Degraded
            };
        }
        commands.iter().map(SupervisedCommand::snapshot).collect()
    }
}

/// Identifier-free snapshots of command processes. This is a stateless reader,
/// not a second lifecycle owner.
pub fn command_snapshots(commands: &[SupervisedCommand]) -> Vec<CommandStatus> {
    commands.iter().map(SupervisedCommand::snapshot).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RestartError {
    Launch,
    Identity,
    InvalidHandle,
    JobAssignment,
}

/// Indefinite monitor loop used by the helper. The stop flag is set by the
/// authenticated Stop command; no process is touched after that point.
pub fn monitor_loop<L, G, J, Q>(
    supervisor: &CommandSupervisor<L, G, J, Q>,
    commands: &std::sync::Arc<std::sync::Mutex<Vec<SupervisedCommand>>>,
    statuses: &std::sync::Arc<std::sync::Mutex<Vec<CommandStatus>>>,
    stop: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    interval_ms: u64,
) where
    L: ProcessLauncher,
    G: IdentityGate,
    J: JobAssigner,
    Q: QuarantineSink,
{
    use std::sync::atomic::Ordering;

    while !stop.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(interval_ms));
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let Ok(mut guarded) = commands.lock() else {
            break;
        };
        let next = supervisor.monitor_once(&mut guarded);
        drop(guarded);
        if let Ok(mut sink) = statuses.lock() {
            *sink = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{ActivityError, ActivityObservation};
    use crate::identity::ServiceRole as IdentityRole;
    use crate::inspect::{InspectionError, LiveIdentity};
    use crate::job_object::{JobObjectError, RawProcessHandle};
    use crate::port::{ListenerInfo, PortInspectionError};
    use crate::process_registry::{
        ListenerInspector, ProcessInspector, ProcessRegistry, VerificationResult,
    };
    use crate::quarantine::{QuarantineSink, QuarantineSnapshot};
    use crate::service_spec::{EnvVar, ServiceKind};
    use crate::start_lifecycle::{LaunchFailure, LaunchedProcess};
    use std::net::{IpAddr, Ipv4Addr};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    const HASH: &str = "abababababababababababababababababababababababababababababababab";
    const PATH: &str = r"C:\Program Files\ApplyMate\runtime\php\php.exe";

    fn spec(role: ServiceRole, service: &'static str) -> ServiceSpec {
        ServiceSpec {
            kind: match role {
                ServiceRole::QueueWorker => ServiceKind::QueueWorker,
                _ => ServiceKind::Scheduler,
            },
            role,
            executable: PathBuf::from(PATH),
            working_directory: PathBuf::from(r"C:\Program Files\ApplyMate\backend"),
            arguments: vec!["artisan".into(), service.into()],
            environment: vec![EnvVar::new("APPLYMATE_STATE_DIR", r"C:\state").unwrap()],
            expected_port: 0,
            bind_address: IpAddr::V4(Ipv4Addr::LOCALHOST),
        }
    }

    fn identity(role: IdentityRole, pid: u32) -> ProcessIdentity {
        ProcessIdentity::new(
            pid,
            PATH,
            134_000_000_000_000_000,
            HASH,
            role,
            None,
            4,
            1_700_000_000_000,
        )
        .unwrap()
    }

    struct MockLauncher {
        calls: Arc<AtomicUsize>,
        identity_captured: bool,
    }

    impl ProcessLauncher for MockLauncher {
        fn launch(&self, _spec: &ServiceSpec) -> Result<LaunchedProcess, LaunchFailure> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(LaunchedProcess {
                pid: 900 + self.calls.load(Ordering::SeqCst) as u32,
                executable_path: PATH.to_string(),
                start_filetime: 134_000_000_000_000_000,
                command_line_hash: HASH.to_string(),
                parent_pid: 4,
                child: None,
                synthetic_handle: Some(42),
                identity_captured: self.identity_captured,
                identity_failure: if self.identity_captured {
                    None
                } else {
                    Some("live_inspection_failed")
                },
                forced_exit: false,
            })
        }
    }

    struct MockInspector;
    impl ProcessInspector for MockInspector {
        fn inspect(&self, pid: u32) -> Result<LiveIdentity, InspectionError> {
            Ok(LiveIdentity {
                pid,
                executable_path: PATH.to_string(),
                start_filetime: 134_000_000_000_000_000,
                command_line_hash: HASH.to_string(),
                parent_pid: 4,
            })
        }
    }

    struct NoListeners;
    impl ListenerInspector for NoListeners {
        fn listeners(&self, _port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            Ok(Vec::new())
        }
    }

    struct RecordingJob(Arc<AtomicUsize>);
    impl JobAssigner for RecordingJob {
        fn assign_process(&self, _process: RawProcessHandle) -> Result<(), JobObjectError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[derive(Default)]
    struct NoQuarantine;
    impl QuarantineSink for NoQuarantine {
        fn quarantine(
            &self,
            _record: QuarantinedChild,
            _child: Option<Child>,
            _handle: Option<RawProcessHandle>,
        ) {
        }
        fn blocks_service(&self, _service: &str) -> bool {
            false
        }
        fn snapshot(&self) -> Vec<QuarantineSnapshot> {
            Vec::new()
        }
    }

    struct StaticActivity(Vec<ActivityObservation>);
    impl ActivitySource for StaticActivity {
        fn observe(&self) -> Result<Vec<ActivityObservation>, ActivityError> {
            Ok(self.0.clone())
        }
    }

    fn clear_activity() -> StaticActivity {
        StaticActivity(vec![
            ActivityObservation::queue("queue", 0),
            ActivityObservation::scheduler("scheduler", 0),
        ])
    }

    fn supervisor(
        launcher: MockLauncher,
        gate: Arc<ProcessRegistry<MockInspector, NoListeners>>,
        job_calls: Arc<AtomicUsize>,
    ) -> CommandSupervisor<
        MockLauncher,
        Arc<ProcessRegistry<MockInspector, NoListeners>>,
        RecordingJob,
        NoQuarantine,
    > {
        CommandSupervisor::new(
            launcher,
            gate,
            RecordingJob(job_calls),
            NoQuarantine,
            PathBuf::from(r"C:\state\runtime.log"),
        )
        .with_limits(2, 50)
    }

    fn registered_command(
        role: ServiceRole,
        service: &'static str,
        pid: u32,
        gate: &Arc<ProcessRegistry<MockInspector, NoListeners>>,
    ) -> SupervisedCommand {
        let id = identity(identity_role(role), pid);
        gate.register(id.clone()).unwrap();
        SupervisedCommand::new(role, service, spec(role, service), id, None, 1)
    }

    #[test]
    fn unexpected_exit_is_restarted_within_the_bound() {
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let job_calls = Arc::new(AtomicUsize::new(0));
        let launch_calls = Arc::new(AtomicUsize::new(0));
        let sup = supervisor(
            MockLauncher {
                calls: launch_calls.clone(),
                identity_captured: true,
            },
            gate.clone(),
            job_calls.clone(),
        );
        let mut command = registered_command(ServiceRole::QueueWorker, "queue-worker", 900, &gate);
        command.forced_exit = true;

        let statuses = sup.monitor_once(std::slice::from_mut(&mut command));

        assert_eq!(statuses[0].state, CommandRuntimeState::Running);
        assert_eq!(statuses[0].restarts, 1);
        assert_eq!(statuses[0].generation, 2);
        assert_eq!(launch_calls.load(Ordering::SeqCst), 1);
        assert_eq!(job_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            gate.registration_state(IdentityRole::LaravelQueue),
            crate::process_registry::RegistrationState::Registered
        );
    }

    #[test]
    fn restart_is_bounded_and_failure_is_degraded() {
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let job_calls = Arc::new(AtomicUsize::new(0));
        let launch_calls = Arc::new(AtomicUsize::new(0));
        let sup = supervisor(
            MockLauncher {
                calls: launch_calls.clone(),
                identity_captured: true,
            },
            gate,
            job_calls,
        );
        let mut command = SupervisedCommand::new(
            ServiceRole::Scheduler,
            "scheduler",
            spec(ServiceRole::Scheduler, "scheduler"),
            identity(IdentityRole::LaravelScheduler, 901),
            None,
            1,
        );
        command.forced_exit = true;
        sup.monitor_once(std::slice::from_mut(&mut command));
        command.forced_exit = true;
        sup.monitor_once(std::slice::from_mut(&mut command));
        command.forced_exit = true;
        let statuses = sup.monitor_once(std::slice::from_mut(&mut command));

        assert_eq!(statuses[0].state, CommandRuntimeState::Degraded);
        assert_eq!(statuses[0].restarts, 2);
        assert_eq!(launch_calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn graceful_stop_revalidates_identity_and_reports_stopped() {
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let sup = supervisor(
            MockLauncher {
                calls: Arc::new(AtomicUsize::new(0)),
                identity_captured: true,
            },
            gate.clone(),
            Arc::new(AtomicUsize::new(0)),
        );
        let mut command = registered_command(ServiceRole::QueueWorker, "queue-worker", 902, &gate);
        let statuses = sup.stop_all(&clear_activity(), std::slice::from_mut(&mut command));

        assert_eq!(statuses[0].state, CommandRuntimeState::Stopped);
        assert!(!statuses[0].state.ready());
        assert_eq!(command.state, CommandRuntimeState::Stopped);
    }

    #[test]
    fn disposable_child_is_stopped_with_real_process_handle() {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

        // A short-lived, loopback-only child. No protected installation, port,
        // service or unrelated process is touched. Its identity is supplied by
        // the mock inspector, so this test exercises real liveness without
        // depending on production live inspection.
        let child = std::process::Command::new("cmd.exe")
            .args(["/C", "ping -n 30 127.0.0.1 >nul"])
            .creation_flags(CREATE_NEW_PROCESS_GROUP)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("disposable child");
        let pid = child.id();

        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let id = identity(IdentityRole::LaravelQueue, pid);
        gate.register(id.clone())
            .expect("register disposable child");
        let mut command = SupervisedCommand::new(
            ServiceRole::QueueWorker,
            "queue-worker",
            spec(ServiceRole::QueueWorker, "queue-worker"),
            id,
            Some(child),
            1,
        );
        let sup = supervisor(
            MockLauncher {
                calls: Arc::new(AtomicUsize::new(0)),
                identity_captured: true,
            },
            gate,
            Arc::new(AtomicUsize::new(0)),
        )
        .with_limits(0, 200);

        let statuses = sup.stop_all(&clear_activity(), std::slice::from_mut(&mut command));

        assert_eq!(statuses[0].state, CommandRuntimeState::Stopped);
        assert!(command
            .child
            .as_mut()
            .expect("owned child")
            .try_wait()
            .expect("wait")
            .is_some());
    }

    #[test]
    fn command_shutdown_runs_scheduler_before_queue_worker() {
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let sup = supervisor(
            MockLauncher {
                calls: Arc::new(AtomicUsize::new(0)),
                identity_captured: true,
            },
            gate.clone(),
            Arc::new(AtomicUsize::new(0)),
        );
        let mut commands = vec![
            registered_command(ServiceRole::QueueWorker, "queue-worker", 910, &gate),
            registered_command(ServiceRole::Scheduler, "scheduler", 911, &gate),
        ];
        commands.reverse();

        let statuses = sup.stop_all(&clear_activity(), &mut commands);

        assert_eq!(statuses.len(), 2);
        assert_eq!(statuses[0].role, ServiceRole::Scheduler);
        assert_eq!(statuses[1].role, ServiceRole::QueueWorker);
        assert!(statuses
            .iter()
            .all(|status| status.state == CommandRuntimeState::Stopped));
    }

    #[test]
    fn unverified_command_is_not_signalled_during_stop() {
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let sup = supervisor(
            MockLauncher {
                calls: Arc::new(AtomicUsize::new(0)),
                identity_captured: true,
            },
            gate.clone(),
            Arc::new(AtomicUsize::new(0)),
        );
        let mut command = SupervisedCommand::new(
            ServiceRole::QueueWorker,
            "queue-worker",
            spec(ServiceRole::QueueWorker, "queue-worker"),
            identity(IdentityRole::LaravelQueue, 903),
            None,
            1,
        );
        let statuses = sup.stop_all(&clear_activity(), std::slice::from_mut(&mut command));

        assert_eq!(statuses[0].state, CommandRuntimeState::Degraded);
        assert_eq!(
            gate.verify_for_action(IdentityRole::LaravelQueue),
            VerificationResult::NotRegistered {
                role: IdentityRole::LaravelQueue
            }
        );
    }

    fn live_child_command(role: ServiceRole, service: &'static str) -> SupervisedCommand {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

        let child = std::process::Command::new("cmd.exe")
            .args(["/C", "ping -n 30 127.0.0.1 >nul"])
            .creation_flags(CREATE_NEW_PROCESS_GROUP)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("disposable loopback child");
        let pid = child.id();
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let id = identity(identity_role(role), pid);
        gate.register(id.clone())
            .expect("register disposable child");
        // The gate is only needed for verification during the test; the command
        // owns the real child handle and stops it through the supervisor.
        let _ = gate;
        SupervisedCommand::new(role, service, spec(role, service), id, Some(child), 1)
    }

    #[test]
    fn active_queue_jobs_block_a_real_child_shutdown() {
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let sup = supervisor(
            MockLauncher {
                calls: Arc::new(AtomicUsize::new(0)),
                identity_captured: true,
            },
            gate.clone(),
            Arc::new(AtomicUsize::new(0)),
        )
        .with_limits(0, 100);
        let mut command = live_child_command(ServiceRole::QueueWorker, "queue-worker");
        gate.register(command.identity.clone())
            .expect("register command identity");

        let active = StaticActivity(vec![
            ActivityObservation::queue("queue", 1),
            ActivityObservation::scheduler("scheduler", 0),
        ]);
        let statuses = sup.stop_all(&active, std::slice::from_mut(&mut command));
        assert_eq!(statuses[0].state, CommandRuntimeState::Degraded);
        assert_eq!(
            statuses[0].shutdown_result,
            CommandShutdownResult::BlockedActivity
        );
        assert_eq!(statuses[0].shutdown_reason, Some("queue_jobs_active"));
        assert!(command
            .child
            .as_mut()
            .expect("owned child")
            .try_wait()
            .expect("wait")
            .is_none());

        let statuses = sup.stop_all(&clear_activity(), std::slice::from_mut(&mut command));
        assert_eq!(statuses[0].state, CommandRuntimeState::Stopped);
        assert!(command
            .child
            .as_mut()
            .expect("owned child")
            .try_wait()
            .expect("wait")
            .is_some());
    }

    #[test]
    fn active_scheduler_run_blocks_a_real_child_shutdown() {
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let sup = supervisor(
            MockLauncher {
                calls: Arc::new(AtomicUsize::new(0)),
                identity_captured: true,
            },
            gate.clone(),
            Arc::new(AtomicUsize::new(0)),
        )
        .with_limits(0, 100);
        let mut command = live_child_command(ServiceRole::Scheduler, "scheduler");
        gate.register(command.identity.clone())
            .expect("register command identity");

        let active = StaticActivity(vec![
            ActivityObservation::queue("queue", 0),
            ActivityObservation::scheduler("scheduler", 2),
        ]);
        let statuses = sup.stop_all(&active, std::slice::from_mut(&mut command));
        assert_eq!(statuses[0].state, CommandRuntimeState::Degraded);
        assert_eq!(
            statuses[0].shutdown_result,
            CommandShutdownResult::BlockedActivity
        );
        assert_eq!(statuses[0].shutdown_reason, Some("scheduler_active"));
        assert!(command
            .child
            .as_mut()
            .expect("owned child")
            .try_wait()
            .expect("wait")
            .is_none());

        let statuses = sup.stop_all(&clear_activity(), std::slice::from_mut(&mut command));
        assert_eq!(statuses[0].state, CommandRuntimeState::Stopped);
    }

    #[test]
    fn missing_command_activity_source_never_proves_idle() {
        let gate = Arc::new(ProcessRegistry::new(MockInspector, NoListeners));
        let sup = supervisor(
            MockLauncher {
                calls: Arc::new(AtomicUsize::new(0)),
                identity_captured: true,
            },
            gate.clone(),
            Arc::new(AtomicUsize::new(0)),
        );
        let mut command = registered_command(ServiceRole::Scheduler, "scheduler", 920, &gate);
        let source = StaticActivity(vec![ActivityObservation::queue("queue", 0)]);
        let statuses = sup.stop_all(&source, std::slice::from_mut(&mut command));

        assert_eq!(statuses[0].state, CommandRuntimeState::Degraded);
        assert_eq!(
            statuses[0].shutdown_result,
            CommandShutdownResult::BlockedActivity
        );
        assert_eq!(
            statuses[0].shutdown_reason,
            Some("activity_scheduler_unknown")
        );
        assert_eq!(command.state, CommandRuntimeState::Degraded);
    }

    #[test]
    fn status_json_exposes_truthful_auxiliary_evidence() {
        let status = CommandStatus {
            role: ServiceRole::Scheduler,
            service: "scheduler",
            state: CommandRuntimeState::Degraded,
            restarts: 2,
            generation: 3,
            identity_verification: "stale",
            startup_failure: Some("process_liveness_timeout"),
            unexpected_exits: 4,
            shutdown_result: CommandShutdownResult::BlockedActivity,
            shutdown_reason: Some("scheduler_active"),
        };
        let json = status.to_json();
        assert!(json.contains("\"identity_verification\":\"stale\""));
        assert!(json.contains("\"startup_failure\":\"process_liveness_timeout\""));
        assert!(json.contains("\"unexpected_exits\":4"));
        assert!(json.contains("\"shutdown_result\":\"blocked_activity\""));
        assert!(json.contains("\"shutdown_reason\":\"scheduler_active\""));
        assert!(json.contains("\"ready\":false"));
        for private_key in [
            "pid",
            "executable",
            "command_line",
            "start_filetime",
            "token",
        ] {
            assert!(
                !json.contains(private_key),
                "status must not expose {}",
                private_key
            );
        }
        assert!(json.len() < crate::protocol::MAX_MESSAGE_BYTES);
    }

    #[test]
    fn status_json_never_claims_application_readiness() {
        let status = CommandStatus {
            role: ServiceRole::QueueWorker,
            service: "queue-worker",
            state: CommandRuntimeState::Running,
            restarts: 0,
            generation: 1,
            identity_verification: "verified",
            startup_failure: None,
            unexpected_exits: 0,
            shutdown_result: CommandShutdownResult::NotAttempted,
            shutdown_reason: None,
        };
        let json = status.to_json();
        assert!(json.contains("\"state\":\"running\""));
        assert!(json.contains("\"ready\":false"));
    }
}
