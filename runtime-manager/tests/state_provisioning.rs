//! R22 focused tests: Install-ID-preserving first-run state provisioning.
//!
//! Every test uses a unique temporary directory under the process temp root.
//! No fixture is deleted by these tests, and no real installation is touched.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::fs;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use applymate_runtime_manager::state;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::{
    AclSizeInformation, GetAclInformation, ACL, ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION,
};

static DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

#[link(name = "advapi32")]
extern "system" {
    fn GetNamedSecurityInfoW(
        pobjectname: *const u16,
        objecttype: i32,
        securityinfo: u32,
        ppsidowner: *mut *mut c_void,
        ppsidgroup: *mut *mut c_void,
        ppdacl: *mut *mut ACL,
        ppsacl: *mut *mut ACL,
        ppsecuritydescriptor: *mut *mut c_void,
    ) -> u32;
}

fn unique_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let seq = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "applymate-r22-state-{}-{}-{}",
        std::process::id(),
        nanos,
        seq
    ))
}

fn prepare_state(files: &[(&str, &[u8])]) -> PathBuf {
    let dir = unique_dir();
    fs::create_dir_all(&dir).expect("state dir");
    for (name, bytes) in files {
        fs::write(dir.join(name), bytes).expect("fixture file");
    }
    dir
}

fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("read state dir") {
        let entry = entry.expect("dir entry");
        if entry.path().is_file() {
            out.insert(
                entry.file_name().to_string_lossy().into_owned(),
                fs::read(entry.path()).expect("read fixture"),
            );
        }
    }
    out
}

fn assert_install_id_format(dir: &Path) -> String {
    let id = state::install_id(dir).expect("install id");
    assert_eq!(id.len(), 16, "Install ID must be 16 hex characters");
    assert!(
        id.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "Install ID must be lowercase hexadecimal"
    );
    id
}

fn assert_token_format(dir: &Path) {
    let raw = fs::read_to_string(dir.join("control.token")).expect("token file");
    let lines: Vec<&str> = raw.lines().collect();
    assert_eq!(lines.len(), 4, "token record must have four lines");
    assert_eq!(lines[0], "v=1", "token schema must remain v=1");

    let token_hex = lines[1]
        .strip_prefix("token_hex=")
        .expect("token_hex field");
    assert_eq!(token_hex.len(), 64, "token must encode 32 bytes as hex");
    assert!(token_hex
        .bytes()
        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));

    let issued = lines[2]
        .strip_prefix("issued_unix_ms=")
        .expect("issued field")
        .parse::<u64>()
        .expect("issued number");
    let expires = lines[3]
        .strip_prefix("expires_unix_ms=")
        .expect("expires field")
        .parse::<u64>()
        .expect("expires number");
    assert_eq!(
        expires,
        issued.saturating_add(365 * 24 * 60 * 60 * 1000),
        "token lifetime must remain 365 days"
    );

    let record = state::load_token(dir).expect("token loader");
    assert_eq!(record.token_hex, token_hex);
    assert_eq!(record.issued_unix_ms, issued);
    assert_eq!(record.expires_unix_ms, expires);
}

fn assert_runtime_schema(dir: &Path) {
    let raw = fs::read(dir.join("runtime.json")).expect("runtime.json");
    assert_eq!(
        raw, b"{\"schema\":1,\"runtime_state\":\"stopped\"}\n",
        "runtime-state schema must remain unchanged"
    );
}

fn dacl_ace_count(path: &Path) -> u32 {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut owner: *mut c_void = null_mut();
    let mut group: *mut c_void = null_mut();
    let mut dacl: *mut ACL = null_mut();
    let mut sacl: *mut ACL = null_mut();
    let mut descriptor: *mut c_void = null_mut();

    // SE_FILE_OBJECT = 1. The narrow FFI declaration avoids adding a new
    // windows-sys feature purely for a test helper.
    let status = unsafe {
        GetNamedSecurityInfoW(
            wide.as_ptr(),
            1,
            DACL_SECURITY_INFORMATION,
            &mut owner,
            &mut group,
            &mut dacl,
            &mut sacl,
            &mut descriptor,
        )
    };
    assert_eq!(status, 0, "GetNamedSecurityInfoW must succeed");
    assert!(!dacl.is_null(), "DACL must be present");
    assert!(!descriptor.is_null(), "security descriptor must be present");

    let mut info = ACL_SIZE_INFORMATION::default();
    let ok = unsafe {
        GetAclInformation(
            dacl as *const ACL,
            &mut info as *mut _ as *mut c_void,
            size_of::<ACL_SIZE_INFORMATION>() as u32,
            AclSizeInformation,
        )
    };
    assert_ne!(ok, 0, "GetAclInformation must succeed");
    let count = info.AceCount;

    unsafe {
        LocalFree(descriptor);
    }
    count
}

