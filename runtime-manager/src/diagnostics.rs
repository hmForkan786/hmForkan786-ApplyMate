//! Bounded, secret-safe diagnostics for child-process operations.
//!
//! R36 closes the R34/R35 observability gap: child stdout, stderr, and exit
//! status are preserved in a structured form, redacted before any CLI or
//! report surface can see them, and capped so very large output cannot create
//! unbounded memory use. Raw child output is never stored here.

use std::fmt::Write as _;
use std::io::{self, Read, Write as IoWrite};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum bytes retained per captured stream. Anything beyond this is drained
/// and discarded, with truncation recorded explicitly.
pub const MAX_DIAGNOSTIC_BYTES: usize = 4096;

/// Named operation recorded in structured diagnostics.
pub const OPERATION_MARIADB_INIT: &str = "mariadb_initialize_datadir";

/// Distinct failure categories. `Success` serializes as `none` because there
/// is no failure when the child exits successfully.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCategory {
    ProcessSpawnFailed,
    ProcessObservationFailed,
    InitializerNonzeroExit,
    Success,
}

impl DiagnosticCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProcessSpawnFailed => "process_spawn_failed",
            Self::ProcessObservationFailed => "process_observation_failed",
            Self::InitializerNonzeroExit => "initializer_nonzero_exit",
            Self::Success => "none",
        }
    }
}

/// Validation state recorded alongside a diagnostic. A successful child exit
/// is only `ProcessSucceeded`; the coordinator's datadir checks remain
/// mandatory before `DatadirVerified` is claimed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalValidation {
    NotEvaluated,
    ProcessSucceeded,
    DatadirVerified,
    Failed,
}

impl FinalValidation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotEvaluated => "not_evaluated",
            Self::ProcessSucceeded => "process_succeeded",
            Self::DatadirVerified => "datadir_verified",
            Self::Failed => "failed",
        }
    }
}

/// Safe operating-system error classification. The raw OS message is never
/// retained because it may contain paths or user names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OsErrorInfo {
    pub class: &'static str,
    pub code: Option<i32>,
}

impl OsErrorInfo {
    pub fn from_io_error(error: &io::Error) -> Self {
        let class = match error.kind() {
            io::ErrorKind::NotFound => "not_found",
            io::ErrorKind::PermissionDenied => "permission_denied",
            io::ErrorKind::InvalidInput => "invalid_input",
            io::ErrorKind::InvalidData => "invalid_data",
            io::ErrorKind::AlreadyExists => "already_exists",
            io::ErrorKind::Interrupted => "interrupted",
            io::ErrorKind::TimedOut => "timed_out",
            io::ErrorKind::WouldBlock => "would_block",
            io::ErrorKind::AddrInUse => "addr_in_use",
            io::ErrorKind::AddrNotAvailable => "addr_not_available",
            io::ErrorKind::BrokenPipe => "broken_pipe",
            io::ErrorKind::ConnectionRefused => "connection_refused",
            io::ErrorKind::ConnectionReset => "connection_reset",
            io::ErrorKind::ConnectionAborted => "connection_aborted",
            io::ErrorKind::NotConnected => "not_connected",
            io::ErrorKind::UnexpectedEof => "unexpected_eof",
            io::ErrorKind::OutOfMemory => "resource_exhausted",
            io::ErrorKind::Unsupported => "unsupported",
            _ => "other",
        };
        Self {
            class,
            code: error.raw_os_error(),
        }
    }
}

/// Sanitized, bounded capture of one child stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizedOutput {
    pub text: String,
    pub original_bytes: usize,
    pub truncated: bool,
    pub invalid_utf8: bool,
    pub empty: bool,
}

impl SanitizedOutput {
    pub fn from_bytes(bytes: &[u8], original_bytes: usize, limit: usize) -> Self {
        let retained = &bytes[..bytes.len().min(limit)];
        let truncated = original_bytes > retained.len();
        let invalid_utf8 = std::str::from_utf8(retained).is_err();
        let text = redact_text(&String::from_utf8_lossy(retained));
        Self {
            text,
            original_bytes,
            truncated,
            invalid_utf8,
            empty: original_bytes == 0,
        }
    }

