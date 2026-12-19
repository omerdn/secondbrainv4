//! The budget module (T8.7.5), started with every user who signs in. It also tells the navigator
//! which extra modules are on, so their screens come and go (`M1`).

use std::rc::Rc;

use client_core::route::Screen;
use client_ui::settings::Settings;
use client_ui::shell::AppWindow;
use feature_budget::{BudgetPanel, Surroundings};
use slint::ComponentHandle;

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the screen.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
) -> BudgetPanel<AppWindow> {
    let panel = BudgetPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            modules_changed: {
                let navigator = navigator.clone();
                Rc::new(move |on| navigator.set_modules(on))
            },
            history: {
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
    signing.when_entered(move |_| following.follow());
    let shown = panel.clone();
    navigator.when_shown(move |route| {
        if route.screen == Screen::Budget {
            shown.open();
        }
    });
    panel
}
