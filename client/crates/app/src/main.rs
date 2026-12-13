//! macOS, Windows and iOS entry point.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use client_platform::folders::Folders;

fn main() -> Result<(), slint::PlatformError> {
    client_app::run(Folders::of_system())
}
