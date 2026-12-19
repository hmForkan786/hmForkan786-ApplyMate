//! Bounded, line-oriented IPC protocol for the Runtime Manager helper.
//!
//! The wire format is versioned. `APPLYRM2` adds a required per-helper session
//! identifier to every action request. `APPLYRM1` clients are incompatible and
//! receive `PROTOCOL_VERSION_UNSUPPORTED`; they must be updated.
//!
//! Stage 1 intentionally uses a tiny hand-written protocol instead of a JSON
//! dependency. Every field is fixed-format, which makes malformed and
//! oversized input trivial to reject without ambiguity.

use crate::auth;

/// Largest complete request or response payload accepted by the helper.
pub const MAX_MESSAGE_BYTES: usize = 4096;
/// Smallest plausible framed message (4-byte length + 8-byte envelope).
pub const MIN_MESSAGE_BYTES: usize = 12;
/// Length-prefix size in bytes (little-endian u32).
pub const HEADER_LEN: usize = 4;

pub const DEFAULT_REQUEST_TIMEOUT_MS: u32 = 5_000;
pub const DEFAULT_RESPONSE_TIMEOUT_MS: u32 = 5_000;

/// Default number of preflight items per page.
pub const DEFAULT_PREFLIGHT_PAGE_SIZE: usize = 8;
/// Maximum number of preflight items a client may request per page.
pub const MAX_PREFLIGHT_PAGE_SIZE: usize = 16;

const REQUEST_MAGIC: &str = "APPLYRM2";
const LEGACY_REQUEST_MAGIC: &str = "APPLYRM1";
const RESPONSE_MAGIC: &str = "APPLYRM2-RESP";

/// Commands allowed by the bounded wire protocol. `hello` is the
/// token-authenticated bootstrap that returns the current helper session
/// identifier; `start` and `stop` are authenticated lifecycle dispatch commands
/// handled by the Runtime Manager. Everything else is rejected.
pub const ALLOWED_COMMANDS: [&str; 10] = [
    "hello",
    "ping",
    "status",
    "health",
    "logs",
    "preflight",
    "start",
    "stop",
    "app_key",
    "runtime_config",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub token_hex: String,
    /// Empty only for the session-less `hello` bootstrap request.
    pub session_hex: String,
    pub command: String,
    pub nonce_hex: String,
    /// Preflight pagination: zero-based item offset (default 0).
    pub offset: usize,
    /// Preflight pagination: requested page size (default `DEFAULT_PREFLIGHT_PAGE_SIZE`).
    pub limit: usize,
    /// Opaque preflight snapshot identifier for subsequent pages.
    pub snapshot_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub ok: bool,
    pub code: String,
    pub message: String,
    pub data: String,
}

impl Response {
    pub fn success(code: &str, message: &str, data: &str) -> Self {
        Self {
            ok: true,
            code: code.to_string(),
            message: message.to_string(),
            data: data.to_string(),
        }
    }

    pub fn error(code: &str, message: &str) -> Self {
        Self {
            ok: false,
            code: code.to_string(),
            message: message.to_string(),
            data: String::new(),
        }
    }
}

/// Builds a canonical request payload. Used by clients and unit tests.
///
/// `session_hex` is `None` only for the token-authenticated `hello` bootstrap.
/// Pagination defaults to offset 0 / `DEFAULT_PREFLIGHT_PAGE_SIZE`.
pub fn build_request(
    token_hex: &str,
    session_hex: Option<&str>,
    command: &str,
    nonce_hex: &str,
) -> String {
    build_request_with_page(
        token_hex,
        session_hex,
        command,
        nonce_hex,
        0,
        DEFAULT_PREFLIGHT_PAGE_SIZE,
    )
}

/// Builds a canonical request payload with explicit preflight pagination fields.
pub fn build_request_with_page(
    token_hex: &str,
    session_hex: Option<&str>,
    command: &str,
    nonce_hex: &str,
    offset: usize,
    limit: usize,
) -> String {
    build_request_with_snapshot(
        token_hex,
        session_hex,
        command,
        nonce_hex,
        offset,
        limit,
        "",
    )
}

