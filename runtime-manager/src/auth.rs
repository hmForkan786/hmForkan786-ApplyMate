//! Token helpers and constant-time authentication for Stage 1 IPC.

use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
use crate::protocol::DEFAULT_PREFLIGHT_PAGE_SIZE;
use crate::protocol::{Request, Response};

/// Returns true when every character is a hexadecimal digit.
pub fn is_hex(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Decodes a hexadecimal string into bytes, returning `None` on odd length
/// or invalid characters.
pub fn hex_decode(value: &str) -> Option<Vec<u8>> {
    if !value.len().is_multiple_of(2) || !is_hex(value) {
        return None;
    }
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        let high = (pair[0] as char).to_digit(16)? as u8;
        let low = (pair[1] as char).to_digit(16)? as u8;
        out.push((high << 4) | low);
    }
    Some(out)
}

/// Encodes bytes as lowercase hexadecimal.
pub fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Compares two byte slices without early exit on the first difference.
///
/// Length is part of the comparison, but all candidate bytes are still
/// scanned so timing does not reveal the matching prefix length.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = 0u8;
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0 && a.len() == b.len()
}

/// Current Unix time in milliseconds.
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Authenticates one request. The stored token is never returned or logged.
pub fn verify(request: &Request, expected_hex: &str, expires_unix_ms: u64) -> Result<(), Response> {
    if now_unix_ms() >= expires_unix_ms {
        return Err(Response::error(
            "TOKEN_EXPIRED",
            "control token has expired",
        ));
    }
    let expected = hex_decode(expected_hex)
        .ok_or_else(|| Response::error("SERVER_ERROR", "stored token is corrupt"))?;
    let supplied = hex_decode(&request.token_hex)
        .ok_or_else(|| Response::error("INVALID_TOKEN", "token format is invalid"))?;

    if !constant_time_eq(&supplied, &expected) {
        return Err(Response::error("INVALID_TOKEN", "authentication failed"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let bytes = vec![0x00, 0x01, 0xab, 0xff];
        assert_eq!(hex_decode(&hex_encode(&bytes)), Some(bytes));
    }

    #[test]
    fn constant_time_eq_rejects_different_lengths_and_values() {
        assert!(constant_time_eq(&[1, 2, 3], &[1, 2, 3]));
        assert!(!constant_time_eq(&[1, 2, 3], &[1, 2, 4]));
        assert!(!constant_time_eq(&[1, 2], &[1, 2, 3]));
    }

    #[test]
    fn expired_token_is_rejected() {
        let request = Request {
            token_hex: "ab".repeat(32),
            session_hex: "ef".repeat(16),
            command: "ping".to_string(),
            nonce_hex: "cd".repeat(16),
            offset: 0,
            limit: DEFAULT_PREFLIGHT_PAGE_SIZE,
            snapshot_id: String::new(),
        };
        let err = verify(&request, &request.token_hex, 1).unwrap_err();
        assert_eq!(err.code, "TOKEN_EXPIRED");
    }
}
