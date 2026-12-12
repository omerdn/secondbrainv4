//! Operating system services behind plain Rust interfaces: secure storage, notifications, tray, deep
//! links, sharing and updates (E8.2, E8.8).
//!
//! The only library crate where `unsafe` and `cfg(target_os)` are allowed; features never see either.

pub mod secure_store;
pub mod session;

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
