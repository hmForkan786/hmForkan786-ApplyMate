//! Bounded authenticated control-pipe client for the Runtime Manager helper.
//!
//! This is the same APPLYRM2 contract used by the desktop shell and the Laravel
//! clients: every connection is token-authenticated, obtains the helper's
//! per-process session through `hello`, and uses a fresh nonce for each action.
//! No secret is written to a log or to CLI output.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crate::protocol::{self, Response};
use crate::{auth, state, win};

const CONNECT_INTERVAL_MS: u64 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeControlError {
    StateUnavailable,
    ConnectTimeout,
    RequestFailed,
    ResponseHeaderRead,
    ResponseHeaderLength,
    ResponsePayloadRead,
    ResponseParse,
    SessionInvalid,
    HelloRejected(String),
    ActionRejected(String),
}

impl PipeControlError {
    pub fn category(&self) -> &'static str {
        match self {
            Self::StateUnavailable => "ipc_state_unavailable",
            Self::ConnectTimeout => "ipc_connect_timeout",
            Self::RequestFailed => "ipc_request_failed",
            Self::ResponseHeaderRead => "ipc_response_header_read",
            Self::ResponseHeaderLength => "ipc_response_header_length",
            Self::ResponsePayloadRead => "ipc_response_payload_read",
            Self::ResponseParse => "ipc_response_parse",
            Self::SessionInvalid => "ipc_session_invalid",
            Self::HelloRejected(_) => "ipc_hello_rejected",
            Self::ActionRejected(_) => "ipc_action_rejected",
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::HelloRejected(code) | Self::ActionRejected(code) if !code.is_empty() => code,
            _ => self.category(),
        }
    }
}

fn fresh_nonce() -> Result<String, PipeControlError> {
    let bytes = win::random_bytes(16).map_err(|_| PipeControlError::StateUnavailable)?;
    Ok(auth::hex_encode(&bytes))
}

fn read_response(file: &mut File) -> Result<Response, PipeControlError> {
    let mut header = [0u8; protocol::HEADER_LEN];
    file.read_exact(&mut header)
        .map_err(|_| PipeControlError::ResponseHeaderRead)?;
    let length = u32::from_le_bytes(header) as usize;
    if length < protocol::MIN_MESSAGE_BYTES || length > protocol::MAX_MESSAGE_BYTES {
        return Err(PipeControlError::ResponseHeaderLength);
    }
    let mut payload = vec![0u8; length];
    file.read_exact(&mut payload)
        .map_err(|_| PipeControlError::ResponsePayloadRead)?;
    protocol::parse_response(&payload).map_err(|_| PipeControlError::ResponseParse)
}

fn write_request(file: &mut File, request: &str) -> Result<(), PipeControlError> {
    let framed = protocol::frame(request.as_bytes());
    file.write_all(&framed)
        .and_then(|_| file.flush())
        .map_err(|_| PipeControlError::RequestFailed)
}

/// Parses the session identifier returned by `hello` without exposing any
/// other field. The value is non-secret and scoped to one helper process.
pub fn session_from_hello(data: &str) -> Option<String> {
    let marker = "\"session_hex\":\"";
    let start = data.find(marker)? + marker.len();
    let rest = &data[start..];
    let end = rest.find('"')?;
    let session = &rest[..end];
    if session.len() != 32 || !session.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(session.to_string())
}

/// Waits for the helper pipe and issues one authenticated action command.
/// Each call opens a new connection because the helper disconnects after one
/// framed request/response exchange.
/// Opens one connection, sends one framed request, reads one framed response,
/// then closes the handle. The helper serves exactly one request per connected
/// instance and disconnects immediately afterwards; reusing a connection for
/// `hello` plus an action is invalid and yields ERROR_PIPE_NOT_CONNECTED.
fn exchange(
    pipe_name: &str,
    token: &str,
    request: &str,
    timeout: Duration,
) -> Result<Response, PipeControlError> {
    let deadline = Instant::now() + timeout;
    let mut file = loop {
        match OpenOptions::new().read(true).write(true).open(pipe_name) {
            Ok(file) => break file,
            Err(_) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(CONNECT_INTERVAL_MS));
            }
            Err(_) => return Err(PipeControlError::ConnectTimeout),
        }
    };
    write_request(&mut file, request)?;
    read_response(&mut file)
}

