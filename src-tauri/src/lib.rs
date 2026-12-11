mod helper_lifecycle;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(serde::Serialize)]
pub struct RuntimeStatus {
    pub ok: bool,
    pub code: String,
    pub message: String,
    pub data: String,
}

fn state_dir() -> PathBuf {
    if let Ok(value) = std::env::var("APPLYMATE_STATE_DIR") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    let appdata = std::env::var("APPDATA")
        .unwrap_or_else(|_| "C:\\Users\\Public\\AppData\\Roaming".to_string());
    PathBuf::from(appdata).join("ApplyMate").join("runtime-state")
}

fn install_id(state_dir: &Path) -> Result<String, String> {
    let text = fs::read_to_string(state_dir.join("install.id"))
        .map_err(|_| "install id unavailable".to_string())?;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("install_id=") {
            let value = value.trim();
            if value.len() == 16 && value.chars().all(|c| c.is_ascii_hexdigit()) {
                return Ok(value.to_string());
            }
        }
    }
    Err("install id unavailable".to_string())
}

/// Parses the exact non-secret control token record written by
/// `state.rs::provision_with_install_id_policy`. The file is never a raw token:
/// it is a v=1 record with four fields. Malformed, missing or expired records
/// are rejected without echoing their contents.
fn read_control_token(state_dir: &Path) -> Result<String, String> {
    let text = fs::read_to_string(state_dir.join("control.token"))
        .map_err(|_| "control token unavailable".to_string())?;
    let mut version = None;
    let mut token_hex = None;
    let mut issued = None;
    let mut expires = None;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("v=") {
            version = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("token_hex=") {
            token_hex = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("issued_unix_ms=") {
            issued = value.trim().parse::<u64>().ok();
        } else if let Some(value) = line.strip_prefix("expires_unix_ms=") {
            expires = value.trim().parse::<u64>().ok();
        }
    }
    if version.as_deref() != Some("1") {
        return Err("invalid token record".to_string());
    }
    let token = token_hex.ok_or_else(|| "invalid token record".to_string())?;
    if token.len() != 64 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid token record".to_string());
    }
    let issued = issued.ok_or_else(|| "invalid token record".to_string())?;
    let expires = expires.ok_or_else(|| "invalid token record".to_string())?;
    if expires <= issued {
        return Err("invalid token record".to_string());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);
    if now > 0 && now >= expires {
        return Err("control token expired".to_string());
    }
    Ok(token)
}

fn random_hex_16() -> Result<String, String> {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            halgorithm: *mut std::ffi::c_void,
            pbbuffer: *mut u8,
            cbbuffer: u32,
            dwflags: u32,
        ) -> i32;
    }
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
    let mut bytes = [0u8; 16];
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err("nonce unavailable".to_string());
    }
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn read_frame(file: &mut fs::File) -> Result<String, String> {
    let mut header = [0u8; 4];
    file.read_exact(&mut header)
        .map_err(|_| "pipe read failed".to_string())?;
    let length = u32::from_le_bytes(header) as usize;
    if !(12..=4096).contains(&length) {
        return Err("invalid frame length".to_string());
    }
    let mut payload = vec![0u8; length];
    file.read_exact(&mut payload)
        .map_err(|_| "pipe read failed".to_string())?;
    String::from_utf8(payload).map_err(|_| "invalid frame".to_string())
}

fn write_frame(file: &mut fs::File, payload: &str) -> Result<(), String> {
    let bytes = payload.as_bytes();
    let header = (bytes.len() as u32).to_le_bytes();
    file.write_all(&header)
        .and_then(|_| file.write_all(bytes))
        .and_then(|_| file.flush())
        .map_err(|_| "pipe write failed".to_string())
}

fn field(frame: &str, prefix: &str) -> String {
    for line in frame.lines() {
        if let Some(value) = line.strip_prefix(prefix) {
            return value.to_string();
        }
    }
    String::new()
}

fn session_from_hello(frame: &str) -> Result<String, String> {
    let data = field(frame, "D:");
    let marker = "\"session_hex\":\"";
    let start = data
        .find(marker)
        .ok_or_else(|| "invalid helper response".to_string())?
        + marker.len();
    let rest = &data[start..];
    let end = rest
        .find('"')
        .ok_or_else(|| "invalid helper response".to_string())?;
    let session = &rest[..end];
    if session.len() == 32 && session.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(session.to_string())
    } else {
        Err("invalid helper response".to_string())
    }
}