    pub fn empty() -> Self {
        Self {
            text: String::new(),
            original_bytes: 0,
            truncated: false,
            invalid_utf8: false,
            empty: true,
        }
    }

    /// Single-line form for CLI output. Newlines and tabs never reach the
    /// structured line unescaped.
    pub fn inline(&self) -> String {
        self.text.replace(['\r', '\n', '\t'], " ")
    }
}

/// Structured diagnostic suitable for a future report. All text fields are
/// already redacted and bounded when this value is constructed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitDiagnostic {
    pub timestamp_unix_ms: u128,
    pub operation: &'static str,
    pub executable: String,
    pub executable_sha256: &'static str,
    pub category: DiagnosticCategory,
    pub child_exit_code: Option<i32>,
    pub normal_exit: bool,
    pub stdout: SanitizedOutput,
    pub stderr: SanitizedOutput,
    pub os_error: Option<OsErrorInfo>,
    pub final_validation: FinalValidation,
}

impl InitDiagnostic {
    fn now_unix_ms() -> u128 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or(0)
    }

    fn redacted_executable(executable: &Path) -> String {
        redact_text(&executable.to_string_lossy())
    }

    pub fn spawn_failed(
        executable: &Path,
        error: &io::Error,
        executable_sha256: &'static str,
    ) -> Self {
        Self {
            timestamp_unix_ms: Self::now_unix_ms(),
            operation: OPERATION_MARIADB_INIT,
            executable: Self::redacted_executable(executable),
            executable_sha256,
            category: DiagnosticCategory::ProcessSpawnFailed,
            child_exit_code: None,
            normal_exit: false,
            stdout: SanitizedOutput::empty(),
            stderr: SanitizedOutput::empty(),
            os_error: Some(OsErrorInfo::from_io_error(error)),
            final_validation: FinalValidation::NotEvaluated,
        }
    }

    /// A child started, but its status or captured streams could not be
    /// observed safely. No child exit code is invented for this category.
    pub fn observation_failed(
        executable: &Path,
        error: &io::Error,
        executable_sha256: &'static str,
    ) -> Self {
        Self {
            timestamp_unix_ms: Self::now_unix_ms(),
            operation: OPERATION_MARIADB_INIT,
            executable: Self::redacted_executable(executable),
            executable_sha256,
            category: DiagnosticCategory::ProcessObservationFailed,
            child_exit_code: None,
            normal_exit: false,
            stdout: SanitizedOutput::empty(),
            stderr: SanitizedOutput::empty(),
            os_error: Some(OsErrorInfo::from_io_error(error)),
            final_validation: FinalValidation::NotEvaluated,
        }
    }

    pub fn nonzero_exit(
        executable: &Path,
        child_exit_code: Option<i32>,
        normal_exit: bool,
        stdout: &[u8],
        stdout_original_bytes: usize,
        stderr: &[u8],
        stderr_original_bytes: usize,
        os_error: Option<OsErrorInfo>,
        executable_sha256: &'static str,
    ) -> Self {
        Self {
            timestamp_unix_ms: Self::now_unix_ms(),
            operation: OPERATION_MARIADB_INIT,
            executable: Self::redacted_executable(executable),
            executable_sha256,
            category: DiagnosticCategory::InitializerNonzeroExit,
            child_exit_code,
            normal_exit,
            stdout: SanitizedOutput::from_bytes(
                stdout,
                stdout_original_bytes,
                MAX_DIAGNOSTIC_BYTES,
            ),
            stderr: SanitizedOutput::from_bytes(
                stderr,
                stderr_original_bytes,
                MAX_DIAGNOSTIC_BYTES,
            ),
            os_error,
            final_validation: FinalValidation::NotEvaluated,
        }
    }

    pub fn success(
        executable: &Path,
        child_exit_code: Option<i32>,
        normal_exit: bool,
        stdout: &[u8],
        stdout_original_bytes: usize,
        stderr: &[u8],
        stderr_original_bytes: usize,
        os_error: Option<OsErrorInfo>,
        executable_sha256: &'static str,
    ) -> Self {
        Self {
            timestamp_unix_ms: Self::now_unix_ms(),
            operation: OPERATION_MARIADB_INIT,
            executable: Self::redacted_executable(executable),
            executable_sha256,
            category: DiagnosticCategory::Success,
            child_exit_code,
            normal_exit,
            stdout: SanitizedOutput::from_bytes(
                stdout,
                stdout_original_bytes,
                MAX_DIAGNOSTIC_BYTES,
            ),
            stderr: SanitizedOutput::from_bytes(
                stderr,
                stderr_original_bytes,
                MAX_DIAGNOSTIC_BYTES,
            ),
            os_error,
            final_validation: FinalValidation::ProcessSucceeded,
        }
    }

    /// Stable failure-category code for reports.
    pub fn code(&self) -> &'static str {
        self.category.as_str()
    }

    /// Records the final coordinator validation outcome without changing any
    /// already-redacted process evidence.
    pub fn with_final_validation(mut self, validation: FinalValidation) -> Self {
        self.final_validation = validation;
        self
    }

    /// Stable, secret-free field list for reports and CLI output.
    pub fn report_fields(&self) -> String {
        fn inline_text(value: &str) -> String {
            value.replace(['\r', '\n', '\t'], " ")
        }

        let mut out = String::with_capacity(512);
        let _ = write!(
            out,
            "ts_ms={} operation={} executable={} exe_sha256={} category={} child_exit={} normal_exit={} stdout=\"{}\" stdout_bytes={} stdout_truncated={} invalid_stdout_utf8={} stderr=\"{}\" stderr_bytes={} stderr_truncated={} invalid_stderr_utf8={} os_error={} os_code={} final_validation={}",
            self.timestamp_unix_ms,
            self.operation,
            inline_text(&self.executable),
            self.executable_sha256,
            self.category.as_str(),
            self.child_exit_code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "none".to_string()),
            self.normal_exit,
            self.stdout.inline(),
            self.stdout.original_bytes,
            self.stdout.truncated,
            self.stdout.invalid_utf8,
            self.stderr.inline(),
            self.stderr.original_bytes,
            self.stderr.truncated,
            self.stderr.invalid_utf8,
            self.os_error
                .map(|info| info.class)
                .unwrap_or("none"),
            self.os_error
                .and_then(|info| info.code)
                .map(|code| code.to_string())
                .unwrap_or_else(|| "none".to_string()),
            self.final_validation.as_str()
        );
        out
    }
}

