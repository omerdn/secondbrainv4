//! The Takipler screen, the new tracker form and a tracker's part of its detail (T8.5.7, PRD
//! `K1`–`K5`, `T1`–`T3`). The screens are in `ui/slint/features/trackers`; what is worked out
//! without them is in [`client_core::tracker`].
//!
//! - A card reads its tracker and this period's summary; the value, what is left and how far a
//!   limit went over are the server's (`K2`).
//! - With no tracker yet, the five presets invite the first one (`K5`).
//! - The tag filter (`E6`) hides cards.
//!
//! Amounts are decimals from what is typed to what is drawn (`T1`). Everything runs on the
//! interface thread; the [`Store`] does the waiting.

mod detail;
mod form;
mod words;

pub use detail::{DetailSurroundings, TrackerDetailPanel};
pub use form::{FormSurroundings, TrackerFormPanel};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use client_core::clock::Clock;
use client_core::contracts::items::Item;
use client_core::contracts::notebooks::StatusLine;
use client_core::contracts::page::Page;
use client_core::contracts::tracking::{TrackerSummary, TrackerView};
use client_core::i18n::Localization;
use client_core::process;
use client_core::state::{Data, Query, Snapshot, Status, Store};
use client_core::tags::TagFilter;
use client_core::tracker::{self, Preset};
use client_ui::trackers::{TrackerCardRow, TrackerPreset, Trackers};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, VecModel, Weak};
use uuid::Uuid;

/// Follows `query`, giving each snapshot to `put` until it returns `false` or the session ends.
pub(crate) fn follow<T: Data>(
    store: &Store,
    query: &Query<T>,
    put: impl Fn(Snapshot<T>) -> bool + 'static,
) -> Option<JoinHandle<()>> {
    let mut observer = store.observe(query);
    let started = slint::spawn_local(async move {
        loop {
            if !put(observer.snapshot()) {
                return;
            }
            if !observer.changed().await {
                return;
            }
        }
    });
    match started {
        Ok(handle) => Some(handle),
        Err(error) => {
            tracing::error!(%error, "a tracker cannot be followed");
            None
        }
    }
}

pub(crate) fn whole(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

/// The preset a tracker's settings are, as `TrackerLook` draws it.
pub(crate) fn look(tracker: &TrackerView) -> i32 {
    Preset::of(tracker.direction, tracker.aggregation).map_or(0, |preset| whole(preset.index()))
}

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    /// The tag filter the strip turns on (`E6`).
    pub filter: TagFilter,
    /// Opens a tracker in the detail panel.
    pub open: Rc<dyn Fn(Uuid)>,
    /// The user's day, for how long ago a card's last line was written (`S3`).
    pub clock: Arc<dyn Clock>,
}

/// Fills `Trackers` and answers it. Clones share the same state.
pub struct TrackersPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TrackersPanel<W> {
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

/// What is known of one tracker.
#[derive(Default)]
struct Card {
    tracker: Option<Arc<TrackerView>>,
    summary: Option<Arc<TrackerSummary>>,
    unmeasured: bool,
    following: Vec<JoinHandle<()>>,
}

#[derive(Default)]
struct State {
    list: Option<Arc<Page<Item>>>,
    loading: bool,
    failed: bool,
    cards: HashMap<Uuid, Card>,
    /// The trackers the filter keeps, in order.
    shown: Vec<Item>,
    following: Vec<JoinHandle<()>>,
    /// The last process lines of the cards (`S3`), the ids they are for, and their follower.
    lines: HashMap<Uuid, StatusLine>,
    line_ids: Vec<Uuid>,
    lines_following: Option<JoinHandle<()>>,
}

impl<W> TrackersPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Trackers<'a>: Global<'a, W>,
{
    /// Connects `Trackers` in `window`.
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
        let model = window.global::<Trackers<'_>>();
        let on = with.clone();
        model.on_open(move |index| on(&|panel| panel.open(index)));
        model.on_retry(move || with(&|panel| panel.follow()));
        panel.show();
        panel
    }

