//! A goal's own part of the detail panel (T8.5.5): its dates, moved from the pencil next to them
//! (`D1`, `D7`); the actual progress and the pace together (`D4`); every linked object's part
//! (`D6`); and completing it or opening it again by hand (`D11`). The part is
//! `ui/slint/features/goals/goal-detail.slint`.
//!
//! Moving the dates asks for the progress again: the server works it out on the new range. Only
//! the goal's owner and assignees change it; the server decides, and a refusal is said.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Datelike, NaiveDate, Utc};
use client_core::api::{ApiError, Change, Failure, Submission};
use client_core::clock::Clock;
use client_core::contracts::error::ErrorCode;
use client_core::contracts::goals::{Goal, GoalProgress};
use client_core::goal::{self, DatesProblem};
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::state::{Mutation, Status, Store, Topic};
use client_ui::goals::{Day, GoalDetail};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, VecModel, Weak};
use uuid::Uuid;

use crate::{follow, today, words};

/// What the goal's part needs from the app.
pub struct DetailSurroundings {
    pub store: Store,
    pub localization: Localization,
    pub toasts: Toasts,
    pub clock: Arc<dyn Clock>,
}

/// Fills `GoalDetail` while a goal is open. Clones share the same state.
pub struct GoalDetailPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for GoalDetailPanel<W> {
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
    goal: Option<Arc<Goal>>,
    progress: Option<Arc<GoalProgress>>,
    unmeasured: bool,
    /// Completing or opening again is on its way.
    busy: bool,
    problem: Option<Key>,
    following: Vec<JoinHandle<()>>,
    /// The progress, asked for on today.
    measuring: Option<JoinHandle<()>>,
    complete: Submission,
    reopen: Submission,
    /// The dates window: what is typed, and what is wrong with it.
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
    dates_problem: Option<DatesProblem>,
    dates_busy: bool,
    dates_failed: Option<Key>,
    dates: Submission,
}

