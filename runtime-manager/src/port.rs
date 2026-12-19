//! Read-only TCP listener inspection for live port-ownership evidence.
//!
//! This module uses `GetExtendedTcpTable` with
//! `TCP_TABLE_OWNER_PID_LISTENER` for both IPv4 and IPv6. It never connects,
//! sends data, modifies, launches or terminates a process.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INSUFFICIENT_BUFFER, ERROR_NOT_SUPPORTED, NO_ERROR,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6TABLE_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_TCP_STATE_LISTEN,
    TCP_TABLE_OWNER_PID_LISTENER,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};

/// Explicit port-inspection failure categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortInspectionError {
    AccessDenied,
    InspectionFailed(String),
}

/// One observed listening endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenerInfo {
    pub port: u16,
    pub address: IpAddr,
    pub owning_pid: u32,
}

impl ListenerInfo {
    /// Runtime services are required to bind loopback only.
    pub fn is_loopback(&self) -> bool {
        match self.address {
            IpAddr::V4(addr) => addr.is_loopback(),
            IpAddr::V6(addr) => addr.is_loopback(),
        }
    }
}

/// Returns all TCP listeners for `port`, or an explicit inspection error.
/// An empty vector means "no listener observed".
pub fn inspect_listeners(port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
    let mut listeners = Vec::new();
    listeners.extend(inspect_ipv4(port)?);
    listeners.extend(inspect_ipv6(port)?);
    Ok(listeners)
}

fn call_table(af: u32) -> Result<Vec<u64>, PortInspectionError> {
    let mut size = 0u32;
    // SAFETY: null buffer with zero size is the documented size-query form.
    let code = unsafe {
        GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            af,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if code != ERROR_INSUFFICIENT_BUFFER {
        return Err(map_code(code, "size query"));
    }
    if size == 0 {
        return Err(PortInspectionError::InspectionFailed(
            "socket table size was zero".to_string(),
        ));
    }

    // u64 storage guarantees 8-byte alignment for the returned structures.
    let mut words = vec![0u64; (size as usize).div_ceil(8)];
    let mut actual = size;
    // SAFETY: storage is at least `size` bytes and suitably aligned.
    let code = unsafe {
        GetExtendedTcpTable(
            words.as_mut_ptr() as *mut core::ffi::c_void,
            &mut actual,
            0,
            af,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if code != NO_ERROR {
        return Err(map_code(code, "table read"));
    }
    Ok(words)
}

fn map_code(code: u32, phase: &str) -> PortInspectionError {
    match code {
        ERROR_ACCESS_DENIED => PortInspectionError::AccessDenied,
        ERROR_NOT_SUPPORTED => PortInspectionError::InspectionFailed(format!(
            "GetExtendedTcpTable {} not supported ({})",
            phase, code
        )),
        other => PortInspectionError::InspectionFailed(format!(
            "GetExtendedTcpTable {} failed ({})",
            phase, other
        )),
    }
}

fn network_port(raw: u32) -> u16 {
    ((raw & 0xffff) as u16).swap_bytes()
}

fn inspect_ipv4(port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
    let words = call_table(AF_INET as u32)?;
    // SAFETY: `words` is aligned and was filled by GetExtendedTcpTable.
    let table = unsafe { &*(words.as_ptr() as *const MIB_TCPTABLE_OWNER_PID) };
    let count = table.dwNumEntries as usize;
    let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
    Ok(rows
        .iter()
        .filter(|row| {
            row.dwState == MIB_TCP_STATE_LISTEN as u32 && network_port(row.dwLocalPort) == port
        })
        .map(|row| ListenerInfo {
            port,
            address: IpAddr::V4(Ipv4Addr::from(row.dwLocalAddr.swap_bytes())),
            owning_pid: row.dwOwningPid,
        })
        .collect())
}

fn inspect_ipv6(port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
    let words = call_table(AF_INET6 as u32)?;
    // SAFETY: `words` is aligned and was filled by GetExtendedTcpTable.
    let table = unsafe { &*(words.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID) };
    let count = table.dwNumEntries as usize;
    let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
    Ok(rows
        .iter()
        .filter(|row| {
            row.dwState == MIB_TCP_STATE_LISTEN as u32 && network_port(row.dwLocalPort) == port
        })
        .map(|row| ListenerInfo {
            port,
            address: IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr)),
            owning_pid: row.dwOwningPid,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_port_conversion_is_correct() {
        // 8080 decimal = 0x1F90; the table stores network byte order 0x901F.
        assert_eq!(network_port(0x0000_901F), 8080);
        // 8100 decimal = 0x1FA4; stored as 0xA41F.
        assert_eq!(network_port(0x0000_A41F), 8100);
    }

    #[test]
    fn inspect_listener_returns_ok_even_when_no_listener() {
        // Port 1 is conventionally free; an empty result or a real listener is
        // both acceptable, but the call must not panic or return ambiguous error.
        let _ = inspect_listeners(1).expect("socket inspection callable");
    }

    #[test]
    fn test_owned_ipv4_loopback_listener_is_detected() {
        let listener = match std::net::TcpListener::bind(("127.0.0.1", 0)) {
            Ok(listener) => listener,
            Err(_) => return, // environment cannot bind loopback; nothing to prove
        };
        let port = listener.local_addr().expect("local addr").port();
        let listeners = inspect_listeners(port).expect("inspect listeners");
        assert!(
            listeners
                .iter()
                .any(|info| info.port == port && info.address.is_ipv4()),
            "test-owned IPv4 loopback listener on {} was not observed: {:?}",
            port,
            listeners
        );
    }

    #[test]
    fn test_owned_ipv6_loopback_listener_is_detected() {
        let listener = match std::net::TcpListener::bind(("::1", 0)) {
            Ok(listener) => listener,
            Err(_) => return, // IPv6 unavailable; nothing to prove
        };
        let port = listener.local_addr().expect("local addr").port();
        let listeners = inspect_listeners(port).expect("inspect listeners");
        assert!(
            listeners
                .iter()
                .any(|info| info.port == port && info.address.is_ipv6()),
            "test-owned IPv6 loopback listener on {} was not observed: {:?}",
            port,
            listeners
        );
    }
}
