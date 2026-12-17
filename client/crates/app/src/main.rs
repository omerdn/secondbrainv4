//! macOS, Windows and iOS entry point.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use client_platform::folders::Folders;

fn main() -> Result<(), slint::PlatformError> {
    // Only debug builds have the gallery (T8.3.8).
    #[cfg(debug_assertions)]
    if std::env::args().any(|argument| argument == "--gallery") {
        return client_app::gallery::run();
    }
    client_app::run(Folders::of_system())
}