fn open_pipe(pipe: &str, timeout: Duration) -> Result<fs::File, String> {
    let deadline = Instant::now() + timeout;
    loop {
        match fs::OpenOptions::new().read(true).write(true).open(pipe) {
            Ok(file) => return Ok(file),
            Err(_) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return Err("helper unavailable".to_string()),
        }
    }
}

fn exchange(pipe: &str, request: &str) -> Result<String, String> {
    let mut file = open_pipe(pipe, Duration::from_secs(5))?;
    write_frame(&mut file, request)?;
    read_frame(&mut file)
}

fn helper_call(command: &str) -> Result<String, String> {
    // Reuse or start the install-owned helper before opening its pipe. The
    // lifecycle module verifies ownership and never terminates a process.
    helper_lifecycle::ensure_helper()?;
    let state_dir = state_dir();
    let install = install_id(&state_dir)?;
    let token = read_control_token(&state_dir)?;
    let pipe = format!(r"\\.\pipe\ApplyMate.RuntimeManager.{}", install);

    // The helper serves exactly one framed request per connection. Each step
    // must therefore use a fresh connection.
    let hello = exchange(
        &pipe,
        &format!(
            "APPLYRM2\nT:{}\nC:hello\nN:{}\nO:0\nL:0\n\n",
            token,
            random_hex_16()?
        ),
    )?;
    if field(&hello, "C:") != "OK" {
        return Err(format!(
            "{}: {}",
            field(&hello, "C:"),
            field(&hello, "D:")
        ));
    }
    let session = session_from_hello(&hello)?;

    let response = exchange(
        &pipe,
        &format!(
            "APPLYRM2\nT:{}\nS:{}\nC:{}\nN:{}\nO:0\nL:0\n\n",
            token,
            session,
            command,
            random_hex_16()?
        ),
    )?;
    let code = field(&response, "C:");
    let data = field(&response, "D:");
    if code == "OK" {
        Ok(data)
    } else {
        Err(format!("{code}: {data}"))
    }
}

fn ok_status(message: &str, data: String) -> RuntimeStatus {
    RuntimeStatus {
        ok: true,
        code: "OK".to_string(),
        message: message.to_string(),
        data,
    }
}

fn err_status(code: &str, message: &str) -> RuntimeStatus {
    RuntimeStatus {
        ok: false,
        code: code.to_string(),
        message: message.to_string(),
        data: String::new(),
    }
}

pub(crate) fn identity_paths_equal(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => a == b,
    }
}

/// Packaged D-01 layout: both `ApplyMate.exe` and `ApplyMate.RuntimeManager.exe`
/// sit directly in the install root. No `runtime\` subdirectory is consulted.
pub(crate) fn resolve_install_root() -> Result<PathBuf, String> {
    if let Ok(value) = std::env::var("APPLYMATE_INSTALL_ROOT") {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            return Ok(path);
        }
    }
    let exe = std::env::current_exe().map_err(|_| "install root unavailable".to_string())?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "install root unavailable".to_string())
}

fn runtime_manager_exe(install_root: &Path) -> PathBuf {
    install_root.join("ApplyMate.RuntimeManager.exe")
}

#[tauri::command]
fn runtime_status() -> Result<RuntimeStatus, String> {
    helper_call("status").map(|data| ok_status("runtime status", data))
}

#[tauri::command]
fn runtime_preflight() -> Result<RuntimeStatus, String> {
    helper_call("preflight").map(|data| ok_status("preflight", data))
}

#[tauri::command]
fn runtime_health() -> Result<RuntimeStatus, String> {
    helper_call("health").map(|data| ok_status("health", data))
}

#[tauri::command]
fn runtime_logs() -> Result<RuntimeStatus, String> {
    helper_call("logs").map(|data| ok_status("logs", data))
}

#[tauri::command]
fn runtime_start() -> Result<RuntimeStatus, String> {
    helper_call("start").map(|data| ok_status("start requested", data))
}

#[tauri::command]
fn runtime_stop() -> Result<RuntimeStatus, String> {
    helper_call("stop").map(|data| ok_status("stop requested", data))
}

