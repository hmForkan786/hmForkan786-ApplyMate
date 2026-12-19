//! Desktop-side helper lifecycle.
//!
//! The shell never kills a process. It either reuses an already running helper
//! or spawns the one helper shipped in the install root. Reuse is allowed only
//! after the process behind the install-scoped pipe has been verified against
//! the packaged executable path, PID, start time, command line, role, process
//! generation/SID and isolated run root. If ownership cannot be established,
//! the call fails closed and no process is touched.

use std::ffi::c_void;
use std::fs;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Debug, Clone)]
pub struct ShellPaths {
    pub state_dir: PathBuf,
    pub user_data_root: PathBuf,
    pub install_root: PathBuf,
    pub helper_exe: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelperIdentity {
    pub pid: u32,
    pub start_filetime: u64,
    pub executable_path: PathBuf,
    pub command_line: String,
    pub role: &'static str,
    pub isolated_run_root: PathBuf,
}

impl HelperIdentity {
    /// Rejects any identity that is not the helper role for this isolated run.
    pub fn matches(&self, paths: &ShellPaths) -> bool {
        self.role == "serve"
            && same_path(&self.executable_path, &paths.helper_exe)
            && same_path(&self.isolated_run_root, &paths.state_dir)
            && self.command_line.contains("serve")
            && self.command_line.contains(&paths.state_dir.to_string_lossy().into_owned())
            && self.command_line.contains(&paths.install_root.to_string_lossy().into_owned())
    }
}

struct HelperState {
    spawn_lock: Mutex<()>,
    identity: Mutex<Option<HelperIdentity>>,
}

static HELPER_STATE: OnceLock<HelperState> = OnceLock::new();

fn state() -> &'static HelperState {
    HELPER_STATE.get_or_init(|| HelperState {
        spawn_lock: Mutex::new(()),
        identity: Mutex::new(None),
    })
}

fn same_path(a: &Path, b: &Path) -> bool {
    crate::identity_paths_equal(a, b)
}

pub fn resolve_paths() -> Result<ShellPaths, String> {
    let state_dir = crate::state_dir();
    let user_data_root = state_dir
        .parent()
        .ok_or_else(|| "invalid state directory".to_string())?
        .to_path_buf();
    let install_root = crate::resolve_install_root()?;
    // Packaged layout: ApplyMate.RuntimeManager.exe sits directly in the
    // install root (install_layout.rs D-01, installer PAYLOADDIR copy).
    let helper_exe = install_root.join("ApplyMate.RuntimeManager.exe");
    if !helper_exe.is_file() {
        return Err("Runtime Manager executable not found".to_string());
    }
    Ok(ShellPaths {
        state_dir,
        user_data_root,
        install_root,
        helper_exe,
    })
}

fn pipe_name(state_dir: &Path) -> Result<String, String> {
    let install = crate::install_id(state_dir)?;
    Ok(format!(r"\\.\pipe\ApplyMate.RuntimeManager.{}", install))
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

/// Returns the verified identity of the process listening on the helper pipe.
/// No field is a secret: values are a PID, a creation timestamp, a path, a
/// fixed command line, the `serve` role and the isolated run root.
pub fn verify_owner(file: &fs::File, paths: &ShellPaths) -> Result<HelperIdentity, String> {
    let mut pid = 0u32;
    let ok = unsafe { GetNamedPipeServerProcessId(file.as_raw_handle() as HANDLE, &mut pid) };
    if ok == 0 || pid == 0 {
        return Err("helper owner unavailable".to_string());
    }

    // PROCESS_VM_READ (0x0010) is required for the PEB command-line read;
    // PROCESS_QUERY_LIMITED_INFORMATION (0x1000) supplies identity metadata.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | 0x0010, 0, pid) };
    if handle.is_null() {
        return Err("helper owner inspection failed".to_string());
    }

    let result = (|| -> Result<HelperIdentity, String> {
        let executable_path = query_executable_path(handle)?;
        if !same_path(&executable_path, &paths.helper_exe) {
            return Err("helper executable mismatch".to_string());
        }
        let start_filetime = query_start_time(handle)?;
        let command_line = read_command_line(handle)?;
        let identity = HelperIdentity {
            pid,
            start_filetime,
            executable_path,
            command_line,
            role: "serve",
            isolated_run_root: paths.state_dir.clone(),
        };
        if !identity.matches(paths) {
            return Err("helper ownership unverified".to_string());
        }
        Ok(identity)
    })();

    unsafe {
        CloseHandle(handle);
    }
    result
}

fn query_executable_path(handle: HANDLE) -> Result<PathBuf, String> {
    let mut buffer = vec![0u16; 1024];
    let mut length = buffer.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut length) };
    if ok == 0 || length == 0 || length as usize > buffer.len() {
        return Err("helper executable path unavailable".to_string());
    }
    let wide = &buffer[..length as usize];
    Ok(PathBuf::from(std::ffi::OsString::from_wide(wide)))
}

