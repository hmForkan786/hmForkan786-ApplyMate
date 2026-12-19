//! Thin, dependency-light Win32 wrappers used by the Runtime Manager helper.
//!
//! This module is deliberately small and explicit: it provides only the
//! kernel primitives required by Stage 1 (random bytes, a current-user DACL,
//! a singleton mutex, and overlapped named-pipe I/O with timeouts).
//! No service-management APIs are exposed here.

use std::ffi::{c_void, OsStr};
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::time::Instant;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_ALREADY_EXISTS, ERROR_IO_PENDING,
    ERROR_OPERATION_ABORTED, ERROR_PIPE_CONNECTED, GENERIC_ALL, GENERIC_READ, GENERIC_WRITE,
    HANDLE, HLOCAL, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
    BCryptGenRandom, BCryptHashData, BCryptOpenAlgorithmProvider, CryptProtectData,
    CryptUnprotectData, BCRYPT_SHA256_ALGORITHM, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use windows_sys::Win32::Security::{
    AclSizeInformation, AddAccessAllowedAce, GetAclInformation, GetLengthSid, GetTokenInformation,
    InitializeAcl, InitializeSecurityDescriptor, SetSecurityDescriptorDacl, TokenUser,
    ACL_REVISION, ACL_SIZE_INFORMATION, SECURITY_ATTRIBUTES, SID, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, CreateFileW, FlushFileBuffers, GetFileAttributesW, MoveFileExW, ReadFile,
    WriteFile, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, INVALID_FILE_ATTRIBUTES, MOVEFILE_REPLACE_EXISTING,
    MOVEFILE_WRITE_THROUGH, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
    NMPWAIT_USE_DEFAULT_WAIT, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT,
};
use windows_sys::Win32::System::SystemServices::SECURITY_DESCRIPTOR_REVISION;
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, GetCurrentThreadId, OpenProcess,
    OpenProcessToken, OpenThread, ResetEvent, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, THREAD_TERMINATE,
};
use windows_sys::Win32::System::IO::{CancelSynchronousIo, GetOverlappedResult, OVERLAPPED};

/// An owned Win32 handle. Closing is automatic and deterministic.
pub struct OwnedHandle(HANDLE);

impl OwnedHandle {
    /// Wraps a handle that is known not to be `INVALID_HANDLE_VALUE`.
    ///
    /// # Safety
    /// The caller must own the handle and must not close it elsewhere.
    pub unsafe fn from_raw(handle: HANDLE) -> Self {
        Self(handle)
    }

    pub fn as_raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: this struct exclusively owns the handle.
        unsafe {
            if self.0 != INVALID_HANDLE_VALUE && !self.0.is_null() {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

// SAFETY: Win32 handles are safe to move between threads when not shared.
unsafe impl Send for OwnedHandle {}

/// Converts a Rust string to a NUL-terminated UTF-16 buffer for Win32 W APIs.
pub fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Returns the last Win32 error code as a plain `u32`.
pub fn last_error() -> u32 {
    // SAFETY: GetLastError has no preconditions.
    unsafe { GetLastError() }
}

/// Fills a buffer with cryptographically secure random bytes (BCrypt RNG).
pub fn random_bytes(len: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; len];
    // SAFETY: buf is valid for `len` bytes; BCRYPT_USE_SYSTEM_PREFERRED_RNG
    // requires no algorithm handle and is the documented CSPRNG path.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            len as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(format!("BCryptGenRandom failed with NTSTATUS {}", status));
    }
    Ok(buf)
}

/// Computes a SHA-256 digest with the Windows CNG provider and returns it as
/// lowercase hex. Used for stable command-line hashing without new crates.
pub fn sha256_hex(bytes: &[u8]) -> Result<String, String> {
    let mut alg = std::ptr::null_mut();
    // SAFETY: algorithm handle output is valid; SHA256 is a built-in CNG algorithm.
    let status = unsafe {
        BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_SHA256_ALGORITHM, std::ptr::null(), 0)
    };
    if status < 0 || alg.is_null() {
        return Err(format!("BCryptOpenAlgorithmProvider failed ({})", status));
    }
    let alg = AlgorithmHandle(alg);

