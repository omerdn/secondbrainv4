//! macOS, Windows and iOS entry point.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), slint::PlatformError> {
    client_app::run()
}
