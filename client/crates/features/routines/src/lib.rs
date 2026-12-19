//! The Rutinler screen and a routine's part of its detail (T8.5.3, PRD `R3`–`R5`, `R7`–`R10`,
//! `R15`). The screens are in `ui/slint/features/routines`; what is worked out without them is in
//! [`client_core::routine`].
//!
//! - A card reads its routine, its last 30 days and its streak; the last day the server gives is
//!   the routine's today, in its own time zone. Counts and the streak are the server's (`R4`, `R5`,
//!   `R9`, `R10`).
//! - +1 and "Geri al" are sent and everything about the routine is asked for again; a +1 that
//!   finishes the day says so on the card.
//! - The tag filter (`E6`) hides cards.
//!
//! Everything runs on the interface thread; the [`Store`] does the waiting.

mod amounts;
mod detail;
mod form;
mod mark;
mod words;

pub use amounts::{AmountsPrompt, Answer, Ask};
pub use detail::{DetailSurroundings, RoutineDetailPanel};
pub use form::{FormSurroundings, RoutineFormPanel};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use chrono::NaiveDate;
use client_core::api::Submission;
use client_core::clock::Clock;
use client_core::contracts::items::Item;
use client_core::contracts::notebooks::StatusLine;
use client_core::contracts::page::Page;
use client_core::contracts::routines::{RoutineDay, RoutineStreak, RoutineView, TrackerAmount};
use client_core::i18n::{Language, Localization};
use client_core::key;
use client_core::process;
use client_core::routine::{self, TodayState};
use client_core::state::{Data, Query, Snapshot, Status, Store};
use client_core::tags::TagFilter;
use client_ui::routines::{RoutineCardRow, Routines};
use client_ui::toasts::{Toast, Toasts};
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
            tracing::error!(%error, "a routine cannot be followed");
            None
        }
    }
}

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    /// The tag filter the strip turns on (`E6`).
    pub filter: TagFilter,
    pub toasts: Toasts,
    /// Opens a routine in the detail panel.
    pub open: Rc<dyn Fn(Uuid)>,
    /// Asks what a +1 writes to the linked trackers (`R14`).
    pub ask: amounts::Ask,
    /// The user's day, for how long ago a card's last line was written (`S3`).
    pub clock: Arc<dyn Clock>,
}

/// Fills `Routines` and answers it. Clones share the same state.
pub struct RoutinesPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for RoutinesPanel<W> {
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

/// What is known of one routine.
#[derive(Default)]
struct Card {
    view: Option<Arc<RoutineView>>,
    days: Option<Arc<Vec<RoutineDay>>>,
    streak: Option<Arc<RoutineStreak>>,
    busy: bool,
    celebrate: bool,
    failed: bool,
    following: Vec<JoinHandle<()>>,
    plus: Submission,
    undo: Submission,
}

#[derive(Default)]
struct State {
    list: Option<Arc<Page<Item>>>,
    loading: bool,
    failed: bool,
    cards: HashMap<Uuid, Card>,
    /// The routines on the screen, in order.
    shown: Vec<Item>,
    following: Vec<JoinHandle<()>>,
    /// The last process lines of the cards (`S3`), the ids they are for, and their follower.
    lines: HashMap<Uuid, StatusLine>,
    line_ids: Vec<Uuid>,
    lines_following: Option<JoinHandle<()>>,
}

impl<W> RoutinesPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Routines<'a>: Global<'a, W>,
{
    /// Connects `Routines` in `window`.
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
        let model = window.global::<Routines<'_>>();
        let on = with.clone();
        model.on_open(move |index| on(&|panel| panel.open(index)));
        let on = with.clone();
        model.on_plus(move |index| on(&|panel| panel.plus(index)));
        let on = with.clone();
        model.on_undo(move |index| on(&|panel| panel.mark(index, false, Vec::new())));
        model.on_retry(move || with(&|panel| panel.follow()));
        panel
    }

    /// Follows the routines of whoever is signed in, and the tag filter.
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
            &routine::routines(),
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

