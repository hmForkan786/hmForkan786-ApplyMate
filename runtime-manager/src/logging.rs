//! Structured, secret-redacted logging for the helper.
//!
//! The logger never receives raw request payloads. As defence in depth,
//! `redact` removes any 64-character hexadecimal token-like value before a
//! line is persisted.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use crate::auth::now_unix_ms;

static LOG_LOCK: Mutex<()> = Mutex::new(());

/// Removes 64-character hexadecimal token-like values from a string.
fn redact_hex_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i].is_ascii_hexdigit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            if i - start == 64 {
                out.push_str("[REDACTED]");
            } else {
                // SAFETY: byte offsets came from ASCII hex scanning of `input`.
                out.push_str(&input[start..i]);
            }
            continue;
        }
        // SAFETY: indexing bytes of a UTF-8 string at an ASCII boundary here
        // is safe because non-ASCII bytes are copied one at a time below.
        if bytes[i].is_ascii() {
            out.push(bytes[i] as char);
        } else {
            let ch = input[i..].chars().next().expect("char exists");
            out.push(ch);
            i += ch.len_utf8() - 1;
        }
        i += 1;
    }
    out
}

/// Known secret-bearing field names. Values following these keys are masked
/// even when they are not 64-character hex strings.
const SECRET_KEYS: [&str; 3] = ["worker_token=", "db_probe_password=", "x-worker-token:"];

/// Defence-in-depth redaction for log lines.
pub fn redact(input: &str) -> String {
    let mut output = redact_hex_tokens(input);
    for key in SECRET_KEYS {
        output = redact_key_value(&output, key);
    }
    output
}

fn redact_key_value(input: &str, key: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    while let Some(offset) = lower[cursor..].find(key) {
        let start = cursor + offset;
        out.push_str(&input[cursor..start + key.len()]);
        let value_start = start + key.len();
        let value_end = input[value_start..]
            .find(|character: char| character.is_whitespace())
            .map(|index| value_start + index)
            .unwrap_or(input.len());
        out.push_str("[REDACTED]");
        cursor = value_end;
    }
    out.push_str(&input[cursor..]);
    out
}

/// Appends one structured log line, always passed through `redact`.
pub fn log(log_path: &Path, level: &str, event: &str, fields: &str) {
    let safe_fields = fields.replace(['\n', '\r'], " ");
    let line = format!(
        "ts_ms={} level={} event={} fields={{{}}}\n",
        now_unix_ms(),
        level,
        event,
        safe_fields
    );
    let line = redact(&line);

    let _guard = LOG_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = file.write_all(line.as_bytes());
        let _ = file.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_64_hex_token_values() {
        let token = "ab".repeat(32);
        let input = format!("token_hex={} cmd=ping", token);
        let output = redact(&input);
        assert!(!output.contains(&token));
        assert!(output.contains("[REDACTED]"));
        assert!(output.contains("cmd=ping"));
    }

    #[test]
    fn keeps_short_hex_unchanged() {
        assert_eq!(redact("cmd=ping install=abcd"), "cmd=ping install=abcd");
    }

    #[test]
    fn redacts_protected_secret_field_values() {
        let input = "worker_token=plain-secret-value db_probe_password=other-secret cmd=ping";
        let output = redact(input);
        assert!(!output.contains("plain-secret-value"));
        assert!(!output.contains("other-secret"));
        assert!(output.contains("cmd=ping"));
    }
}
