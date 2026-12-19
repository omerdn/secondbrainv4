//! Goal templates (T8.7.7), started with every user who signs in; the gallery is read once its
//! screen is opened.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::route::Screen;
use client_core::search::screen_of;
use client_ui::shell::AppWindow;
use feature_templates::{Surroundings, TemplatesPanel};

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the screen.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    clock: Arc<dyn Clock>,
) -> TemplatesPanel<AppWindow> {
    let panel = TemplatesPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            clock,
            opened: {
                let navigator = navigator.clone();
                Rc::new(move |kind, id| match screen_of(kind.as_str()) {
                    Some(screen) => {
                        navigator.open(screen);
                        navigator.show_detail(id);
                    }
                    None => tracing::warn!(area = "templates", "what was made has no screen"),
                })
            },
        },
    );
    let following = panel.clone();
    signing.when_entered(move |user| following.follow(&user.timezone));
    let shown = panel.clone();
    navigator.when_shown(move |route| {
        if route.screen == Screen::Templates {
            shown.open();
        }
    });
    panel
}