    let mut hash = std::ptr::null_mut();
    // SAFETY: algorithm handle is valid; hash object is allocated by CNG.
    let status = unsafe {
        BCryptCreateHash(
            alg.0,
            &mut hash,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
            0,
            0,
        )
    };
    if status < 0 || hash.is_null() {
        return Err(format!("BCryptCreateHash failed ({})", status));
    }
    let hash = HashHandle(hash);

    // SAFETY: input buffer is valid for `bytes.len()` bytes.
    let status = unsafe { BCryptHashData(hash.0, bytes.as_ptr(), bytes.len() as u32, 0) };
    if status < 0 {
        return Err(format!("BCryptHashData failed ({})", status));
    }

    let mut digest = [0u8; 32];
    // SAFETY: digest buffer is exactly the SHA-256 output size.
    let status = unsafe { BCryptFinishHash(hash.0, digest.as_mut_ptr(), digest.len() as u32, 0) };
    if status < 0 {
        return Err(format!("BCryptFinishHash failed ({})", status));
    }
    Ok(crate::auth::hex_encode(&digest))
}

/// Protects bytes with Windows DPAPI under the current user's scope only.
///
/// `CRYPTPROTECT_LOCAL_MACHINE` is deliberately never used. The description is
/// a fixed non-secret string; DPAPI may surface it in diagnostics. The output
/// buffer is allocated by Windows and released with `LocalFree` on every path.
/// Errors contain only a Win32 code, never plaintext or protected bytes.
pub fn protect_current_user(plaintext: &[u8]) -> Result<Vec<u8>, String> {
    if plaintext.len() > u32::MAX as usize {
        return Err("dpapi_input_too_large".to_string());
    }
    let description = wide("ApplyMate.RuntimeManager.ProtectedSecret.v1");
    let input = CRYPT_INTEGER_BLOB {
        cbData: plaintext.len() as u32,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut output: CRYPT_INTEGER_BLOB = unsafe { zeroed() };
    // SAFETY: input points to a live byte slice, description is NUL-terminated,
    // all optional pointers are null, and output is a writable blob.
    let ok = unsafe {
        CryptProtectData(
            &input,
            description.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        let code = last_error();
        // SAFETY: Windows may allocate an output blob even on failure.
        if !output.pbData.is_null() {
            unsafe {
                let _ = LocalFree(output.pbData as HLOCAL);
            }
        }
        return Err(format!("dpapi_protect_failed({})", code));
    }
    copy_and_free_dpapi_output(output, "dpapi_protect_output_invalid")
}

/// Unprotects bytes previously protected by [`protect_current_user`].
/// Uses the same fixed non-secret description policy and CurrentUser scope.
pub fn unprotect_current_user(protected: &[u8]) -> Result<Vec<u8>, String> {
    if protected.len() > u32::MAX as usize || protected.is_empty() {
        return Err("dpapi_input_invalid".to_string());
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: protected.len() as u32,
        pbData: protected.as_ptr() as *mut u8,
    };
    let mut output: CRYPT_INTEGER_BLOB = unsafe { zeroed() };
    // SAFETY: input points to a live byte slice and output is writable. A null
    // description pointer is valid because only the description is discarded.
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        let code = last_error();
        if !output.pbData.is_null() {
            unsafe {
                let _ = LocalFree(output.pbData as HLOCAL);
            }
        }
        return Err(format!("dpapi_unprotect_failed({})", code));
    }
    copy_and_free_dpapi_output(output, "dpapi_unprotect_output_invalid")
}

fn copy_and_free_dpapi_output(output: CRYPT_INTEGER_BLOB, error: &str) -> Result<Vec<u8>, String> {
    if output.pbData.is_null() || output.cbData == 0 {
        return Err(error.to_string());
    }
    // SAFETY: Windows allocated cbData bytes at pbData and owns them until
    // LocalFree, which is called after the copy on every path.
    let bytes =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(output.pbData as HLOCAL);
    }
    Ok(bytes)
}

struct AlgorithmHandle(windows_sys::Win32::Security::Cryptography::BCRYPT_ALG_HANDLE);
impl Drop for AlgorithmHandle {
    fn drop(&mut self) {
        // SAFETY: handle is owned by this struct.
        unsafe {
            let _ = BCryptCloseAlgorithmProvider(self.0, 0);
        }
    }
}

struct HashHandle(windows_sys::Win32::Security::Cryptography::BCRYPT_HASH_HANDLE);
impl Drop for HashHandle {
    fn drop(&mut self) {
        // SAFETY: handle is owned by this struct.
        unsafe {
            let _ = BCryptDestroyHash(self.0);
        }
    }
}

