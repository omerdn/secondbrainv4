//! The real reports of this computer (T8.2.15). Neither the network nor the sleep of the machine is
//! touched, so this only shows that the system accepts us and is quiet when nothing happens.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::mpsc;
use std::time::Duration;

use client_platform::system::{SystemEvent, listen};

#[test]
fn the_system_accepts_the_listener() {
    let (events, heard) = mpsc::channel();
    listen(move |event| {
        let _ = events.send(event);
    });
    // On a machine without a network exactly that is the first report.
    let first = heard.recv_timeout(Duration::from_secs(1));
    assert!(
        matches!(first, Err(_) | Ok(SystemEvent::Network(false))),
        "{first:?}"
    );

    #[cfg(target_os = "macos")]
    {
        wake();
        let woken = heard.recv_timeout(Duration::from_secs(1));
        assert_eq!(woken, Ok(SystemEvent::Resumed));
    }
}

/// Says within this process what the system says after a sleep.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn wake() {
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidWakeNotification};

    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: a constant of AppKit, and no object is passed.
    unsafe { center.postNotificationName_object(NSWorkspaceDidWakeNotification, None) };
}
