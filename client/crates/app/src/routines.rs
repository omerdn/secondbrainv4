//! The Rutinler screen and a routine's part of the detail (T8.5.3), creating and changing routines
//! (T8.5.4), started with every user who signs in.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::tags::TagFilter;
use client_ui::shell::AppWindow;
use client_ui::toasts::Toasts;
use feature_routines::{
    AmountsPrompt, DetailSurroundings, FormSurroundings, RoutineDetailPanel, RoutineFormPanel,
    RoutinesPanel, Surroundings,
};

use crate::account::Signing;
use crate::detail::DetailView;
use crate::navigation::Navigator;

/// The parts of the Rutinler screen; they live as long as the window.
pub struct Routines {
    pub list: RoutinesPanel<AppWindow>,
    pub detail: RoutineDetailPanel<AppWindow>,
    pub form: RoutineFormPanel<AppWindow>,
    /// Asks for the trackers' amounts of a +1; Bugün asks with it too.
    pub amounts: AmountsPrompt<AppWindow>,
}

/// Connects the cards; a routine opens over them in the detail panel.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    detail_view: &DetailView,
    filter: TagFilter,
    toasts: Toasts,
    clock: Arc<dyn Clock>,
) -> Routines {
    let open: Rc<dyn Fn(uuid::Uuid)> = {
        let navigator = navigator.clone();
        Rc::new(move |routine| navigator.show_detail(routine))
    };
    let amounts =
        AmountsPrompt::attach(window, signing.store.clone(), signing.localization.clone());
    let form = RoutineFormPanel::attach(
        window,
        FormSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            clock: Arc::clone(&clock),
            toasts: toasts.clone(),
            open: Rc::clone(&open),
        },
    );
    let list = RoutinesPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            filter,
            toasts: toasts.clone(),
            open,
            ask: amounts.asker(false),
            clock: Arc::clone(&clock),
        },
    );
    let edit = {
        let form = form.clone();
        Rc::new(move |view, today| form.edit_routine(view, today))
    };
    let detail = RoutineDetailPanel::attach(
        window,
        DetailSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            toasts,
            ask: amounts.asker(true),
            edit,
        },
    );
    let part = detail.clone();
    detail_view.when_shown(move |shown| match shown {
        Some(shown) if shown.kind == "routine" => {
            part.show_routine(Some(shown.id), shown.editable);
        }
        _ => part.show_routine(None, false),
    });
    let following = (list.clone(), detail.clone(), form.clone());
    signing.when_entered(move |user| {
        following.0.follow();
        following.1.entered(user.id.into());
        following.2.entered(user.id.into(), &user.timezone);
    });
    Routines {
        list,
        detail,
        form,
        amounts,
    }
}
