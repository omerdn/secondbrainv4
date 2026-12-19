//! A tracker's part of the detail panel (T8.5.7, PRD `K1`–`K4`, `T2`, `T3`):
//! `ui/slint/features/trackers/tracker-detail.slint`.
//!
//! - This period comes from `GET /trackers/{id}/summary` (`K2`); its `today` is the user's day as
//!   the server sees it, and the chart's 14 days end on it (`K3`).
//! - A new entry carries its value as a decimal text and an optional note that stays with the
//!   entry (`T2`, `T3`); what was typed stays if it fails.
//! - An entry is deleted by whoever entered it or the tracker's owner; the owner moves the
//!   tracker to the trash and the panel closes (`K4`, `N4`). The server has the last word.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::Datelike;
use client_core::api::{ApiError, Change, Failure, Nothing, Submission};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::{Item, ItemMembers};
use client_core::contracts::page::Page;
use client_core::contracts::tracking::{
    CreateEntryRequest, EntryView, TrackerSummary, TrackerView,
};
use client_core::i18n::{Key, Localization};
use client_core::key;
use client_core::state::{Mutation, Status, Store, Topic};
use client_core::tracker;
use client_ui::trackers::{Bar, TrackerDetail, TrackerEntryRow, TrackerPersonRow};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

use crate::{follow, words};

/// What the part needs from the app.
pub struct DetailSurroundings {
    pub store: Store,
    pub localization: Localization,
    /// Closes the detail panel, once the tracker went to the trash.
    pub close: Rc<dyn Fn()>,
}

/// Fills `TrackerDetail` for the tracker in the panel. Clones share the same state.
pub struct TrackerDetailPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TrackerDetailPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: DetailSurroundings,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    id: Option<Uuid>,
    editable: bool,
    owner: bool,
    /// Whoever is signed in, for their own entries (`K4`).
    me: Option<Uuid>,
    tracker: Option<Arc<TrackerView>>,
    summary: Option<Arc<TrackerSummary>>,
    /// The names beside everyone's values (`AK5`).
    members: Option<Arc<ItemMembers>>,
    unmeasured: bool,
    history: Option<Arc<Page<EntryView>>>,
    history_failed: bool,
    /// The day the history is read up to.
    charted_to: Option<chrono::NaiveDate>,
    following: Vec<JoinHandle<()>>,
    history_following: Option<JoinHandle<()>>,
    value: String,
    note: String,
    value_error: Option<Key>,
    adding: bool,
    add_failed: bool,
    adding_with: Submission,
    removing: bool,
    remove_problem: Option<Key>,
    trash_busy: bool,
    trash_problem: Option<Key>,
}

impl<W> TrackerDetailPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> TrackerDetail<'a>: Global<'a, W>,
{
    /// Connects `TrackerDetail` in `window`.
    pub fn attach(window: &W, around: DetailSurroundings) -> Self {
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
        let model = window.global::<TrackerDetail<'_>>();
        let on = with.clone();
        model.on_entry_edited(move |value, note| {
            on(&|panel| {
                let mut state = panel.inner.state.borrow_mut();
                value.as_str().clone_into(&mut state.value);
                note.as_str().clone_into(&mut state.note);
                if state.value_error.is_some() && tracker::parse_amount(&state.value).is_some() {
                    state.value_error = None;
                    drop(state);
                    panel.show();
                }
            });
        });
        let on = with.clone();
        model.on_add(move || on(&|panel| panel.add()));
        let on = with.clone();
        model.on_remove(move |index| on(&|panel| panel.remove(index)));
        let on = with.clone();
        model.on_trash(move || on(&|panel| panel.trash()));
        model.on_retry(move || {
            with(&|panel| {
                let (id, editable, owner) = {
                    let state = panel.inner.state.borrow();
                    (state.id, state.editable, state.owner)
                };
                panel.show_tracker(id, editable, owner);
            });
        });
        panel
    }

