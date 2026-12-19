//! The Takipler screen, the new tracker form and a tracker's part of the detail (T8.5.7),
//! started with every user who signs in.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::tags::TagFilter;
use client_ui::shell::AppWindow;
use feature_trackers::{
    DetailSurroundings, FormSurroundings, Surroundings, TrackerDetailPanel, TrackerFormPanel,
    TrackersPanel,
};

use crate::account::Signing;
use crate::detail::DetailView;
use crate::navigation::Navigator;

/// The parts of the Takipler screen; they live as long as the window.
pub struct Trackers {
    pub list: TrackersPanel<AppWindow>,
    pub form: TrackerFormPanel<AppWindow>,
    pub detail: TrackerDetailPanel<AppWindow>,
}

/// Connects the cards; a tracker opens over them in the detail panel.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    detail_view: &DetailView,
    filter: TagFilter,
    clock: Arc<dyn Clock>,
) -> Trackers {
    let open: Rc<dyn Fn(uuid::Uuid)> = {
        let navigator = navigator.clone();
        Rc::new(move |tracker| navigator.show_detail(tracker))
    };
    let close: Rc<dyn Fn()> = {
        let navigator = navigator.clone();
        Rc::new(move || navigator.close_detail())
    };
    let list = TrackersPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            filter,
            open: Rc::clone(&open),
            clock,
        },
    );
    let form = TrackerFormPanel::attach(
        window,
        FormSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            open,
        },
    );
    let detail = TrackerDetailPanel::attach(
        window,
        DetailSurroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            close,
        },
    );
    let part = detail.clone();
    detail_view.when_shown(move |shown| match shown {
        Some(shown) if shown.kind == "tracker" => {
            part.show_tracker(Some(shown.id), shown.editable, shown.deletable);
        }
        _ => part.show_tracker(None, false, false),
    });
    let following = list.clone();
    let me = detail.clone();
    signing.when_entered(move |user| {
        me.set_me(user.id.as_uuid());
        following.follow();
    });
    Trackers { list, form, detail }
}
