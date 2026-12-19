//! The Hedefler screen, the new goal wizard and a goal's part of the detail (T8.5.5, T8.5.6),
//! started with every user who signs in.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::route::Screen;
use client_core::tags::TagFilter;
use client_ui::shell::AppWindow;
use client_ui::toasts::Toasts;
use feature_goals::{
    DetailSurroundings, FormSurroundings, GoalDetailPanel, GoalFormPanel, GoalsPanel, Surroundings,
};

use crate::account::Signing;
use crate::detail::DetailView;
use crate::navigation::Navigator;

/// The parts of the Hedefler screen; they live as long as the window.
pub struct Goals {
    pub list: GoalsPanel<AppWindow>,
    pub detail: GoalDetailPanel<AppWindow>,
    pub form: GoalFormPanel<AppWindow>,
}

/// Connects the cards; a goal opens over them in the detail panel.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    detail_view: &DetailView,
    filter: TagFilter,
    toasts: Toasts,
    clock: Arc<dyn Clock>,
) -> Goals {
    let open: Rc<dyn Fn(uuid::Uuid)> = {
        let navigator = navigator.clone();
        Rc::new(move |goal| navigator.show_detail(goal))
    };
    let list = GoalsPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            filter,
            open: Rc::clone(&open),
            clock: Arc::clone(&clock),
        },
    );
    let form = GoalFormPanel::attach(
        window,
        FormSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            clock: Arc::clone(&clock),
            toasts: toasts.clone(),
            open,
        },
    );
    let detail = GoalDetailPanel::attach(
        window,
        DetailSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            toasts,
            clock,
            templates: {
                let navigator = navigator.clone();
                Rc::new(move || navigator.open(Screen::Templates))
            },
        },
    );
    let part = detail.clone();
    detail_view.when_shown(move |shown| match shown {
        Some(shown) if shown.kind == "goal" => part.show_goal(Some(shown.id), shown.editable),
        _ => part.show_goal(None, false),
    });
    let following = list.clone();
    signing.when_entered(move |_| following.follow());
    Goals { list, detail, form }
}
