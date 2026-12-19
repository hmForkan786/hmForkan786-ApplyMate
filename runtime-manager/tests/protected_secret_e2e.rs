//! Isolated cross-language integration: Rust protected store -> Python Worker.
//!
//! Uses only synthetic tokens, temporary state directories, and in-process
//! HTTP via FastAPI TestClient. No real service, database, or production state
//! is touched. Skips when the Worker virtual environment is unavailable.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use applymate_runtime_manager::runtime_secrets::RuntimeSecrets;
use applymate_runtime_manager::worker_probe::SecretProvider;
use applymate_runtime_manager::worker_secret_provider::ProtectedWorkerSecrets;

const INSTALL: &str = "0123456789abcdef";
const WRONG_INSTALL: &str = "ffffffffffffffff";
const TOKEN: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc";
const SEPARATOR: &[u8] = b"\n--PAYLOAD--\n";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace")
        .to_path_buf()
}

fn temp_state() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "applymate-e2e-secret-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp state dir");
    dir
}

fn write_install(state_dir: &Path, install: &str) {
    fs::write(
        state_dir.join("install.id"),
        format!("install_id={}\n", install),
    )
    .expect("install.id");
}

fn write_token(state_dir: &Path) {
    RuntimeSecrets::for_state_dir(state_dir)
        .create_worker_token(INSTALL, 1, TOKEN)
        .expect("create synthetic protected token");
}

fn token_path(state_dir: &Path) -> PathBuf {
    state_dir.join("secrets").join("worker_token.v1.bin")
}

fn run_probe(
    state_dir: &Path,
    scenario: &str,
    appdata: &Path,
    stdin_token: Option<&str>,
) -> (String, String) {
    let root = workspace();
    let worker_dir = root.join("worker");
    let python = std::env::var_os("APPLYRM_WORKER_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| worker_dir.join(".venv").join("Scripts").join("python.exe"));
    let script = worker_dir.join("tests").join("e2e_probe.py");

    let mut command = Command::new(python);
    command
        .arg(&script)
        .arg("--state-dir")
        .arg(state_dir)
        .arg("--scenario")
        .arg(scenario)
        .current_dir(&worker_dir)
        .env("APPDATA", appdata)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("spawn isolated Python probe");
    if let Some(stdin) = child.stdin.as_mut() {
        if let Some(token) = stdin_token {
            stdin.write_all(token.as_bytes()).expect("write stdin");
        }
    }
    let output = child.wait_with_output().expect("wait for Python probe");
    assert!(
        output.status.success(),
        "python probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        String::from_utf8(output.stdout).expect("stdout utf8"),
        String::from_utf8(output.stderr).expect("stderr utf8"),
    )
}

fn assert_line(stdout: &str, expected: &str) {
    assert!(
        stdout.lines().any(|line| line == expected),
        "missing {} in output:\n{}",
        expected,
        stdout
    );
}

fn assert_no_token(stdout: &str, stderr: &str) {
    assert!(!stdout.contains(TOKEN), "token leaked to stdout");
    assert!(!stderr.contains(TOKEN), "token leaked to stderr");
}

#[test]
fn rust_and_python_share_protected_worker_token() {
    let root = workspace();
    let worker_dir = root.join("worker");
    let python = std::env::var_os("APPLYRM_WORKER_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| worker_dir.join(".venv").join("Scripts").join("python.exe"));
    if !python.exists() || !worker_dir.join("tests").join("e2e_probe.py").exists() {
        eprintln!("SKIP: Worker virtual environment or probe script unavailable");
        return;
    }

    let state_dir = temp_state();
    let appdata = state_dir.join("appdata");
    fs::create_dir_all(&appdata).expect("appdata");
    write_install(&state_dir, INSTALL);
    write_token(&state_dir);

    // 1-6, 10: custom state dir, exact record, auth, rejections, no fallback.
    let (stdout, stderr) = run_probe(&state_dir, "valid", &appdata, Some(TOKEN));
    for expected in [
        "custom_state_dir=true",
        "load_none=false",
        "token_matches=true",
        "ready_ok=true",
        "wrong_rejected=true",
        "missing_rejected=true",
        "tasks_rejected=true",
    ] {
        assert_line(&stdout, expected);
    }
    assert_no_token(&stdout, &stderr);

    // 4: Runtime Manager provider retrieves the same synthetic token.
    let provider = ProtectedWorkerSecrets::new(
        Arc::new(RuntimeSecrets::for_state_dir(&state_dir)),
        INSTALL.to_string(),
    );
    assert_eq!(provider.worker_token().as_deref(), Some(TOKEN));
    assert_no_token(&format!("{:?}", provider), "");

    // 7: missing protected token fails closed.
    fs::remove_file(token_path(&state_dir)).expect("remove token");
    let (stdout, stderr) = run_probe(&state_dir, "missing", &appdata, None);
    assert_line(&stdout, "load_none=true");
    assert_line(&stdout, "ready_rejected=true");
    assert_no_token(&stdout, &stderr);

    // 8: wrong install ID fails closed.
    write_token(&state_dir);
    write_install(&state_dir, WRONG_INSTALL);
    let (stdout, stderr) = run_probe(&state_dir, "wrong_install", &appdata, None);
    assert_line(&stdout, "load_none=true");
    assert_line(&stdout, "ready_rejected=true");
    assert_no_token(&stdout, &stderr);

    // 9: corrupt DPAPI ciphertext fails closed.
    write_install(&state_dir, INSTALL);
    let path = token_path(&state_dir);
    let mut bytes = fs::read(&path).expect("read protected file");
    let index = bytes
        .windows(SEPARATOR.len())
        .position(|window| window == SEPARATOR)
        .expect("separator")
        + SEPARATOR.len();
    bytes[index] ^= 0xff;
    fs::write(&path, bytes).expect("write corrupt payload");
    let (stdout, stderr) = run_probe(&state_dir, "corrupt", &appdata, None);
    assert_line(&stdout, "load_none=true");
    assert_line(&stdout, "ready_rejected=true");
    assert_no_token(&stdout, &stderr);

    let _ = fs::remove_dir_all(&state_dir);
}