/// Builds a canonical request payload with explicit pagination and snapshot ID.
pub fn build_request_with_snapshot(
    token_hex: &str,
    session_hex: Option<&str>,
    command: &str,
    nonce_hex: &str,
    offset: usize,
    limit: usize,
    snapshot_id: &str,
) -> String {
    let snapshot_line = if snapshot_id.is_empty() {
        String::new()
    } else {
        format!("P:{}\n", snapshot_id)
    };
    match session_hex {
        Some(session_hex) => format!(
            "{}\nT:{}\nS:{}\nC:{}\nN:{}\nO:{}\nL:{}\n{}",
            REQUEST_MAGIC, token_hex, session_hex, command, nonce_hex, offset, limit, snapshot_line
        ),
        None => format!(
            "{}\nT:{}\nC:{}\nN:{}\nO:{}\nL:{}\n{}",
            REQUEST_MAGIC, token_hex, command, nonce_hex, offset, limit, snapshot_line
        ),
    }
}

/// Frames a payload with a 4-byte little-endian length prefix.
pub fn frame(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Reads a framed message from a byte stream, enforcing the hard size bound.
pub fn read_frame(bytes: &[u8]) -> Result<Vec<u8>, Response> {
    if bytes.len() < HEADER_LEN {
        return Err(Response::error(
            "MALFORMED_REQUEST",
            "missing length prefix",
        ));
    }
    let len = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if len < MIN_MESSAGE_BYTES {
        return Err(Response::error("MALFORMED_REQUEST", "payload too short"));
    }
    if len > MAX_MESSAGE_BYTES {
        return Err(Response::error(
            "MESSAGE_TOO_LARGE",
            "payload exceeds limit",
        ));
    }
    if bytes.len() < HEADER_LEN + len {
        return Err(Response::error("MALFORMED_REQUEST", "truncated payload"));
    }
    Ok(bytes[HEADER_LEN..HEADER_LEN + len].to_vec())
}

/// Strictly parses a request payload. Unknown or duplicate fields are rejected.
pub fn parse_request(bytes: &[u8]) -> Result<Request, Response> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Response::error("MALFORMED_REQUEST", "payload is not UTF-8"))?;

    let mut lines: Vec<&str> = text.lines().collect();
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }

    // The field count is intentionally not fixed here: a request with the
    // token line omitted must be classified as MISSING_TOKEN, not as a
    // generic malformed envelope. Duplicate or unknown fields are still
    // rejected by the loop below.
    if lines.len() < 2 {
        return Err(Response::error("MALFORMED_REQUEST", "invalid envelope"));
    }
    match lines.first().copied() {
        Some(REQUEST_MAGIC) => {}
        Some(LEGACY_REQUEST_MAGIC) => {
            return Err(Response::error(
                "PROTOCOL_VERSION_UNSUPPORTED",
                "APPLYRM1 clients are incompatible; use APPLYRM2",
            ));
        }
        _ => return Err(Response::error("MALFORMED_REQUEST", "invalid envelope")),
    }

    let mut token: Option<&str> = None;
    let mut session: Option<&str> = None;
    let mut command: Option<&str> = None;
    let mut nonce: Option<&str> = None;
    let mut offset: Option<&str> = None;
    let mut limit: Option<&str> = None;
    let mut snapshot_id: Option<&str> = None;

    for line in &lines[1..] {
        if let Some(value) = line.strip_prefix("T:") {
            if token.is_some() {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "duplicate token field",
                ));
            }
            token = Some(value);
        } else if let Some(value) = line.strip_prefix("S:") {
            if session.is_some() {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "duplicate session field",
                ));
            }
            session = Some(value);
        } else if let Some(value) = line.strip_prefix("C:") {
            if command.is_some() {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "duplicate command field",
                ));
            }
            command = Some(value);
        } else if let Some(value) = line.strip_prefix("N:") {
            if nonce.is_some() {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "duplicate nonce field",
                ));
            }
            nonce = Some(value);
        } else if let Some(value) = line.strip_prefix("O:") {
            if offset.is_some() {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "duplicate offset field",
                ));
            }
            offset = Some(value);
        } else if let Some(value) = line.strip_prefix("L:") {
            if limit.is_some() {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "duplicate limit field",
                ));
            }
            limit = Some(value);
        } else if let Some(value) = line.strip_prefix("P:") {
            if snapshot_id.is_some() {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "duplicate snapshot field",
                ));
            }
            snapshot_id = Some(value);
        } else {
            return Err(Response::error("MALFORMED_REQUEST", "unknown field"));
        }
    }

    let token_hex = match token {
        Some("") => {
            return Err(Response::error("MISSING_TOKEN", "token is required"));
        }
        Some(value) => value,
        None => return Err(Response::error("MISSING_TOKEN", "token is required")),
    };
    if token_hex.len() != 64 || !auth::is_hex(token_hex) {
        return Err(Response::error("INVALID_TOKEN", "token format is invalid"));
    }

    let command = command.ok_or_else(|| Response::error("MALFORMED_REQUEST", "command missing"))?;
    if !ALLOWED_COMMANDS.contains(&command) {
        return Err(Response::error(
            "UNSUPPORTED_COMMAND",
            "command is not allowed",
        ));
    }

    let nonce_hex = nonce.ok_or_else(|| Response::error("MALFORMED_REQUEST", "nonce missing"))?;
    if nonce_hex.len() != 32 || !auth::is_hex(nonce_hex) {
        return Err(Response::error(
            "MALFORMED_REQUEST",
            "nonce format is invalid",
        ));
    }

    // Pagination fields are optional and only meaningful for preflight.
    let offset = match offset {
        None => 0usize,
        Some(value) => match value.parse::<usize>() {
            Ok(v) => v,
            Err(_) => {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "offset must be a non-negative integer",
                ))
            }
        },
    };
    let limit = match limit {
        None => DEFAULT_PREFLIGHT_PAGE_SIZE,
        Some(value) => match value.parse::<usize>() {
            Ok(0) => DEFAULT_PREFLIGHT_PAGE_SIZE,
            Ok(v) => v.min(MAX_PREFLIGHT_PAGE_SIZE),
            Err(_) => {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "limit must be a non-negative integer",
                ))
            }
        },
    };

    let snapshot_id = match snapshot_id {
        None | Some("") => String::new(),
        Some(value) => {
            if value.len() > 64 || !auth::is_hex(value) {
                return Err(Response::error(
                    "MALFORMED_REQUEST",
                    "snapshot_id format is invalid",
                ));
            }
            value.to_string()
        }
    };

    // `hello` is the token-authenticated bootstrap that returns the current
    // session identifier, so it is the only command allowed to omit `S:`.
    // Every action request must carry a well-formed session identifier.
    let session_hex = match session {
        Some("") | None => {
            if command != "hello" {
                return Err(Response::error("MISSING_SESSION", "session is required"));
            }
            ""
        }
        Some(value) => {
            if value.len() != 32 || !auth::is_hex(value) {
                return Err(Response::error(
                    "INVALID_SESSION",
                    "session format is invalid",
                ));
            }
            value
        }
    };

    Ok(Request {
        token_hex: token_hex.to_string(),
        session_hex: session_hex.to_string(),
        command: command.to_string(),
        nonce_hex: nonce_hex.to_string(),
        offset,
        limit,
        snapshot_id,
    })
}

