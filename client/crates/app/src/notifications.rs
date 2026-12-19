//! The notification center (T8.7.2), started with every user who signs in.

use std::rc::Rc;

use client_core::route::Screen;
use client_ui::shell::AppWindow;
use feature_notifications::{NotificationsPanel, Open, Surroundings};

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the screen. A notification opens its object over its own screen, as search does; each
/// time the screen comes into sight what changed elsewhere is read again.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
) -> NotificationsPanel<AppWindow> {
    let open: Open = {
        let navigator = navigator.clone();
        Rc::new(move |route| {
            navigator.open(route.screen);
            if let Some(id) = route.detail {
                navigator.show_detail(id);
            }
        })
    };
    let panel = NotificationsPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            open,
        },
    );
    let following = panel.clone();
    signing.when_entered(move |_| following.follow());
    let shown = panel.clone();
    navigator.when_shown(move |route| {
        if route.screen == Screen::Notifications {
            shown.refresh();
        }
    });
    panel
}
