//! The archive, the trash and saved views (T8.7.8), started with every user who signs in. The
//! views are read at once for the sidebar; the rest when its screen is opened.

use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::route::Screen;
use client_ui::shell::{AppWindow, Navigation, PinnedView};
use feature_collections::{ShelfPanel, Surroundings, ViewsPanel};
use slint::{ComponentHandle, ModelRc, VecModel};
use uuid::Uuid;

use crate::account::Signing;
use crate::navigation::Navigator;

/// The two panels.
pub struct Collections {
    pub shelf: ShelfPanel<AppWindow>,
    pub views: ViewsPanel<AppWindow>,
}

/// Connects the screens.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    clock: Arc<dyn Clock>,
) -> Collections {
    let around = Surroundings {
        store: signing.store.clone(),
        localization: signing.localization.clone(),
        clock,
        opened: {
            let navigator = navigator.clone();
            Rc::new(move |id| navigator.show_detail(id))
        },
    };
    let shelf = ShelfPanel::attach(window, around.clone());
    let views = ViewsPanel::attach(window, around);
    let (following, viewing) = (shelf.clone(), views.clone());
    signing.when_entered(move |_| {
        following.follow();
        viewing.follow();
    });
    // The sidebar shows the pinned views (`F2`).
    let sidebar = window.as_weak();
    views.when_pinned(move |pinned, chosen| {
        let Some(window) = sidebar.upgrade() else {
            return;
        };
        let navigation = window.global::<Navigation<'_>>();
        navigation.set_pinned(ModelRc::new(VecModel::from(
            pinned
                .iter()
                .map(|(id, name)| PinnedView {
                    id: id.to_string().into(),
                    name: name.as_str().into(),
                })
                .collect::<Vec<_>>(),
        )));
        navigation
            .set_pinned_current(chosen.map_or_else(Default::default, |id| id.to_string().into()));
    });
    let (opening, place) = (views.clone(), navigator.clone());
    window.global::<Navigation<'_>>().on_open_pinned(move |id| {
        if let Ok(id) = Uuid::parse_str(&id) {
            opening.choose_pinned(id);
            place.open(Screen::Views);
        }
    });
    let (shown_shelf, shown_views) = (shelf.clone(), views.clone());
    navigator.when_shown(move |route| match route.screen {
        Screen::Archive | Screen::Trash => shown_shelf.open(route.screen),
        Screen::Views => shown_views.open(),
        _ => {}
    });
    Collections { shelf, views }
}