    /// The list or the filter changed: follow every routine shown, forget the others.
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
        let view = follow(store, &routine::routine(id), move |snapshot| {
            on(&|card| {
                if snapshot.data.is_some() {
                    card.view.clone_from(&snapshot.data)
                }
            })
        });
        let on = put.clone();
        let days = follow(store, &routine::recent(id), move |snapshot| {
            on(&|card| {
                if snapshot.data.is_some() {
                    card.days.clone_from(&snapshot.data)
                }
            })
        });
        let streak = follow(store, &routine::streak(id), move |snapshot| {
            put(&|card| {
                if snapshot.data.is_some() {
                    card.streak.clone_from(&snapshot.data)
                }
            })
        });
        let mut state = self.inner.state.borrow_mut();
        let card = state.cards.entry(id).or_default();
        card.following
            .extend([view, days, streak].into_iter().flatten());
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    fn item_at(&self, index: i32) -> Option<Item> {
        let index = usize::try_from(index).ok()?;
        self.inner.state.borrow().shown.get(index).cloned()
    }

    fn open(&self, index: i32) {
        if let Some(item) = self.item_at(index) {
            (self.inner.around.open)(item.id);
        }
    }

    fn today_of(&self, id: Uuid) -> Option<RoutineDay> {
        let state = self.inner.state.borrow();
        let days = state.cards.get(&id)?.days.as_ref()?;
        routine::today_of(days)
    }

    /// +1 on the card at `index`, once the linked trackers' amounts are known.
    fn plus(&self, index: i32) {
        let Some(item) = self.item_at(index) else {
            return;
        };
        let weak = Rc::downgrade(&self.inner);
        (self.inner.around.ask)(
            item.id,
            Box::new(move |entries| {
                if let (Some(entries), Some(inner)) = (entries, weak.upgrade()) {
                    let panel = Self { inner };
                    // The cards may have moved while it asked.
                    if let Some(index) = panel.index_of(item.id) {
                        panel.mark(index, true, entries);
                    }
                }
            }),
        );
    }

    fn index_of(&self, id: Uuid) -> Option<i32> {
        let state = self.inner.state.borrow();
        let index = state.shown.iter().position(|item| item.id == id)?;
        i32::try_from(index).ok()
    }

