//! Operating system services behind plain Rust interfaces: secure storage, files, log, notifications, tray, deep
//! links, sharing and updates (E8.2, E8.8).
//!
//! The only library crate where `unsafe` and `cfg(target_os)` are allowed; features never see either.

pub mod clipboard;
pub mod folders;
pub mod logs;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub mod motion;
pub mod secure_store;
pub mod session;
pub mod share;
pub mod system;

use client_core::api::Platform;

/// The platform this build is for.
pub const fn current() -> Platform {
    if cfg!(target_os = "windows") {
        Platform::Windows
    } else if cfg!(target_os = "android") {
        Platform::Android
    } else if cfg!(target_os = "ios") {
        Platform::Ios
    } else {
        Platform::MacOs
    }
}

/// The languages set in the system as BCP 47 tags, the preferred one first. Read once at the start.
/// Android tells only the first one.
pub fn languages() -> Vec<String> {
    sys_locale::get_locales().collect()
}

/// Opens an `https` address in the system's browser, never inside the app (ADR-0032). Returns
/// whether the system took it; other addresses are refused, except the local server in a debug
/// build.
pub fn open_in_browser(address: &str) -> bool {
    let local = cfg!(debug_assertions)
        && ["http://localhost:", "http://127.0.0.1:"]
            .iter()
            .any(|start| address.starts_with(start));
    if !address.starts_with("https://") && !local {
        tracing::warn!("only https addresses open in the browser");
        return false;
    }
    match webbrowser::open(address) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "the browser did not open");
            false
        }
    }
}

/// Opens a link someone wrote in a page (`Y4`): `http` and `https` only, in the system's browser.
/// Returns whether the system took it.
pub fn open_link(address: &str) -> bool {
    let lower = address.trim().to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        tracing::warn!("only http and https links open");
        return false;
    }
    match webbrowser::open(address.trim()) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "the browser did not open");
            false
        }
    }
}
