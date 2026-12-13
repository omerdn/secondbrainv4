//! IP Helper and power notifications. Both call from threads of the system.

use std::ffi::c_void;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HANDLE, WIN32_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIpForwardTable2, MIB_IPFORWARD_ROW2, MIB_NOTIFICATION_TYPE,
    MibParameterNotification, NotifyRouteChange2,
};
use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;
use windows_sys::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC};

pub(super) fn start() -> Result<(), String> {
    // The state at the start; the notification tells only changes.
    super::network(has_way_out());
    let network = checked("route notification", watch_routes());
    let waking = checked("resume notification", watch_waking());
    network.and(waking)
}

fn checked(what: &str, code: WIN32_ERROR) -> Result<(), String> {
    match code {
        ERROR_SUCCESS => Ok(()),
        code => Err(format!("{what}: error {code}")),
    }
}

/// A route to everywhere. VPNs often add two for one half of the addresses each instead.
/// Networks between virtual machines and the like have none.
fn leads_out(route: &MIB_IPFORWARD_ROW2) -> bool {
    route.DestinationPrefix.PrefixLength <= 1
}

#[allow(unsafe_code)]
fn has_way_out() -> bool {
    let mut table = ptr::null_mut();
    // SAFETY: on success `table` points to `NumEntries` rows, which are read before it is freed.
    unsafe {
        if GetIpForwardTable2(AF_UNSPEC, &mut table) != ERROR_SUCCESS {
            // Not known: better to try than to say that there is no network.
            return true;
        }
        let rows = ptr::addr_of!((*table).Table).cast::<MIB_IPFORWARD_ROW2>();
        let found = (0..(*table).NumEntries as usize).any(|index| leads_out(&*rows.add(index)));
        FreeMibTable(table.cast());
        found
    }
}

#[allow(unsafe_code)]
fn watch_routes() -> WIN32_ERROR {
    let mut handle: HANDLE = ptr::null_mut();
    // SAFETY: the callback needs no context. It is never cancelled, so the handle is not kept.
    unsafe { NotifyRouteChange2(AF_UNSPEC, Some(on_route), ptr::null(), false, &mut handle) }
}

#[allow(unsafe_code)]
unsafe extern "system" fn on_route(
    _context: *const c_void,
    route: *const MIB_IPFORWARD_ROW2,
    kind: MIB_NOTIFICATION_TYPE,
) {
    // SAFETY: null or a row that lives during the call.
    let route = unsafe { route.as_ref() };
    // Added or removed; a changed metric is not a change of the network.
    if kind != MibParameterNotification && route.is_some_and(leads_out) {
        super::network(has_way_out());
    }
}

#[allow(unsafe_code)]
fn watch_waking() -> WIN32_ERROR {
    let recipient = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
        Callback: Some(on_power),
        Context: ptr::null_mut(),
    };
    let mut registration = ptr::null_mut();
    // SAFETY: with this flag the recipient is such a structure, copied during the call.
    unsafe {
        PowerRegisterSuspendResumeNotification(
            DEVICE_NOTIFY_CALLBACK,
            ptr::from_ref(&recipient).cast_mut().cast(),
            &mut registration,
        )
    }
}

#[allow(unsafe_code)]
unsafe extern "system" fn on_power(
    _context: *const c_void,
    event: u32,
    _setting: *const c_void,
) -> u32 {
    // Sent on every wake, also when nobody is at the computer.
    if event == PBT_APMRESUMEAUTOMATIC {
        super::resumed();
    }
    ERROR_SUCCESS
}
