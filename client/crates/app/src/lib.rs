//! Application shell: creates the window and connects features to it.

pub mod account;
#[cfg(target_os = "android")]
mod android;
pub mod budget;
pub mod calendar;
pub mod collections;
pub mod detail;
#[cfg(debug_assertions)]
pub mod editor_trial;
pub mod friends;
#[cfg(debug_assertions)]
pub mod gallery;
pub mod goals;
pub mod lifestyle;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod motion;
pub mod navigation;
pub mod notes;
pub mod notifications;
pub mod page;
pub mod routines;
pub mod search;
pub mod sessions;
pub mod settings;
pub mod sharing;
pub mod status;
pub mod system_bars;
pub mod tags;
pub mod tasks;
pub mod teams;
pub mod templates;
pub mod text_size;
mod texts;
mod theme;
pub mod today;
pub mod trackers;
mod values;

use std::sync::Arc;

use client_core::clock::SystemClock;
use client_core::i18n::{Locale, Localization};
use client_core::preferences::DevicePreferences;
use client_core::tags::TagFilter;
use client_platform::folders::Folders;
use client_platform::logs;
use client_platform::session::TokenStore;
use client_ui::shell::AppWindow;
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
    let (window, navigator) = shell(localization.current())?;
    follow(&window, &localization)?;
    // Requests, the live channel and the secure storage work here; the window never waits for them.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
    let signing = account::start(
        &window,
        &navigator,
        &localization,
        &runtime,
        client_platform::current(),
        account::server(),
        Some(TokenStore::default()),
    )?;
    status::start(
        &window,
        &signing.connection,
        &signing.api,
        &runtime,
        client_platform::current(),
        client_core::VERSION,
        |address| {
            client_platform::open_in_browser(address);
        },
    )?;
    let _settings = settings::start(
        &window,
        &signing,
        &runtime,
        account::server(),
        preferences.clone(),
        |address| {
            client_platform::open_in_browser(address);
        },
    );
    let sharing = sharing::start(&window, &signing, &runtime);
    let sharing_here = sharing.clone();
    let _detail = detail::DetailView::start(
        &window,
        &navigator,
        &signing,
        runtime.handle(),
        sharing,
        Arc::new(SystemClock),
    )?;
    let filter = TagFilter::default();
    let tags = tags::start(&window, &signing, preferences.clone(), filter.clone());
    let _friends = friends::start(&window, &navigator, &signing);
    let _notifications = notifications::start(&window, &navigator, &signing);
    let _teams = teams::start(&window, &navigator, &signing);
    let _budget = budget::start(&window, &navigator, &signing);
    let _lifestyle = lifestyle::start(&window, &navigator, &signing);
    let _templates = templates::start(&window, &navigator, &signing, Arc::new(SystemClock));
    let _collections = collections::start(&window, &navigator, &signing, Arc::new(SystemClock));
    // One list of toasts for the window: a second would take the first one's place.
    let toasts = client_ui::toasts::Toasts::new(&window);
    let _routines = routines::start(
        &window,
        &navigator,
        &signing,
        &_detail,
        filter.clone(),
        toasts.clone(),
        Arc::new(SystemClock),
    );
    let _goals = goals::start(
        &window,
        &navigator,
        &signing,
        &_detail,
        filter.clone(),
        toasts.clone(),
        Arc::new(SystemClock),
    );
    let _trackers = trackers::start(
        &window,
        &navigator,
        &signing,
        &_detail,
        filter.clone(),
        Arc::new(SystemClock),
    );
    let _calendar = calendar::start(
        &window,
        &navigator,
        &signing,
        filter.clone(),
        Arc::new(SystemClock),
    );
    let _sessions = sessions::start(
        &window,
        &signing,
        runtime.handle(),
        toasts.clone(),
        Arc::new(SystemClock),
    );
    let _tasks = tasks::start(
        &window,
        &navigator,
        &signing,
        &_detail,
        filter.clone(),
        toasts.clone(),
        Arc::new(SystemClock),
    );
    let _notes = notes::start(
        &window,
        &navigator,
        &signing,
        &runtime,
        sharing_here,
        preferences.clone(),
        toasts.clone(),
    );
    let today = today::start(
        &window,
        &navigator,
        &signing,
        &_routines,
        &_tasks,
        filter,
        toasts,
        Arc::new(SystemClock),
    );
    let _wrapped = today::start_wrapped(
        &window,
        &signing,
        today::device_share(runtime.handle().clone()),
    );
    let _search = search::start(
        &window,
        &navigator,
        &signing,
        client_platform::current(),
        preferences.clone(),
        &tags,
    );
    // The system's news about the network and waking up (`BP5`).
    client_platform::system::follow(&signing.connection);
    // An address given at the start, until the systems hand links over (T8.8.1, T8.8.6).
    if let Some(address) = std::env::args()
        .skip(1)
        .find(|arg| arg.starts_with("routune:"))
    {
        account::open_address(&signing, &navigator, &address);
    }
    ThemeSwitch::new(&window, preferences, Arc::new(SystemClock)).follow()?;
    today::follow_wakes(&today)?;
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
    Ok((window, navigator))
}
