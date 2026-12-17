//! The task board (T8.5.1), started with every user who signs in.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::tags::TagFilter;
use client_ui::shell::AppWindow;
use client_ui::toasts::Toasts;
use feature_tasks::{Surroundings, TasksPanel};

use crate::account::Signing;
use crate::navigation::Navigator;

/// Connects the board; a card opens over it in the detail panel.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    filter: TagFilter,
    toasts: Toasts,
    clock: Arc<dyn Clock>,
) -> TasksPanel<AppWindow> {
    let open = {
        let navigator = navigator.clone();
        move |task| navigator.show_detail(task)
    };
    let panel = TasksPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            clock,
            filter,
            toasts,
            open: Rc::new(open),
        },
    );
    let following = panel.clone();
    signing.when_entered(move |_| following.follow());
    panel
}
