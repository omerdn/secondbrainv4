//! Search, the command palette and the shortcuts (T8.4.9), with what their commands do here; the
//! tags it suggests join the strip's filter (T8.4.10).

use std::rc::Rc;

use client_core::api::Platform;
use client_core::preferences::{DevicePreferences, Theme};
use client_core::route::Screen;
use client_core::search::{Command, screen_of};
use client_core::shortcuts::{self, Shortcut};
use client_ui::shell::AppWindow;
use feature_search::{SearchPanel, Surroundings};
use feature_tags::TagsPanel;
use slint::ComponentHandle;

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the palette and the shortcuts to `window`.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    platform: Platform,
    preferences: DevicePreferences,
    tags: &TagsPanel<AppWindow>,
) -> SearchPanel<AppWindow> {
    let evening = {
        let window = window.as_weak();
        move || {
            window.upgrade().is_some_and(|window| {
                window
                    .global::<client_ui::shell::Appearance<'_>>()
                    .get_evening()
            })
        }
    };
    let open = {
        let navigator = navigator.clone();
        move |item: &client_core::contracts::items::Item| match screen_of(&item.kind) {
            Some(screen) => {
                navigator.open(screen);
                navigator.show_detail(item.id);
            }
            None => tracing::warn!(area = "search", "a found object has no screen yet"),
        }
    };
    let run = {
        let navigator = navigator.clone();
        let window = window.as_weak();
        let evening = evening.clone();
        move |command: Command| match command {
            Command::Session => navigator.open(Screen::Session),
            Command::GoTo(screen) => navigator.open(screen),
            Command::Settings => {
                if let Some(window) = window.upgrade() {
                    window
                        .global::<client_ui::settings::Settings<'_>>()
                        .set_open(true);
                }
            }
            Command::Theme => {
                let theme = if evening() {
                    Theme::Day
                } else {
                    Theme::Evening
                };
                preferences.update(|preferences| preferences.theme = theme);
            }
        }
    };
    // The windows are on their screens; elsewhere N does nothing.
    let new = {
        let navigator = navigator.clone();
        let window = window.as_weak();
        move || {
            let Some(window) = window.upgrade() else {
                return false;
            };
            match navigator.current().screen {
                Screen::Today => {
                    window
                        .global::<client_ui::today::TodayPage<'_>>()
                        .set_focus_asked(true);
                    true
                }
                Screen::Tasks => {
                    window
                        .global::<client_ui::tasks::NewTask<'_>>()
                        .set_open(true);
                    true
                }
                _ => false,
            }
        }
    };
    window
        .global::<client_ui::shell::Navigation<'_>>()
        .set_search_keys(shortcuts::keys(Shortcut::Search, platform).into());
    SearchPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            platform,
            open: Rc::new(open),
            run: Rc::new(run),
            new: Rc::new(new),
            modules: {
                let navigator = navigator.clone();
                Rc::new(move || navigator.modules())
            },
            evening: Rc::new(evening),
            tags: {
                let tags = tags.clone();
                Rc::new(move || tags.shown())
            },
            toggle_tag: {
                let tags = tags.clone();
                Rc::new(move |tag| tags.toggle_tag(tag))
            },
        },
    )
}
