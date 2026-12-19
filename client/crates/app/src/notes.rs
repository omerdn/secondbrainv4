//! The Defterler screen (T8.6.9), started with every user who signs in. The lists, the bar and
//! the dialogs are `feature-notes`; the page itself is the editor, here, with its channel.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use client_core::i18n::Localization;
use client_core::key;
use client_core::preferences::DevicePreferences;
use client_core::route::Screen;
use client_editor::collab::Me;
use client_editor::live::{LivePage, LiveState};
use client_editor::view::PageView;
use client_ui::shell::AppWindow;
use client_ui::toasts::Toasts;
use feature_notes::{NotesPanel, Surroundings};
use feature_sharing::SharingPanel;
use tokio::runtime::Runtime;
use uuid::Uuid;

use crate::account::Signing;
use crate::navigation::Navigator;

/// The screen's parts; they live as long as the window.
pub struct Notes {
    pub panel: NotesPanel<AppWindow>,
    pub view: PageView<AppWindow>,
}

/// The page open in the editor, and who is editing it.
#[derive(Default)]
struct Editing {
    me: Option<Me>,
    page: Option<(Uuid, Rc<LivePage<AppWindow>>)>,
    /// What the server lets the user do with it now.
    may_edit: Rc<Cell<bool>>,
}

/// Connects the screen; `sharing` opens an object's people over it.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    signing: &Signing,
    runtime: &Runtime,
    sharing: SharingPanel<AppWindow>,
    preferences: DevicePreferences,
    toasts: Toasts,
) -> Notes {
    let view = PageView::attach(window, crate::page::keys());
    crate::page::connect_system(&view);
    view.set_cards(Rc::new(client_editor::cards::ServerCards::new(
        signing.api.clone(),
        runtime.handle().clone(),
    )));
    let editing = Rc::new(RefCell::new(Editing::default()));
    // The panel is made after the editor's handler, which needs it: it is handed over here.
    let panel_slot: Rc<RefCell<Option<NotesPanel<AppWindow>>>> = Rc::default();
    let edit: feature_notes::Edit = {
        let view = view.clone();
        let api = signing.api.clone();
        let runtime = runtime.handle().clone();
        let editing = Rc::clone(&editing);
        let panel_slot = Rc::clone(&panel_slot);
        let localization = signing.localization.clone();
        let store = signing.store.clone();
        Rc::new(move |page| {
            let mut now = editing.borrow_mut();
            // Leaving a page: what was written there may be an object's last line now (`S3`).
            let leaving = now
                .page
                .as_ref()
                .is_some_and(|(open, _)| page.is_none_or(|(id, _)| id != *open));
            if leaving {
                store.invalidate(&[client_core::process::written()]);
            }
            match page {
                // Only what the user may do changed.
                Some((id, may_edit)) if now.page.as_ref().is_some_and(|(open, _)| *open == id) => {
                    now.may_edit.set(may_edit);
                    if let Some((_, live)) = &now.page {
                        live.set_may_edit(may_edit);
                        if let Some(panel) = panel_slot.borrow().as_ref() {
                            panel.live_note(&note(&localization, live.state(), may_edit));
                        }
                    }
                }
                Some((id, may_edit)) => {
                    now.page = None;
                    now.may_edit = Rc::new(Cell::new(may_edit));
                    let Some(me) = now.me.clone() else {
                        return;
                    };
                    match LivePage::open(&view, &api, &runtime, id, me, may_edit) {
                        Ok(live) => {
                            let live = Rc::new(live);
                            let panel = panel_slot.borrow().clone();
                            if let Some(panel) = panel {
                                let seen = panel.clone();
                                live.on_peers(move |peers| {
                                    seen.present(
                                        peers
                                            .iter()
                                            .map(|peer| (peer.id.clone(), peer.name.clone()))
                                            .collect(),
                                    );
                                });
                                let told = panel.clone();
                                let speaking = localization.clone();
                                let may_edit_now = Rc::clone(&now.may_edit);
                                live.on_state(move |state| {
                                    told.live_note(&note(&speaking, state, may_edit_now.get()));
                                });
                                panel.live_note(&note(
                                    &localization,
                                    LiveState::Connecting,
                                    may_edit,
                                ));
                            }
                            now.page = Some((id, live));
                        }
                        Err(error) => tracing::error!(%error, "a page could not be opened"),
                    }
                }
                None => {
                    now.page = None;
                    view.close();
                    if let Some(panel) = panel_slot.borrow().as_ref() {
                        panel.live_note("");
                    }
                }
            }
        })
    };
    let panel = NotesPanel::attach(
        window,
        Surroundings {
            store: signing.store.clone(),
            localization: signing.localization.clone(),
            toasts,
            preferences,
            show: {
                let navigator = navigator.clone();
                Rc::new(move |id| navigator.show_detail(id))
            },
            follow: {
                let navigator = navigator.clone();
                Rc::new(move |address| {
                    navigator.follow(address);
                })
            },
            share: Rc::new(move |id| sharing.open(id)),
            edit,
        },
    );
    *panel_slot.borrow_mut() = Some(panel.clone());
    let following = panel.clone();
    let on_notebooks = Cell::new(false);
    let store = signing.store.clone();
    navigator.when_shown(move |route| {
        let here = route.screen == Screen::Notebooks;
        if here {
            following.asked(route.detail);
        } else if on_notebooks.get() {
            // The page stays open behind the other screen; what was written may be a last line.
            store.invalidate(&[client_core::process::written()]);
        }
        on_notebooks.set(here);
    });
    let starting = panel.clone();
    signing.when_entered(move |user| {
        editing.borrow_mut().me = Some(Me {
            id: user.id.to_string(),
            name: user.username.clone(),
        });
        starting.start(Uuid::from(user.id));
    });
    Notes { panel, view }
}

/// What the page's channel says above it; "" while it is live and the user may edit.
fn note(localization: &Localization, state: LiveState, may_edit: bool) -> String {
    let language = localization.current().language;
    let key = match state {
        LiveState::Connecting => key!("editor.status.connecting"),
        LiveState::Reconnecting | LiveState::AccessLost | LiveState::SessionEnded => {
            key!("editor.status.disconnected")
        }
        LiveState::Live if may_edit => return String::new(),
        LiveState::Live => key!("editor.status.viewOnly"),
    };
    language.text(key).to_owned()
}
