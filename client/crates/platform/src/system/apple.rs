//! Network framework and notification centers.

use std::ffi::c_void;
use std::ptr::NonNull;

use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName};

/// `nw_path_status_unsatisfied`. The others are "satisfied" and "satisfiable", where the system
/// connects on demand.
const UNSATISFIED: i32 = 2;

/// `nw_path_monitor_t` and `nw_path_t`: objects we never look into.
type Object = *mut c_void;

// SAFETY: as declared in <Network/path_monitor.h> and <Network/path.h>.
#[allow(unsafe_code)]
#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_path_monitor_create() -> Object;
    fn nw_path_monitor_set_queue(monitor: Object, queue: &DispatchQueue);
    fn nw_path_monitor_set_update_handler(monitor: Object, handler: &DynBlock<dyn Fn(Object)>);
    fn nw_path_monitor_start(monitor: Object);
    fn nw_path_get_status(path: Object) -> i32;
}

pub(super) fn start() -> Result<(), &'static str> {
    watch_waking();
    watch_network()
}

#[allow(unsafe_code)]
fn watch_network() -> Result<(), &'static str> {
    // A serial queue: the reports arrive in order.
    let queue = DispatchQueue::new("dev.routune.network", None);
    // Called with the current state right after the start, then on every change.
    let handler = RcBlock::new(|path: Object| {
        // SAFETY: the system passes a valid path that lives during the call.
        let status = unsafe { nw_path_get_status(path) };
        super::network(status != UNSATISFIED);
    });
    // SAFETY: the monitor is set up before it starts, as required. It keeps the queue and a copy of
    // the block, which captures nothing. It is never cancelled or released, so it stays valid.
    unsafe {
        let monitor = nw_path_monitor_create();
        if monitor.is_null() {
            return Err("no path monitor");
        }
        nw_path_monitor_set_queue(monitor, &queue);
        nw_path_monitor_set_update_handler(monitor, &handler);
        nw_path_monitor_start(monitor);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn watch_waking() {
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidWakeNotification};

    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: a constant of AppKit.
    call_resumed(&center, unsafe { NSWorkspaceDidWakeNotification });
}

#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
fn watch_waking() {
    use objc2_ui_kit::UIApplicationWillEnterForegroundNotification;

    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: a constant of UIKit.
    call_resumed(&center, unsafe {
        UIApplicationWillEnterForegroundNotification
    });
}

#[allow(unsafe_code)]
fn call_resumed(center: &NSNotificationCenter, name: &NSNotificationName) {
    let block = RcBlock::new(|_: NonNull<NSNotification>| super::resumed());
    // SAFETY: the block captures nothing, so any thread may call it. The center keeps the observer
    // until it is removed, which never happens.
    unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block);
    }
}
