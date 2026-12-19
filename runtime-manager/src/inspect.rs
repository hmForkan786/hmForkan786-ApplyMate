//! Narrow Win32 process inspection for identity verification.
//!
//! This module never terminates or modifies a process. It opens processes
//! with the least access required for inspection and returns explicit errors
//! for not-found, access-denied and general inspection failures.

use std::ffi::c_void;

use windows_sys::Win32::Foundation::{FILETIME, HANDLE, STILL_ACTIVE};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};

use crate::identity::canonicalize_path_string;
use crate::win::{self, OwnedHandle};

/// Result of inspecting a live process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveIdentity {
    pub pid: u32,
    pub executable_path: String,
    pub start_filetime: u64,
    pub command_line_hash: String,
    pub parent_pid: u32,
}

/// Explicit inspection failure categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectionError {
    NotFound,
    AccessDenied,
    InspectionFailed(String),
}

#[repr(C)]
#[derive(Default)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    _padding: u32,
    buffer: *mut u16,
}

#[repr(C)]
#[derive(Default)]
struct ProcessBasicInformation {
    exit_status: i32,
    peb_base_address: *mut c_void,
    affinity_mask: usize,
    base_priority: i32,
    unique_process_id: usize,
    inherited_from_unique_process_id: usize,
}

#[repr(C)]
#[derive(Default)]
struct UserProcessParametersHead {
    maximum_length: u32,
    length: u32,
    flags: u32,
    debug_flags: u32,
    console_handle: HANDLE,
    console_flags: u32,
    _padding: u32,
    standard_input: HANDLE,
    standard_output: HANDLE,
    standard_error: HANDLE,
    // CURDIR is a UNICODE_STRING plus a HANDLE (24 bytes on x64), not 16.
    current_directory: UnicodeString,
    current_directory_handle: HANDLE,
    dll_path: UnicodeString,
    image_path_name: UnicodeString,
    command_line: UnicodeString,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(
        process_handle: HANDLE,
        process_information_class: u32,
        process_information: *mut c_void,
        process_information_length: u32,
        return_length: *mut u32,
    ) -> i32;
}

/// Maps a Win32 `OpenProcess` error to an explicit category.
pub fn map_open_error(error: u32) -> InspectionError {
    match error {
        5 => InspectionError::AccessDenied,
        87 | 1168 => InspectionError::NotFound,
        other => InspectionError::InspectionFailed(format!("OpenProcess failed ({})", other)),
    }
}

/// SHA-256 of the **exact** UTF-16 command line returned by process inspection.
///
/// Encoding is deterministic: each `u16` code unit is appended as two bytes in
/// little-endian order, with no trimming, whitespace collapsing or rewriting.
/// Two command lines that differ only by meaningful whitespace therefore
/// produce different hashes.
pub fn command_line_hash_utf16(units: &[u16]) -> Result<String, String> {
    let mut bytes = Vec::with_capacity(units.len() * 2);
    for unit in units {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    win::sha256_hex(&bytes)
}

/// Opens a process with only the rights needed for path, time and cmdline reads.
fn open_for_inspection(pid: u32) -> Result<OwnedHandle, InspectionError> {
    if pid == 0 {
        return Err(InspectionError::NotFound);
    }
    // SAFETY: desired access is limited to query + VM read; no write/terminate.
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid) };
    if raw.is_null() {
        return Err(map_open_error(win::last_error()));
    }
    Ok(unsafe { OwnedHandle::from_raw(raw) })
}

/// Inspects one process. No process is modified.
pub fn inspect_process(pid: u32) -> Result<LiveIdentity, InspectionError> {
    let handle = open_for_inspection(pid)?;

    // SAFETY: handle is valid and output pointer is writable.
    let mut exit_code = 0u32;
    if unsafe { GetExitCodeProcess(handle.as_raw(), &mut exit_code) } == 0 {
        return Err(InspectionError::InspectionFailed(format!(
            "GetExitCodeProcess failed ({})",
            win::last_error()
        )));
    }
    if exit_code != STILL_ACTIVE as u32 {
        return Err(InspectionError::NotFound);
    }

    let executable_path = query_executable_path(&handle)?;
    let start_filetime = query_creation_time(&handle)?;
    let (parent_pid, command_line_units) = query_command_line(&handle)?;
    let command_line_hash =
        command_line_hash_utf16(&command_line_units).map_err(InspectionError::InspectionFailed)?;

    Ok(LiveIdentity {
        pid,
        executable_path,
        start_filetime,
        command_line_hash,
        parent_pid,
    })
}

fn query_executable_path(handle: &OwnedHandle) -> Result<String, InspectionError> {
    let mut buffer = vec![0u16; 32_768];
    let mut length = buffer.len() as u32;
    // SAFETY: buffer is valid for `length` UTF-16 units; Win32 writes a NUL-terminated string.
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle.as_raw(),
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        )
    };
    if ok == 0 || length == 0 || length as usize > buffer.len() {
        return Err(InspectionError::InspectionFailed(format!(
            "QueryFullProcessImageNameW failed ({})",
            win::last_error()
        )));
    }
    let raw = String::from_utf16_lossy(&buffer[..length as usize]);
    Ok(canonicalize_path_string(&raw))
}

