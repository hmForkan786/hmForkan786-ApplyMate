//! Integration tests for the Runtime Manager helper.
//!
//! Every test provisions a fresh temporary state directory and spawns its own
//! helper process. No real ApplyMate state, database, service or process is
//! touched.
//!
//! Protocol `APPLYRM2` requires the per-helper session identifier on every
//! action request. Tests bootstrap it with the token-authenticated `hello`
//! request, exactly as a real client must.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use applymate_runtime_manager::protocol::{self, Response, HEADER_LEN, MAX_MESSAGE_BYTES};
use applymate_runtime_manager::runtime_secrets::RuntimeSecrets;
use applymate_runtime_manager::state;
use applymate_runtime_manager::win::{self, OwnedHandle};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
static NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Produces a 32-hex-character nonce that is unique within this test process.
fn unique_nonce() -> String {
    format!("{:032x}", NONCE_COUNTER.fetch_add(1, Ordering::SeqCst))
}

fn temp_state_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "applymate-rm-test-{}-{}",
        std::process::id(),
        TEST_COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn spawn_helper(
    state_dir: &Path,
    request_timeout_ms: u32,
    response_timeout_ms: u32,
    instances: usize,
) -> Child {
    Command::new(env!("CARGO_BIN_EXE_applymate-runtime-manager"))
        .args([
            "serve".to_string(),
            "--state-dir".to_string(),
            state_dir.to_string_lossy().to_string(),
            "--request-timeout-ms".to_string(),
            request_timeout_ms.to_string(),
            "--response-timeout-ms".to_string(),
            response_timeout_ms.to_string(),
            "--instances".to_string(),
            instances.to_string(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn helper")
}

fn wait_for_pipe(pipe: &str) {
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if win::open_client_pipe(pipe).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    panic!("helper pipe did not become ready");
}

fn wait_for_named_pipe(pipe: &str) {
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if win::open_client_pipe(pipe).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    panic!("named pipe did not become ready: {}", pipe);
}

fn read_response(handle: &OwnedHandle, timeout_ms: u32) -> Result<Response, String> {
    let mut header = [0u8; HEADER_LEN];
    let got = win::read_exact(handle, &mut header, timeout_ms)?;
    if got != HEADER_LEN {
        return Err("short response header".to_string());
    }
    let len = u32::from_le_bytes(header) as usize;
    if len > MAX_MESSAGE_BYTES {
        return Err("oversized response".to_string());
    }
    let mut body = vec![0u8; len];
    win::read_exact(handle, &mut body, timeout_ms)?;
    protocol::parse_response(&body)
}

fn raw_call(pipe: &str, framed: &[u8], timeout_ms: u32) -> Result<Response, String> {
    let handle = win::open_client_pipe(pipe)?;
    win::write_all_async(&handle, framed, timeout_ms)?;
    read_response(&handle, timeout_ms)
}

fn extract_session(data: &str) -> String {
    let key = "\"session_hex\":\"";
    let start = data
        .find(key)
        .unwrap_or_else(|| panic!("session missing from hello data: {}", data))
        + key.len();
    let end = data[start..]
        .find('"')
        .unwrap_or_else(|| panic!("unterminated session in hello data: {}", data))
        + start;
    let session = data[start..end].to_string();
    assert_eq!(session.len(), 32, "session must be 32 hex characters");
    assert!(
        session.bytes().all(|b| b.is_ascii_hexdigit()),
        "session must be hexadecimal"
    );
    session
}

/// Token-authenticated session bootstrap, exactly as a real client performs it.
fn bootstrap_session(pipe: &str, token_hex: &str) -> String {
    let payload = protocol::build_request(token_hex, None, "hello", &unique_nonce());
    let resp = raw_call(pipe, &protocol::frame(payload.as_bytes()), 3_000).expect("hello response");
    assert!(resp.ok, "hello must succeed: {}", resp.code);
    assert_eq!(resp.code, "OK");
    extract_session(&resp.data)
}

struct TestEnv {
    dir: PathBuf,
    pipe: String,
    token_hex: String,
    session_hex: String,
    request_timeout_ms: u32,
    response_timeout_ms: u32,
    instances: usize,
    child: Child,
}

impl TestEnv {
    fn new(request_timeout_ms: u32, instances: usize) -> Self {
        Self::with_timeouts(request_timeout_ms, 2_000, instances)
    }

    fn with_timeouts(request_timeout_ms: u32, response_timeout_ms: u32, instances: usize) -> Self {
        let dir = temp_state_dir();
        state::provision(&dir).expect("provision test state");
        let mut env = Self::from_state_dir(dir, request_timeout_ms, response_timeout_ms, instances);
        env.bootstrap();
        env
    }

    /// Spawns a helper for an already-provisioned state directory and waits for
    /// the pipe, without bootstrapping a session.
    fn from_state_dir(
        dir: PathBuf,
        request_timeout_ms: u32,
        response_timeout_ms: u32,
        instances: usize,
    ) -> Self {
        let token = state::load_token(&dir).expect("load test token");
        let pipe = state::pipe_name(&dir).expect("pipe name");
        let child = spawn_helper(&dir, request_timeout_ms, response_timeout_ms, instances);
        let env = Self {
            dir,
            pipe,
            token_hex: token.token_hex,
            session_hex: String::new(),
            request_timeout_ms,
            response_timeout_ms,
            instances,
            child,
        };
        wait_for_pipe(&env.pipe);
        env
    }

    fn bootstrap(&mut self) {
        self.session_hex = bootstrap_session(&self.pipe, &self.token_hex);
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Restarts the helper against the same state directory and token.
    fn restart(&mut self) {
        self.stop();
        self.child = spawn_helper(
            &self.dir,
            self.request_timeout_ms,
            self.response_timeout_ms,
            self.instances,
        );
        wait_for_pipe(&self.pipe);
        self.bootstrap();
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn call(env: &TestEnv, command: &str, timeout_ms: u32) -> Result<Response, String> {
    call_with_nonce(
        env,
        &env.token_hex,
        Some(&env.session_hex),
        command,
        &unique_nonce(),
        timeout_ms,
    )
}

fn call_with_token(
    env: &TestEnv,
    token_hex: &str,
    command: &str,
    timeout_ms: u32,
) -> Result<Response, String> {
    call_with_nonce(
        env,
        token_hex,
        Some(&env.session_hex),
        command,
        &unique_nonce(),
        timeout_ms,
    )
}

fn call_with_session(
    env: &TestEnv,
    session_hex: &str,
    command: &str,
    timeout_ms: u32,
) -> Result<Response, String> {
    call_with_nonce(
        env,
        &env.token_hex,
        Some(session_hex),
        command,
        &unique_nonce(),
        timeout_ms,
    )
}

fn call_with_nonce(
    env: &TestEnv,
    token_hex: &str,
    session_hex: Option<&str>,
    command: &str,
    nonce_hex: &str,
    timeout_ms: u32,
) -> Result<Response, String> {
    let payload = protocol::build_request(token_hex, session_hex, command, nonce_hex);
    let framed = protocol::frame(payload.as_bytes());
    raw_roundtrip(env, &framed, timeout_ms)
}

fn raw_roundtrip(env: &TestEnv, framed: &[u8], timeout_ms: u32) -> Result<Response, String> {
    raw_call(&env.pipe, framed, timeout_ms)
}

#[test]
fn valid_authenticated_ping_returns_ok() {
    let env = TestEnv::new(1_000, 8);
    let resp = call(&env, "ping", 2_000).expect("ping response");
    assert!(resp.ok, "ping must succeed");
    assert_eq!(resp.code, "OK");
    assert!(resp.data.contains("\"authenticated\":true"));
    assert!(resp.data.contains("runtime-manager"));
}

#[test]
fn valid_authenticated_status_returns_static_stopped_state() {
    let env = TestEnv::new(1_000, 8);
    let resp = call(&env, "status", 2_000).expect("status response");
    assert!(resp.ok, "status must succeed");
    assert!(resp.data.contains("\"runtime_state\":\"stopped\""));
}

#[test]
fn hello_bootstrap_returns_current_session() {
    let env = TestEnv::new(1_000, 8);
    let payload = protocol::build_request(&env.token_hex, None, "hello", &unique_nonce());
    let resp =
        raw_roundtrip(&env, &protocol::frame(payload.as_bytes()), 2_000).expect("hello response");
    assert!(resp.ok);
    assert_eq!(resp.code, "OK");
    assert_eq!(extract_session(&resp.data), env.session_hex);
    // The bootstrapped session is immediately usable for an action request.
    let status = call(&env, "status", 2_000).expect("status response");
    assert!(status.ok);
}

#[test]
fn legacy_protocol_client_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let payload = format!(
        "APPLYRM1\nT:{}\nC:ping\nN:{}\n",
        env.token_hex,
        unique_nonce()
    );
    let resp =
        raw_roundtrip(&env, &protocol::frame(payload.as_bytes()), 2_000).expect("version response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "PROTOCOL_VERSION_UNSUPPORTED");
}

#[test]
fn missing_session_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let payload = protocol::build_request(&env.token_hex, None, "status", &unique_nonce());
    let resp =
        raw_roundtrip(&env, &protocol::frame(payload.as_bytes()), 2_000).expect("error response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "MISSING_SESSION");
}

#[test]
fn malformed_session_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let payload = protocol::build_request(
        &env.token_hex,
        Some("not-a-valid-session"),
        "status",
        &unique_nonce(),
    );
    let resp =
        raw_roundtrip(&env, &protocol::frame(payload.as_bytes()), 2_000).expect("error response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "INVALID_SESSION");
}

#[test]
fn stale_session_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let stale = "00".repeat(16);
    assert_ne!(stale, env.session_hex);
    let resp = call_with_session(&env, &stale, "ping", 2_000).expect("error response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "STALE_SESSION");
}

#[test]
fn missing_token_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let payload = format!(
        "APPLYRM2\nS:{}\nC:ping\nN:{}\n",
        env.session_hex,
        unique_nonce()
    );
    let resp =
        raw_roundtrip(&env, &protocol::frame(payload.as_bytes()), 2_000).expect("error response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "MISSING_TOKEN");
}

#[test]
fn invalid_token_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let wrong = "00".repeat(32);
    let resp = call_with_token(&env, &wrong, "ping", 2_000).expect("error response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "INVALID_TOKEN");
}

#[test]
fn malformed_message_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let payload = b"this is not a valid applymate request";
    let resp = raw_roundtrip(&env, &protocol::frame(payload), 2_000).expect("error response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "MALFORMED_REQUEST");
}

#[test]
fn oversized_message_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let mut framed = protocol::frame(b"short");
    let oversized = (MAX_MESSAGE_BYTES + 1) as u32;
    framed[0..HEADER_LEN].copy_from_slice(&oversized.to_le_bytes());
    let resp = raw_roundtrip(&env, &framed, 2_000).expect("error response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "MESSAGE_TOO_LARGE");
}

#[test]
fn unsupported_command_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let resp = call(&env, "reboot", 2_000).expect("error response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "UNSUPPORTED_COMMAND");
}

#[test]
fn request_timeout_returns_explicit_error() {
    let env = TestEnv::new(250, 8);
    // Connect and deliberately send nothing.
    let handle = win::open_client_pipe(&env.pipe).expect("client pipe");
    let resp = read_response(&handle, 3_000).expect("timeout response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "REQUEST_TIMEOUT");
}

#[test]
fn concurrent_clients_receive_their_own_complete_responses() {
    let env = TestEnv::new(1_000, 8);
    let cases = [
        ("ping", "\"authenticated\":true"),
        ("status", "\"lifecycle_state\":\"stopped\""),
        ("health", "\"helper\":\"ok\""),
        ("logs", "\"available\":true"),
        ("ping", "\"authenticated\":true"),
        ("status", "\"lifecycle_state\":\"stopped\""),
    ];

    let mut handles = Vec::new();
    for (command, marker) in cases {
        let pipe = env.pipe.clone();
        let token = env.token_hex.clone();
        let session = env.session_hex.clone();
        handles.push(std::thread::spawn(move || {
            let payload = protocol::build_request(&token, Some(&session), command, &unique_nonce());
            let framed = protocol::frame(payload.as_bytes());
            let client = win::open_client_pipe(&pipe).expect("client");
            win::write_all_async(&client, &framed, 3_000).expect("write");
            let resp = read_response(&client, 3_000).expect("complete response");
            (command, marker, resp)
        }));
    }

    for handle in handles {
        let (command, marker, resp) = handle.join().expect("client thread");
        assert!(resp.ok, "{} must succeed", command);
        assert!(
            resp.data.contains(marker),
            "{} received another client's response: {}",
            command,
            resp.data
        );
    }
}

#[test]
fn nonce_reuse_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    let nonce = unique_nonce();

    let first = call_with_nonce(
        &env,
        &env.token_hex,
        Some(&env.session_hex),
        "ping",
        &nonce,
        2_000,
    )
    .expect("first use");
    assert!(first.ok, "first use of a nonce must succeed");

    let replay = call_with_nonce(
        &env,
        &env.token_hex,
        Some(&env.session_hex),
        "ping",
        &nonce,
        2_000,
    )
    .expect("replay");
    assert!(!replay.ok, "reused nonce must be rejected");
    assert_eq!(replay.code, "REPLAY_DETECTED");
}

#[test]
fn different_nonces_are_accepted() {
    let env = TestEnv::new(1_000, 8);
    for _ in 0..5 {
        let resp = call(&env, "ping", 2_000).expect("ping response");
        assert!(resp.ok);
        assert_eq!(resp.code, "OK");
    }
}

#[test]
fn failed_authentication_does_not_consume_a_nonce() {
    let env = TestEnv::new(1_000, 8);
    let nonce = unique_nonce();

    let denied = call_with_nonce(
        &env,
        &"22".repeat(32),
        Some(&env.session_hex),
        "ping",
        &nonce,
        2_000,
    )
    .expect("auth failure response");
    assert!(!denied.ok);
    assert_eq!(denied.code, "INVALID_TOKEN");

    let allowed = call_with_nonce(
        &env,
        &env.token_hex,
        Some(&env.session_hex),
        "ping",
        &nonce,
        2_000,
    )
    .expect("first authenticated use");
    assert!(
        allowed.ok,
        "an unauthenticated request must not poison the replay cache"
    );
}

#[test]
fn concurrent_requests_with_same_nonce_have_exactly_one_winner() {
    let env = TestEnv::new(1_000, 8);
    let nonce = unique_nonce();
    let mut handles = Vec::new();

    for _ in 0..6 {
        let pipe = env.pipe.clone();
        let token = env.token_hex.clone();
        let session = env.session_hex.clone();
        let nonce = nonce.clone();
        handles.push(std::thread::spawn(move || {
            let payload = protocol::build_request(&token, Some(&session), "ping", &nonce);
            let framed = protocol::frame(payload.as_bytes());
            let client = win::open_client_pipe(&pipe).expect("client");
            win::write_all_async(&client, &framed, 3_000).expect("write");
            read_response(&client, 3_000).expect("response")
        }));
    }

    let responses: Vec<Response> = handles
        .into_iter()
        .map(|handle| handle.join().expect("client thread"))
        .collect();
    assert_eq!(
        responses.iter().filter(|resp| resp.ok).count(),
        1,
        "exactly one concurrent request may use a nonce"
    );
    assert!(
        responses
            .iter()
            .filter(|resp| !resp.ok)
            .all(|resp| resp.code == "REPLAY_DETECTED"),
        "all losing requests must report REPLAY_DETECTED"
    );
}

#[test]
fn helper_restart_rejects_previous_session_request() {
    let mut env = TestEnv::new(1_000, 8);
    let old_session = env.session_hex.clone();
    let token_before = env.token_hex.clone();

    // A valid request in the current session, captured for replay after restart.
    let old_payload = protocol::build_request(
        &env.token_hex,
        Some(&old_session),
        "status",
        &unique_nonce(),
    );
    let old_framed = protocol::frame(old_payload.as_bytes());
    let before = raw_roundtrip(&env, &old_framed, 2_000).expect("pre-restart response");
    assert!(before.ok, "request must be valid before restart");

    env.restart();

    assert_eq!(env.token_hex, token_before, "token must be unchanged");
    assert_ne!(
        env.session_hex, old_session,
        "session must rotate per helper"
    );

    let replay = raw_roundtrip(&env, &old_framed, 2_000).expect("post-restart response");
    assert!(!replay.ok, "previous-session request must be rejected");
    assert_eq!(replay.code, "STALE_SESSION");

    let current = call(&env, "status", 2_000).expect("current-session response");
    assert!(current.ok, "the new session must remain usable");
}

#[test]
fn expired_token_is_rejected_by_helper() {
    let dir = temp_state_dir();
    state::provision(&dir).expect("provision test state");

    // Force the stored token's absolute expiry into the past before startup.
    let token_path = dir.join("control.token");
    let text = std::fs::read_to_string(&token_path).expect("read token");
    let expired = text
        .lines()
        .map(|line| {
            if line.starts_with("expires_unix_ms=") {
                "expires_unix_ms=1".to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(&token_path, expired).expect("rewrite token expiry");

    let env = TestEnv::from_state_dir(dir, 1_000, 2_000, 8);
    let payload = protocol::build_request(&env.token_hex, None, "hello", &unique_nonce());
    let resp =
        raw_roundtrip(&env, &protocol::frame(payload.as_bytes()), 2_000).expect("expiry response");
    assert!(!resp.ok);
    assert_eq!(resp.code, "TOKEN_EXPIRED");
}

#[test]
fn delayed_client_receives_complete_response() {
    let env = TestEnv::new(1_000, 8);
    let payload = protocol::build_request(
        &env.token_hex,
        Some(&env.session_hex),
        "status",
        &unique_nonce(),
    );
    let framed = protocol::frame(payload.as_bytes());

    let client = win::open_client_pipe(&env.pipe).expect("client");
    win::write_all_async(&client, &framed, 2_000).expect("write");
    // The server must not disconnect before this client reads.
    std::thread::sleep(Duration::from_millis(400));

    let resp = read_response(&client, 2_000).expect("complete response after delay");
    assert!(resp.ok, "response must survive a delayed read");
    assert!(resp.data.contains("\"lifecycle_state\":\"stopped\""));
}

#[test]
fn client_disconnect_is_handled_without_crashing_server() {
    let env = TestEnv::new(1_000, 8);
    let payload = protocol::build_request(
        &env.token_hex,
        Some(&env.session_hex),
        "ping",
        &unique_nonce(),
    );
    let framed = protocol::frame(payload.as_bytes());

    let abandoned = win::open_client_pipe(&env.pipe).expect("client");
    win::write_all_async(&abandoned, &framed, 2_000).expect("write");
    drop(abandoned);
    std::thread::sleep(Duration::from_millis(150));

    let resp = call(&env, "ping", 2_000).expect("server must remain healthy");
    assert!(resp.ok);
    assert_eq!(resp.code, "OK");
}

#[test]
fn stalled_client_flush_is_bounded_and_server_recovers() {
    // A 400 ms response timeout bounds the server's flush wait.
    let env = TestEnv::with_timeouts(1_000, 400, 8);
    let payload = protocol::build_request(
        &env.token_hex,
        Some(&env.session_hex),
        "ping",
        &unique_nonce(),
    );
    let framed = protocol::frame(payload.as_bytes());

    let stalled = win::open_client_pipe(&env.pipe).expect("stalled client");
    win::write_all_async(&stalled, &framed, 2_000).expect("write");
    // Never read from `stalled`: the server must cancel the flush and disconnect.
    std::thread::sleep(Duration::from_millis(1_600));

    let mut header = [0u8; HEADER_LEN];
    assert!(
        win::read_exact(&stalled, &mut header, 300).is_err(),
        "server did not bound its flush wait"
    );

    let resp = call(&env, "ping", 2_000).expect("server must keep serving");
    assert!(resp.ok);
}

#[test]
fn singleton_helper_protection_rejects_second_instance() {
    let env = TestEnv::new(1_000, 8);
    let mut second = Command::new(env!("CARGO_BIN_EXE_applymate-runtime-manager"))
        .args([
            "serve".to_string(),
            "--state-dir".to_string(),
            env.dir.to_string_lossy().to_string(),
            "--instances".to_string(),
            "1".to_string(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn second helper");

    let deadline = Instant::now() + Duration::from_secs(4);
    let status = loop {
        if let Some(status) = second.try_wait().expect("try_wait") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = second.kill();
            panic!("second helper did not exit; singleton protection failed");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(!status.success(), "second helper must report an error");
    let output = second.wait_with_output().expect("collect output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        text.contains("singleton") || text.contains("already"),
        "expected singleton error, got: {}",
        text
    );
}

#[test]
fn control_token_and_session_never_appear_in_logs() {
    let env = TestEnv::new(1_000, 8);
    let _ = call(&env, "ping", 2_000).expect("ping");
    let _ = call(&env, "hello", 2_000).expect("hello");
    let _ = call_with_token(&env, &"11".repeat(32), "ping", 2_000).expect("auth failure");
    let logs = std::fs::read_to_string(state::log_path(&env.dir)).expect("read log");
    assert!(
        !logs.contains(&env.token_hex),
        "control token was written to logs"
    );
    assert!(
        !logs.contains(&env.session_hex),
        "session identifier was written to logs"
    );
}

#[test]
fn status_health_and_logs_are_read_only() {
    // Requests in this test are strictly sequential, so a generous instance
    // count keeps parallel test contention low.
    let env = TestEnv::new(1_000, 8);
    let state_file = applymate_runtime_manager::runtime_state::state_path(&env.dir);
    assert!(
        !state_file.exists(),
        "fresh test state must have no runtime state"
    );

    let first_status = call(&env, "status", 2_000).expect("status response");
    assert!(first_status.ok);
    assert!(first_status
        .data
        .contains("\"lifecycle_state\":\"stopped\""));

    let health = call(&env, "health", 2_000).expect("health response");
    assert!(health.ok);
    assert!(health.data.contains("\"helper\":\"ok\""));
    assert!(health.data.contains("\"state_store\":\"missing\""));

    let logs = call(&env, "logs", 2_000).expect("logs response");
    assert!(logs.ok);

    let second_status = call(&env, "status", 2_000).expect("status response");
    assert_eq!(
        first_status.data, second_status.data,
        "status must not change after read-only commands"
    );
    assert!(
        !state_file.exists(),
        "read-only commands must not create or modify runtime state"
    );
}

#[test]
fn start_is_blocked_without_a_payload_and_stop_is_blocked_without_side_effects() {
    let mut env = TestEnv::new(1_000, 8);
    let state_file = applymate_runtime_manager::runtime_state::state_path(&env.dir);

    // This test helper has no packaged install root, so the fresh preflight gate
    // must block every service. No process may be launched and no state written.
    let started = call(&env, "start", 2_000).expect("start response");
    assert!(!started.ok, "blocked start must not report success");
    assert_eq!(started.code, "START_BLOCKED");
    assert!(started.data.contains("preflight_unavailable"));
    assert!(started.data.contains("\"status\":\"blocked\""));
    assert!(!started.data.contains("token"));
    assert!(!started.data.contains("session"));

    let stopped = call(&env, "stop", 2_000).expect("stop response");
    assert!(!stopped.ok);
    assert_eq!(stopped.code, "STOP_BLOCKED");
    assert!(stopped
        .data
        .contains("control_credential_or_plan_unavailable"));

    let status = call(&env, "status", 2_000).expect("status response");
    assert!(status.ok);
    assert!(status.data.contains("\"lifecycle_state\":\"stopped\""));
    assert!(
        !state_file.exists(),
        "start/stop must not write runtime state"
    );
    assert!(
        env.child.try_wait().expect("try_wait").is_none(),
        "start/stop must not terminate the helper"
    );
}

#[test]
fn logs_are_bounded_and_redacted() {
    use std::io::Write as _;

    let env = TestEnv::new(1_000, 8);
    let log_path = state::log_path(&env.dir);
    let secret = "deadbeef".repeat(8); // exactly 64 hex characters
    let long_run = "a".repeat(2_000);

    {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .expect("open helper log");
        writeln!(file, "PHASE3B_EARLY_MARKER").expect("write early marker");
        for index in 0..100 {
            writeln!(file, "filler line {}", index).expect("write filler");
        }
        writeln!(file, "secret={}", secret).expect("write secret");
        writeln!(file, "long={}", long_run).expect("write long line");
    }

    let resp = call(&env, "logs", 2_000).expect("logs response");
    assert!(resp.ok);
    assert_eq!(resp.code, "OK");
    assert!(resp.data.contains("\"available\":true"));
    assert!(resp.data.contains("\"bounded\":true"));
    assert!(
        resp.data.contains("\"count\":64"),
        "tail must be bounded to 64 entries"
    );
    assert!(
        !resp.data.contains("PHASE3B_EARLY_MARKER"),
        "oldest entries must be dropped"
    );
    assert!(
        !resp.data.contains(&secret),
        "64-hex secret must be redacted"
    );
    assert!(resp.data.contains("[REDACTED]"));
    assert!(
        !resp.data.contains(&"a".repeat(600)),
        "individual entries must be length-capped"
    );
    assert!(resp.data.contains("...(truncated)"));
}

#[test]
fn preflight_diagnostics_is_authenticated_and_bounded() {
    let mut env = TestEnv::new(1_000, 8);
    // Unauthenticated (no session) is rejected.
    let unauth_payload =
        protocol::build_request(&env.token_hex, None, "preflight", &unique_nonce());
    let unauth = raw_call(
        &env.pipe,
        &protocol::frame(unauth_payload.as_bytes()),
        2_000,
    )
    .expect("unauth response");
    assert!(!unauth.ok, "unauthenticated preflight must be rejected");

    // Authenticated request returns a response (success or safe error) within bounds.
    let resp = call(&env, "preflight", 2_000).expect("preflight response");
    assert!(resp.data.len() <= protocol::MAX_MESSAGE_BYTES);
    assert!(!resp.data.contains("password"));
    assert!(!resp.data.contains("token-value"));
    assert!(!resp.data.contains("secret-value"));
    // helper stays alive (read-only, no side effects)
    assert!(env.child.try_wait().expect("try_wait").is_none());
}

#[test]
fn preflight_diagnostics_malformed_request_is_rejected() {
    let env = TestEnv::new(1_000, 8);
    // Empty/short frame.
    let short = [0u8; 4];
    let res = raw_call(&env.pipe, &short, 2_000);
    assert!(res.is_err() || !res.unwrap().ok);
    // Unsupported command still rejected.
    let bad = call(&env, "definitely_not_a_command", 2_000).expect("bad response");
    assert!(!bad.ok);
    assert_eq!(bad.code, "UNSUPPORTED_COMMAND");
}

/// Two real PHP clients must be able to fetch protected keys at the same time.
/// This reproduces the Laravel bootstrap shape: each PHP process opens the App
/// Key pipe, answers its own challenge and requests current/previous keys.
#[test]
fn two_simultaneous_php_clients_receive_independent_app_keys() {
    let php = std::env::var_os("APPLYMATE_TEST_PHP")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\xampp\php\php.exe"));
    let backend = std::env::var_os("APPLYMATE_TEST_BACKEND")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("backend")
        });
    let autoload = backend.join("vendor").join("autoload.php");

    if !php.is_file() || !autoload.is_file() {
        eprintln!(
            "skipping PHP App Key concurrency test: set APPLYMATE_TEST_PHP and APPLYMATE_TEST_BACKEND"
        );
        return;
    }

    let dir = temp_state_dir();
    state::provision(&dir).expect("provision state");
    let install_id = state::install_id(&dir).expect("install id");
    let secrets = RuntimeSecrets::for_state_dir(&dir);
    secrets
        .create_app_key(
            &install_id,
            1,
            "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        )
        .expect("current app key");
    secrets
        .create_previous_app_key(
            &install_id,
            2,
            "base64://////////////////////////////////////////8",
        )
        .expect("previous app key");

    let script = dir.join("app_key_request.php");
    std::fs::write(
        &script,
        r#"<?php
require $argv[1];
use App\Services\PipeRuntimeAppKeyClient;
try {
    $client = new PipeRuntimeAppKeyClient();
    $current = hash('sha256', $client->currentKey());
    $previous = $client->previousKey();
    echo 'current='.$current.' previous='.($previous === null ? 'missing' : hash('sha256', $previous))."\n";
} catch (Throwable $error) {
    echo 'error='.$error->getMessage()."\n";
    exit(1);
}
"#,
    )
    .expect("write PHP client fixture");

    let app_key_pipe = format!(r"\\.\pipe\ApplyMate.RuntimeManager.AppKey.{}", install_id);
    let env = TestEnv::from_state_dir(dir, 1_000, 2_000, 8);
    wait_for_named_pipe(&app_key_pipe);

    let mut children = Vec::new();
    for _ in 0..2 {
        children.push(
            Command::new(&php)
                .args([&script, &autoload])
                .env("APPLYMATE_STATE_DIR", &env.dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("spawn PHP App Key client"),
        );
    }

    let mut outputs = Vec::new();
    for child in children {
        let output = child.wait_with_output().expect("PHP App Key client output");
        assert!(
            output.status.success(),
            "PHP App Key client failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        assert!(
            stdout.starts_with("current=") && stdout.contains(" previous="),
            "unexpected PHP App Key client output: {}",
            stdout
        );
        assert!(
            !stdout.contains(" previous=missing"),
            "previous key must be delivered: {}",
            stdout
        );
        outputs.push(stdout);
    }

    assert_eq!(
        outputs[0], outputs[1],
        "simultaneous PHP clients must receive the same protected keys"
    );
}