    /// Whoever signed in; their own entries are theirs to delete.
    pub fn set_me(&self, me: Uuid) {
        self.inner.state.borrow_mut().me = Some(me);
        self.show();
    }

    fn model(&self, change: impl FnOnce(&TrackerDetail<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            change(&window.global::<TrackerDetail<'_>>());
        }
    }

    /// The panel shows `tracker`, or no tracker. `editable` takes entries; `owner` may delete
    /// others' entries and the tracker.
    pub fn show_tracker(&self, tracker: Option<Uuid>, editable: bool, owner: bool) {
        {
            let mut state = self.inner.state.borrow_mut();
            let history = state.history_following.take();
            for handle in state.following.drain(..).chain(history) {
                handle.abort();
            }
            let me = state.me;
            *state = State {
                id: tracker,
                editable,
                owner,
                me,
                ..State::default()
            };
        }
        self.model(|model| {
            model.set_value(SharedString::new());
            model.set_entry_note(SharedString::new());
            model.set_confirming(-1);
            model.set_trashing(false);
        });
        self.show();
        let Some(id) = tracker else {
            return;
        };
        let store = &self.inner.around.store;
        let weak = Rc::downgrade(&self.inner);
        let read = follow(store, &tracker::tracker(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            if snapshot.data.is_some() {
                inner.state.borrow_mut().tracker = snapshot.data;
            }
            Self { inner }.show();
            true
        });
        let weak = Rc::downgrade(&self.inner);
        let measured = follow(store, &tracker::summary(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.unmeasured = matches!(snapshot.status, Status::Failed(_));
                if snapshot.data.is_some() {
                    state.summary = snapshot.data;
                }
            }
            let panel = Self { inner };
            panel.chart();
            panel.show();
            true
        });
        let weak = Rc::downgrade(&self.inner);
        let named = follow(store, &tracker::members(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            if snapshot.data.is_some() {
                inner.state.borrow_mut().members = snapshot.data;
            }
            Self { inner }.show();
            true
        });
        self.inner
            .state
            .borrow_mut()
            .following
            .extend([read, measured, named].into_iter().flatten());
    }