#[tauri::command]
fn runtime_first_run_complete() -> Result<RuntimeStatus, String> {
    let install_root = resolve_install_root()?;
    let rm = runtime_manager_exe(&install_root);
    if !rm.is_file() {
        return Ok(err_status(
            "HELPER_UNAVAILABLE",
            "Runtime Manager executable not found",
        ));
    }
    let state = state_dir();
    // Ensure the parent user-data dir exists; Runtime Manager will validate/create as needed.
    if let Some(parent) = state.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let output = Command::new(&rm)
        .arg("first-run-complete")
        .arg("--install-root")
        .arg(&install_root)
        .arg("--user-data-root")
        .arg(state.parent().unwrap_or(&state))
        .arg("--state-dir")
        .arg(&state)
        .arg("--execute")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| "first-run-complete failed to start".to_string())?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    // Never return stderr/stdout raw if it could be noisy; only return the fixed result line.
    let result_line = stdout
        .lines()
        .rev()
        .find(|l| l.starts_with("first-run-complete result="))
        .unwrap_or(stdout.as_str())
        .to_string();
    if output.status.success() {
        Ok(ok_status("first-run complete", result_line))
    } else {
        let code = result_line
            .split_whitespace()
            .find_map(|p| p.strip_prefix("code="))
            .unwrap_or("FIRST_RUN_FAILED")
            .to_string();
        let msg = if stderr.is_empty() || result_line.is_empty() {
            "first-run-complete failed".to_string()
        } else {
            result_line
        };
        Ok(err_status(&code, &msg))
    }
}

/// Client (webview) persistent log: one active file plus rotated backups,
/// hard size cap so a malfunctioning page can never fill the disk.
const CLIENT_LOG_MAX_BYTES: u64 = 1_048_576;
const CLIENT_LOG_BACKUPS: usize = 3;
const CLIENT_LOG_MAX_MESSAGE_CHARS: usize = 2_000;
const CLIENT_LOG_MAX_META_CHARS: usize = 4_000;

fn sanitize_log_text(input: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(max_chars.min(input.len()));
    for ch in input.chars() {
        if out.chars().count() >= max_chars {
            break;
        }
        out.push(if ch.is_control() { ' ' } else { ch });
    }
    out
}

