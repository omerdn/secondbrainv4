//! The Hedefler screen and a goal's part of its detail (T8.5.5, PRD `D1`–`D7`, `D11`). The screens
//! are in `ui/slint/features/goals`; what is worked out without them is in [`client_core::goal`].
//!
//! - A card reads its goal and its progress on the user's today; the actual progress, the pace
//!   and every linked object's part are the server's (`D3`–`D6`).
//! - The tabs keep running, completed (`D11`) and ended goals apart; a goal not read yet stays
//!   on "Süren" so it does not jump between tabs.
//! - The tag filter (`E6`) hides cards.
//!
//! Everything runs on the interface thread; the [`Store`] does the waiting.

mod detail;
mod form;
mod words;

pub use detail::{DetailSurroundings, GoalDetailPanel};
pub use form::{FormSurroundings, GoalFormPanel};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Local, NaiveDate};
use client_core::clock::Clock;
use client_core::contracts::goals::{Goal, GoalProgress};
use client_core::contracts::items::Item;
use client_core::contracts::notebooks::StatusLine;
use client_core::contracts::page::Page;
use client_core::goal::{self, Phase};
use client_core::i18n::{Key, Localization};
use client_core::key;
use client_core::process;
use client_core::state::{Data, Query, Snapshot, Status, Store};
use client_core::tags::TagFilter;
use client_ui::goals::{GoalCardRow, GoalPace, GoalTab, Goals};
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
            tracing::error!(%error, "a goal cannot be followed");
            None
        }
    }
}

/// The user's day on `clock`.
pub(crate) fn today(clock: &dyn Clock) -> NaiveDate {
    clock.now().with_timezone(&Local).date_naive()
}

pub(crate) fn whole(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    /// The tag filter the strip turns on (`E6`).
    pub filter: TagFilter,
    /// Opens a goal in the detail panel.
    pub open: Rc<dyn Fn(Uuid)>,
    pub clock: Arc<dyn Clock>,
}

/// Fills `Goals` and answers it. Clones share the same state.
pub struct GoalsPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for GoalsPanel<W> {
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

/// What is known of one goal.
#[derive(Default)]
struct Card {
    goal: Option<Arc<Goal>>,
    progress: Option<Arc<GoalProgress>>,
    unmeasured: bool,
    following: Vec<JoinHandle<()>>,
}

#[derive(Default)]
struct State {
    list: Option<Arc<Page<Item>>>,
    loading: bool,
    failed: bool,
    cards: HashMap<Uuid, Card>,
    /// The goals the filter keeps, in order.
    shown: Vec<Item>,
    /// The goals of the chosen tab, as on the screen.
    rows: Vec<Uuid>,
    tab: Option<Phase>,
    following: Vec<JoinHandle<()>>,
    /// The last process lines of the cards (`S3`), the ids they are for, and their follower.
    lines: HashMap<Uuid, StatusLine>,
    line_ids: Vec<Uuid>,
    lines_following: Option<JoinHandle<()>>,
}

impl<W> GoalsPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Goals<'a>: Global<'a, W>,
{
    /// Connects `Goals` in `window`.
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
        let model = window.global::<Goals<'_>>();
        let on = with.clone();
        model.on_open(move |index| on(&|panel| panel.open(index)));
        let on = with.clone();
        model.on_tab_chosen(move |index| on(&|panel| panel.choose_tab(index)));
        model.on_retry(move || with(&|panel| panel.follow()));
        panel
    }

    /// Follows the goals of whoever is signed in, and the tag filter.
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
        let list = follow(&self.inner.around.store, &goal::goals(), move |snapshot| {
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
        });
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

