//! The Takvim screen (T8.5.8), started with every user who signs in.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::search::screen_of;
use client_core::tags::TagFilter;
use client_ui::shell::AppWindow;
use feature_calendar::{CalendarPanel, Open, Surroundings};

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the calendar; an entry opens its item over its own screen, as search does. Each sign-in starts on
/// today's month.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    filter: TagFilter,
    clock: Arc<dyn Clock>,
) -> CalendarPanel<AppWindow> {
    let open: Open = {
        let navigator = navigator.clone();
        Rc::new(move |item, kind| match screen_of(kind) {
            Some(screen) => {
                navigator.open(screen);
                navigator.show_detail(item);
            }
            None => tracing::warn!(area = "calendar", "an entry has no screen yet"),
        })
    };
    let panel = CalendarPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            filter,
            open,
            clock,
        },
    );
    let following = panel.clone();
    signing.when_entered(move |_| following.follow());
    panel
}