fn rotate_client_log(log_file: &Path) -> Result<(), String> {
    for i in (1..CLIENT_LOG_BACKUPS).rev() {
        let from = log_file.with_extension(format!("log.{i}"));
        let to = log_file.with_extension(format!("log.{}", i + 1));
        if from.is_file() {
            let _ = fs::remove_file(&to);
            fs::rename(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    let first = log_file.with_extension("log.1");
    let _ = fs::remove_file(&first);
    fs::rename(log_file, &first).map_err(|e| e.to_string())
}

fn append_client_log(log_dir: &Path, line: &str) -> Result<(), String> {
    fs::create_dir_all(log_dir).map_err(|e| e.to_string())?;
    let log_file = log_dir.join("client.log");
    if let Ok(meta) = fs::metadata(&log_file) {
        if meta.len() >= CLIENT_LOG_MAX_BYTES {
            rotate_client_log(&log_file)?;
        }
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_file)
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())
}

/// Persists one sanitized webview log event under the runtime state logs
/// directory. The webview layer redacts secrets before sending; this
/// command additionally caps lengths, strips control characters (log
/// injection), whitelists levels, and rotates by size.
#[tauri::command]
fn log_client_event(
    level: String,
    message: String,
    meta: Option<serde_json::Value>,
) -> Result<(), String> {
    if !matches!(level.as_str(), "debug" | "info" | "warn" | "error") {
        return Err("invalid log level".to_string());
    }
    let message = sanitize_log_text(&message, CLIENT_LOG_MAX_MESSAGE_CHARS);
    let meta_json = match &meta {
        Some(value) => sanitize_log_text(
            &serde_json::to_string(value).map_err(|e| e.to_string())?,
            CLIENT_LOG_MAX_META_CHARS,
        ),
        None => String::new(),
    };
    let ts_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let line = format!("ts_ms={ts_ms} level={level} source=webview message={message} meta={meta_json}");
    append_client_log(&state_dir().join("logs"), &line)
}

fn extract_service_port(data: &str, role: &str) -> Option<u16> {
    let marker = format!("\"role\":\"{}\",\"port\":", role);
    let start = data.find(&marker)? + marker.len();
    let digits: String = data[start..]
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    digits.parse::<u16>().ok()
}

/// Loads the SPA from the helper-reported Laravel origin. Same-origin loading
/// keeps Sanctum cookies, CSRF cookies and router paths working in Tauri.
fn backend_origin_once() -> Result<String, String> {
    let status = helper_call("status")?;
    let port = extract_service_port(&status, "laravel")
        .ok_or_else(|| "managed Laravel port unavailable".to_string())?;
    if port < 8080 || port > 8090 {
        return Err("managed Laravel port outside approved range".to_string());
    }
    Ok(format!("http://127.0.0.1:{}", port))
}

/// Bounded wait for the local runtime. The launcher starts the Runtime Manager
/// and services before the shell, so this only absorbs short startup races and
/// never loops forever.
fn backend_origin() -> Result<String, String> {
    let mut last_error = String::from("managed backend not ready");
    for _ in 0..30 {
        match backend_origin_once() {
            Ok(origin) => return Ok(origin),
            Err(error) => last_error = error,
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err(last_error)
}

pub fn run() {
    let app_url = match backend_origin() {
        Ok(origin) => format!("{}/", origin),
        Err(error) => {
            // No managed backend: load the bundled shell, which shows a clear
            // connection error from its authentication forms.
            eprintln!("ApplyMate backend unavailable: {}", error);
            "index.html".to_string()
        }
    };

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            runtime_status,
            runtime_preflight,
            runtime_health,
            runtime_logs,
            runtime_start,
            runtime_stop,
            runtime_first_run_complete,
            log_client_event
        ])
        .setup(move |app| {
            let url = if app_url.starts_with("http://") {
                tauri::WebviewUrl::External(app_url.parse()?)
            } else {
                tauri::WebviewUrl::App(std::path::PathBuf::from(app_url))
            };
            tauri::WebviewWindowBuilder::new(app, "main", url)
                .title("ApplyMate")
                .inner_size(1280.0, 800.0)
                .min_inner_size(640.0, 480.0)
                .center()
                .resizable(true)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the ApplyMate shell");
}

#[cfg(test)]
mod tests {
    use super::{session_from_hello, RuntimeStatus};
    use std::path::PathBuf;

    #[test]
    fn runtime_status_serializes_helper_json_as_an_opaque_string() {
        let status = RuntimeStatus {
            ok: true,
            code: "OK".to_string(),
            message: "current status".to_string(),
            data: r#"{"lifecycle_state":"ready","commands":[{"role":"queue-worker","state":"running","ready":false}]}"#
                .to_string(),
        };
        let json = serde_json::to_string(&status).expect("serialize");
        assert!(json.contains("\"ok\":true"));
        assert!(json.contains("\"code\":\"OK\""));
        assert!(json.contains("\\\"lifecycle_state\\\":\\\"ready\\\""));
        assert!(json.contains("\\\"ready\\\":false"));
        assert!(!json.contains("\"lifecycle_state\":\"ready\""));
    }

    #[test]
    fn control_token_record_is_parsed_and_raw_text_is_rejected() {
        let dir = std::env::temp_dir().join(format!(
            "applymate-token-parse-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let token = "a".repeat(64);
        std::fs::write(
            dir.join("control.token"),
            format!("v=1\ntoken_hex={}\nissued_unix_ms=1\nexpires_unix_ms=18446744073709551615\n", token),
        )
        .expect("token record");
        assert_eq!(super::read_control_token(&dir).expect("valid record"), token);

        std::fs::write(dir.join("control.token"), token.clone()).expect("raw token");
        assert!(super::read_control_token(&dir).is_err());

        std::fs::write(
            dir.join("control.token"),
            format!("v=2\ntoken_hex={}\nissued_unix_ms=1\nexpires_unix_ms=18446744073709551615\n", token),
        )
        .expect("wrong version");
        assert!(super::read_control_token(&dir).is_err());

        std::fs::write(
            dir.join("control.token"),
            "v=1\ntoken_hex=zz\nissued_unix_ms=1\nexpires_unix_ms=18446744073709551615\n",
        )
        .expect("bad token");
        assert!(super::read_control_token(&dir).is_err());
    }

    #[test]
    fn helper_lives_in_install_root_not_runtime_subdirectory() {
        let install = PathBuf::from(r"C:\isolated\install");
        assert_eq!(
            super::runtime_manager_exe(&install),
            PathBuf::from(r"C:\isolated\install\ApplyMate.RuntimeManager.exe")
        );
    }

    #[test]
    fn client_log_sanitizes_controls_and_truncates() {
        assert_eq!(super::sanitize_log_text("a\nb\rc\td", 100), "a b c d");
        let long = "x".repeat(5_000);
        assert_eq!(super::sanitize_log_text(&long, 10).chars().count(), 10);
    }

    #[test]
    fn client_log_rotates_at_size_limit() {
        let dir = std::env::temp_dir().join(format!(
            "applymate-client-log-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);

        let big = "x".repeat(600_000);
        super::append_client_log(&dir, &big).expect("first append");
        super::append_client_log(&dir, &big).expect("second append");
        // File is now over the cap; the next append must rotate first.
        super::append_client_log(&dir, "small").expect("third append");

        assert!(dir.join("client.log.1").is_file(), "rotated backup kept");
        let current = std::fs::read_to_string(dir.join("client.log")).expect("current log");
        assert_eq!(current.trim(), "small");
        assert!(!dir.join("client.log.2").exists(), "only one rotation so far");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hello_session_is_extracted() {
        let frame = "APPLYRM1\nC:OK\nM:helper session\nD:{\"session_hex\":\"0123456789abcdef0123456789abcdef\"}\n";
        assert_eq!(
            session_from_hello(frame).expect("session"),
            "0123456789abcdef0123456789abcdef"
        );
    }
}

/// Regression coverage for the Tauri 2 capability that unblocks the Runtime
/// Manager IPC from the managed loopback origin. These tests exercise the same
/// URLPattern engine (`tauri::utils::acl::RemoteUrlPattern`) that the runtime
/// uses to resolve remote capability access.
#[cfg(test)]
mod acl_capability_tests {
    use tauri::utils::acl::RemoteUrlPattern;
    use tauri::Url;

    const CAPABILITY: &str = include_str!("../capabilities/default.json");

    const EXPECTED_PERMISSIONS: [&str; 8] = [
        "allow-runtime-status",
        "allow-runtime-preflight",
        "allow-runtime-health",
        "allow-runtime-logs",
        "allow-runtime-start",
        "allow-runtime-stop",
        "allow-runtime-first-run-complete",
        "allow-log-client-event",
    ];

    fn capability() -> serde_json::Value {
        serde_json::from_str(CAPABILITY).expect("capability is valid JSON")
    }

    fn remote_urls() -> Vec<String> {
        capability()["remote"]["urls"]
            .as_array()
            .expect("remote.urls is an array")
            .iter()
            .map(|value| value.as_str().expect("url is a string").to_string())
            .collect()
    }

    fn patterns() -> Vec<RemoteUrlPattern> {
        remote_urls()
            .iter()
            .map(|url| url.parse::<RemoteUrlPattern>().expect("valid URLPattern"))
            .collect()
    }

    fn allowed(url: &str) -> bool {
        let url: Url = url.parse().expect("valid test URL");
        patterns().iter().any(|pattern| pattern.test(&url))
    }

    #[test]
    fn capability_is_scoped_to_the_main_window_and_the_approved_commands() {
        let capability = capability();

        assert_eq!(capability["windows"], serde_json::json!(["main"]));
        assert_eq!(capability["local"], serde_json::json!(true));

        let permissions: Vec<&str> = capability["permissions"]
            .as_array()
            .expect("permissions is an array")
            .iter()
            .map(|value| value.as_str().expect("permission is a string"))
            .collect();
        assert_eq!(permissions, EXPECTED_PERMISSIONS);

        // No plugin namespaced (filesystem/shell/process/credential/dialog)
        // permissions and no wildcard entries.
        for permission in &permissions {
            assert!(!permission.contains(':'), "unexpected plugin permission {permission}");
            assert_ne!(*permission, "*");
            assert!(!permission.contains('*'));
        }
    }

    #[test]
    fn remote_urls_are_exact_loopback_ports_without_wildcards() {
        let urls = remote_urls();
        let expected: Vec<String> = (8080..=8090)
            .map(|port| format!("http://127.0.0.1:{port}"))
            .collect();

        assert_eq!(urls, expected);
        for url in &urls {
            assert!(!url.contains('*'), "wildcard host/port is forbidden: {url}");
            assert!(url.starts_with("http://127.0.0.1:"), "non-loopback origin: {url}");
        }
    }

    #[test]
    fn intended_loopback_origins_can_reach_the_runtime_commands() {
        for port in 8080..=8090 {
            assert!(allowed(&format!("http://127.0.0.1:{port}/")));
            assert!(allowed(&format!("http://127.0.0.1:{port}/jobs?page=2")));
            assert!(allowed(&format!("http://127.0.0.1:{port}/#/dashboard")));
        }
    }

    #[test]
    fn unexpected_hosts_ports_and_external_sites_are_denied() {
        assert!(!allowed("http://127.0.0.2:8080/"));
        assert!(!allowed("http://localhost:8080/"));
        assert!(!allowed("http://127.0.0.1:8079/"));
        assert!(!allowed("http://127.0.0.1:8091/"));
        assert!(!allowed("https://127.0.0.1:8080/"));
        assert!(!allowed("https://evil.example/"));
        assert!(!allowed("http://127.0.0.1.evil.example:8080/"));
        assert!(!allowed("http://evil.example:8080/"));
    }
}
