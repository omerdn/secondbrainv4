//! The Arkadaşlar screen (T8.7.1), started with every user who signs in.

use client_core::route::Screen;
use client_ui::shell::AppWindow;
use feature_friends::{FriendsPanel, Surroundings};

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the screen; it reads what changed elsewhere each time it comes into sight.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
) -> FriendsPanel<AppWindow> {
    let panel = FriendsPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
        },
    );
    let following = panel.clone();
    signing.when_entered(move |user| following.follow(user.id.into(), &user.username));
    let shown = panel.clone();
    navigator.when_shown(move |route| {
        if route.screen == Screen::Friends {
            shown.refresh();
        }
    });
    panel
}