fn query_creation_time(handle: &OwnedHandle) -> Result<u64, InspectionError> {
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut ignored = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    // SAFETY: all four FILETIME outputs are writable.
    let ok = unsafe {
        GetProcessTimes(
            handle.as_raw(),
            &mut creation,
            &mut ignored,
            &mut ignored,
            &mut ignored,
        )
    };
    if ok == 0 {
        return Err(InspectionError::InspectionFailed(format!(
            "GetProcessTimes failed ({})",
            win::last_error()
        )));
    }
    Ok(((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64)
}

fn query_command_line(handle: &OwnedHandle) -> Result<(u32, Vec<u16>), InspectionError> {
    let mut pbi = ProcessBasicInformation::default();
    let mut returned = 0u32;
    // SAFETY: pbi is a valid repr(C) buffer of the documented size.
    let status = unsafe {
        NtQueryInformationProcess(
            handle.as_raw(),
            0, // ProcessBasicInformation
            &mut pbi as *mut _ as *mut c_void,
            std::mem::size_of::<ProcessBasicInformation>() as u32,
            &mut returned,
        )
    };
    if status != 0 || pbi.peb_base_address.is_null() {
        return Err(InspectionError::InspectionFailed(format!(
            "NtQueryInformationProcess failed (0x{:x})",
            status
        )));
    }

    // On x64 the ProcessParameters pointer is at PEB+0x20.
    let mut params_ptr: *mut c_void = std::ptr::null_mut();
    // SAFETY: PEB+0x20 is a pointer-sized field on x64; buffer is writable.
    let ok = read_process_memory(
        handle.as_raw(),
        (pbi.peb_base_address as usize + 0x20) as *const c_void,
        &mut params_ptr as *mut _ as *mut c_void,
        std::mem::size_of::<*mut c_void>(),
    );
    if !ok || params_ptr.is_null() {
        return Err(InspectionError::InspectionFailed(
            "cannot read PEB ProcessParameters".to_string(),
        ));
    }

    let mut params = UserProcessParametersHead::default();
    // SAFETY: params is a valid repr(C) buffer for the structure head.
    let ok = read_process_memory(
        handle.as_raw(),
        params_ptr,
        &mut params as *mut _ as *mut c_void,
        std::mem::size_of::<UserProcessParametersHead>(),
    );
    if !ok || params.command_line.buffer.is_null() || params.command_line.length == 0 {
        return Err(InspectionError::InspectionFailed(
            "cannot read process command line".to_string(),
        ));
    }

    let units = params.command_line.length as usize / 2;
    let mut wide = vec![0u16; units];
    // SAFETY: command_line.buffer points to `length` bytes of UTF-16 data.
    let ok = read_process_memory(
        handle.as_raw(),
        params.command_line.buffer as *const c_void,
        wide.as_mut_ptr() as *mut c_void,
        params.command_line.length as usize,
    );
    if !ok {
        return Err(InspectionError::InspectionFailed(
            "cannot read command line buffer".to_string(),
        ));
    }

    Ok((pbi.inherited_from_unique_process_id as u32, wide))
}

fn read_process_memory(
    handle: HANDLE,
    address: *const c_void,
    buffer: *mut c_void,
    size: usize,
) -> bool {
    let mut read = 0usize;
    // SAFETY: caller supplies valid address and writable buffer of `size`.
    let ok = unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory(
            handle, address, buffer, size, &mut read,
        )
    };
    ok != 0 && read == size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_error_mapping_is_explicit() {
        assert_eq!(map_open_error(5), InspectionError::AccessDenied);
        assert_eq!(map_open_error(87), InspectionError::NotFound);
        assert!(matches!(
            map_open_error(999),
            InspectionError::InspectionFailed(_)
        ));
    }

    #[test]
    fn command_line_hash_uses_exact_utf16_bytes() {
        let abc: Vec<u16> = "abc".encode_utf16().collect();
        assert_eq!(
            command_line_hash_utf16(&abc).expect("hash"),
            "13e228567e8249fce53337f25d7970de3bd68ab2653424c7b8f9fd05e33caedf"
        );
    }

    #[test]
    fn meaningful_whitespace_differences_produce_distinct_hashes() {
        let double: Vec<u16> = r"C:\app.exe  --flag".encode_utf16().collect();
        let single: Vec<u16> = r"C:\app.exe --flag".encode_utf16().collect();
        let leading: Vec<u16> = r" C:\app.exe --flag".encode_utf16().collect();
        let h1 = command_line_hash_utf16(&double).expect("hash");
        let h2 = command_line_hash_utf16(&single).expect("hash");
        let h3 = command_line_hash_utf16(&leading).expect("hash");
        assert_ne!(h1, h2, "double space must not equal single space");
        assert_ne!(h2, h3, "leading space must not be trimmed");
    }
}
