//! The Bugün screen (T8.5.11, PRD `H1`–`H7`). The screen is in `ui/slint/features/today`; the
//! rules of what it says are in [`client_core::today`].
//!
//! - The server works out the day for the device's date; the answer is about every object and
//!   about sessions, so any change the live channel reports refreshes it.
//! - Routines are marked here (`H1`): +1 asks for the linked trackers' amounts first, as on the
//!   Rutinler screen, and "Geri al" takes back the latest entry. Other rows open their item over
//!   the item's own screen.
//! - Quick add (`H7`): Enter opens "Yeni görev" with the typed title; nothing is parsed. N puts
//!   the keyboard in the field.
//! - When the date turns the day is read again: a single timer waits for the next midnight, and
//!   the app asks again when the device wakes up, as timers stand still while it sleeps.
//! - The tag filter (`E6`) narrows every list.
//!
//! - Wrapped cards of the finished week, month and year follow the day ([`WrappedPanel`]).
//!
//! Everything runs on the interface thread; the [`Store`] does the waiting.

mod words;
mod wrapped;

pub use wrapped::{Outcome, Share, WrappedPanel, WrappedSurroundings};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Local, NaiveDate, Timelike};
use client_core::api::{Nothing, Submission};
use client_core::calendar;
use client_core::clock::Clock;
use client_core::contracts::routines::{RoutineToday, TrackerAmount};
use client_core::contracts::today::Today;
use client_core::i18n::Localization;
use client_core::key;
use client_core::routine;
use client_core::state::{Snapshot, Status, Store};
use client_core::tags::TagFilter;
use client_core::today::{self, Greeting};
use client_ui::toasts::{Toast, Toasts};
use client_ui::today::{TodayPage, TodayRoutineRow, TodayRow};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, Timer, TimerMode, VecModel, Weak};
use uuid::Uuid;

/// What the amounts of a +1 are given to: the amounts, or `None` when the window was closed.
pub type Answer = Box<dyn FnOnce(Option<Vec<TrackerAmount>>)>;

/// Asks for the amounts of a +1 on a routine (`R14`), then answers.
pub type Ask = Rc<dyn Fn(Uuid, Answer)>;

/// Opens an item of a kind (`task`, `routine`, `goal`…) over its own screen.
pub type Open = Rc<dyn Fn(Uuid, &str)>;

/// Where the screen sends the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Routines,
    Session,
    /// "Yeni görev", with the title typed into quick add.
    NewTask(String),
    NewGoal,
}

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    /// The tag filter the strip turns on (`E6`).
    pub filter: TagFilter,
    pub toasts: Toasts,
    pub clock: Arc<dyn Clock>,
    pub open: Open,
    pub go: Rc<dyn Fn(Place)>,
    pub ask: Ask,
}

/// Fills `TodayPage` and answers it. Clones share the same state.
pub struct TodayPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TodayPanel<W> {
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
    /// Waits for the next midnight.
    turn: Timer,
}

#[derive(Default)]
struct Marking {
    busy: bool,
    failed: bool,
    plus: Submission,
    undo: Submission,
}

#[derive(Default)]
struct State {
    /// Who is greeted.
    name: String,
    /// The device's date the shown day was read for.
    day: Option<NaiveDate>,
    today: Option<Arc<Today>>,
    loading: bool,
    failed: bool,
    /// The routines as shown, which `mark`, `undo` and `open-routine` are given an index into.
    routines: Vec<RoutineToday>,
    marking: HashMap<Uuid, Marking>,
    /// What `open` is given an index into.
    opens: Vec<(Uuid, String)>,
    saving_days: Submission,
    days_busy: bool,
    reading: Option<JoinHandle<()>>,
    filtering: Option<JoinHandle<()>>,
}