    /// The list or the filter changed: follow every goal shown, forget the others.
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
        let read = follow(store, &goal::goal(id), move |snapshot| {
            on(&|card| {
                if snapshot.data.is_some() {
                    card.goal.clone_from(&snapshot.data);
                }
            })
        });
        let today = today(self.inner.around.clock.as_ref());
        let measured = follow(store, &goal::progress(id, today), move |snapshot| {
            put(&|card| {
                card.unmeasured = matches!(snapshot.status, Status::Failed(_));
                if snapshot.data.is_some() {
                    card.progress.clone_from(&snapshot.data);
                }
            })
        });
        let mut state = self.inner.state.borrow_mut();
        let card = state.cards.entry(id).or_default();
        card.following
            .extend([read, measured].into_iter().flatten());
    }

    fn open(&self, index: i32) {
        let id = usize::try_from(index)
            .ok()
            .and_then(|index| self.inner.state.borrow().rows.get(index).copied());
        if let Some(id) = id {
            (self.inner.around.open)(id);
        }
    }

    fn choose_tab(&self, index: i32) {
        let Some(tab) = usize::try_from(index).ok().and_then(Phase::at) else {
            return;
        };
        self.inner.state.borrow_mut().tab = Some(tab);
        self.show();
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let today = today(self.inner.around.clock.as_ref());
        let mut state = self.inner.state.borrow_mut();
        let tab = state.tab.unwrap_or(Phase::Running);
        let phase_of = |state: &State, id: Uuid| {
            state
                .cards
                .get(&id)
                .and_then(|card| card.goal.as_deref())
                .map_or(Phase::Running, |goal| goal::phase(goal, today))
        };
        let mut counts = [0_usize; 3];
        for item in &state.shown {
            counts[phase_of(&state, item.id).index()] += 1;
        }
        let rows: Vec<Uuid> = state
            .shown
            .iter()
            .map(|item| item.id)
            .filter(|id| phase_of(&state, *id) == tab)
            .collect();
        let cards: Vec<GoalCardRow> = rows
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let item = state.shown.iter().find(|item| item.id == *id)?;
                let card = state.cards.get(id);
                let goal = card.and_then(|card| card.goal.as_deref());
                let progress = card.and_then(|card| card.progress.as_deref());
                let counts = goal.map(|goal| goal::link_counts(&goal.links));
                Some(GoalCardRow {
                    index: whole(index),
                    id: item.id.to_string().into(),
                    title: item.title.as_str().into(),
                    line: state
                        .lines
                        .get(&item.id)
                        .map(|line| process::line_text(line, today, language))
                        .unwrap_or_default()
                        .into(),
                    known: goal.is_some(),
                    dates: goal
                        .map(|goal| words::dates(goal, locale))
                        .unwrap_or_default()
                        .into(),
                    left: goal
                        .map(|goal| words::left(goal, today, language))
                        .unwrap_or_default()
                        .into(),
                    measured: progress.is_some(),
                    unmeasured: progress.is_none() && card.is_some_and(|card| card.unmeasured),
                    #[allow(clippy::cast_possible_truncation)]
                    actual: progress.map_or(0.0, |progress| progress.actual as f32),
                    actual_text: progress
                        .map(|progress| words::actual(progress, language))
                        .unwrap_or_default()
                        .into(),
                    pace_text: progress
                        .map(|progress| words::pace(progress, language))
                        .unwrap_or_default()
                        .into(),
                    pace: progress.map_or(GoalPace::OnTrack, words::pace_tone),
                    ring_text: progress
                        .map(|progress| words::share(progress.actual))
                        .unwrap_or_default()
                        .into(),
                    tasks: whole(counts.map_or(0, |counts| counts.tasks)),
                    routines: whole(counts.map_or(0, |counts| counts.routines)),
                    other: whole(counts.map_or(0, |counts| counts.other)),
                    unlinked: counts.is_some_and(|counts| counts.total() == 0),
                })
            })
            .collect();
        let tabs: Vec<GoalTab> = Phase::ALL
            .iter()
            .map(|phase| GoalTab {
                name: language.text(tab_name(*phase)).into(),
                count: whole(counts[phase.index()]),
            })
            .collect();
        let any = state
            .list
            .as_ref()
            .is_some_and(|page| !page.items.is_empty());
        let (loading, failed) = (state.loading, state.failed);
        state.rows = rows;
        drop(state);
        let model = window.global::<Goals<'_>>();
        model.set_rows(ModelRc::new(VecModel::from(cards)));
        model.set_tabs(ModelRc::new(VecModel::from(tabs)));
        model.set_tab(whole(tab.index()));
        model.set_any(any);
        model.set_loading(loading);
        model.set_failed(failed);
        model.set_none(language.text(none_text(tab)).into());
    }
}

fn tab_name(phase: Phase) -> Key {
    match phase {
        Phase::Running => key!("goals.page.tabs.running"),
        Phase::Completed => key!("goals.page.tabs.completed"),
        Phase::Ended => key!("goals.page.tabs.ended"),
    }
}

fn none_text(phase: Phase) -> Key {
    match phase {
        Phase::Running => key!("goals.page.none.running"),
        Phase::Completed => key!("goals.page.none.completed"),
        Phase::Ended => key!("goals.page.none.ended"),
    }
}
