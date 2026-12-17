//! Application shell: creates the window and connects features to it.

#[cfg(target_os = "android")]
mod android;
#[cfg(debug_assertions)]
pub mod gallery;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod motion;
pub mod navigation;
pub mod system_bars;
pub mod text_size;
mod texts;
mod theme;
mod values;

use std::sync::Arc;

use client_core::clock::SystemClock;
use client_core::i18n::{Locale, Localization};
use client_core::preferences::DevicePreferences;
use client_platform::folders::Folders;
use client_platform::logs;
use client_ui::shell::AppWindow;
use client_ui::tasks::TasksModel;
use slint::ComponentHandle;

pub use navigation::Navigator;
pub use texts::follow;
pub use theme::ThemeSwitch;

/// Opens the window and runs until it is closed. Without `folders` there is no log and the device's
/// preferences are forgotten at the end.
pub fn run(folders: Option<Folders>) -> Result<(), slint::PlatformError> {
    if let Some(folders) = &folders {
        // Nowhere to report it: the app works without a log.
        let _ = logs::start(&folders.logs);
    }
    tracing::info!(version = client_core::VERSION, platform = ?client_platform::current(), "started");
    let result = open(folders);
    if let Err(error) = &result {
        tracing::error!(%error, "the window could not be opened");
    }
    result
}

fn open(folders: Option<Folders>) -> Result<(), slint::PlatformError> {
    // The selected tags are used with the strip.
    let preferences = DevicePreferences::load(folders.map(|folders| folders.preferences()));
    let localization = Localization::new(&client_platform::languages());
    let window = window(localization.current())?;
    follow(&window, &localization)?;
    ThemeSwitch::new(&window, preferences, Arc::new(SystemClock)).follow()?;
    text_size::follow(&window, text_size::USUAL);
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    motion::follow();
    window.run()
}

/// The window with everything in it, not shown yet.
pub fn window(locale: Locale) -> Result<AppWindow, slint::PlatformError> {
    shell(locale).map(|(window, _)| window)
}

/// The window and what moves between its screens.
pub fn shell(locale: Locale) -> Result<(AppWindow, Navigator), slint::PlatformError> {
    let window = AppWindow::new()?;
    let navigator = Navigator::new(&window);
    texts::connect(&window, locale);
    values::connect(&window, Arc::new(SystemClock));
    window.set_version(client_core::VERSION.into());
    feature_tasks::attach(&window.global::<TasksModel<'_>>());
    Ok((window, navigator))
}