    /// Reads the 14 days up to the summary's today, once that is known or when it moves.
    fn chart(&self) {
        let (id, today) = {
            let state = self.inner.state.borrow();
            let Some(today) = state.summary.as_ref().map(|summary| summary.today) else {
                return;
            };
            if state.charted_to == Some(today) {
                return;
            }
            let Some(id) = state.id else {
                return;
            };
            (id, today)
        };
        {
            let mut state = self.inner.state.borrow_mut();
            state.charted_to = Some(today);
            if let Some(handle) = state.history_following.take() {
                handle.abort();
            }
        }
        let weak = Rc::downgrade(&self.inner);
        let following = follow(
            &self.inner.around.store,
            &tracker::history(id, today),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.history_failed = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() {
                        state.history = snapshot.data;
                    }
                }
                Self { inner }.show();
                true
            },
        );
        self.inner.state.borrow_mut().history_following = following;
    }

    /// Adds the typed value, with its note (`K1`, `T2`).
    fn add(&self) {
        let (id, request, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            let Some(id) = state.id else {
                return;
            };
            if state.adding || !state.editable {
                return;
            }
            let Some(value) = tracker::parse_amount(&state.value) else {
                state.value_error = Some(key!("trackers.errors.invalidNumber"));
                drop(state);
                self.show();
                return;
            };
            let note = state.note.trim();
            let request = CreateEntryRequest {
                value,
                occurred_at: None,
                note: (!note.is_empty()).then(|| note.to_owned()),
            };
            state.value_error = None;
            state.adding = true;
            state.add_failed = false;
            (id, request, std::mem::take(&mut state.adding_with))
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let mutation =
                Mutation::new(Change::post(format!("/trackers/{id}/entries")).json(&request))
                    .affects(Topic::item(id, "tracker"));
            let answer: Result<EntryView, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                state.adding = false;
                match &answer {
                    Ok(_) => {
                        state.value.clear();
                        state.note.clear();
                        state.adding_with = Submission::default();
                    }
                    Err(error) => {
                        tracing::warn!(area = "trackers", code = ?error.failure, "an entry was not added");
                        state.add_failed = true;
                        state.adding_with = submission;
                    }
                }
            }
            if answer.is_ok() {
                panel.model(|model| {
                    model.set_value(SharedString::new());
                    model.set_entry_note(SharedString::new());
                });
            }
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "an entry cannot be added");
        }
    }

    /// The entries listed, newest first.
    fn listed(state: &State) -> Vec<EntryView> {
        state
            .history
            .as_ref()
            .map(|page| tracker::recent(&page.items).into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Deletes a listed entry after its second press (`K4`).
    fn remove(&self, index: i32) {
        let (id, entry, today) = {
            let mut state = self.inner.state.borrow_mut();
            if state.removing {
                return;
            }
            let listed = Self::listed(&state);
            let (Some(id), Some(entry), Some(today)) = (
                state.id,
                usize::try_from(index)
                    .ok()
                    .and_then(|index| listed.get(index).cloned()),
                state.charted_to,
            ) else {
                return;
            };
            state.removing = true;
            state.remove_problem = None;
            (id, entry, today)
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let gone = entry.id;
            let mutation = Mutation::new(Change::delete(format!("/trackers/{id}/entries/{gone}")))
                .edit(&tracker::history(id, today), move |page| {
                    page.items.retain(|one| one.id != gone);
                })
                .affects(Topic::item(id, "tracker"));
            let answer: Result<Nothing, ApiError> =
                store.submit(&mut Submission::default(), mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                state.removing = false;
                if let Err(error) = &answer {
                    tracing::warn!(area = "trackers", code = ?error.failure, "an entry was not deleted");
                    state.remove_problem = Some(refusal(error));
                }
            }
            panel.model(|model| model.set_confirming(-1));
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "an entry cannot be deleted");
        }
    }

    /// Moves the tracker to the trash after its second press (`K4`, `N4`), then closes the panel.
    fn trash(&self) {
        let id = {
            let mut state = self.inner.state.borrow_mut();
            let Some(id) = state.id else {
                return;
            };
            if state.trash_busy {
                return;
            }
            state.trash_busy = true;
            state.trash_problem = None;
            id
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let mutation = Mutation::new(Change::delete(format!("/items/{id}")))
                .affects(Topic::item(id, "tracker"));
            let answer: Result<Item, ApiError> =
                store.submit(&mut Submission::default(), mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            panel.inner.state.borrow_mut().trash_busy = false;
            match answer {
                Ok(_) => {
                    panel.model(|model| model.set_trashing(false));
                    (panel.inner.around.close)();
                }
                Err(error) => {
                    tracing::warn!(area = "trackers", code = ?error.failure, "a tracker was not trashed");
                    panel.inner.state.borrow_mut().trash_problem = Some(refusal(&error));
                    panel.show();
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "a tracker cannot be trashed");
        }
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let state = self.inner.state.borrow();
        let model = window.global::<TrackerDetail<'_>>();
        let tracker = state.tracker.as_deref();
        model.set_shown(state.id.is_some());
        model.set_editable(
            state.editable && tracker.is_some_and(|tracker| tracker.item.deleted_at.is_none()),
        );
        model.set_deletable(
            tracker.is_some_and(|tracker| tracker::may_delete_tracker(tracker, state.owner)),
        );
        let both = tracker.zip(state.summary.as_deref());
        model.set_measured(both.is_some());
        model.set_unmeasured(both.is_none() && state.unmeasured);
        if let Some((tracker, summary)) = both {
            model.set_period(words::summary_period(summary, locale).into());
            model.set_status(words::status(tracker, summary, language).into());
            model.set_share(tracker::progress(summary.value, summary.target_value));
            model.set_over(summary.over_limit);
            model.set_note(words::note(tracker, summary, language).into());
        }
        model.set_people(ModelRc::new(VecModel::from(people(&state, language))));
        let unit = tracker
            .map(|tracker| tracker.unit.as_str())
            .unwrap_or_default();
        model.set_value_label(
            language
                .fill(key!("trackers.fields.value"), &[("unit", unit)])
                .into(),
        );
        model.set_value_error(
            state
                .value_error
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
        model.set_adding(state.adding);
        model.set_add_failed(state.add_failed);
        let charted = tracker.zip(state.history.as_deref()).zip(state.charted_to);
        model.set_charted(charted.is_some());
        model.set_chart_failed(charted.is_none() && state.history_failed);
        if let Some(((tracker, history), today)) = charted {
            let days = tracker::daily(&history.items, tracker.aggregation, today);
            let values: Vec<_> = days.iter().map(|(_, value)| *value).collect();
            let shares = tracker::bar_shares(&values);
            let bars: Vec<Bar> =
                days.iter()
                    .zip(shares)
                    .map(|((day, value), share)| {
                        let written = locale.day(*day);
                        Bar {
                            given: value.is_some(),
                            share: share.unwrap_or_default(),
                            name: if *day == today || *day == tracker::first_day(today) {
                                day.day().to_string().into()
                            } else {
                                SharedString::new()
                            },
                            label: match value {
                                Some(value) => language.fill(
                                    key!("trackers.chartDay"),
                                    &[
                                        ("day", &written),
                                        ("value", &language.amount(&tracker::plain(*value))),
                                        ("unit", &tracker.unit),
                                    ],
                                ),
                                None => language
                                    .fill(key!("trackers.chartEmptyDay"), &[("day", &written)]),
                            }
                            .into(),
                            strong: *day == today,
                        }
                    })
                    .collect();
            model.set_bars(ModelRc::new(VecModel::from(bars)));
            model.set_chart_label(language.text(key!("trackers.history")).into());
            let entries: Vec<TrackerEntryRow> = Self::listed(&state)
                .iter()
                .map(|entry| TrackerEntryRow {
                    day: locale.day(entry.local_date).into(),
                    note: entry.note.as_deref().unwrap_or_default().into(),
                    amount: words::amount(entry.value, &tracker.unit, language).into(),
                    deletable: tracker::may_delete_entry(tracker, entry, state.me, state.owner),
                })
                .collect();
            model.set_entries(ModelRc::new(VecModel::from(entries)));
        }
        model.set_removing(state.removing);
        model.set_remove_problem(
            state
                .remove_problem
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
        model.set_trash_busy(state.trash_busy);
        model.set_trash_problem(
            state
                .trash_problem
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
    }
}

/// Why a deletion did not happen: only the owner may, or it failed.
fn refusal(error: &ApiError) -> Key {
    if error.failure == Failure::Server(ErrorCode::Forbidden) {
        key!("trackers.ownerOnly")
    } else {
        key!("trackers.deleteFailed")
    }
}

/// Everyone's value in the period, the user first (`AK5`).
fn people(state: &State, language: client_core::i18n::Language) -> Vec<TrackerPersonRow> {
    let (Some(tracker), Some(summary), Some(me)) =
        (state.tracker.as_deref(), state.summary.as_deref(), state.me)
    else {
        return Vec::new();
    };
    let members = state
        .members
        .as_deref()
        .map_or(&[][..], |members| members.members.as_slice());
    tracker::side_by_side(&summary.people, me)
        .into_iter()
        .map(|(person, share)| {
            let name = if person.user_id == me {
                language.text(key!("trackers.you")).to_owned()
            } else {
                members
                    .iter()
                    .find(|member| member.user_id == person.user_id)
                    .map_or_else(
                        || language.text(key!("trackers.formerMember")).to_owned(),
                        |member| member.display_name.clone(),
                    )
            };
            TrackerPersonRow {
                name: name.into(),
                amount: words::amount(person.value, &tracker.unit, language).into(),
                share,
            }
        })
        .collect()
}