/// Owns aligned scratch memory for Win32 security descriptors and ACLs.
#[repr(C, align(8))]
struct AlignedBuf([u8; 4096]);

impl AlignedBuf {
    fn zeroed() -> Self {
        // SAFETY: all-zero bytes are valid for the POD structures stored here.
        unsafe { zeroed() }
    }
}

/// A DACL containing exactly one ACE: full control for the current user.
pub struct CurrentUserDacl {
    _sid: Vec<u8>,
    _acl_buf: Box<AlignedBuf>,
    _sd_buf: Box<AlignedBuf>,
    sa: SECURITY_ATTRIBUTES,
}

impl CurrentUserDacl {
    /// Builds a current-user-only security descriptor.
    pub fn new() -> Result<Self, String> {
        let sid = current_user_sid()?;

        let mut acl_buf = Box::new(AlignedBuf::zeroed());
        let mut sd_buf = Box::new(AlignedBuf::zeroed());

        // SAFETY: acl_buf is 4096 aligned bytes; InitializeAcl writes within it.
        unsafe {
            if InitializeAcl(
                acl_buf.0.as_mut_ptr() as *mut _,
                acl_buf.0.len() as u32,
                ACL_REVISION,
            ) == 0
            {
                return Err(format!("InitializeAcl failed ({})", last_error()));
            }
            if AddAccessAllowedAce(
                acl_buf.0.as_mut_ptr() as *mut _,
                ACL_REVISION,
                GENERIC_ALL,
                sid.as_ptr() as *const c_void as *mut c_void,
            ) == 0
            {
                return Err(format!("AddAccessAllowedAce failed ({})", last_error()));
            }
            if InitializeSecurityDescriptor(
                sd_buf.0.as_mut_ptr() as *mut c_void,
                SECURITY_DESCRIPTOR_REVISION,
            ) == 0
            {
                return Err(format!(
                    "InitializeSecurityDescriptor failed ({})",
                    last_error()
                ));
            }
            if SetSecurityDescriptorDacl(
                sd_buf.0.as_mut_ptr() as *mut c_void,
                1,
                acl_buf.0.as_ptr() as *const _,
                0,
            ) == 0
            {
                return Err(format!(
                    "SetSecurityDescriptorDacl failed ({})",
                    last_error()
                ));
            }
        }

        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd_buf.0.as_mut_ptr() as *mut c_void,
            bInheritHandle: 0,
        };

        Ok(Self {
            _sid: sid,
            _acl_buf: acl_buf,
            _sd_buf: sd_buf,
            sa,
        })
    }

    /// Returns a pointer valid while `self` is alive.
    pub fn as_ptr(&self) -> *const SECURITY_ATTRIBUTES {
        &self.sa
    }

    /// Returns the number of ACEs in the DACL; used by unit tests.
    pub fn ace_count(&self) -> u32 {
        let mut info = ACL_SIZE_INFORMATION {
            AceCount: 0,
            AclBytesInUse: 0,
            AclBytesFree: 0,
        };
        // SAFETY: pointer and buffer size are valid for ACL_SIZE_INFORMATION.
        let ok = unsafe {
            GetAclInformation(
                self._acl_buf.0.as_ptr() as *const _,
                &mut info as *mut _ as *mut c_void,
                size_of::<ACL_SIZE_INFORMATION>() as u32,
                AclSizeInformation,
            )
        };
        if ok == 0 {
            u32::MAX
        } else {
            info.AceCount
        }
    }
}

