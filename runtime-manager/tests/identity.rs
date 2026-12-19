//! Stage 2 integration tests: identity inspection, verification, state and adoption.
//!
//! Live-process tests use only a dedicated, harmless test-owned child. No
//! unrelated process is inspected, modified or terminated.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use applymate_runtime_manager::adoption::{
    classify_identity, classify_identity_with_port, classify_service, AdoptionClass,
};
use applymate_runtime_manager::identity::{
    canonicalize_path_string, path_eq, ProcessIdentity, ServiceRole,
};
use applymate_runtime_manager::inspect::{inspect_process, InspectionError, LiveIdentity};
use applymate_runtime_manager::port::{inspect_listeners, PortInspectionError};
use applymate_runtime_manager::runtime_state::{
    load_state, save_state, state_path, RuntimeState, ServiceRecord, ServiceState, StateError,
};
use std::os::windows::process::CommandExt;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "applymate-id-test-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

struct TestChild(std::process::Child);

impl TestChild {
    fn spawn() -> Self {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let child = Command::new(r"C:\Windows\System32\PING.EXE")
            .args(["-n", "30", "-w", "1000", "127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn test child");
        std::thread::sleep(std::time::Duration::from_millis(300));
        Self(child)
    }

    fn pid(&self) -> u32 {
        self.0.id()
    }
}

impl Drop for TestChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn identity_from_live(live: &LiveIdentity) -> ProcessIdentity {
    ProcessIdentity::new(
        live.pid,
        &live.executable_path,
        live.start_filetime,
        &live.command_line_hash,
        ServiceRole::Custom("test_child".to_string()),
        None,
        live.parent_pid,
        1_700_000_000_000,
    )
    .expect("identity")
}

#[test]
fn live_identity_can_be_verified_and_serialized() {
    let child = TestChild::spawn();
    let live = inspect_process(child.pid()).expect("inspect test child");
    let identity = identity_from_live(&live);
    let service = ServiceRecord {
        role: identity.role.clone(),
        state: ServiceState::Running,
        expected_port: None,
        identity: Some(identity.clone()),
    };

    let classified = classify_service(&service, Ok(live.clone()));
    assert_eq!(classified, AdoptionClass::VerifiedRunning);

    let state = RuntimeState::new(1_700_000_000_000, 1, vec![service]);
    let text = state.serialize();
    let parsed = RuntimeState::deserialize(&text).expect("state roundtrip");
    assert_eq!(parsed, state);
}

#[test]
fn path_normalization_and_comparison_are_stable() {
    assert_eq!(
        canonicalize_path_string(r"\\?\c:\foo\.\bar\..\baz.exe"),
        r"C:\foo\baz.exe"
    );
    assert!(path_eq(r"C:\Foo\Bar.exe", r"c:\foo\bar.exe"));
}

#[test]
fn start_time_and_path_and_command_mismatch_are_detected() {
    let child = TestChild::spawn();
    let live = inspect_process(child.pid()).expect("inspect");
    let recorded = identity_from_live(&live);

    let mut bad_time = live.clone();
    bad_time.start_filetime += 1;
    assert_eq!(
        classify_identity(&recorded, None, None, Ok(bad_time)),
        AdoptionClass::IdentityMismatch
    );

    let mut bad_path = live.clone();
    bad_path.executable_path = r"C:\Windows\System32\notepad.exe".to_string();
    assert_eq!(
        classify_identity(&recorded, None, None, Ok(bad_path)),
        AdoptionClass::IdentityMismatch
    );

    let mut bad_hash = live;
    bad_hash.command_line_hash = "00".repeat(32);
    assert_eq!(
        classify_identity(&recorded, None, None, Ok(bad_hash)),
        AdoptionClass::IdentityMismatch
    );
}

#[test]
fn pid_not_found_and_access_denied_are_explicit() {
    let recorded = ProcessIdentity::new(
        4_294_967_000,
        r"C:\Windows\System32\cmd.exe",
        134_000_000_000_000_000,
        &"ab".repeat(32),
        ServiceRole::Custom("test_child".to_string()),
        None,
        0,
        1,
    )
    .expect("identity");
    assert_eq!(
        classify_identity(&recorded, None, None, Err(InspectionError::NotFound)),
        AdoptionClass::AlreadyExited
    );
    assert_eq!(
        applymate_runtime_manager::inspect::map_open_error(5),
        InspectionError::AccessDenied
    );
}

#[test]
fn parent_pid_mismatch_is_advisory_and_port_mismatch_is_enforced() {
    let child = TestChild::spawn();
    let live = inspect_process(child.pid()).expect("inspect");
    let mut recorded = identity_from_live(&live);
    recorded.parent_pid = live.parent_pid.wrapping_add(777);
    assert_eq!(
        classify_identity(
            &recorded,
            Some(&recorded.role.clone()),
            None,
            Ok(live.clone())
        ),
        AdoptionClass::VerifiedRunning
    );

    let service = ServiceRecord {
        role: ServiceRole::LaravelListener,
        state: ServiceState::Starting,
        expected_port: Some(8090),
        identity: Some(recorded),
    };
    // The record's role differs from the service's role, so this is a mismatch.
    assert_eq!(
        classify_service(&service, Ok(live)),
        AdoptionClass::IdentityMismatch
    );

    let recorded_with_port = ProcessIdentity::new(
        child.pid(),
        &live_path(&child),
        live_start(&child),
        &live_hash(&child),
        ServiceRole::LaravelListener,
        Some(8080),
        0,
        1,
    )
    .expect("identity");
    let service_with_port = ServiceRecord {
        role: ServiceRole::LaravelListener,
        state: ServiceState::Starting,
        expected_port: Some(8090),
        identity: Some(recorded_with_port),
    };
    assert_eq!(
        classify_service(
            &service_with_port,
            Ok(inspect_process(child.pid()).unwrap())
        ),
        AdoptionClass::IdentityMismatch
    );
}

fn live_path(child: &TestChild) -> String {
    inspect_process(child.pid()).unwrap().executable_path
}
fn live_start(child: &TestChild) -> u64 {
    inspect_process(child.pid()).unwrap().start_filetime
}
fn live_hash(child: &TestChild) -> String {
    inspect_process(child.pid()).unwrap().command_line_hash
}

#[test]
fn missing_and_malformed_state_are_safe() {
    let dir = temp_dir();
    assert_eq!(load_state(&dir), Err(StateError::NotFound));
    std::fs::write(state_path(&dir), b"not a state file").expect("write malformed");
    assert!(matches!(load_state(&dir), Err(StateError::Malformed(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_update_failure_preserves_previous_valid_state() {
    let dir = temp_dir();
    let original = RuntimeState::new(100, 1, vec![]);
    save_state(&dir, &original).expect("initial save");

    let lock =
        applymate_runtime_manager::win::open_exclusive(&state_path(&dir)).expect("lock file");
    let updated = RuntimeState::new(200, 2, vec![]);
    assert!(save_state(&dir, &updated).is_err());
    drop(lock);

    assert_eq!(load_state(&dir), Ok(original));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unknown_future_schema_is_rejected_without_overwrite() {
    let dir = temp_dir();
    let future = "APPLYRM-STATE|v=999|ts=1|gen=1\n";
    std::fs::write(state_path(&dir), future).expect("write future state");
    assert_eq!(load_state(&dir), Err(StateError::UnsupportedVersion(999)));
    let candidate = RuntimeState::new(1, 1, vec![]);
    assert!(matches!(
        save_state(&dir, &candidate),
        Err(StateError::UnsupportedVersion(999))
    ));
    assert_eq!(std::fs::read_to_string(state_path(&dir)).unwrap(), future);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn serialized_state_and_logs_exclude_secrets() {
    let dir = temp_dir();
    let state = RuntimeState::new(
        1,
        1,
        vec![ServiceRecord {
            role: ServiceRole::MariaDbServer,
            state: ServiceState::Stopped,
            expected_port: Some(3307),
            identity: None,
        }],
    );
    let text = state.serialize();
    for forbidden in ["token", "password", "APP_KEY", "cookie", "secret"] {
        assert!(!text.contains(forbidden));
    }
    let log_path = dir.join("helper.log");
    applymate_runtime_manager::logging::log(&log_path, "INFO", "stage2_test", "cmd=ping");
    let log = std::fs::read_to_string(&log_path).expect("log");
    assert!(!log.contains("token"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exited_test_child_is_classified_as_already_exited() {
    let mut child = TestChild::spawn();
    let live = inspect_process(child.pid()).expect("inspect");
    let recorded = identity_from_live(&live);
    child.0.kill().expect("kill test child");
    let _ = child.0.wait();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(
        classify_identity(&recorded, None, None, inspect_process(child.pid())),
        AdoptionClass::AlreadyExited
    );
}

fn free_loopback_port() -> u16 {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("ephemeral port");
    listener.local_addr().expect("addr").port()
}

struct ListenerChild {
    child: std::process::Child,
    port: u16,
}

impl ListenerChild {
    fn spawn() -> Self {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let port = free_loopback_port();
        let command = format!(
            "$l=[System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback,{}); $l.Start(); Start-Sleep -Seconds 30",
            port
        );
        let child = Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &command])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn test listener");

        let env = Self { child, port };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while std::time::Instant::now() < deadline {
            if let Ok(listeners) = inspect_listeners(port) {
                if listeners.iter().any(|l| l.owning_pid == env.child.id()) {
                    return env;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("test listener did not bind expected port");
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for ListenerChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn matching_live_port_owner_is_verified() {
    let listener = ListenerChild::spawn();
    let live = inspect_process(listener.pid()).expect("inspect listener process");
    let recorded = ProcessIdentity::new(
        live.pid,
        &live.executable_path,
        live.start_filetime,
        &live.command_line_hash,
        ServiceRole::Custom("test_listener".to_string()),
        Some(listener.port),
        live.parent_pid,
        1,
    )
    .expect("identity");
    let observations = inspect_listeners(listener.port).expect("observe port");
    let result = classify_identity_with_port(
        &recorded,
        Some(&recorded.role.clone()),
        Some(listener.port),
        Ok(live),
        Ok(observations),
    );
    assert_eq!(result, AdoptionClass::VerifiedRunning);
}

#[test]
fn different_pid_on_expected_port_is_not_verified() {
    let listener = ListenerChild::spawn();
    let other = TestChild::spawn();
    let live = inspect_process(other.pid()).expect("inspect other process");
    let recorded = ProcessIdentity::new(
        live.pid,
        &live.executable_path,
        live.start_filetime,
        &live.command_line_hash,
        ServiceRole::Custom("test_child".to_string()),
        Some(listener.port),
        live.parent_pid,
        1,
    )
    .expect("identity");
    let observations = inspect_listeners(listener.port).expect("observe port");
    assert!(observations.iter().any(|l| l.owning_pid == listener.pid()));
    let result = classify_identity_with_port(
        &recorded,
        None,
        Some(listener.port),
        Ok(live),
        Ok(observations),
    );
    assert_eq!(result, AdoptionClass::PortOwnershipMismatch);
}

#[test]
fn no_listener_on_expected_port_is_not_verified() {
    let child = TestChild::spawn();
    let live = inspect_process(child.pid()).expect("inspect");
    let port = free_loopback_port();
    let recorded = ProcessIdentity::new(
        live.pid,
        &live.executable_path,
        live.start_filetime,
        &live.command_line_hash,
        ServiceRole::Custom("test_child".to_string()),
        Some(port),
        live.parent_pid,
        1,
    )
    .expect("identity");
    let observations = inspect_listeners(port).expect("observe port");
    assert!(
        observations.is_empty(),
        "ephemeral port must have no listener"
    );
    let result =
        classify_identity_with_port(&recorded, None, Some(port), Ok(live), Ok(observations));
    assert_eq!(result, AdoptionClass::PortNotListening);
}

#[test]
fn inaccessible_socket_inspection_cannot_verify() {
    let child = TestChild::spawn();
    let live = inspect_process(child.pid()).expect("inspect");
    let port = free_loopback_port();
    let recorded = ProcessIdentity::new(
        live.pid,
        &live.executable_path,
        live.start_filetime,
        &live.command_line_hash,
        ServiceRole::Custom("test_child".to_string()),
        Some(port),
        live.parent_pid,
        1,
    )
    .expect("identity");
    for error in [
        PortInspectionError::AccessDenied,
        PortInspectionError::InspectionFailed("socket table unavailable".to_string()),
    ] {
        let result =
            classify_identity_with_port(&recorded, None, Some(port), Ok(live.clone()), Err(error));
        assert_eq!(result, AdoptionClass::Ambiguous);
    }
}

#[test]
fn distinct_command_lines_with_whitespace_differences_hash_differently() {
    let a: Vec<u16> = r"C:\app.exe --one  --two".encode_utf16().collect();
    let b: Vec<u16> = r"C:\app.exe --one --two".encode_utf16().collect();
    let ha = applymate_runtime_manager::inspect::command_line_hash_utf16(&a).expect("hash");
    let hb = applymate_runtime_manager::inspect::command_line_hash_utf16(&b).expect("hash");
    assert_ne!(ha, hb);
}