impl<W> TodayPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> TodayPage<'a>: Global<'a, W>,
{
    /// Connects `TodayPage` in `window`.
    pub fn attach(window: &W, around: Surroundings) -> Self {
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                state: RefCell::default(),
                turn: Timer::default(),
            }),
        };
        let weak = Rc::downgrade(&panel.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let model = window.global::<TodayPage<'_>>();
        let on = with.clone();
        model.on_quick_add(move |text| on(&|panel| panel.quick_add(&text)));
        let on = with.clone();
        model.on_mark(move |index| on(&|panel| panel.plus(index)));
        let on = with.clone();
        model.on_undo(move |index| on(&|panel| panel.mark(index, false, Vec::new())));
        let on = with.clone();
        model.on_open_routine(move |index| on(&|panel| panel.open_routine(index)));
        let on = with.clone();
        model.on_open(move |index| on(&|panel| panel.open(index)));
        let on = with.clone();
        model.on_open_session(move || on(&|panel| panel.go(Place::Session)));
        let on = with.clone();
        model.on_all_routines(move || on(&|panel| panel.go(Place::Routines)));
        let on = with.clone();
        model.on_plan_task(move || on(&|panel| panel.go(Place::NewTask(String::new()))));
        let on = with.clone();
        model.on_create_goal(move || on(&|panel| panel.go(Place::NewGoal)));
        let on = with.clone();
        model.on_edit_days(move || on(&|panel| panel.edit_days()));
        let on = with.clone();
        model.on_save_days(move || on(&|panel| panel.save_days()));
        model.on_retry(move || with(&|panel| panel.read()));
        panel
    }

    /// Starts on today for whoever signed in, greeting them by `name`, and follows the tag filter.
    pub fn follow(&self, name: &str) {
        {
            let mut state = self.inner.state.borrow_mut();
            if let Some(handle) = state.filtering.take() {
                handle.abort();
            }
            *state = State {
                name: name.to_owned(),
                ..State::default()
            };
        }
        let mut filter = self.inner.around.filter.subscribe();
        let weak = Rc::downgrade(&self.inner);
        let filtering = slint::spawn_local(async move {
            while filter.changed().await.is_ok() {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                Self { inner }.show();
            }
        })
        .ok();
        self.inner.state.borrow_mut().filtering = filtering;
        self.model(|model| {
            model.set_quick_text("".into());
            model.set_editing_days(false);
        });
        self.read();
    }

    /// Reads the day again if the date turned: when the device wakes up, for one.
    pub fn check_day(&self) {
        let read_for = self.inner.state.borrow().day;
        if read_for.is_some_and(|day| day != self.today()) {
            self.read();
        } else {
            self.wait_for_tomorrow();
        }
    }

    /// N on the Bugün screen: the keyboard goes to quick add (`H7`).
    pub fn take_keyboard(&self) {
        self.model(|model| model.set_focus_asked(true));
    }

    fn today(&self) -> NaiveDate {
        calendar::today_in(self.inner.around.clock.now(), &Local)
    }

    fn model(&self, set: impl FnOnce(&TodayPage<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            set(&window.global::<TodayPage<'_>>());
        }
    }

    /// One timer, for the next midnight; nothing runs while the day goes on.
    fn wait_for_tomorrow(&self) {
        let now = self.inner.around.clock.now().with_timezone(&Local);
        let wait = today::until_next_day(&now);
        let weak = Rc::downgrade(&self.inner);
        self.inner.turn.start(TimerMode::SingleShot, wait, move || {
            if let Some(inner) = weak.upgrade() {
                Self { inner }.check_day();
            }
        });
    }

    fn read(&self) {
        let day = self.today();
        {
            let mut state = self.inner.state.borrow_mut();
            if let Some(handle) = state.reading.take() {
                handle.abort();
            }
            if state.day != Some(day) {
                state.today = None;
            }
            state.day = Some(day);
            state.loading = true;
            state.failed = false;
        }
        let mut observer = self.inner.around.store.observe(&today::today(day));
        let weak = Rc::downgrade(&self.inner);
        let reading = slint::spawn_local(async move {
            loop {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                Self { inner }.answered(observer.snapshot());
                if !observer.changed().await {
                    return;
                }
            }
        });
        match reading {
            Ok(handle) => self.inner.state.borrow_mut().reading = Some(handle),
            Err(error) => tracing::error!(%error, "the day cannot be followed"),
        }
        self.wait_for_tomorrow();
        self.show();
    }

    fn answered(&self, snapshot: Snapshot<Today>) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.loading = matches!(snapshot.status, Status::Loading);
            state.failed = matches!(snapshot.status, Status::Failed(_)) && snapshot.data.is_none();
            if snapshot.data.is_some() {
                state.today = snapshot.data;
            }
        }
        self.show();
    }

    fn go(&self, place: Place) {
        (self.inner.around.go)(place);
    }

    fn quick_add(&self, text: &str) {
        let title = text.trim();
        if title.is_empty() {
            return;
        }
        let title = title.to_owned();
        self.model(|model| model.set_quick_text("".into()));
        self.go(Place::NewTask(title));
    }

    fn open(&self, index: i32) {
        let found = {
            let state = self.inner.state.borrow();
            usize::try_from(index)
                .ok()
                .and_then(|index| state.opens.get(index).cloned())
        };
        if let Some((id, kind)) = found {
            (self.inner.around.open)(id, &kind);
        }
    }

    fn routine_at(&self, index: i32) -> Option<RoutineToday> {
        let state = self.inner.state.borrow();
        usize::try_from(index)
            .ok()
            .and_then(|index| state.routines.get(index).cloned())
    }

    fn open_routine(&self, index: i32) {
        if let Some(routine) = self.routine_at(index) {
            (self.inner.around.open)(routine.item.id, "routine");
        }
    }

    /// +1 once the linked trackers' amounts are known.
    fn plus(&self, index: i32) {
        let Some(routine) = self.routine_at(index) else {
            return;
        };
        let weak = Rc::downgrade(&self.inner);
        let id = routine.item.id;
        (self.inner.around.ask)(
            id,
            Box::new(move |entries| {
                if let (Some(entries), Some(inner)) = (entries, weak.upgrade()) {
                    let panel = Self { inner };
                    // The rows may have moved while it asked.
                    let index = panel
                        .inner
                        .state
                        .borrow()
                        .routines
                        .iter()
                        .position(|routine| routine.item.id == id);
                    if let Some(index) = index.and_then(|index| i32::try_from(index).ok()) {
                        panel.mark(index, true, entries);
                    }
                }
            }),
        );
    }

    /// +1 (`plus`, with what it writes to the trackers) or "Geri al" on the routine at `index`.
    fn mark(&self, index: i32, plus: bool, entries: Vec<TrackerAmount>) {
        let Some(routine) = self.routine_at(index) else {
            return;
        };
        let id = routine.item.id;
        let date = routine.day.date;
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            let marking = state.marking.entry(id).or_default();
            if marking.busy {
                return;
            }
            marking.busy = true;
            marking.failed = false;
            std::mem::take(if plus {
                &mut marking.plus
            } else {
                &mut marking.undo
            })
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let mutation = if plus {
                routine::plus(id, date, entries)
            } else {
                routine::take_back(id, date)
            };
            let answer = store.submit::<Nothing>(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                let marking = state.marking.entry(id).or_default();
                marking.busy = false;
                if let Err(error) = &answer {
                    tracing::warn!(area = "today", code = ?error.failure, "a mark failed");
                    marking.failed = true;
                }
                *(if plus {
                    &mut marking.plus
                } else {
                    &mut marking.undo
                }) = submission;
            }
            if plus && answer.is_ok() {
                panel.marked(&routine, date);
            }
            panel.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a mark cannot be sent");
        }
    }

    /// Says the +1 landed and offers to take it back.
    fn marked(&self, routine: &RoutineToday, date: NaiveDate) {
        let language = self.inner.around.localization.current().language;
        let store = self.inner.around.store.clone();
        let id = routine.item.id;
        let undo = move || {
            let started = slint::spawn_local(async move {
                let mut submission = Submission::default();
                if let Err(error) = store
                    .submit::<Nothing>(&mut submission, routine::take_back(id, date))
                    .await
                {
                    tracing::warn!(area = "today", code = ?error.failure, "undoing a mark failed");
                }
            });
            if let Err(error) = started {
                tracing::error!(%error, "a mark cannot be taken back");
            }
        };
        self.inner.around.toasts.show(
            Toast::done(language.fill(key!("routines.marked"), &[("title", &routine.item.title)]))
                .action(language.text(key!("routines.undo")), undo),
        );
    }

    fn edit_days(&self) {
        let days = self
            .inner
            .state
            .borrow()
            .today
            .as_ref()
            .map_or(7, |today| today.forgotten_days);
        self.model(|model| {
            model.set_days_text(days.to_string().into());
            model.set_days_problem("".into());
            model.set_editing_days(true);
        });
    }

    fn save_days(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.inner.around.localization.current().language;
        let model = window.global::<TodayPage<'_>>();
        let Some(days) = today::parse_forgotten_days(&model.get_days_text()) else {
            model.set_days_problem(language.text(key!("today.thresholdInvalid")).into());
            return;
        };
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            if state.days_busy {
                return;
            }
            state.days_busy = true;
            std::mem::take(&mut state.saving_days)
        };
        model.set_days_problem("".into());
        model.set_days_busy(true);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer = store
                .submit::<Nothing>(&mut submission, today::set_forgotten_days(days))
                .await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                state.days_busy = false;
                state.saving_days = submission;
            }
            panel.model(|model| {
                model.set_days_busy(false);
                match &answer {
                    Ok(_) => model.set_editing_days(false),
                    Err(error) => {
                        tracing::warn!(area = "today", code = ?error.failure, "the threshold was not saved");
                        model.set_days_problem(language.text(key!("today.saveFailed")).into());
                    }
                }
            });
        });
        if let Err(error) = sent {
            tracing::error!(%error, "the threshold cannot be sent");
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.inner.around.localization.current().language;
        let now = self.inner.around.clock.now().with_timezone(&Local);
        let greeting = today::greeting(now.hour());
        let filter = self.inner.around.filter.current();
        let mut state = self.inner.state.borrow_mut();
        let day = state.day.unwrap_or_else(|| now.date_naive());
        let model = window.global::<TodayPage<'_>>();
        model.set_date_line(words::date_line(day, language).into());
        model.set_evening(greeting == Greeting::Evening);
        model.set_greeting(words::greeting(greeting, &state.name, language).into());
        model.set_loading(state.loading);
        model.set_failed(state.failed);
        let Some(shown) = state
            .today
            .as_deref()
            .map(|today| today::narrowed(today, &filter))
        else {
            model.set_known(false);
            model.set_summary("".into());
            state.routines.clear();
            state.opens.clear();
            return;
        };
        let progress = today::progress(&shown);
        model.set_known(true);
        model.set_summary(words::summary(today::summary(&shown), language).into());
        model.set_progress(progress.share());
        model.set_progress_label(words::progress(progress, language).into());
        model.set_progress_hint(words::progress_hint(progress, language).into());

        let routines: Vec<TodayRoutineRow> = shown
            .routines
            .iter()
            .enumerate()
            .map(|(index, routine)| {
                let marking = state.marking.get(&routine.item.id);
                let day = &routine.day;
                TodayRoutineRow {
                    index: small(index),
                    title: routine.item.title.as_str().into(),
                    line: words::routine_line(day.done, day.target, day.complete, language).into(),
                    done: day.done,
                    target: day.target,
                    complete: day.complete,
                    busy: marking.is_some_and(|marking| marking.busy),
                    failed: marking.is_some_and(|marking| marking.failed),
                }
            })
            .collect();
        let complete = shown
            .routines
            .iter()
            .filter(|routine| routine.day.complete)
            .count();
        model.set_routines_count(
            if shown.routines.is_empty() {
                String::new()
            } else {
                language.fill(
                    key!("today.routinesDone"),
                    &[
                        ("done", &complete.to_string()),
                        ("total", &shown.routines.len().to_string()),
                    ],
                )
            }
            .into(),
        );
        model.set_routines(ModelRc::new(VecModel::from(routines)));

        let mut opens = Vec::new();
        let mut row = |id: Uuid, kind: &str, title: &str, line: String, late: bool, share: f32| {
            opens.push((id, kind.to_owned()));
            TodayRow {
                index: small(opens.len() - 1),
                title: title.into(),
                kind: kind.into(),
                line: line.into(),
                late,
                share,
            }
        };
        let overdue: Vec<TodayRow> = shown
            .overdue
            .iter()
            .map(|task| {
                let line = words::task_line(task, shown.today, language);
                row(task.item.id, "task", &task.item.title, line, true, -1.0)
            })
            .collect();
        let upcoming: Vec<TodayRow> = shown
            .upcoming
            .iter()
            .map(|task| {
                let line = words::task_line(task, shown.today, language);
                row(task.item.id, "task", &task.item.title, line, false, -1.0)
            })
            .collect();
        let goals: Vec<TodayRow> = shown
            .goals
            .iter()
            .map(|goal| {
                let line = words::goal_line(goal.actual, goal.pace, language);
                #[allow(clippy::cast_possible_truncation)]
                let share = goal.actual.clamp(0.0, 1.0) as f32;
                row(goal.item.id, "goal", &goal.item.title, line, false, share)
            })
            .collect();
        let resume: Vec<TodayRow> = shown
            .resume
            .iter()
            .map(|entry| {
                let line = entry.line.as_ref().map_or_else(
                    || words::kind(&entry.item, language),
                    |line| line.text.clone(),
                );
                row(
                    entry.item.id,
                    &entry.item.kind,
                    &entry.item.title,
                    line,
                    false,
                    -1.0,
                )
            })
            .collect();
        let forgotten: Vec<TodayRow> = shown
            .forgotten
            .iter()
            .map(|item| {
                let line = words::kind(item, language);
                row(item.id, &item.kind, &item.title, line, false, -1.0)
            })
            .collect();
        model.set_overdue_count(words::overdue_count(&shown, language).into());
        model.set_overdue(ModelRc::new(VecModel::from(overdue)));
        model.set_upcoming(ModelRc::new(VecModel::from(upcoming)));
        model.set_goals(ModelRc::new(VecModel::from(goals)));
        model.set_resume(ModelRc::new(VecModel::from(resume)));
        model.set_forgotten(ModelRc::new(VecModel::from(forgotten)));
        model
            .set_forgotten_heading(words::forgotten_heading(shown.forgotten_days, language).into());
        model.set_has_session(shown.session.is_some());
        model.set_session_line(
            shown
                .session
                .as_ref()
                .map(|session| words::glance(today::glance(&session.timer), language))
                .unwrap_or_default()
                .into(),
        );
        state.opens = opens;
        state.routines = shown.routines;
    }
}

fn small(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}