/// Returns a copy of the current process user's SID bytes.
pub fn current_user_sid() -> Result<Vec<u8>, String> {
    // SAFETY: GetCurrentProcess returns a pseudo-handle owned by the OS.
    let process = unsafe { GetCurrentProcess() };
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: output pointer is valid; TOKEN_QUERY is the required access.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(format!("OpenProcessToken failed ({})", last_error()));
    }
    let token = unsafe { OwnedHandle::from_raw(token) };

    let mut needed = 0u32;
    // SAFETY: null buffer with zero length is the documented size-query form.
    unsafe {
        let _ = GetTokenInformation(token.as_raw(), TokenUser, ptr::null_mut(), 0, &mut needed);
    }
    if needed == 0 {
        return Err(format!(
            "GetTokenInformation size query failed ({})",
            last_error()
        ));
    }

    let mut buf = vec![0u8; needed as usize];
    // SAFETY: buf is valid for `needed` bytes and aligned sufficiently for
    // TOKEN_USER on x64 (Vec allocations are at least 8-byte aligned).
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw(),
            TokenUser,
            buf.as_mut_ptr() as *mut c_void,
            needed,
            &mut needed,
        )
    };
    if ok == 0 {
        return Err(format!("GetTokenInformation failed ({})", last_error()));
    }

    // SAFETY: GetTokenInformation wrote a TOKEN_USER at the start of buf.
    let user = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
    let sid_ptr = user.User.Sid;
    if sid_ptr.is_null() {
        return Err("TokenUser contained a null SID".to_string());
    }
    // SAFETY: sid_ptr is a valid SID returned by GetTokenInformation.
    let sid_len = unsafe { GetLengthSid(sid_ptr as *mut SID as _) } as usize;
    if sid_len == 0 || sid_len > buf.len() {
        return Err("Invalid SID length from token".to_string());
    }
    // SAFETY: sid_ptr points to sid_len readable bytes.
    let sid = unsafe { std::slice::from_raw_parts(sid_ptr as *const u8, sid_len) }.to_vec();
    Ok(sid)
}

/// Returns the caller PID of a connected named pipe instance.
pub fn named_pipe_client_pid(handle: &OwnedHandle) -> Result<u32, String> {
    let mut pid = 0u32;
    // SAFETY: handle is a connected pipe; output pointer is writable.
    let ok = unsafe { GetNamedPipeClientProcessId(handle.as_raw(), &mut pid) };
    if ok == 0 || pid == 0 {
        return Err(format!(
            "GetNamedPipeClientProcessId failed ({})",
            last_error()
        ));
    }
    Ok(pid)
}

/// Returns the user SID of an arbitrary process (least-privilege query access).
pub fn process_user_sid(pid: u32) -> Result<Vec<u8>, String> {
    // SAFETY: query-limited access is sufficient for token/SID reads.
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
        return Err(format!("OpenProcess failed ({})", last_error()));
    }
    let process = unsafe { OwnedHandle::from_raw(raw) };
    let mut token = std::ptr::null_mut();
    // SAFETY: output pointer is valid; TOKEN_QUERY is required.
    if unsafe { OpenProcessToken(process.as_raw(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(format!("OpenProcessToken failed ({})", last_error()));
    }
    let token = unsafe { OwnedHandle::from_raw(token) };

    let mut needed = 0u32;
    // SAFETY: documented size-query form.
    unsafe {
        let _ = GetTokenInformation(token.as_raw(), TokenUser, ptr::null_mut(), 0, &mut needed);
    }
    if needed == 0 {
        return Err("GetTokenInformation size query failed".to_string());
    }
    let mut buf = vec![0u8; needed as usize];
    // SAFETY: buf is valid and sufficiently aligned for TOKEN_USER on x64.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw(),
            TokenUser,
            buf.as_mut_ptr() as *mut c_void,
            needed,
            &mut needed,
        )
    };
    if ok == 0 {
        return Err("GetTokenInformation failed".to_string());
    }
    // SAFETY: GetTokenInformation wrote a TOKEN_USER at the start of buf.
    let user = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
    let sid_ptr = user.User.Sid;
    if sid_ptr.is_null() {
        return Err("TokenUser contained a null SID".to_string());
    }
    // SAFETY: SID returned by GetTokenInformation.
    let sid_len = unsafe { GetLengthSid(sid_ptr as *mut SID as _) } as usize;
    if sid_len == 0 || sid_len > buf.len() {
        return Err("Invalid SID length from token".to_string());
    }
    // SAFETY: sid_ptr points to sid_len readable bytes.
    Ok(unsafe { std::slice::from_raw_parts(sid_ptr as *const u8, sid_len) }.to_vec())
}

/// Enforces a single helper instance per install.
pub fn acquire_singleton(name: &str) -> Result<OwnedHandle, String> {
    let wide_name = wide(name);
    // SAFETY: attributes are null, name buffer is NUL-terminated and valid.
    let raw = unsafe { CreateMutexW(ptr::null(), 1, wide_name.as_ptr()) };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(format!("CreateMutexW failed ({})", last_error()));
    }
    let handle = unsafe { OwnedHandle::from_raw(raw) };
    if last_error() == ERROR_ALREADY_EXISTS {
        return Err("singleton_already_running".to_string());
    }
    Ok(handle)
}