/// Counts bytes drained past the retention limit without storing them.
#[derive(Default)]
struct CountingSink(usize);

impl IoWrite for CountingSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reads at most `limit` bytes into memory, then drains and counts the rest.
/// This keeps diagnostics bounded even when a child writes a large amount.
pub fn drain_bounded<R: Read>(mut reader: R, limit: usize) -> io::Result<(Vec<u8>, usize)> {
    let mut kept = Vec::with_capacity(limit.saturating_add(1));
    {
        let mut limited = reader.by_ref().take(limit.saturating_add(1) as u64);
        limited.read_to_end(&mut kept)?;
    }
    let read_len = kept.len();
    let mut sink = CountingSink::default();
    io::copy(&mut reader, &mut sink)?;
    let original_bytes = read_len.saturating_add(sink.0);
    kept.truncate(limit);
    Ok((kept, original_bytes))
}

/// Redacts secret-like values from arbitrary diagnostic text.
///
/// Existing `logging::redact` handles 64-character hex tokens and known
/// legacy field names. This adds assignments, bearer credentials,
/// credential-bearing CLI flags, and Windows user-path components.
pub fn redact_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for (index, line) in input.lines().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str(&redact_line(line));
    }
    out
}

fn redact_line(line: &str) -> String {
    let mut current = crate::logging::redact(line);
    current = redact_assignments(&current);
    current = redact_bearer(&current);
    redact_windows_users(&current)
}

const SECRET_KEYS: [&str; 26] = [
    "password=",
    "passwd=",
    "pwd=",
    "pass=",
    "secret=",
    "token=",
    "token_hex=",
    "control.token=",
    "control_token=",
    "plaintext=",
    "dpapi_plaintext=",
    "credential=",
    "api_key=",
    "apikey=",
    "app_key=",
    "appkey=",
    "authorization=",
    "authorization:",
    "auth=",
    "auth:",
    "--password=",
    "--passwd=",
    "--secret=",
    "--token=",
    "--api-key=",
    "--auth=",
];

