//! Application shell: creates the window and connects features to it.

#[cfg(target_os = "android")]
mod android;
pub mod texts;

use client_core::i18n::Localization;
use client_ui::shell::AppWindow;
use client_ui::tasks::TasksModel;
use slint::ComponentHandle;

/// Opens the window and runs until it is closed.
pub fn run() -> Result<(), slint::PlatformError> {
    let localization = Localization::new(&client_platform::languages());
    let window = AppWindow::new()?;
    texts::connect(&window, &localization)?;
    window.set_version(client_core::VERSION.into());
    feature_tasks::attach(&window.global::<TasksModel<'_>>());
    window.run()
}
