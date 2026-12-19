//! The lifestyle modules (T8.7.6): series, books, calories and belongings, started with every user
//! who signs in. Each screen reads its module only once it is opened.

use std::rc::Rc;

use client_core::route::Screen;
use client_ui::settings::Settings;
use client_ui::shell::AppWindow;
use feature_lifestyle::{LifestylePanel, Module, Surroundings};
use slint::ComponentHandle;

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the screens.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
) -> LifestylePanel<AppWindow> {
    let panel = LifestylePanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            details: {
                let navigator = navigator.clone();
                Rc::new(move |id| {
                    navigator.open(Screen::Trackers);
                    navigator.show_detail(id);
                })
            },
            settings: {
                let window = window.as_weak();
                Rc::new(move || {
                    if let Some(window) = window.upgrade() {
                        window.global::<Settings<'_>>().set_open(true);
                    }
                })
            },
        },
    );
    let following = panel.clone();
    signing.when_entered(move |user| following.follow(user.id.into()));
    let shown = panel.clone();
    navigator.when_shown(move |route| {
        let module = match route.screen {
            Screen::Series => Module::Series,
            Screen::Books => Module::Books,
            Screen::Calories => Module::Calories,
            Screen::Belongings => Module::Belongings,
            _ => return,
        };
        shown.open(module);
    });
    panel
}