fn redact_assignments(input: &str) -> String {
    let mut current = input.to_string();
    for key in SECRET_KEYS {
        current = redact_one_key(&current, key);
    }
    current
}

fn redact_one_key(input: &str, key: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;

    while let Some(offset) = lower[cursor..].find(key) {
        let key_start = cursor + offset;
        out.push_str(&input[cursor..key_start + key.len()]);
        let mut value_start = key_start + key.len();
        let bytes = input.as_bytes();
        while value_start < bytes.len() && matches!(bytes[value_start], b' ' | b'\t') {
            out.push(bytes[value_start] as char);
            value_start += 1;
        }
        if value_start >= bytes.len() {
            cursor = value_start;
            break;
        }

        let mut value_end = value_start;
        while value_end < bytes.len() {
            let byte = bytes[value_end];
            if byte.is_ascii_whitespace()
                || matches!(byte, b',' | b';' | b'"' | b'\'' | b')' | b']')
            {
                break;
            }
            value_end += 1;
        }

        let first_token = &input[value_start..value_end];
        if first_token == "[REDACTED" && bytes.get(value_end) == Some(&b']') {
            out.push_str("[REDACTED]");
            cursor = value_end + 1;
            continue;
        }
        if first_token.eq_ignore_ascii_case("bearer") || first_token.eq_ignore_ascii_case("basic") {
            let mut token_start = value_end;
            while token_start < bytes.len() && matches!(bytes[token_start], b' ' | b'\t') {
                token_start += 1;
            }
            let mut token_end = token_start;
            while token_end < bytes.len() && !bytes[token_end].is_ascii_whitespace() {
                token_end += 1;
            }
            value_end = token_end;
        }

        if value_end > value_start {
            out.push_str("[REDACTED]");
        }
        cursor = value_end;
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_bearer(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let marker = "bearer ";
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    while let Some(offset) = lower[cursor..].find(marker) {
        let start = cursor + offset + marker.len();
        out.push_str(&input[cursor..start]);
        let bytes = input.as_bytes();
        let mut end = start;
        while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
            end += 1;
        }
        if end > start && &input[start..end] != "[REDACTED]" {
            out.push_str("[REDACTED]");
        } else {
            out.push_str(&input[start..end]);
        }
        cursor = end;
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_windows_users(input: &str) -> String {
    const MARKERS: [&str; 2] = ["users\\", "users/"];
    let lower = input.to_ascii_lowercase();
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut index = 0usize;

    while index < bytes.len() {
        let marker_len = MARKERS
            .iter()
            .find(|marker| lower[index..].starts_with(**marker))
            .map(|marker| marker.len());
        if let Some(marker_len) = marker_len {
            let component_start = index + marker_len;
            let mut component_end = component_start;
            while component_end < bytes.len()
                && !matches!(bytes[component_end], b'\\' | b'/' | b' ' | b'"')
            {
                component_end += 1;
            }
            if component_end > component_start {
                out.push_str(&input[index..component_start]);
                out.push_str("<redacted>");
                index = component_end;
                continue;
            }
        }
        let character = input[index..].chars().next().expect("character exists");
        out.push(character);
        index += character.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_token_like_values_and_keeps_context() {
        let token = "ab".repeat(32);
        let input = format!("token_hex={} cmd=ping", token);
        let output = redact_text(&input);
        assert!(!output.contains(&token));
        assert!(output.contains("[REDACTED]"));
        assert!(output.contains("cmd=ping"));
    }

    #[test]
    fn redacts_password_assignment_and_credential_flag() {
        let output = redact_text("password=hunter2 --password=other cmd=ping");
        assert!(!output.contains("hunter2"));
        assert!(!output.contains("other"));
        assert!(output.contains("cmd=ping"));
    }

    #[test]
    fn redacts_authorization_bearer_value() {
        let output = redact_text("Authorization: Bearer abc123 def=ok");
        assert!(!output.contains("abc123"));
        assert!(output.contains("[REDACTED]"));
        assert!(output.contains("def=ok"));
    }

    #[test]
    fn redacts_windows_user_component() {
        let output = redact_text(r"C:\Users\SomeUser\AppData\my.ini");
        assert!(!output.contains("SomeUser"));
        assert!(output.contains(r"C:\Users\<redacted>\AppData\my.ini"));
    }

    #[test]
    fn preserves_multiline_structure() {
        let output = redact_text("line one\nline two\n");
        assert_eq!(output, "line one\nline two");
    }

    #[test]
    fn sanitizes_invalid_utf8_and_reports_it() {
        let bytes = [b'o', b'k', 0xFF, b'x'];
        let output = SanitizedOutput::from_bytes(&bytes, bytes.len(), MAX_DIAGNOSTIC_BYTES);
        assert!(output.invalid_utf8);
        assert!(!output.truncated);
        assert!(output.text.contains("ok"));
    }

    #[test]
    fn empty_output_is_explicit() {
        let output = SanitizedOutput::from_bytes(b"", 0, MAX_DIAGNOSTIC_BYTES);
        assert!(output.empty);
        assert_eq!(output.inline(), "");
    }

    #[test]
    fn oversized_output_is_truncated() {
        let bytes = vec![b'a'; MAX_DIAGNOSTIC_BYTES + 100];
        let output = SanitizedOutput::from_bytes(&bytes, bytes.len(), MAX_DIAGNOSTIC_BYTES);
        assert!(output.truncated);
        assert_eq!(output.text.len(), MAX_DIAGNOSTIC_BYTES);
        assert_eq!(output.original_bytes, MAX_DIAGNOSTIC_BYTES + 100);
    }

    #[test]
    fn drain_bounded_caps_memory_and_counts_all_bytes() {
        let data = vec![b'z'; MAX_DIAGNOSTIC_BYTES * 3];
        let (kept, total) = drain_bounded(data.as_slice(), MAX_DIAGNOSTIC_BYTES).expect("drain");
        assert_eq!(kept.len(), MAX_DIAGNOSTIC_BYTES);
        assert_eq!(total, data.len());
    }

    #[test]
    fn serialization_includes_contract_fields_and_is_redacted() {
        let secret = "ab".repeat(32);
        let stderr = format!("password=hunter2 token={} keep=context", secret);
        let diagnostic = InitDiagnostic::nonzero_exit(
            Path::new(r"C:\Users\SyntheticUser\mariadb-install-db.exe"),
            Some(7),
            true,
            b"stdout context",
            14,
            stderr.as_bytes(),
            stderr.len(),
            None,
            "test-sha256",
        );

        let rendered = diagnostic.report_fields();
        for field in [
            "ts_ms=",
            "operation=mariadb_initialize_datadir",
            "exe_sha256=test-sha256",
            "category=initializer_nonzero_exit",
            "child_exit=7",
            "normal_exit=true",
            "stdout=\"stdout context\"",
            "stdout_truncated=false",
            "stderr=\"password=[REDACTED] token=[REDACTED] keep=context\"",
            "stderr_truncated=false",
            "os_error=none",
            "os_code=none",
            "final_validation=not_evaluated",
        ] {
            assert!(
                rendered.contains(field),
                "missing field: {} in {}",
                field,
                rendered
            );
        }
        assert!(!rendered.contains("SyntheticUser"));
        assert!(!rendered.contains("hunter2"));
        assert!(!rendered.contains(&secret));
        assert!(!rendered.contains('\n'));
    }

    #[test]
    fn spawn_serialization_never_invents_a_child_exit_code() {
        let diagnostic = InitDiagnostic::spawn_failed(
            Path::new("mariadb-install-db.exe"),
            &std::io::Error::from(std::io::ErrorKind::PermissionDenied),
            "test-sha256",
        );
        let rendered = diagnostic.report_fields();
        assert!(rendered.contains("category=process_spawn_failed"));
        assert!(rendered.contains("child_exit=none"));
        assert!(rendered.contains("os_error=permission_denied"));
        assert!(rendered.contains("final_validation=not_evaluated"));
    }
}