    /// Follows the trackers of whoever is signed in, and the tag filter.
    pub fn follow(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.following.drain(..) {
                handle.abort();
            }
            state.loading = true;
            state.failed = false;
        }
        let weak = Rc::downgrade(&self.inner);
        let list = follow(
            &self.inner.around.store,
            &tracker::trackers(),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.loading = matches!(snapshot.status, Status::Loading);
                    state.failed = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() || state.failed {
                        state.list = snapshot.data;
                    }
                }
                Self { inner }.listed();
                true
            },
        );
        let mut filter = self.inner.around.filter.subscribe();
        let weak = Rc::downgrade(&self.inner);
        let filter_loop = slint::spawn_local(async move {
            while filter.changed().await.is_ok() {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                Self { inner }.listed();
            }
        })
        .ok();
        let mut state = self.inner.state.borrow_mut();
        state.following.extend(list);
        state.following.extend(filter_loop);
    }

    /// The list or the filter changed: follow every tracker shown, forget the others.
    fn listed(&self) {
        let filter = self.inner.around.filter.current();
        let shown: Vec<Item> = {
            let state = self.inner.state.borrow();
            state
                .list
                .as_ref()
                .map(|page| {
                    page.items
                        .iter()
                        .filter(|item| filter.keeps(item.id))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        };
        let new: Vec<Uuid> = {
            let mut state = self.inner.state.borrow_mut();
            state
                .cards
                .retain(|id, _| shown.iter().any(|item| item.id == *id));
            let new = shown
                .iter()
                .map(|item| item.id)
                .filter(|id| !state.cards.contains_key(id))
                .collect();
            state.shown = shown;
            new
        };
        for id in new {
            self.follow_card(id);
        }
        self.follow_lines();
        self.show();
    }

    /// Follows the last process lines of the cards on the screen (`S3`); a new set of cards asks
    /// again, the same set keeps what it follows.
    fn follow_lines(&self) {
        let ids: Vec<Uuid> = {
            let state = self.inner.state.borrow();
            let mut ids: Vec<Uuid> = state.shown.iter().map(|item| item.id).collect();
            ids.sort_unstable();
            if ids == state.line_ids {
                return;
            }
            ids
        };
        let weak = Rc::downgrade(&self.inner);
        let following = process::follow_lines(&self.inner.around.store, &ids, move |lines| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            inner.state.borrow_mut().lines = lines;
            Self { inner }.show();
            true
        });
        let mut state = self.inner.state.borrow_mut();
        state.line_ids = ids;
        if let Some(old) = state.lines_following.take() {
            old.abort();
        }
        match slint::spawn_local(following) {
            Ok(handle) => state.lines_following = Some(handle),
            Err(error) => tracing::error!(%error, "the process lines cannot be followed"),
        }
    }

    /// "Barre'da kaldım · 3 gün önce" under a card; empty without a line.
    fn line_of(&self, id: Uuid) -> String {
        let today = self
            .inner
            .around
            .clock
            .now()
            .with_timezone(&chrono::Local)
            .date_naive();
        let language = self.inner.around.localization.current().language;
        self.inner
            .state
            .borrow()
            .lines
            .get(&id)
            .map(|line| process::line_text(line, today, language))
            .unwrap_or_default()
    }

    fn follow_card(&self, id: Uuid) {
        let store = &self.inner.around.store;
        let weak = Rc::downgrade(&self.inner);
        let put = move |change: &dyn Fn(&mut Card)| -> bool {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            let known = {
                let mut state = inner.state.borrow_mut();
                match state.cards.get_mut(&id) {
                    Some(card) => {
                        change(card);
                        true
                    }
                    None => false,
                }
            };
            if known {
                Self { inner }.show();
            }
            known
        };
        let on = put.clone();
        let read = follow(store, &tracker::tracker(id), move |snapshot| {
            on(&|card| {
                if snapshot.data.is_some() {
                    card.tracker.clone_from(&snapshot.data);
                }
            })
        });
        let measured = follow(store, &tracker::summary(id), move |snapshot| {
            put(&|card| {
                card.unmeasured = matches!(snapshot.status, Status::Failed(_));
                if snapshot.data.is_some() {
                    card.summary.clone_from(&snapshot.data);
                }
            })
        });
        let mut state = self.inner.state.borrow_mut();
        let card = state.cards.entry(id).or_default();
        card.following
            .extend([read, measured].into_iter().flatten());
    }

    fn open(&self, index: i32) {
        let id = usize::try_from(index).ok().and_then(|index| {
            self.inner
                .state
                .borrow()
                .shown
                .get(index)
                .map(|item| item.id)
        });
        if let Some(id) = id {
            (self.inner.around.open)(id);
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
        let rows: Vec<TrackerCardRow> = state
            .shown
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let card = state.cards.get(&item.id);
                let tracker = card.and_then(|card| card.tracker.as_deref());
                let summary = card.and_then(|card| card.summary.as_deref());
                let both = tracker.zip(summary);
                TrackerCardRow {
                    index: whole(index),
                    title: item.title.as_str().into(),
                    line: self.line_of(item.id).into(),
                    preset: tracker.map_or(0, look),
                    sentence: tracker
                        .map(|tracker| words::tracker_sentence(tracker, locale))
                        .unwrap_or_default()
                        .into(),
                    measured: both.is_some(),
                    unmeasured: both.is_none() && card.is_some_and(|card| card.unmeasured),
                    status: both
                        .map(|(tracker, summary)| words::status(tracker, summary, language))
                        .unwrap_or_default()
                        .into(),
                    share: summary.map_or(0.0, |summary| {
                        tracker::progress(summary.value, summary.target_value)
                    }),
                    over: summary.is_some_and(|summary| summary.over_limit),
                    note: both
                        .map(|(tracker, summary)| words::note(tracker, summary, language))
                        .unwrap_or_default()
                        .into(),
                }
            })
            .collect();
        let presets: Vec<TrackerPreset> = Preset::ALL
            .iter()
            .map(|preset| TrackerPreset {
                name: language.text(words::preset_name(*preset)).into(),
                hint: language.text(words::preset_hint(*preset)).into(),
            })
            .collect();
        let any = state
            .list
            .as_ref()
            .is_some_and(|page| !page.items.is_empty());
        let model = window.global::<Trackers<'_>>();
        model.set_rows(ModelRc::new(VecModel::from(rows)));
        model.set_presets(ModelRc::new(VecModel::from(presets)));
        model.set_any(any);
        model.set_loading(state.loading);
        model.set_failed(state.failed);
    }
}