/// Creates one named-pipe server instance with a current-user-only DACL.
pub fn create_server_pipe(name: &str, dacl: &CurrentUserDacl) -> Result<OwnedHandle, String> {
    let wide_name = wide(name);
    // SAFETY: all parameters are valid; security descriptor is owned by `dacl`
    // for the duration of this call and is copied by the kernel.
    let raw = unsafe {
        CreateNamedPipeW(
            wide_name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            PIPE_UNLIMITED_INSTANCES,
            4096,
            4096,
            NMPWAIT_USE_DEFAULT_WAIT,
            dacl.as_ptr(),
        )
    };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(format!("CreateNamedPipeW failed ({})", last_error()));
    }
    Ok(unsafe { OwnedHandle::from_raw(raw) })
}

/// Opens the named pipe as a client with overlapped I/O enabled.
pub fn open_client_pipe(name: &str) -> Result<OwnedHandle, String> {
    let wide_name = wide(name);
    // SAFETY: all parameters are valid; no security attributes needed for a client.
    let raw = unsafe {
        CreateFileW(
            wide_name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            std::ptr::null_mut(),
        )
    };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(format!("CreateFileW failed ({})", last_error()));
    }
    Ok(unsafe { OwnedHandle::from_raw(raw) })
}

/// Opens the named pipe as a client with synchronous I/O. This is the mode
/// used by the working desktop and diagnostic clients; overlapped completion
/// has no observable benefit for these short, bounded request/response frames.
pub fn open_client_pipe_sync(name: &str) -> Result<OwnedHandle, String> {
    let wide_name = wide(name);
    // SAFETY: NUL-terminated name and valid creation flags.
    let raw = unsafe {
        CreateFileW(
            wide_name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(format!("CreateFileW failed ({})", last_error()));
    }
    Ok(unsafe { OwnedHandle::from_raw(raw) })
}

/// Reads exactly `buf.len()` bytes from a synchronous handle.
pub fn read_exact_sync(handle: &OwnedHandle, buf: &mut [u8]) -> Result<usize, String> {
    let mut total = 0usize;
    while total < buf.len() {
        let mut read = 0u32;
        // SAFETY: buffer slice and output length are valid; no overlapped I/O.
        let ok = unsafe {
            ReadFile(
                handle.as_raw(),
                buf[total..].as_mut_ptr(),
                (buf.len() - total) as u32,
                &mut read,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(format!("ReadFile failed ({} bytes={})", last_error(), read));
        }
        if read == 0 {
            return Err(format!("ReadFile failed (0 bytes read)"));
        }
        total += read as usize;
    }
    Ok(total)
}

/// Creates a private directory with the supplied current-user-only DACL.
/// An existing directory is accepted so provisioning is safe to re-invoke.
pub fn create_private_dir(path: &std::path::Path, dacl: &CurrentUserDacl) -> Result<(), String> {
    let wide_path = wide(&path.to_string_lossy());
    // SAFETY: NUL-terminated path and a kernel-copied security descriptor.
    let ok = unsafe { CreateDirectoryW(wide_path.as_ptr(), dacl.as_ptr()) };
    if ok == 0 {
        let err = last_error();
        if err != ERROR_ALREADY_EXISTS {
            return Err(format!("CreateDirectoryW failed ({})", err));
        }
    }
    Ok(())
}

/// Creates a private file with the supplied current-user-only DACL.
pub fn create_private_file(
    path: &std::path::Path,
    dacl: &CurrentUserDacl,
) -> Result<OwnedHandle, String> {
    let wide_path = wide(&path.to_string_lossy());
    // SAFETY: path is NUL-terminated; security descriptor is valid for this call.
    let raw = unsafe {
        CreateFileW(
            wide_path.as_ptr(),
            GENERIC_WRITE,
            0,
            dacl.as_ptr(),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(format!("CreateFileW(private) failed ({})", last_error()));
    }
    Ok(unsafe { OwnedHandle::from_raw(raw) })
}

/// Flushes a synchronous file handle, checking the result.
pub fn flush_file(handle: &OwnedHandle) -> Result<(), String> {
    // SAFETY: handle is owned and valid for the duration of the call.
    if unsafe { FlushFileBuffers(handle.as_raw()) } == 0 {
        return Err(format!("FlushFileBuffers failed ({})", last_error()));
    }
    Ok(())
}

/// Returns true when the path is a reparse point (symlink/junction).
/// Callers reject reparse points for protected secret paths.
pub fn is_reparse_point(path: &std::path::Path) -> Result<bool, String> {
    let wide_path = wide(&path.to_string_lossy());
    // SAFETY: path is NUL-terminated; no output buffers are involved.
    let attributes = unsafe { GetFileAttributesW(wide_path.as_ptr()) };
    if attributes == INVALID_FILE_ATTRIBUTES {
        return Err(format!("GetFileAttributesW failed ({})", last_error()));
    }
    Ok(attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0)
}

/// Atomically replaces `to` with `from` in the same directory.
/// `MOVEFILE_WRITE_THROUGH` requests durable metadata before returning.
pub fn atomic_replace(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    let wide_from = wide(&from.to_string_lossy());
    let wide_to = wide(&to.to_string_lossy());
    // SAFETY: both paths are NUL-terminated and the flags are valid constants.
    let ok = unsafe {
        MoveFileExW(
            wide_from.as_ptr(),
            wide_to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        return Err(format!("MoveFileExW failed ({})", last_error()));
    }
    Ok(())
}

/// Moves `from` to `to` only when `to` does not already exist.
///
/// Unlike [`atomic_replace`], a pre-existing destination is never overwritten.
/// This is the commit primitive for records that must be created exactly once,
/// such as the single previous APP_KEY record.
pub fn atomic_move_new(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    let wide_from = wide(&from.to_string_lossy());
    let wide_to = wide(&to.to_string_lossy());
    // SAFETY: both paths are NUL-terminated and the flag is a valid constant.
    // Omitted `MOVEFILE_REPLACE_EXISTING` makes an existing target an error.
    let ok = unsafe { MoveFileExW(wide_from.as_ptr(), wide_to.as_ptr(), MOVEFILE_WRITE_THROUGH) };
    if ok == 0 {
        return Err(format!("MoveFileExW failed ({})", last_error()));
    }
    Ok(())
}

/// Opens a file for shared reading but without share-delete access. This lets
/// readers proceed while blocking rename-over operations in isolated tests.
pub fn open_share_read_no_delete(path: &std::path::Path) -> Result<OwnedHandle, String> {
    let wide_path = wide(&path.to_string_lossy());
    // SAFETY: NUL-terminated path; sharing mode allows reads but not replacement.
    let raw = unsafe {
        CreateFileW(
            wide_path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(format!("CreateFileW(share-read) failed ({})", last_error()));
    }
    Ok(unsafe { OwnedHandle::from_raw(raw) })
}

/// Opens an existing file with exclusive share mode (used by atomic-update
/// failure tests to simulate a locked destination).
pub fn open_exclusive(path: &std::path::Path) -> Result<OwnedHandle, String> {
    let wide_path = wide(&path.to_string_lossy());
    // SAFETY: path is NUL-terminated; no sharing is requested.
    let raw = unsafe {
        CreateFileW(
            wide_path.as_ptr(),
            GENERIC_READ,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(format!("exclusive open failed ({})", last_error()));
    }
    Ok(unsafe { OwnedHandle::from_raw(raw) })
}

/// Writes all bytes synchronously to a handle created without overlapped I/O.
pub fn write_all_sync(handle: &OwnedHandle, bytes: &[u8]) -> Result<(), String> {
    let mut written = 0u32;
    // SAFETY: buffer and output length are valid; no overlapped I/O is used.
    let ok = unsafe {
        WriteFile(
            handle.as_raw(),
            bytes.as_ptr(),
            bytes.len() as u32,
            &mut written,
            ptr::null_mut(),
        )
    };
    if ok == 0 || written as usize != bytes.len() {
        return Err(format!("WriteFile failed ({})", last_error()));
    }
    Ok(())
}

/// Waits for a client to connect to a server pipe instance.
pub fn connect(handle: &OwnedHandle, timeout_ms: u32) -> Result<(), String> {
    let event = unsafe { OwnedHandle::from_raw(create_event()?) };
    let mut ov: OVERLAPPED = unsafe { zeroed() };
    ov.hEvent = event.as_raw();
    // SAFETY: overlapped structure is initialized and bound to a valid event.
    let ok = unsafe { ConnectNamedPipe(handle.as_raw(), &mut ov) };
    if ok != 0 {
        return Ok(());
    }
    let err = last_error();
    if err == ERROR_PIPE_CONNECTED {
        return Ok(());
    }
    if err != ERROR_IO_PENDING {
        return Err(format!("ConnectNamedPipe failed ({})", err));
    }
    wait_overlapped(handle, event.as_raw(), &ov, timeout_ms, "connect")?;
    Ok(())
}

/// Reads exactly `buf.len()` bytes using overlapped I/O with a timeout.
pub fn read_exact(handle: &OwnedHandle, buf: &mut [u8], timeout_ms: u32) -> Result<usize, String> {
    let mut total = 0usize;
    let started = Instant::now();
    // A byte-mode named pipe may return fewer bytes than requested. Fill the
    // whole buffer within one bounded deadline, never assuming one read is all
    // of the framed message.
    while total < buf.len() {
        let elapsed = started.elapsed().as_millis() as u32;
        let remaining = timeout_ms.saturating_sub(elapsed);
        if remaining == 0 {
            return Err("read timeout".to_string());
        }
        let event = unsafe { OwnedHandle::from_raw(create_event()?) };
        let mut ov: OVERLAPPED = unsafe { zeroed() };
        ov.hEvent = event.as_raw();
        // SAFETY: buffer slice is valid; overlapped is initialized and bound to the event.
        let ok = unsafe {
            ReadFile(
                handle.as_raw(),
                buf[total..].as_mut_ptr(),
                (buf.len() - total) as u32,
                ptr::null_mut(),
                &mut ov,
            )
        };
        let transferred = if ok != 0 {
            let mut count = 0u32;
            if unsafe { GetOverlappedResult(handle.as_raw(), &ov, &mut count, 0) } == 0 {
                return Err(format!("GetOverlappedResult(read) failed ({})", last_error()));
            }
            count as usize
        } else {
            let err = last_error();
            if err != ERROR_IO_PENDING {
                return Err(format!("ReadFile failed ({})", err));
            }
            wait_overlapped(handle, event.as_raw(), &ov, remaining, "read")? as usize
        };
        if transferred == 0 {
            return Err("read made no progress".to_string());
        }
        total += transferred;
    }
    Ok(total)
}

/// Writes all bytes using overlapped I/O with a timeout.
pub fn write_all_async(handle: &OwnedHandle, bytes: &[u8], timeout_ms: u32) -> Result<(), String> {
    let mut written = 0usize;
    let started = Instant::now();
    while written < bytes.len() {
        let elapsed = started.elapsed().as_millis() as u32;
        let remaining = timeout_ms.saturating_sub(elapsed);
        if remaining == 0 {
            return Err("write timeout".to_string());
        }
        let event = unsafe { OwnedHandle::from_raw(create_event()?) };
        let mut ov: OVERLAPPED = unsafe { zeroed() };
        ov.hEvent = event.as_raw();
        // SAFETY: buffer slice is valid; overlapped is initialized and bound to the event.
        let ok = unsafe {
            WriteFile(
                handle.as_raw(),
                bytes[written..].as_ptr(),
                (bytes.len() - written) as u32,
                ptr::null_mut(),
                &mut ov,
            )
        };
        let transferred = if ok != 0 {
            let mut count = 0u32;
            if unsafe { GetOverlappedResult(handle.as_raw(), &ov, &mut count, 0) } == 0 {
                return Err(format!("GetOverlappedResult(write) failed ({})", last_error()));
            }
            count as usize
        } else {
            let err = last_error();
            if err != ERROR_IO_PENDING {
                return Err(format!("WriteFile failed ({})", err));
            }
            wait_overlapped(handle, event.as_raw(), &ov, remaining, "write")? as usize
        };
        if transferred == 0 {
            return Err("write made no progress".to_string());
        }
        written += transferred;
    }
    Ok(())
}

/// Flushes buffered response bytes to the client, bounded by `timeout_ms`.
///
/// `FlushFileBuffers` on the server end of a named pipe does not return until
/// the client has read all buffered data. That guarantees delivery before the
/// caller invokes `DisconnectNamedPipe`, which would otherwise discard unread
/// data, but the wait is potentially unbounded if a client stalls. A watchdog
/// therefore requests cancellation of this thread's synchronous flush once the
/// timeout elapses. On cancellation the caller disconnects: unread bytes are
/// discarded deliberately (bounded-discard fallback) and the instance returns
/// to service.
pub fn flush_response(handle: &OwnedHandle, timeout_ms: u32) -> Result<(), String> {
    let raw_thread = unsafe { OpenThread(THREAD_TERMINATE, 0, GetCurrentThreadId()) };
    if raw_thread.is_null() {
        return Err(format!("OpenThread failed ({})", last_error()));
    }
    // Kept alive until the watchdog is joined; the watchdog only needs the
    // numeric handle value, never ownership.
    let thread_handle = unsafe { OwnedHandle::from_raw(raw_thread) };
    let thread_value = thread_handle.as_raw() as usize;

    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        if done_rx
            .recv_timeout(std::time::Duration::from_millis(u64::from(timeout_ms)))
            .is_ok()
        {
            return;
        }
        // The flush is still pending. Cancel it, retrying briefly in case the
        // timer fired immediately before FlushFileBuffers entered its wait.
        let retry_deadline = std::time::Instant::now() + std::time::Duration::from_millis(1_000);
        loop {
            // SAFETY: the thread handle was opened with THREAD_TERMINATE for
            // the thread that issues the flush and stays open until this
            // watchdog is joined.
            let cancelled = unsafe { CancelSynchronousIo(thread_value as HANDLE) };
            if cancelled != 0 || done_rx.try_recv().is_ok() {
                return;
            }
            if std::time::Instant::now() >= retry_deadline {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });

    // SAFETY: the handle is the connected server end of a duplex pipe, so it
    // has the GENERIC_WRITE access that FlushFileBuffers requires.
    let ok = unsafe { FlushFileBuffers(handle.as_raw()) };
    let err = last_error();
    let _ = done_tx.send(());
    let _ = watchdog.join();

    if ok != 0 {
        Ok(())
    } else if err == ERROR_OPERATION_ABORTED {
        Err("flush cancelled after timeout".to_string())
    } else {
        Err(format!("FlushFileBuffers failed ({})", err))
    }
}

/// Detaches the current client from a server pipe instance.
pub fn disconnect(handle: &OwnedHandle) {
    // SAFETY: handle is a connected server pipe instance.
    unsafe {
        let _ = DisconnectNamedPipe(handle.as_raw());
    }
}

fn create_event() -> Result<HANDLE, String> {
    // SAFETY: manual-reset, initially-signalled-false, unnamed private event.
    let raw = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        Err(format!("CreateEventW failed ({})", last_error()))
    } else {
        Ok(raw)
    }
}

fn wait_overlapped(
    handle: &OwnedHandle,
    event: HANDLE,
    ov: &OVERLAPPED,
    timeout_ms: u32,
    op: &str,
) -> Result<u32, String> {
    // SAFETY: event handle and timeout are valid.
    let wait = unsafe { WaitForSingleObject(event, timeout_ms) };
    if wait == WAIT_TIMEOUT {
        // SAFETY: cancelling is best-effort; the event handle owns completion.
        unsafe {
            let _ = windows_sys::Win32::System::IO::CancelIoEx(handle.as_raw(), ov);
        }
        return Err(format!("{} timeout", op));
    }
    if wait != WAIT_OBJECT_0 {
        return Err(format!("{} wait failed ({})", op, wait));
    }
    let mut transferred = 0u32;
    // SAFETY: overlapped operation has completed; pointers are valid.
    let ok = unsafe { GetOverlappedResult(handle.as_raw(), ov, &mut transferred, 1) };
    if ok == 0 {
        return Err(format!(
            "GetOverlappedResult({}) failed ({})",
            op,
            last_error()
        ));
    }
    // SAFETY: this event is private to this operation.
    unsafe {
        let _ = ResetEvent(event);
    }
    Ok(transferred)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dacl_contains_exactly_one_current_user_ace() {
        let dacl = CurrentUserDacl::new().expect("dacl");
        assert_eq!(
            dacl.ace_count(),
            1,
            "only the current user may be granted access"
        );
    }

    #[test]
    fn random_bytes_are_nonzero_and_length_correct() {
        let a = random_bytes(32).expect("rng");
        let b = random_bytes(32).expect("rng");
        assert_eq!(a.len(), 32);
        assert_ne!(a, b, "CSPRNG must not repeat");
        assert!(a.iter().any(|x| *x != 0));
    }
}
