//! The task board (T8.5.1), creating a task and its part of the detail (T8.5.2), started with
//! every user who signs in.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::tags::TagFilter;
use client_ui::shell::AppWindow;
use client_ui::toasts::Toasts;
use feature_tasks::{
    CreateSurroundings, DetailSurroundings, NewTaskPanel, Surroundings, TaskDetailPanel, TasksPanel,
};

use crate::account::Signing;
use crate::detail::DetailView;
use crate::navigation::Navigator;

/// The parts of the Görevler screen; they live as long as the window.
pub struct Tasks {
    pub board: TasksPanel<AppWindow>,
    pub create: NewTaskPanel<AppWindow>,
    pub detail: TaskDetailPanel<AppWindow>,
}

/// Connects the board and the new task window; a task opens over them in the detail panel.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    detail_view: &DetailView,
    filter: TagFilter,
    toasts: Toasts,
    clock: Arc<dyn Clock>,
) -> Tasks {
    let open: Rc<dyn Fn(uuid::Uuid)> = {
        let navigator = navigator.clone();
        Rc::new(move |task| navigator.show_detail(task))
    };
    let board = TasksPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            clock: Arc::clone(&clock),
            filter,
            toasts: toasts.clone(),
            open: Rc::clone(&open),
        },
    );
    let create = NewTaskPanel::attach(
        window,
        CreateSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            clock,
            toasts,
            open,
        },
    );
    let detail = TaskDetailPanel::attach(
        window,
        DetailSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
        },
    );
    let part = detail.clone();
    detail_view.when_shown(move |shown| match shown {
        Some(shown) if shown.kind == "task" => part.show_task(Some(shown.id), shown.editable),
        _ => part.show_task(None, false),
    });
    let following = (board.clone(), create.clone(), detail.clone());
    signing.when_entered(move |user| {
        following.0.follow();
        following.1.entered(user.id.into());
        following.2.entered(user.id.into());
    });
    Tasks {
        board,
        create,
        detail,
    }
}