/// Serializes a response payload.
pub fn serialize_response(response: &Response) -> Vec<u8> {
    let status = if response.ok { "OK" } else { "ERR" };
    format!(
        "{}\nS:{}\nC:{}\nM:{}\nD:{}\n",
        RESPONSE_MAGIC, status, response.code, response.message, response.data
    )
    .into_bytes()
}

/// Parses a response payload (used by tests and future clients).
pub fn parse_response(bytes: &[u8]) -> Result<Response, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "response is not UTF-8".to_string())?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() != 5 || lines[0] != RESPONSE_MAGIC {
        return Err("invalid response envelope".to_string());
    }
    let status = lines[1].strip_prefix("S:").ok_or("missing status")?;
    let code = lines[2].strip_prefix("C:").ok_or("missing code")?;
    let message = lines[3].strip_prefix("M:").ok_or("missing message")?;
    let data = lines[4].strip_prefix("D:").ok_or("missing data")?;
    Ok(Response {
        ok: status == "OK",
        code: code.to_string(),
        message: message.to_string(),
        data: data.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> String {
        "ef".repeat(16)
    }

    #[test]
    fn frame_roundtrip() {
        let session = session();
        let payload = build_request(
            "ab".repeat(32).as_str(),
            Some(&session),
            "ping",
            "cd".repeat(16).as_str(),
        );
        let framed = frame(payload.as_bytes());
        let parsed = read_frame(&framed).expect("frame");
        assert_eq!(parsed, payload.as_bytes());
    }

    #[test]
    fn oversized_frame_is_rejected() {
        let mut framed = frame(&[0u8; MIN_MESSAGE_BYTES]);
        framed[0..4].copy_from_slice(&((MAX_MESSAGE_BYTES + 1) as u32).to_le_bytes());
        let err = read_frame(&framed).unwrap_err();
        assert_eq!(err.code, "MESSAGE_TOO_LARGE");
    }

    #[test]
    fn unsupported_command_is_rejected() {
        let session = session();
        let payload = build_request(
            "ab".repeat(32).as_str(),
            Some(&session),
            "reboot",
            "cd".repeat(16).as_str(),
        );
        let err = parse_request(payload.as_bytes()).unwrap_err();
        assert_eq!(err.code, "UNSUPPORTED_COMMAND");
    }

    #[test]
    fn legacy_protocol_version_is_rejected() {
        let payload = format!(
            "APPLYRM1\nT:{}\nC:ping\nN:{}\n",
            "ab".repeat(32),
            "cd".repeat(16)
        );
        let err = parse_request(payload.as_bytes()).unwrap_err();
        assert_eq!(err.code, "PROTOCOL_VERSION_UNSUPPORTED");
    }

    #[test]
    fn missing_session_is_rejected_for_actions() {
        let payload = build_request(
            "ab".repeat(32).as_str(),
            None,
            "status",
            "cd".repeat(16).as_str(),
        );
        let err = parse_request(payload.as_bytes()).unwrap_err();
        assert_eq!(err.code, "MISSING_SESSION");
    }

    #[test]
    fn malformed_session_is_rejected() {
        let payload = build_request(
            "ab".repeat(32).as_str(),
            Some("not-a-session"),
            "status",
            "cd".repeat(16).as_str(),
        );
        let err = parse_request(payload.as_bytes()).unwrap_err();
        assert_eq!(err.code, "INVALID_SESSION");
    }

    #[test]
    fn hello_bootstrap_does_not_require_session() {
        let payload = build_request(
            "ab".repeat(32).as_str(),
            None,
            "hello",
            "cd".repeat(16).as_str(),
        );
        let request = parse_request(payload.as_bytes()).expect("hello parses");
        assert_eq!(request.command, "hello");
        assert!(request.session_hex.is_empty());
    }

    #[test]
    fn duplicate_session_is_rejected() {
        let payload = format!(
            "APPLYRM2\nT:{}\nS:{}\nS:{}\nC:ping\nN:{}\n",
            "ab".repeat(32),
            session(),
            session(),
            "cd".repeat(16)
        );
        let err = parse_request(payload.as_bytes()).unwrap_err();
        assert_eq!(err.code, "MALFORMED_REQUEST");
    }

    #[test]
    fn app_key_command_is_allowlisted_with_zero_token_marker() {
        let payload = build_request(
            "0".repeat(64).as_str(),
            Some(&session()),
            "app_key",
            "cd".repeat(16).as_str(),
        );
        let request = parse_request(payload.as_bytes()).expect("app_key request");
        assert_eq!(request.command, "app_key");
        assert_eq!(request.token_hex, "0".repeat(64));
        assert!(ALLOWED_COMMANDS.contains(&"app_key"));
        assert!(ALLOWED_COMMANDS.contains(&"runtime_config"));
    }

    #[test]
    fn process_control_commands_are_outside_the_allowlist() {
        // Any command that would imply launching, stopping, adopting or
        // terminating a process is rejected before dispatch. No process code
        // is reachable from the protocol layer.
        for command in [
            "launch",
            "start_service",
            "stop_service",
            "terminate",
            "adopt",
            "retry_cleanup",
            "quarantine_retry",
        ] {
            let payload = build_request(
                "ab".repeat(32).as_str(),
                Some(&session()),
                command,
                "cd".repeat(16).as_str(),
            );
            let err = parse_request(payload.as_bytes()).unwrap_err();
            assert_eq!(err.code, "UNSUPPORTED_COMMAND", "command {}", command);
        }
    }

    #[test]
    fn read_only_status_still_requires_a_current_session() {
        let payload = build_request(
            "ab".repeat(32).as_str(),
            None,
            "status",
            "cd".repeat(16).as_str(),
        );
        let err = parse_request(payload.as_bytes()).unwrap_err();
        assert_eq!(err.code, "MISSING_SESSION");

        let payload = build_request(
            "ab".repeat(32).as_str(),
            Some("ff".repeat(16).as_str()),
            "status",
            "cd".repeat(16).as_str(),
        );
        let request = parse_request(payload.as_bytes()).expect("well-formed session");
        assert_eq!(request.command, "status");
        // Matching the session is a separate server-side check; the protocol
        // only validates its shape.
    }
}