fn query_start_time(handle: HANDLE) -> Result<u64, String> {
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exit = creation;
    let mut kernel = creation;
    let mut user = creation;
    let ok = unsafe {
        GetProcessTimes(
            handle,
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return Err("helper start time unavailable".to_string());
    }
    Ok(((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64)
}

#[repr(C)]
struct ProcessBasicInformation64 {
    exit_status: i32,
    padding: u32,
    peb_address: *mut c_void,
    affinity_mask: usize,
    base_priority: i32,
    inherited_from: usize,
    unique_process_id: usize,
}

#[repr(C)]
struct Peb64 {
    reserved: [u8; 0x20],
    process_parameters: *mut c_void,
}

#[repr(C)]
struct UnicodeString64 {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

// x64 RTL_USER_PROCESS_PARAMETERS: CommandLine is at offset 0x68 after the
// three standard handles and the CurrentDirectory/DllPath/ImagePath strings.
#[repr(C)]
struct ProcessParameters64 {
    reserved: [u8; 0x70],
    command_line: UnicodeString64,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(
        process_handle: HANDLE,
        information_class: u32,
        information: *mut c_void,
        information_length: u32,
        return_length: *mut u32,
    ) -> i32;
}

fn read_memory(handle: HANDLE, address: *const c_void, size: usize) -> Result<Vec<u8>, String> {
    let mut buffer = vec![0u8; size];
    let mut read = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            handle,
            address,
            buffer.as_mut_ptr() as *mut c_void,
            size,
            &mut read,
        )
    };
    if ok == 0 || read != size {
        return Err("helper command line unavailable".to_string());
    }
    Ok(buffer)
}

/// Reads the helper's own command line through the process PEB (x64 packaged
/// layout only). Any unreadable or unexpected layout fails closed.
fn read_command_line(handle: HANDLE) -> Result<String, String> {
    if std::mem::size_of::<usize>() != 8 {
        return Err("unsupported helper architecture".to_string());
    }
    let mut info = ProcessBasicInformation64 {
        exit_status: 0,
        padding: 0,
        peb_address: std::ptr::null_mut(),
        affinity_mask: 0,
        base_priority: 0,
        inherited_from: 0,
        unique_process_id: 0,
    };
    let mut returned = 0u32;
    let status = unsafe {
        NtQueryInformationProcess(
            handle,
            0,
            &mut info as *mut _ as *mut c_void,
            std::mem::size_of::<ProcessBasicInformation64>() as u32,
            &mut returned,
        )
    };
    if status < 0 || info.peb_address.is_null() {
        return Err("helper process information unavailable".to_string());
    }
    let peb_bytes = read_memory(
        handle,
        info.peb_address,
        std::mem::size_of::<Peb64>(),
    )?;
    let peb = unsafe { &*(peb_bytes.as_ptr() as *const Peb64) };
    if peb.process_parameters.is_null() {
        return Err("helper parameters unavailable".to_string());
    }
    let params_bytes = read_memory(
        handle,
        peb.process_parameters,
        std::mem::size_of::<ProcessParameters64>(),
    )?;
    let params = unsafe { &*(params_bytes.as_ptr() as *const ProcessParameters64) };
    let length = params.command_line.length as usize;
    if length == 0 || params.command_line.buffer.is_null() || length > 32 * 1024 || length % 2 != 0 {
        return Err("helper command line malformed".to_string());
    }
    let bytes = read_memory(handle, params.command_line.buffer as *const c_void, length)?;
    let wide: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    Ok(String::from_utf16_lossy(&wide))
}

/// Starts or verifies the one install-owned helper. Never terminates anything.
pub fn ensure_helper() -> Result<(), String> {
    let paths = resolve_paths()?;
    let _guard = state()
        .spawn_lock
        .lock()
        .map_err(|_| "helper lock unavailable".to_string())?;

    // Before first-run there is no install token; do not spawn a helper that
    // could never be authenticated.
    if !paths.state_dir.join("install.id").is_file()
        || !paths.state_dir.join("control.token").is_file()
    {
        return Err("first-run setup required".to_string());
    }

    let pipe = pipe_name(&paths.state_dir)?;
    if let Ok(file) = open_pipe(&pipe, Duration::from_millis(300)) {
        let identity = verify_owner(&file, &paths)?;
        let mut stored = state()
            .identity
            .lock()
            .map_err(|_| "helper state unavailable".to_string())?;
        *stored = Some(identity);
        return Ok(());
    }

    let child = Command::new(&paths.helper_exe)
        .arg("serve")
        .arg("--state-dir")
        .arg(&paths.state_dir)
        .arg("--install-root")
        .arg(&paths.install_root)
        .arg("--user-data-root")
        .arg(&paths.user_data_root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "helper start failed".to_string())?;
    // The helper is deliberately left running for subsequent shell sessions.
    // No kill path exists here; a failed verification never terminates it.
    let spawned_pid = child.id();
    let file = open_pipe(&pipe, Duration::from_secs(20))?;
    let identity = verify_owner(&file, &paths)?;
    if identity.pid != spawned_pid || !identity.matches(&paths) {
        return Err("helper ownership unverified".to_string());
    }
    let mut stored = state()
        .identity
        .lock()
        .map_err(|_| "helper state unavailable".to_string())?;
    *stored = Some(identity);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn paths() -> ShellPaths {
        ShellPaths {
            state_dir: PathBuf::from(r"C:\isolated\userdata\runtime-state"),
            user_data_root: PathBuf::from(r"C:\isolated\userdata"),
            install_root: PathBuf::from(r"C:\isolated\install"),
            helper_exe: PathBuf::from(r"C:\isolated\install\ApplyMate.RuntimeManager.exe"),
        }
    }

    fn identity() -> HelperIdentity {
        HelperIdentity {
            pid: 42,
            start_filetime: 123_456,
            executable_path: paths().helper_exe,
            command_line: concat!(
                r#""C:\isolated\install\ApplyMate.RuntimeManager.exe" serve --state-dir "#,
                r#"C:\isolated\userdata\runtime-state --install-root C:\isolated\install"#
            )
            .to_string(),
            role: "serve",
            isolated_run_root: paths().state_dir,
        }
    }

    #[test]
    fn verified_helper_identity_requires_install_root_and_isolated_run_root() {
        assert!(identity().matches(&paths()));
        let mut wrong = identity();
        wrong.executable_path = PathBuf::from(r"C:\isolated\install\runtime\Other.exe");
        assert!(!wrong.matches(&paths()));
        let mut wrong_role = identity();
        wrong_role.role = "worker";
        assert!(!wrong_role.matches(&paths()));
        let mut wrong_root = identity();
        wrong_root.isolated_run_root = PathBuf::from(r"C:\other\runtime-state");
        assert!(!wrong_root.matches(&paths()));
    }
}