    /// +1 (`plus`, with what it writes to the trackers) or "Geri al" on the card at `index`, for
    /// the routine's today.
    fn mark(&self, index: i32, plus: bool, entries: Vec<TrackerAmount>) {
        let Some(item) = self.item_at(index) else {
            return;
        };
        let Some(before) = self.today_of(item.id) else {
            return;
        };
        let id = item.id;
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            let Some(card) = state.cards.get_mut(&id) else {
                return;
            };
            if card.busy {
                return;
            }
            card.busy = true;
            card.failed = false;
            std::mem::take(if plus { &mut card.plus } else { &mut card.undo })
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer = if plus {
                mark::plus(&store, &mut submission, id, before.date, entries).await
            } else {
                mark::undo(&store, &mut submission, id, before.date).await
            };
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                if let Some(card) = state.cards.get_mut(&id) {
                    card.busy = false;
                    match &answer {
                        Ok(after) => {
                            card.celebrate = routine::finished_the_day(&before, after)
                                || (card.celebrate && after.complete);
                        }
                        Err(error) => {
                            tracing::warn!(area = "routines", code = ?error.failure, "a mark failed");
                            card.failed = true;
                        }
                    }
                    *(if plus { &mut card.plus } else { &mut card.undo }) = submission;
                }
            }
            if plus && answer.is_ok() {
                panel.marked(&item, before.date);
            }
            panel.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a mark cannot be sent");
        }
    }

    /// Says the +1 landed and offers to take it back.
    fn marked(&self, item: &Item, date: NaiveDate) {
        let language = self.language();
        let store = self.inner.around.store.clone();
        let id = item.id;
        let undo = move || {
            let started = slint::spawn_local(async move {
                let mut submission = Submission::default();
                if let Err(error) = mark::undo(&store, &mut submission, id, date).await {
                    tracing::warn!(area = "routines", code = ?error.failure, "undoing a mark failed");
                }
            });
            if let Err(error) = started {
                tracing::error!(%error, "a mark cannot be taken back");
            }
        };
        self.inner.around.toasts.show(
            Toast::done(language.fill(key!("routines.marked"), &[("title", &item.title)]))
                .action(language.text(key!("routines.undo")), undo),
        );
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let state = self.inner.state.borrow();
        let mut todays = Vec::new();
        let rows: Vec<RoutineCardRow> = state
            .shown
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let card = state.cards.get(&item.id);
                let days = card.and_then(|card| card.days.as_deref());
                let today = days.and_then(|days| routine::today_of(days));
                todays.extend(today);
                let view = card.and_then(|card| card.view.as_deref());
                let plan = match (view, today) {
                    (Some(view), Some(today)) => words::plan_line(view, today.date, language),
                    _ => String::new(),
                };
                let mode = view
                    .filter(|view| {
                        routine::completion(view.completion_mode, view.rotation)
                            != routine::Completion::Pool
                    })
                    .map(|view| words::mode_line(view, language))
                    .unwrap_or_default();
                RoutineCardRow {
                    index: i32::try_from(index).unwrap_or(i32::MAX),
                    id: item.id.to_string().into(),
                    title: item.title.as_str().into(),
                    plan: plan.into(),
                    mode: mode.into(),
                    known: today.is_some(),
                    scheduled: today.is_some_and(|day| day.scheduled),
                    done: today.map_or(0, |day| day.done),
                    target: today.map_or(0, |day| day.target),
                    complete: today.is_some_and(|day| day.complete),
                    live: routine::is_live(item),
                    busy: card.is_some_and(|card| card.busy),
                    celebrate: card.is_some_and(|card| card.celebrate),
                    failed: card.is_some_and(|card| card.failed),
                    strip: ModelRc::new(VecModel::from(
                        days.map(|days| words::strip(days, locale))
                            .unwrap_or_default(),
                    )),
                    streak: words::streak_line(
                        card.and_then(|card| card.streak.as_deref()),
                        language,
                    )
                    .into(),
                    pending: card
                        .and_then(|card| card.streak.as_deref())
                        .is_some_and(|streak| streak.today_pending),
                    line: self.line_of(item.id).into(),
                }
            })
            .collect();
        let summary = summary(state.list.as_deref(), state.shown.len(), &todays, language);
        let (left, right): (Vec<_>, Vec<_>) =
            rows.iter().cloned().partition(|row| row.index % 2 == 0);
        let model = window.global::<Routines<'_>>();
        model.set_rows(ModelRc::new(VecModel::from(rows)));
        model.set_left(ModelRc::new(VecModel::from(left)));
        model.set_right(ModelRc::new(VecModel::from(right)));
        model.set_loading(state.loading);
        model.set_failed(state.failed);
        model.set_summary(summary.into());
    }
}

/// "3 rutin · bugün 1 / 2 tamam", once the list is read.
fn summary(
    list: Option<&Page<Item>>,
    count: usize,
    todays: &[RoutineDay],
    language: Language,
) -> String {
    if list.is_none() {
        return String::new();
    }
    let count_text = language.count(
        key!("routines.page.count"),
        i64::try_from(count).unwrap_or(i64::MAX),
        &[],
    );
    if todays.len() < count {
        return count_text;
    }
    let today = match routine::today_state(todays) {
        TodayState::None => language.text(key!("routines.page.today.none")).to_owned(),
        TodayState::NotStarted => language
            .text(key!("routines.page.today.notStarted"))
            .to_owned(),
        TodayState::Partly { done, total } => language.fill(
            key!("routines.page.today.partly"),
            &[("done", &done.to_string()), ("total", &total.to_string())],
        ),
        TodayState::AllDone => language
            .text(key!("routines.page.today.allDone"))
            .to_owned(),
    };
    format!("{count_text} · {today}")
}
