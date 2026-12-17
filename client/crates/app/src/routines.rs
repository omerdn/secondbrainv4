//! The Rutinler screen and a routine's part of the detail (T8.5.3), started with every user who
//! signs in.

use std::rc::Rc;

use client_core::tags::TagFilter;
use client_ui::shell::AppWindow;
use client_ui::toasts::Toasts;
use feature_routines::{DetailSurroundings, RoutineDetailPanel, RoutinesPanel, Surroundings};

use crate::account::Signing;
use crate::detail::DetailView;
use crate::navigation::Navigator;

/// The parts of the Rutinler screen; they live as long as the window.
pub struct Routines {
    pub list: RoutinesPanel<AppWindow>,
    pub detail: RoutineDetailPanel<AppWindow>,
}

/// Connects the cards; a routine opens over them in the detail panel.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    detail_view: &DetailView,
    filter: TagFilter,
    toasts: Toasts,
) -> Routines {
    let open: Rc<dyn Fn(uuid::Uuid)> = {
        let navigator = navigator.clone();
        Rc::new(move |routine| navigator.show_detail(routine))
    };
    let list = RoutinesPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            filter,
            toasts,
            open,
        },
    );
    let detail = RoutineDetailPanel::attach(
        window,
        DetailSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
        },
    );
    let part = detail.clone();
    detail_view.when_shown(move |shown| match shown {
        Some(shown) if shown.kind == "routine" => {
            part.show_routine(Some(shown.id), shown.editable);
        }
        _ => part.show_routine(None, false),
    });
    let following = (list.clone(), detail.clone());
    signing.when_entered(move |user| {
        following.0.follow();
        following.1.entered(user.id.into());
    });
    Routines { list, detail }
}