impl<W> GoalDetailPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> GoalDetail<'a>: Global<'a, W>,
{
    /// Connects `GoalDetail` in `window`.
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
        let model = window.global::<GoalDetail<'_>>();
        let on = with.clone();
        model.on_complete(move || on(&|panel| panel.set_completed(true)));
        let on = with.clone();
        model.on_reopen(move || on(&|panel| panel.set_completed(false)));
        let on = with.clone();
        model.on_edit_dates(move || on(&|panel| panel.edit_dates()));
        let on = with.clone();
        model.on_dates_edited(move |start, end| on(&|panel| panel.dates_edited(&start, &end)));
        let on = with.clone();
        model.on_save_dates(move || on(&|panel| panel.save_dates()));
        model.on_retry(move || with(&|panel| panel.measure()));
        panel
    }

    /// The detail shows `goal` now, or no goal.
    pub fn show_goal(&self, goal: Option<Uuid>, editable: bool) {
        {
            let mut state = self.inner.state.borrow_mut();
            if state.id == goal && state.editable == editable {
                return;
            }
            let state = &mut *state;
            for handle in state.following.drain(..).chain(state.measuring.take()) {
                handle.abort();
            }
            *state = State {
                id: goal,
                editable,
                ..State::default()
            };
        }
        self.close_dates();
        self.show();
        let Some(id) = goal else {
            return;
        };
        let weak = Rc::downgrade(&self.inner);
        let read = follow(&self.inner.around.store, &goal::goal(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            if snapshot.data.is_some() {
                inner.state.borrow_mut().goal = snapshot.data;
            }
            Self { inner }.show();
            true
        });
        self.inner.state.borrow_mut().following.extend(read);
        self.measure();
    }

    /// Follows the progress on today; again after a failure.
    fn measure(&self) {
        let id = {
            let mut state = self.inner.state.borrow_mut();
            if let Some(handle) = state.measuring.take() {
                handle.abort();
            }
            state.unmeasured = false;
            state.id
        };
        let Some(id) = id else {
            return;
        };
        self.show();
        let today = today(self.inner.around.clock.as_ref());
        let weak = Rc::downgrade(&self.inner);
        let measuring = follow(
            &self.inner.around.store,
            &goal::progress(id, today),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.unmeasured = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() {
                        state.progress = snapshot.data;
                    }
                }
                Self { inner }.show();
                true
            },
        );
        self.inner.state.borrow_mut().measuring = measuring;
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    // ---- Completing (`D11`) ----

    fn set_completed(&self, completed: bool) {
        let (id, title, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            let (Some(goal), false) = (state.goal.clone(), state.busy) else {
                return;
            };
            state.busy = true;
            state.problem = None;
            let submission = std::mem::take(if completed {
                &mut state.complete
            } else {
                &mut state.reopen
            });
            (goal.item.id, goal.item.title.clone(), submission)
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer = send_completion(&store, &mut submission, id, completed).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                state.busy = false;
                *(if completed {
                    &mut state.complete
                } else {
                    &mut state.reopen
                }) = submission;
                if let Err(error) = &answer {
                    tracing::warn!(area = "goals", code = ?error.failure, "a completion failed");
                    state.problem = Some(refusal(error));
                }
            }
            if completed && answer.is_ok() {
                panel.completed(id, &title);
            }
            panel.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a completion cannot be sent");
        }
    }

    /// Says the goal is completed and offers to open it again.
    fn completed(&self, id: Uuid, title: &str) {
        let language = self.language();
        let store = self.inner.around.store.clone();
        let reopen = move || {
            let started = slint::spawn_local(async move {
                let mut submission = Submission::default();
                if let Err(error) = send_completion(&store, &mut submission, id, false).await {
                    tracing::warn!(area = "goals", code = ?error.failure, "reopening failed");
                }
            });
            if let Err(error) = started {
                tracing::error!(%error, "a goal cannot be reopened");
            }
        };
        self.inner.around.toasts.show(
            Toast::done(language.fill(key!("goals.completion.completed"), &[("title", title)]))
                .action(language.text(key!("tasks.undo")), reopen),
        );
    }

    // ---- Dates (`D1`, `D7`) ----

    fn edit_dates(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            let Some(goal) = state.goal.clone() else {
                return;
            };
            state.start = Some(goal.start_date);
            state.end = Some(goal.end_date);
            state.dates_problem = None;
            state.dates_failed = None;
        }
        self.show();
        if let Some(window) = self.inner.window.upgrade() {
            window.global::<GoalDetail<'_>>().set_dates_open(true);
        }
    }

    fn close_dates(&self) {
        if let Some(window) = self.inner.window.upgrade() {
            window.global::<GoalDetail<'_>>().set_dates_open(false);
        }
    }

    fn dates_edited(&self, start: &Day, end: &Day) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.start = date_of(start);
            state.end = date_of(end);
            // A problem said stays only while it is still there.
            if state.dates_problem.is_some() {
                state.dates_problem = goal::dates_problem(state.start, state.end);
            }
        }
        self.show();
    }

    fn save_dates(&self) {
        let (id, patch, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            if state.dates_busy {
                return;
            }
            let Some(goal) = state.goal.clone() else {
                return;
            };
            state.dates_problem = goal::dates_problem(state.start, state.end);
            state.dates_failed = None;
            let (Some(start), Some(end), None) = (state.start, state.end, state.dates_problem)
            else {
                drop(state);
                self.show();
                return;
            };
            let Some(patch) = goal::dates_patch(&goal, start, end) else {
                drop(state);
                self.close_dates();
                return;
            };
            state.dates_busy = true;
            (goal.item.id, patch, std::mem::take(&mut state.dates))
        };
        self.show();
        let (start, end) = (patch.start_date, patch.end_date);
        let mutation = Mutation::new(Change::patch(format!("/goals/{id}")).json(&patch))
            .edit(&goal::goal(id), move |goal| {
                if let Some(start) = start {
                    goal.start_date = start;
                }
                if let Some(end) = end {
                    goal.end_date = end;
                }
            })
            .affects(Topic::item(id, "goal"));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer: Result<Goal, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            let saved = {
                let mut state = panel.inner.state.borrow_mut();
                state.dates_busy = false;
                state.dates = submission;
                match &answer {
                    Ok(_) => true,
                    Err(error) => {
                        tracing::warn!(area = "goals", code = ?error.failure, "the dates were not saved");
                        state.dates_failed = Some(key!("goals.saveFailed"));
                        false
                    }
                }
            };
            if saved {
                panel.close_dates();
            }
            panel.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "the dates cannot be sent");
        }
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let today = today(self.inner.around.clock.as_ref());
        let state = self.inner.state.borrow();
        let model = window.global::<GoalDetail<'_>>();
        let goal = state.goal.as_deref();
        let progress = state.progress.as_deref();
        model.set_shown(state.id.is_some() && goal.is_some());
        model.set_editable(state.editable && goal.is_some_and(|goal| goal::is_live(&goal.item)));
        model.set_dates(
            goal.map(|goal| words::dates(goal, locale))
                .unwrap_or_default()
                .into(),
        );
        model.set_left(
            goal.map(|goal| words::left(goal, today, language))
                .unwrap_or_default()
                .into(),
        );
        model.set_completed(goal.is_some_and(|goal| goal.completed_at.is_some()));
        model.set_completed_on(
            goal.map(|goal| words::completed_on(goal, locale))
                .unwrap_or_default()
                .into(),
        );
        model.set_busy(state.busy);
        model.set_problem(
            state
                .problem
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
        model.set_measured(progress.is_some());
        model.set_unmeasured(progress.is_none() && state.unmeasured);
        if let Some(progress) = progress {
            #[allow(clippy::cast_possible_truncation)]
            {
                model.set_actual(progress.actual as f32);
                model.set_expected(progress.expected as f32);
            }
            model.set_actual_value(words::share(progress.actual).into());
            model.set_actual_text(words::actual(progress, language).into());
            model.set_pace_text(words::pace(progress, language).into());
            model.set_pace(words::pace_tone(progress));
            model.set_pace_hint(words::pace_hint(progress, language).into());
            model.set_shares(ModelRc::new(VecModel::from(words::shares(
                goal, progress, language,
            ))));
        } else {
            model.set_shares(ModelRc::default());
        }
        model.set_start(day_of(state.start));
        model.set_end(day_of(state.end));
        let problem = |field: DatesProblem| match state.dates_problem {
            Some(found) if found == field => language.text(dates_text(found)),
            _ => "",
        };
        model.set_start_error(problem(DatesProblem::StartMissing).into());
        let end_error = match state.dates_problem {
            Some(found @ (DatesProblem::EndMissing | DatesProblem::EndBeforeStart)) => {
                language.text(dates_text(found))
            }
            _ => "",
        };
        model.set_end_error(end_error.into());
        model.set_dates_busy(state.dates_busy);
        model.set_dates_failed(
            state
                .dates_failed
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
    }
}

