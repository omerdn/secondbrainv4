//! Application shell: creates the window and connects features to it.

#[cfg(target_os = "android")]
mod android;
mod texts;

use client_core::i18n::{Locale, Localization};
use client_ui::shell::AppWindow;
use client_ui::tasks::TasksModel;
use slint::ComponentHandle;

pub use texts::follow;

/// Opens the window and runs until it is closed.
pub fn run() -> Result<(), slint::PlatformError> {
    let localization = Localization::new(&client_platform::languages());
    let window = window(localization.current())?;
    follow(&window, &localization)?;
    window.run()
}

/// The window with everything in it, not shown yet.
pub fn window(locale: Locale) -> Result<AppWindow, slint::PlatformError> {
    let window = AppWindow::new()?;
    texts::connect(&window, locale);
    window.set_version(client_core::VERSION.into());
    feature_tasks::attach(&window.global::<TasksModel<'_>>());
    Ok(window)
}