pub fn call(state_dir: &Path, command: &str, timeout: Duration) -> Result<Response, PipeControlError> {
    let install = state::install_id(state_dir).map_err(|_| PipeControlError::StateUnavailable)?;
    let token = state::load_token(state_dir)
        .map_err(|_| PipeControlError::StateUnavailable)?
        .token_hex;
    let pipe_name = format!(r"\\.\pipe\ApplyMate.RuntimeManager.{}", install);

    let hello = protocol::build_request(&token, None, "hello", &fresh_nonce()?);
    let hello_response = exchange(&pipe_name, &token, &hello, timeout)?;
    if !hello_response.ok || hello_response.code != "OK" {
        return Err(PipeControlError::HelloRejected(hello_response.code));
    }
    let session = session_from_hello(&hello_response.data)
        .ok_or(PipeControlError::SessionInvalid)?;

    let request = protocol::build_request(
        &token,
        Some(&session),
        command,
        &fresh_nonce()?,
    );
    let response = exchange(&pipe_name, &token, &request, timeout)?;
    if !response.ok && (response.code == "STALE_SESSION" || response.code == "REPLAY_DETECTED") {
        return Err(PipeControlError::ActionRejected(response.code));
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_session_is_parsed_without_accepting_malformed_values() {
        assert_eq!(
            session_from_hello(r#"{"session_hex":"0123456789abcdef0123456789abcdef"}"#),
            Some("0123456789abcdef0123456789abcdef".to_string())
        );
        assert_eq!(session_from_hello(r#"{"session_hex":"short"}"#), None);
        assert_eq!(session_from_hello(r#"{"session_hex":"zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"}"#), None);
    }

    #[test]
    fn action_request_carries_session_and_fresh_nonce_shape() {
        let request = protocol::build_request(
            "aabb",
            Some("0123456789abcdef0123456789abcdef"),
            "start",
            "00112233445566778899aabbccddeeff",
        );
        assert!(request.starts_with("APPLYRM2\nT:aabb\nS:0123456789abcdef0123456789abcdef\nC:start\nN:"));
        assert!(!request.contains("token="));
    }

    #[test]
    fn framed_helper_response_roundtrips_through_reader_expectations() {
        let response = Response::success(
            "OK",
            "helper session",
            r#"{"session_hex":"0123456789abcdef0123456789abcdef"}"#,
        );
        let framed = protocol::frame(&protocol::serialize_response(&response));
        let declared = u32::from_le_bytes(framed[..protocol::HEADER_LEN].try_into().unwrap()) as usize;
        assert_eq!(declared, framed.len() - protocol::HEADER_LEN);
        assert!(declared >= protocol::MIN_MESSAGE_BYTES);
        assert!(declared <= protocol::MAX_MESSAGE_BYTES);
        let parsed = protocol::parse_response(&framed[protocol::HEADER_LEN..]).expect("parse");
        assert_eq!(parsed.code, "OK");
        assert!(session_from_hello(&parsed.data).is_some());
    }

    #[test]
    fn missing_state_is_rejected_before_any_pipe_open() {
        let dir = std::env::temp_dir().join(format!("applymate-ipc-no-state-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let error = call(&dir, "status", Duration::from_millis(50)).expect_err("no state");
        assert_eq!(error.category(), "ipc_state_unavailable");
    }

    #[test]
    fn connection_retry_is_bounded_and_classified() {
        let dir = std::env::temp_dir().join(format!("applymate-ipc-timeout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let install = format!("{:016x}", std::process::id());
        std::fs::write(dir.join("install.id"), format!("install_id={install}\n"))
            .expect("install id");
        std::fs::write(
            dir.join("control.token"),
            format!("v=1\ntoken_hex={}\nissued_unix_ms=1\nexpires_unix_ms=18446744073709551615\n", "a".repeat(64)),
        )
        .expect("token record");
        let started = Instant::now();
        let error = call(&dir, "status", Duration::from_millis(100)).expect_err("no helper");
        assert_eq!(error.category(), "ipc_connect_timeout");
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn ipc_failures_have_distinct_secret_free_categories() {
        let cases = [
            (PipeControlError::StateUnavailable, "ipc_state_unavailable"),
            (PipeControlError::ConnectTimeout, "ipc_connect_timeout"),
            (PipeControlError::RequestFailed, "ipc_request_failed"),
            (PipeControlError::ResponseHeaderRead, "ipc_response_header_read"),
            (PipeControlError::ResponseHeaderLength, "ipc_response_header_length"),
            (PipeControlError::ResponsePayloadRead, "ipc_response_payload_read"),
            (PipeControlError::ResponseParse, "ipc_response_parse"),
            (PipeControlError::SessionInvalid, "ipc_session_invalid"),
            (PipeControlError::HelloRejected("AUTH".into()), "ipc_hello_rejected"),
            (PipeControlError::ActionRejected("STALE_SESSION".into()), "ipc_action_rejected"),
        ];
        let mut seen = std::collections::BTreeSet::new();
        for (error, expected) in cases {
            assert_eq!(error.category(), expected);
            assert!(seen.insert(expected));
            assert!(!format!("{:?}", error).contains("token"));
        }
        assert_eq!(seen.len(), 10);
    }
}