/// Marks the goal completed, or opens it again (`D11`).
async fn send_completion(
    store: &Store,
    submission: &mut Submission,
    id: Uuid,
    completed: bool,
) -> Result<Goal, ApiError> {
    let path = format!("/goals/{id}/completion");
    let change = if completed {
        Change::put(path)
    } else {
        Change::delete(path)
    };
    let at = Utc::now();
    let mutation = Mutation::new(change)
        .edit(&goal::goal(id), move |goal| {
            goal.completed_at = completed.then_some(at);
        })
        .affects(Topic::item(id, "goal"));
    store.submit(submission, mutation).await
}

/// What a refused change says.
fn refusal(error: &ApiError) -> Key {
    match error.failure {
        Failure::Server(ErrorCode::Forbidden) => key!("goals.completion.notAllowed"),
        _ => key!("goals.saveFailed"),
    }
}

fn dates_text(problem: DatesProblem) -> Key {
    match problem {
        DatesProblem::StartMissing | DatesProblem::EndMissing => key!("goals.errors.required"),
        DatesProblem::EndBeforeStart => key!("goals.errors.endBeforeStart"),
    }
}

fn date_of(day: &Day) -> Option<NaiveDate> {
    let part = |value| u32::try_from(value).ok();
    NaiveDate::from_ymd_opt(day.year, part(day.month)?, part(day.day)?).filter(|_| day.year > 0)
}

fn day_of(date: Option<NaiveDate>) -> Day {
    let part = |value: u32| i32::try_from(value).unwrap_or_default();
    date.map_or_else(Day::default, |date| Day {
        year: date.year(),
        month: part(date.month()),
        day: part(date.day()),
    })
}