#[test]
fn valid_existing_install_id_is_reused_and_bytes_unchanged() {
    let original = b"install_id=0123456789abcdef\n";
    let dir = prepare_state(&[("install.id", original)]);

    state::provision(&dir).expect("provision");

    assert_eq!(
        fs::read(dir.join("install.id")).expect("install id bytes"),
        original,
        "existing Install ID file bytes must not change"
    );
    assert_eq!(
        state::install_id(&dir).expect("install id"),
        "0123456789abcdef"
    );
    assert!(dir.join("control.token").is_file());
    assert!(dir.join("runtime.json").is_file());
    assert!(dir.join("helper.log").is_file());
}

#[test]
fn missing_install_id_generates_valid_lowercase_hex_id() {
    let dir = unique_dir();

    state::provision(&dir).expect("provision");

    let id = assert_install_id_format(&dir);
    assert_eq!(
        fs::read(dir.join("install.id")).expect("install id bytes"),
        format!("install_id={}\n", id).into_bytes()
    );
}

#[test]
fn malformed_install_id_fails_before_creating_token_or_other_files() {
    let dir = prepare_state(&[("install.id", b"install_id=not-hex!\n")]);
    let before = snapshot(&dir);

    let error = state::provision(&dir).expect_err("malformed id must fail");
    assert_eq!(error, "install id is malformed; refusing to provision");
    assert_eq!(snapshot(&dir), before, "no file may be created or modified");
    assert!(!dir.join("control.token").exists());
    assert!(!dir.join("runtime.json").exists());
    assert!(!dir.join("helper.log").exists());
}

#[test]
fn existing_control_token_refuses_without_modifications() {
    let sentinel = b"existing-token-record";
    let dir = prepare_state(&[("control.token", sentinel)]);
    let before = snapshot(&dir);

    let error = state::provision(&dir).expect_err("token must block provisioning");
    assert_eq!(error, "token already provisioned; refusing to overwrite");
    assert_eq!(
        snapshot(&dir),
        before,
        "token fixture must remain unchanged"
    );
}

#[test]
fn existing_runtime_json_refuses_without_modifications() {
    let sentinel = b"existing-runtime";
    let dir = prepare_state(&[("runtime.json", sentinel)]);
    let before = snapshot(&dir);

    let error = state::provision(&dir).expect_err("runtime.json must block provisioning");
    assert_eq!(error, "runtime.json already present; refusing to overwrite");
    assert_eq!(snapshot(&dir), before, "no file may be created or modified");
    assert!(!dir.join("control.token").exists());
}

#[test]
fn existing_helper_log_refuses_without_modifications() {
    let sentinel = b"existing-log";
    let dir = prepare_state(&[("helper.log", sentinel)]);
    let before = snapshot(&dir);

    let error = state::provision(&dir).expect_err("helper.log must block provisioning");
    assert_eq!(error, "helper.log already present; refusing to overwrite");
    assert_eq!(snapshot(&dir), before, "no file may be created or modified");
    assert!(!dir.join("control.token").exists());
}

#[test]
fn unsupported_partial_states_fail_before_writes() {
    let valid_id = b"install_id=abcdef0123456789\n";
    let malformed_id = b"install_id=XYZ\n";
    let sentinel = b"partial-state";

    let cases: Vec<Vec<(&str, &[u8])>> = vec![
        vec![("install.id", valid_id), ("runtime.json", sentinel)],
        vec![("install.id", valid_id), ("helper.log", sentinel)],
        vec![("runtime.json", sentinel), ("helper.log", sentinel)],
        vec![("install.id", malformed_id), ("runtime.json", sentinel)],
    ];

    for files in cases {
        let dir = prepare_state(&files);
        let before = snapshot(&dir);

        assert!(
            state::provision(&dir).is_err(),
            "partial state must be refused"
        );
        assert_eq!(snapshot(&dir), before, "no file may be created or modified");
        assert!(!dir.join("control.token").exists());
    }
}

#[test]
fn successful_provisioning_creates_all_four_files_with_expected_formats() {
    let dir = unique_dir();

    let token_path = state::provision(&dir).expect("provision");

    assert_eq!(token_path, dir.join("control.token"));
    for name in ["install.id", "control.token", "runtime.json", "helper.log"] {
        assert!(dir.join(name).is_file(), "missing {}", name);
    }
    assert_install_id_format(&dir);
    assert_token_format(&dir);
    assert_runtime_schema(&dir);
    assert_eq!(fs::read(dir.join("helper.log")).expect("helper log"), b"");
}

#[test]
fn current_user_only_permissions_are_enforced_on_created_state() {
    let dir = unique_dir();

    state::provision(&dir).expect("provision");

    assert_eq!(dacl_ace_count(&dir), 1, "state dir DACL must have one ACE");
    for name in ["install.id", "control.token", "runtime.json", "helper.log"] {
        assert_eq!(
            dacl_ace_count(&dir.join(name)),
            1,
            "{} DACL must have one ACE",
            name
        );
    }
    assert_eq!(
        applymate_runtime_manager::win::CurrentUserDacl::new()
            .expect("dacl")
            .ace_count(),
        1,
        "the single ACE must be the current user ACE"
    );
}
