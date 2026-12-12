//! Application shell: creates the window and connects features to it.

#[cfg(target_os = "android")]
mod android;

use client_ui::shell::AppWindow;
use client_ui::tasks::TasksModel;
use slint::ComponentHandle;

/// Opens the window and runs until it is closed.
pub fn run() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    window.set_version(client_core::VERSION.into());
    feature_tasks::attach(&window.global::<TasksModel<'_>>());
    window.run()
}
