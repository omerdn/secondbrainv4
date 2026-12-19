//! The archive and the trash (`N4`).

use std::cell::RefCell;
use std::rc::Rc;

use client_core::api::{ApiError, Change, Nothing, Submission};
use client_core::collections::{self, days_left, kind_name, purge_allowed, purge_word};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::{Item, ListState};
use client_core::key;
use client_core::route::Screen;
use client_core::state::{Mutation, Topic};
use client_ui::collections::{ItemLine, ShelfPage};
use slint::{ComponentHandle, Global, Weak};
use uuid::Uuid;

use crate::{Followed, Surroundings, follow, rows, spawn};

/// Fills `ShelfPage` and answers it. Clones share the same state.
pub struct ShelfPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for ShelfPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: Surroundings,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    signed_in: bool,
    archived: Followed<Vec<Item>>,
    trashed: Followed<Vec<Item>>,
    /// Items on their way back, and why one did not come back.
    busy: Vec<Uuid>,
    problem: Option<(Uuid, bool)>,
    purging: Option<Uuid>,
    purge_busy: bool,
    purge_failed: bool,
    purge_with: Submission,
}

impl<W> ShelfPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> ShelfPage<'a>: Global<'a, W>,
{
    /// Connects `ShelfPage` in `window`. Nothing is read until a screen is opened.
    pub fn attach(window: &W, around: Surroundings) -> Self {
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                state: RefCell::default(),
            }),
        };
        let weak = Rc::downgrade(&panel.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let model = window.global::<ShelfPage<'_>>();
        let on = with.clone();
        model.on_retry(move || {
            on(&|panel| panel.inner.around.store.invalidate(&[Topic::Items]));
        });
        let on = with.clone();
        model.on_open(move |id| {
            on(&|panel| {
                if let Ok(id) = Uuid::parse_str(&id) {
                    (panel.inner.around.opened)(id);
                }
            });
        });
        let on = with.clone();
        model.on_unarchive(move |id| on(&|panel| panel.bring_back(&id, "unarchive")));
        let on = with.clone();
        model.on_restore(move |id| on(&|panel| panel.bring_back(&id, "restore")));
        let on = with.clone();
        model.on_purge(move |id| {
            on(&|panel| {
                {
                    let mut state = panel.inner.state.borrow_mut();
                    state.purging = Uuid::parse_str(&id).ok();
                    state.purge_failed = false;
                }
                if let Some(window) = panel.inner.window.upgrade() {
                    window.global::<ShelfPage<'_>>().set_typed("".into());
                }
                panel.show();
            });
        });
        let on = with.clone();
        model.on_typed_edited(move || on(&|panel| panel.show()));
        let on = with.clone();
        model.on_confirm_purge(move || on(&|panel| panel.purge()));
        model.on_cancel_purge(move || {
            with(&|panel| {
                panel.inner.state.borrow_mut().purging = None;
                panel.show();
            });
        });
        panel
    }

    /// Starts with a user signed in.
    pub fn follow(&self) {
        self.forget();
        self.inner.state.borrow_mut().signed_in = true;
    }

    /// `screen` is in sight: its list is read once.
    pub fn open(&self, screen: Screen) {
        let state = match screen {
            Screen::Archive => ListState::Archived,
            Screen::Trash => ListState::Trash,
            _ => return,
        };
        {
            let me = self.inner.state.borrow();
            let list = if state == ListState::Trash {
                &me.trashed
            } else {
                &me.archived
            };
            if !me.signed_in || list.handle.is_some() {
                drop(me);
                self.show();
                return;
            }
        }
        let weak = Rc::downgrade(&self.inner);
        let trash = state == ListState::Trash;
        let handle = follow(
            &self.inner.around.store,
            &collections::in_state(state),
            weak,
            move |inner, status, data| {
                {
                    let mut me = inner.state.borrow_mut();
                    let list = if trash {
                        &mut me.trashed
                    } else {
                        &mut me.archived
                    };
                    list.status = Some(status);
                    if data.is_some() {
                        list.data = data;
                    }
                }
                Self {
                    inner: Rc::clone(inner),
                }
                .show();
            },
        );
        {
            let mut me = self.inner.state.borrow_mut();
            if trash {
                me.trashed.handle = handle;
            } else {
                me.archived.handle = handle;
            }
        }
        self.show();
    }

    fn forget(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.archived.stop();
            state.trashed.stop();
            *state = State::default();
        }
        self.show();
    }

    fn item(&self, id: Uuid) -> Option<Item> {
        let state = self.inner.state.borrow();
        [&state.archived, &state.trashed]
            .into_iter()
            .flat_map(|list| list.data.iter().flat_map(|items| items.iter()))
            .find(|item| item.id == id)
            .cloned()
    }

    /// Out of the archive or back from the trash.
    fn bring_back(&self, id: &str, how: &'static str) {
        let Some(item) = Uuid::parse_str(id).ok().and_then(|id| self.item(id)) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            if state.busy.contains(&item.id) {
                return;
            }
            state.busy.push(item.id);
            state.problem = None;
        }
        self.show();
        let mutation = Mutation::new(Change::post(format!("/items/{}/{how}", item.id)))
            .affects(Topic::item(item.id, item.kind.clone()))
            .affects([Topic::Board]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        spawn(async move {
            let mut submission = Submission::default();
            let answer: Result<Item, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.busy.retain(|busy| *busy != item.id);
                if let Err(error) = answer {
                    tracing::warn!(area = "collections", code = ?error.failure, "an item did not come back");
                    let denied = error.code() == Some(ErrorCode::Forbidden);
                    state.problem = Some((item.id, denied));
                }
            }
            Self { inner }.show();
        });
    }

    /// Deletes the item for good once the word is typed (`N4`).
    fn purge(&self) {
        let typed = self
            .inner
            .window
            .upgrade()
            .map(|window| window.global::<ShelfPage<'_>>().get_typed().to_string())
            .unwrap_or_default();
        let language = self.inner.around.localization.current().language;
        let Some(item) = self
            .inner
            .state
            .borrow()
            .purging
            .and_then(|id| self.item(id))
        else {
            return;
        };
        if !purge_allowed(&typed, language) {
            return;
        }
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            if state.purge_busy {
                return;
            }
            state.purge_busy = true;
            state.purge_failed = false;
            std::mem::take(&mut state.purge_with)
        };
        self.show();
        let mutation = Mutation::new(Change::post(format!("/items/{}/purge", item.id)))
            .affects(Topic::item(item.id, item.kind.clone()));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        spawn(async move {
            let answer: Result<Nothing, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.purge_busy = false;
                match answer {
                    Ok(_) => state.purging = None,
                    Err(error) => {
                        tracing::warn!(area = "collections", code = ?error.failure, "an item was not deleted");
                        state.purge_failed = true;
                        state.purge_with = submission;
                    }
                }
            }
            Self { inner }.show();
        });
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<ShelfPage<'_>>();
        let language = self.inner.around.localization.current().language;
        let now = self.inner.around.clock.now();
        let state = self.inner.state.borrow();
        let line = |item: &Item| ItemLine {
            id: item.id.to_string().into(),
            kind: kind_name(&item.kind, language).into(),
            title: item.title.as_str().into(),
            note: item
                .deleted_at
                .map(|at| language.count(key!("archive.daysLeft"), days_left(at, now), &[]))
                .unwrap_or_default()
                .into(),
            busy: state.busy.contains(&item.id),
            problem: match state.problem {
                Some((id, denied)) if id == item.id => language
                    .text(if denied {
                        key!("archive.notAllowed")
                    } else {
                        key!("archive.failed")
                    })
                    .into(),
                _ => "".into(),
            },
        };
        model.set_archive_loading(state.archived.handle.is_some() && state.archived.loading());
        model.set_archive_failed(state.archived.failed());
        model.set_archived(rows(shown(&state.archived).map(line)));
        model.set_trash_loading(state.trashed.handle.is_some() && state.trashed.loading());
        model.set_trash_failed(state.trashed.failed());
        model.set_trashed(rows(shown(&state.trashed).map(line)));

        let purging = state.purging.and_then(|id| {
            state
                .trashed
                .data
                .iter()
                .flat_map(|items| items.iter())
                .find(|item| item.id == id)
        });
        model.set_purging(purging.map_or_else(Default::default, |item| item.id.to_string().into()));
        model.set_purge_ask(
            purging
                .map(|item| language.fill(key!("archive.purgeAsk"), &[("title", &item.title)]))
                .unwrap_or_default()
                .into(),
        );
        model.set_purge_hint(
            language
                .fill(key!("archive.purgeType"), &[("word", purge_word(language))])
                .into(),
        );
        model.set_purge_allowed(purge_allowed(&model.get_typed(), language));
        model.set_purge_busy(state.purge_busy);
        model.set_purge_failed(state.purge_failed);
    }
}

fn shown(list: &Followed<Vec<Item>>) -> impl Iterator<Item = &Item> {
    list.data.iter().flat_map(|items| items.iter())
}
