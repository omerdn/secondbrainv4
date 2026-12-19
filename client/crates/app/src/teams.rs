//! Teams (T8.7.3), started with every user who signs in.

use std::rc::Rc;

use client_core::route::Screen;
use client_ui::shell::AppWindow;
use feature_teams::{Open, Show, Surroundings, TeamsPanel};

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the screen. A team's board, log and settings are its page on Takımlar (`routune://teams/<id>`), so
/// going back closes them.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
) -> TeamsPanel<AppWindow> {
    let open: Open = {
        let navigator = navigator.clone();
        Rc::new(move |team| {
            navigator.open(Screen::Teams);
            navigator.show_detail(team);
        })
    };
    let show: Show = {
        let navigator = navigator.clone();
        Rc::new(move |route| {
            navigator.open(route.screen);
            if let Some(id) = route.detail {
                navigator.show_detail(id);
            }
        })
    };
    let panel = TeamsPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            open,
            show,
        },
    );
    let following = panel.clone();
    signing.when_entered(move |user| following.follow(user.id.into()));
    let shown = panel.clone();
    navigator.when_shown(move |route| {
        if route.screen == Screen::Teams {
            shown.open(route.detail);
        }
    });
    panel
}
