//! The system's wish for less motion (PRD `UX7`, ADR-0036). Slint follows it by itself on Windows and
//! Android; on macOS and iOS it has to be told.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2_foundation::{NSNotification, NSNotificationCenter};

/// Whether less motion is wanted now. Call it on the main thread.
pub fn is_reduced() -> bool {
    #[cfg(target_os = "macos")]
    return objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
    #[cfg(target_os = "ios")]
    return objc2_ui_kit::UIAccessibilityIsReduceMotionEnabled();
}

/// Calls `listener` after every change until the app ends, on any thread. Call it once.
#[allow(unsafe_code)]
pub fn on_change(listener: impl Fn() + Send + Sync + 'static) {
    // SAFETY: constants of the system's frameworks.
    #[cfg(target_os = "macos")]
    let (center, name) = unsafe {
        (
            objc2_app_kit::NSWorkspace::sharedWorkspace().notificationCenter(),
            objc2_app_kit::NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
        )
    };
    // SAFETY: the same.
    #[cfg(target_os = "ios")]
    let (center, name) = unsafe {
        (
            NSNotificationCenter::defaultCenter(),
            objc2_ui_kit::UIAccessibilityReduceMotionStatusDidChangeNotification,
        )
    };
    let center: &NSNotificationCenter = &center;
    let block = RcBlock::new(move |_: NonNull<NSNotification>| listener());
    // SAFETY: the listener is `Send` and `Sync`, so any thread may call the block. The center keeps
    // the observer until it is removed, which never happens.
    unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block);
    }
}
