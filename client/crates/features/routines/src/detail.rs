//! A routine's own part of the detail panel (T8.5.3): the heat map of the last weeks (`R8`), where
//! a day is picked and marked (`R4`, `R7`), the streak (`R9`, `R10`), who did what on a shared
//! routine (`R5`) and the plan. The part is `ui/slint/features/routines/routine-detail.slint`.
//!
//! Its manager changes the plan (`R11`) and how a shared routine is completed (`R5`, `R5a`), with
//! its turns (`R6`); a member swaps their own turns. Its owner chooses the trackers each
//! completion writes to (`R14`); a refusal says which rule was not met (T8.5.4).
//!
//! The routine's today is the last day the server gives without a range; the heat map's days are
//! asked for from there. Only the last 3 days offer a +1, and the server decides: a refusal is said
//! under the buttons.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Days, NaiveDate};
use client_core::api::{ApiError, Change, Failure, Submission};
use client_core::charts::Grid;
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::{Item, ItemMembers};
use client_core::contracts::page::Page;
use client_core::contracts::routines::{
    LinkedTracker, PeopleDays, RotationView, RoutineDay, RoutineStreak, RoutineView, SwapRequest,
    TrackerAmount, UpdateRoutineRequest,
};
use client_core::creation;
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::routine::form::Draft;
use client_core::routine::turns::{self, COMPLETIONS, ROTATIONS, TURNS_SHOWN};
use client_core::routine::{self, Completion, HEAT_WEEKS, STRIP_DAYS};
use client_core::state::{Mutation, Status, Store, Topic};
use client_ui::routines::{Choice, PeopleDayRow, RoutineDetail};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

use crate::amounts::Ask;
use crate::form::{at, choice, link_refusal, link_trackers};
use crate::{follow, mark, words};

/// What the routine's part needs from the app.
pub struct DetailSurroundings {
    pub store: Store,
    pub localization: Localization,
    pub toasts: Toasts,
    /// Asks what a +1 writes to the linked trackers (`R14`).
    pub ask: Ask,
    /// Opens the window that changes the routine's plan, with the routine's today (`R11`).
    pub edit: Rc<dyn Fn(Arc<RoutineView>, NaiveDate)>,
}

/// Fills `RoutineDetail` while a routine is open. Clones share the same state.
pub struct RoutineDetailPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for RoutineDetailPanel<W> {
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
    me: Option<Uuid>,
    view: Option<Arc<RoutineView>>,
    /// The routine's today, from its last 30 days.
    today: Option<NaiveDate>,
    days: Option<Arc<Vec<RoutineDay>>>,
    streak: Option<Arc<RoutineStreak>>,
    members: Option<Arc<ItemMembers>>,
    people: Option<Arc<PeopleDays>>,
    people_failed: bool,
    /// The picked day; today until another is picked.
    picked: Option<NaiveDate>,
    busy: bool,
    problem: Option<Key>,
    following: Vec<JoinHandle<()>>,
    /// The loops that depend on today; asked for again when it changes.
    ranged: Vec<JoinHandle<()>>,
    plus: Submission,
    undo: Submission,
    /// Who takes the next turns, followed while the routine has turns (`R6`).
    rotation: Option<Arc<RotationView>>,
    rotation_followed: bool,
    rotation_failed: bool,
    /// The turns picked for a swap.
    picked_turns: Vec<NaiveDate>,
    /// A choice of mode, rotation or order, or a swap, is on its way.
    shared_busy: bool,
    shared_problem: Option<Key>,
    /// The trackers each completion writes to (`R14`).
    linked: Option<Arc<Vec<LinkedTracker>>>,
    linked_failed: bool,
    /// The owner is choosing them: their own trackers, once read.
    link_editing: bool,
    link_choices: Option<Vec<(Item, bool)>>,
    link_choices_failed: bool,
    link_busy: bool,
    link_problem: Option<Key>,
}

impl<W> RoutineDetailPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> RoutineDetail<'a>: Global<'a, W>,
{
    /// Connects `RoutineDetail` in `window`.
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
        let model = window.global::<RoutineDetail<'_>>();
        let on = with.clone();
        model.on_picked(move |index| on(&|panel| panel.pick(index)));
        let on = with.clone();
        model.on_plus(move || on(&|panel| panel.plus()));
        let on = with.clone();
        model.on_undo(move || on(&|panel| panel.mark(false, Vec::new())));
        let on = with.clone();
        model.on_edit(move || on(&|panel| panel.edit()));
        let on = with.clone();
        model.on_mode_chosen(move |index| on(&|panel| panel.choose_mode(index)));
        let on = with.clone();
        model.on_rotation_chosen(move |index| on(&|panel| panel.choose_rotation(index)));
        let on = with.clone();
        model.on_moved_up(move |index| on(&|panel| panel.move_up(index)));
        let on = with.clone();
        model.on_turn_toggled(move |index| on(&|panel| panel.toggle_turn(index)));
        let on = with.clone();
        model.on_swap(move || on(&|panel| panel.swap()));
        let on = with.clone();
        model.on_link_edit(move || on(&|panel| panel.edit_links()));
        let on = with.clone();
        model.on_link_toggled(move |index, chosen| on(&|panel| panel.toggle_link(index, chosen)));
        let on = with.clone();
        model.on_link_save(move || on(&|panel| panel.save_links()));
        model.on_link_cancel(move || {
            with(&|panel| {
                {
                    let mut state = panel.inner.state.borrow_mut();
                    state.link_editing = false;
                    state.link_problem = None;
                }
                panel.show();
            });
        });
        panel
    }

    /// Whoever signed in is "Sen" among the people.
    pub fn entered(&self, me: Uuid) {
        self.inner.state.borrow_mut().me = Some(me);
    }

    /// The detail shows `routine` now, or no routine.
    pub fn show_routine(&self, routine: Option<Uuid>, editable: bool) {
        {
            let mut state = self.inner.state.borrow_mut();
            if state.id == routine && state.editable == editable {
                return;
            }
            let state = &mut *state;
            for handle in state.following.drain(..).chain(state.ranged.drain(..)) {
                handle.abort();
            }
            let me = state.me;
            *state = State {
                id: routine,
                editable,
                me,
                ..State::default()
            };
        }
        self.show();
        let Some(id) = routine else {
            return;
        };
        let store = &self.inner.around.store;
        let weak = Rc::downgrade(&self.inner);
        let view = follow(store, &routine::routine(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            if snapshot.data.is_some() {
                inner.state.borrow_mut().view = snapshot.data;
            }
            let panel = Self { inner };
            panel.follow_rotation();
            panel.show();
            true
        });
        let weak = Rc::downgrade(&self.inner);
        let linked = follow(store, &turns::linked(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            {
                let mut state = inner.state.borrow_mut();
                state.linked_failed = matches!(snapshot.status, Status::Failed(_));
                if snapshot.data.is_some() {
                    state.linked = snapshot.data;
                }
            }
            Self { inner }.show();
            true
        });
        let streak = self.follow_into(store, &routine::streak(id), |state, data| {
            state.streak = data;
        });
        let weak = Rc::downgrade(&self.inner);
        let members = follow(store, &routine::members(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            if snapshot.data.is_some() {
                inner.state.borrow_mut().members = snapshot.data;
            }
            let panel = Self { inner };
            panel.follow_people();
            panel.show();
            true
        });
        let weak = Rc::downgrade(&self.inner);
        let recent = follow(store, &routine::recent(id), move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            let today = snapshot
                .data
                .as_deref()
                .and_then(|days| routine::today_of(days))
                .map(|day| day.date);
            let moved = {
                let mut state = inner.state.borrow_mut();
                let moved = today.is_some() && today != state.today;
                if moved {
                    state.today = today;
                }
                moved
            };
            let panel = Self { inner };
            if moved {
                panel.follow_range();
            }
            panel.show();
            true
        });
        self.inner.state.borrow_mut().following.extend(
            [view, streak, members, recent, linked]
                .into_iter()
                .flatten(),
        );
    }

    /// Follows `query` while the routine is open, keeping the last answer.
    fn follow_into<T: client_core::state::Data>(
        &self,
        store: &Store,
        query: &client_core::state::Query<T>,
        put: impl Fn(&mut State, Option<Arc<T>>) + 'static,
    ) -> Option<JoinHandle<()>> {
        let weak = Rc::downgrade(&self.inner);
        follow(store, query, move |snapshot| {
            let Some(inner) = weak.upgrade() else {
                return false;
            };
            if snapshot.data.is_some() {
                put(&mut inner.state.borrow_mut(), snapshot.data);
            }
            Self { inner }.show();
            true
        })
    }

    /// The heat map's days, from today.
    fn follow_range(&self) {
        let (id, today) = {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.ranged.drain(..) {
                handle.abort();
            }
            let (Some(id), Some(today)) = (state.id, state.today) else {
                return;
            };
            (id, today)
        };
        let grid = Grid::ending(today, HEAT_WEEKS);
        let store = self.inner.around.store.clone();
        let days = self.follow_into(
            &store,
            &routine::days(id, grid.first, today),
            |state, data| {
                state.days = data;
            },
        );
        self.inner.state.borrow_mut().ranged.extend(days);
        self.follow_people();
    }

    /// Who did what in the last week, once the routine is known to be shared.
    fn follow_people(&self) {
        let (id, today) = {
            let state = self.inner.state.borrow();
            let shared = state
                .members
                .as_ref()
                .is_some_and(|members| members.members.len() > 1);
            let following = state.people.is_some() || state.people_failed;
            match (state.id, state.today) {
                (Some(id), Some(today)) if shared && !following => (id, today),
                _ => return,
            }
        };
        let from = today
            .checked_sub_days(Days::new(STRIP_DAYS as u64 - 1))
            .unwrap_or(today);
        let weak = Rc::downgrade(&self.inner);
        let people = follow(
            &self.inner.around.store,
            &routine::people(id, from, today),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.people_failed = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() {
                        state.people = snapshot.data;
                    }
                }
                Self { inner }.show();
                true
            },
        );
        self.inner.state.borrow_mut().ranged.extend(people);
    }

    /// Who takes the next turns, once the routine is known to have them.
    fn follow_rotation(&self) {
        let id = {
            let mut state = self.inner.state.borrow_mut();
            let turns = state.view.as_deref().is_some_and(|view| {
                routine::completion(view.completion_mode, view.rotation) == Completion::Turns
            });
            match state.id {
                Some(id) if turns && !state.rotation_followed => {
                    state.rotation_followed = true;
                    id
                }
                _ => return,
            }
        };
        let weak = Rc::downgrade(&self.inner);
        let rotation = follow(
            &self.inner.around.store,
            &turns::rotation(id),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.rotation_failed = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() {
                        state.rotation = snapshot.data;
                    }
                }
                Self { inner }.show();
                true
            },
        );
        self.inner.state.borrow_mut().following.extend(rotation);
    }

    fn grid(&self) -> Option<Grid> {
        let today = self.inner.state.borrow().today?;
        Some(Grid::ending(today, HEAT_WEEKS))
    }

    fn pick(&self, index: i32) {
        let Some(day) = self
            .grid()
            .and_then(|grid| grid.day(u32::try_from(index).ok()?))
        else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            state.picked = Some(day);
            state.problem = None;
        }
        self.show();
    }

    fn picked(&self) -> Option<NaiveDate> {
        let state = self.inner.state.borrow();
        state.picked.or(state.today)
    }

    /// +1 on the picked day, once the linked trackers' amounts are known.
    fn plus(&self) {
        let (Some(id), Some(date)) = (self.inner.state.borrow().id, self.picked()) else {
            return;
        };
        let weak = Rc::downgrade(&self.inner);
        (self.inner.around.ask)(
            id,
            Box::new(move |entries| {
                if let (Some(entries), Some(inner)) = (entries, weak.upgrade()) {
                    let panel = Self { inner };
                    // Still the same routine and day.
                    if panel.inner.state.borrow().id == Some(id) && panel.picked() == Some(date) {
                        panel.mark(true, entries);
                    }
                }
            }),
        );
    }

    /// +1 (with what it writes to the trackers) or "Geri al" on the picked day.
    fn mark(&self, plus: bool, entries: Vec<TrackerAmount>) {
        let (Some(id), Some(date)) = (self.inner.state.borrow().id, self.picked()) else {
            return;
        };
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            if state.busy {
                return;
            }
            state.busy = true;
            state.problem = None;
            std::mem::take(if plus {
                &mut state.plus
            } else {
                &mut state.undo
            })
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer = if plus {
                mark::plus(&store, &mut submission, id, date, entries).await
            } else {
                mark::undo(&store, &mut submission, id, date).await
            };
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                if state.id != Some(id) {
                    return;
                }
                state.busy = false;
                if let Err(error) = &answer {
                    tracing::warn!(area = "routines", code = ?error.failure, "a mark failed");
                    state.problem = Some(mark::problem(error));
                }
                *(if plus {
                    &mut state.plus
                } else {
                    &mut state.undo
                }) = submission;
            }
            Self { inner }.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a mark cannot be sent");
        }
    }

    // ---- The plan (`R11`) ----

    fn edit(&self) {
        let (view, today) = {
            let state = self.inner.state.borrow();
            (state.view.clone(), state.today)
        };
        if let (Some(view), Some(today)) = (view, today) {
            (self.inner.around.edit)(view, today);
        }
    }

    // ---- A shared routine (`R5`, `R5a`, `R6`) ----

    fn choose_mode(&self, index: i32) {
        let Some(chosen) = at(index).and_then(|index| COMPLETIONS.get(index).copied()) else {
            return;
        };
        let current = self
            .inner
            .state
            .borrow()
            .view
            .as_deref()
            .map(|view| routine::completion(view.completion_mode, view.rotation));
        if current != Some(chosen) {
            self.change(turns::choose(chosen));
        }
    }

    fn choose_rotation(&self, index: i32) {
        let Some(chosen) = at(index).and_then(|index| ROTATIONS.get(index).copied()) else {
            return;
        };
        let current = self
            .inner
            .state
            .borrow()
            .view
            .as_deref()
            .and_then(|view| view.rotation);
        if current != Some(chosen) {
            self.change(UpdateRoutineRequest {
                rotation: Some(Some(chosen)),
                ..UpdateRoutineRequest::default()
            });
        }
    }

    fn move_up(&self, index: i32) {
        let order = {
            let state = self.inner.state.borrow();
            let (Some(rotation), Some(index)) = (state.rotation.as_deref(), at(index)) else {
                return;
            };
            turns::moved_up(&rotation.members, index)
        };
        if let Some(order) = order {
            self.change(UpdateRoutineRequest {
                rotation_order: Some(order),
                ..UpdateRoutineRequest::default()
            });
        }
    }

    /// Sends a change of how the routine is completed; it counts from today (`R5a`).
    fn change(&self, request: UpdateRoutineRequest) {
        let Some(id) = self.start_shared() else {
            return;
        };
        let change = Change::patch(format!("/routines/{id}")).json(&request);
        let mutation =
            Mutation::new(change).affects([Topic::Item(id), Topic::Items, Topic::kind("routine")]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer: Result<RoutineView, ApiError> =
                store.submit(&mut Submission::default(), mutation).await;
            if let Some(inner) = weak.upgrade() {
                Self { inner }.shared_done(id, answer.map(drop), None);
            }
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a routine's mode cannot be sent");
        }
    }

    fn toggle_turn(&self, index: i32) {
        {
            let mut state = self.inner.state.borrow_mut();
            let Some(today) = state.today else {
                return;
            };
            let date = state.rotation.as_deref().and_then(|rotation| {
                upcoming(rotation, today)
                    .nth(at(index)?)
                    .map(|turn| turn.date)
            });
            if let Some(date) = date {
                turns::pick_turn(&mut state.picked_turns, date);
                state.shared_problem = None;
            }
        }
        self.show();
    }

    /// Swaps the two picked turns; only one's own, unless a manager (`R6`).
    fn swap(&self) {
        let picked = self.inner.state.borrow().picked_turns.clone();
        let [first, second] = picked[..] else {
            return;
        };
        let Some(id) = self.start_shared() else {
            return;
        };
        let change = Change::post(format!("/routines/{id}/rotation/swaps"))
            .json(&SwapRequest { first, second });
        let mutation = Mutation::new(change).affects([Topic::Item(id)]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer: Result<RotationView, ApiError> =
                store.submit(&mut Submission::default(), mutation).await;
            if let Some(inner) = weak.upgrade() {
                Self { inner }.shared_done(
                    id,
                    answer.map(drop),
                    Some(key!("routines.shared.swapped")),
                );
            }
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a swap cannot be sent");
        }
    }

    fn start_shared(&self) -> Option<Uuid> {
        let id = {
            let mut state = self.inner.state.borrow_mut();
            if state.shared_busy {
                return None;
            }
            state.shared_busy = true;
            state.shared_problem = None;
            state.id?
        };
        self.show();
        Some(id)
    }

    fn shared_done(&self, id: Uuid, answer: Result<(), ApiError>, done: Option<Key>) {
        {
            let mut state = self.inner.state.borrow_mut();
            if state.id != Some(id) {
                return;
            }
            state.shared_busy = false;
            match &answer {
                Ok(()) => state.picked_turns.clear(),
                Err(error) => {
                    tracing::warn!(area = "routines", code = ?error.failure, "a shared change failed");
                    state.shared_problem = Some(match error.failure {
                        Failure::Server(ErrorCode::Forbidden) if done.is_some() => {
                            key!("routines.shared.swapOwnOnly")
                        }
                        Failure::Server(ErrorCode::Forbidden) => key!("tasks.notAllowed"),
                        _ => key!("routines.saveFailed"),
                    });
                }
            }
        }
        // Turns may have begun.
        self.follow_rotation();
        if let (Ok(()), Some(done)) = (&answer, done) {
            self.inner
                .around
                .toasts
                .show(Toast::done(self.language().text(done)));
        }
        self.show();
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    // ---- Linked trackers (`R14`) ----

    /// The owner chooses the trackers: their own are read, the linked ones are chosen.
    fn edit_links(&self) {
        let me = {
            let mut state = self.inner.state.borrow_mut();
            state.link_editing = true;
            state.link_problem = None;
            state.link_choices = None;
            state.link_choices_failed = false;
            state.me
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let page: Option<Arc<Page<Item>>> = creation::once(&store, &turns::trackers()).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                if !state.link_editing {
                    return;
                }
                match page {
                    Some(page) => {
                        let linked: Vec<Uuid> = state
                            .linked
                            .iter()
                            .flat_map(|linked| linked.iter().map(|tracker| tracker.item.id))
                            .collect();
                        state.link_choices = Some(
                            turns::own_trackers(&page.items, me.unwrap_or_default())
                                .into_iter()
                                .map(|item| (item.clone(), linked.contains(&item.id)))
                                .collect(),
                        );
                    }
                    None => state.link_choices_failed = true,
                }
            }
            Self { inner }.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "the trackers cannot be read");
        }
    }

    fn toggle_link(&self, index: i32, chosen: bool) {
        if let Some(index) = at(index)
            && let Some(choice) = self
                .inner
                .state
                .borrow_mut()
                .link_choices
                .as_mut()
                .and_then(|choices| choices.get_mut(index))
        {
            choice.1 = chosen;
        }
        self.inner.state.borrow_mut().link_problem = None;
        self.show();
    }

    fn save_links(&self) {
        let (id, trackers) = {
            let mut state = self.inner.state.borrow_mut();
            let (Some(id), Some(choices)) = (state.id, state.link_choices.as_ref()) else {
                return;
            };
            if state.link_busy {
                return;
            }
            let trackers: Vec<Uuid> = choices
                .iter()
                .filter(|(_, chosen)| *chosen)
                .map(|(item, _)| item.id)
                .collect();
            state.link_busy = true;
            state.link_problem = None;
            (id, trackers)
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer = link_trackers(&store, id, trackers).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                if state.id != Some(id) {
                    return;
                }
                state.link_busy = false;
                match &answer {
                    Ok(_) => state.link_editing = false,
                    Err(error) => {
                        tracing::warn!(area = "routines", code = ?error.failure, "linking trackers failed");
                        state.link_problem = Some(link_refusal(error));
                    }
                }
            }
            Self { inner }.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "the trackers cannot be linked");
        }
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<RoutineDetail<'_>>();
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let state = self.inner.state.borrow();
        let (Some(view), Some(today)) = (state.view.as_deref(), state.today) else {
            model.set_shown(false);
            return;
        };
        let grid = Grid::ending(today, HEAT_WEEKS);
        let days = state.days.as_deref().map(Vec::as_slice).unwrap_or_default();
        let picked = state.picked.unwrap_or(today);
        let day = days.iter().find(|day| day.date == picked);
        let selected = (picked - grid.first).num_days();
        let live = routine::is_live(&view.item);
        let may = routine::may_mark(picked, today);
        model.set_cells(ModelRc::new(VecModel::from(words::heat(
            grid, days, locale,
        ))));
        model.set_months(ModelRc::new(VecModel::from(words::months(grid, language))));
        let weekdays: Vec<SharedString> = language
            .weekdays_from_monday()
            .iter()
            .enumerate()
            .map(|(index, name)| {
                if index % 2 == 0 {
                    (*name).into()
                } else {
                    SharedString::new()
                }
            })
            .collect();
        model.set_weekdays(ModelRc::new(VecModel::from(weekdays)));
        model.set_selected(i32::try_from(selected).unwrap_or(-1));
        model.set_day(
            if picked == today {
                language.text(key!("routines.today")).to_owned()
            } else {
                locale.day_with_weekday(picked)
            }
            .into(),
        );
        model.set_day_known(day.is_some());
        model.set_scheduled(day.is_some_and(|day| day.scheduled));
        model.set_done(day.map_or(0, |day| day.done));
        model.set_target(day.map_or(0, |day| day.target));
        model.set_markable(live && state.editable && may && day.is_some_and(|day| day.scheduled));
        model.set_too_old(!may && picked < today && day.is_some_and(|day| day.scheduled));
        model.set_busy(state.busy);
        model.set_problem(
            state
                .problem
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
        model.set_streak(words::streak_line(state.streak.as_deref(), language).into());
        model.set_pending(
            state
                .streak
                .as_deref()
                .is_some_and(|streak| streak.today_pending),
        );
        model.set_plan(
            routine::current_plan(&view.versions, today)
                .map(|version| words::plan_sentence(&version.rrule, language))
                .unwrap_or_default()
                .into(),
        );
        model.set_per_day(
            language
                .count(
                    key!("routines.targetPerDay"),
                    i64::from(view.daily_target),
                    &[],
                )
                .into(),
        );
        let start = locale.day_with_weekday(view.start_date);
        model.set_dates(
            match view.end_date {
                None => language.fill(key!("routines.dates"), &[("start", &start)]),
                Some(end) => language.fill(
                    key!("routines.datesWithEnd"),
                    &[("start", &start), ("end", &locale.day_with_weekday(end))],
                ),
            }
            .into(),
        );
        model.set_zone(
            language
                .fill(key!("routines.timezone"), &[("zone", &view.timezone)])
                .into(),
        );
        model.set_reminders(
            if view.reminder_times.is_empty() {
                language.text(key!("routines.noReminders")).to_owned()
            } else {
                view.reminder_times.join(", ")
            }
            .into(),
        );
        let members = state.members.as_deref();
        let shared = members.is_some_and(|members| members.members.len() > 1);
        model.set_shared(shared);
        model.set_mode(words::mode_line(view, language).into());
        model.set_people_failed(state.people_failed);
        let people: Vec<PeopleDayRow> = match (members, state.people.as_deref()) {
            (Some(members), Some(people)) if shared => {
                let order: Vec<Uuid> = members
                    .members
                    .iter()
                    .map(|member| member.user_id)
                    .collect();
                let name_of = |user: Uuid| {
                    if Some(user) == state.me {
                        language.text(key!("routines.shared.you")).to_owned()
                    } else {
                        members
                            .members
                            .iter()
                            .find(|member| member.user_id == user)
                            .map_or_else(
                                || language.text(key!("routines.shared.former")).to_owned(),
                                |member| member.display_name.clone(),
                            )
                    }
                };
                let each = routine::completion(view.completion_mode, view.rotation)
                    == routine::Completion::Individual;
                (0..STRIP_DAYS as u64)
                    .filter_map(|back| today.checked_sub_days(Days::new(back)))
                    .filter(|date| *date >= view.start_date)
                    .map(|date| {
                        let lines: Vec<String> = routine::lines_on(people, date, &order)
                            .iter()
                            .map(|line| {
                                let name = name_of(line.user);
                                let done = line.done.to_string();
                                if each && line.responsible {
                                    language.fill(
                                        key!("routines.shared.lineOfTarget"),
                                        &[
                                            ("name", &name),
                                            ("done", &done),
                                            ("target", &view.daily_target.to_string()),
                                        ],
                                    )
                                } else {
                                    language.fill(
                                        key!("routines.shared.line"),
                                        &[("name", &name), ("done", &done)],
                                    )
                                }
                            })
                            .collect();
                        PeopleDayRow {
                            day: if date == today {
                                language.text(key!("routines.today")).into()
                            } else {
                                locale.day_with_weekday(date).into()
                            },
                            lines: lines.join(" · ").into(),
                        }
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        model.set_people(ModelRc::new(VecModel::from(people)));
        self.show_settings(&model, &state, view, today);
        model.set_shown(true);
    }

    /// The plan's next days, the shared routine's choices and turns, and the linked trackers.
    fn show_settings(
        &self,
        model: &RoutineDetail<'_>,
        state: &State,
        view: &RoutineView,
        today: NaiveDate,
    ) {
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let members = state.members.as_deref();
        let live = routine::is_live(&view.item);
        let manage = live && state.editable && members.is_some_and(|members| members.can_manage);
        let shared = members.is_some_and(|members| members.members.len() > 1);
        model.set_manage(manage);
        model.set_next(ModelRc::new(VecModel::from(words::next_days(
            &Draft::of(view, today).next(today),
            today,
            locale,
        ))));
        let completion = routine::completion(view.completion_mode, view.rotation);
        let has_turns = completion == Completion::Turns;
        model.set_manage_shared(manage && shared);
        model.set_turns(shared && has_turns);
        let modes: Vec<Choice> = COMPLETIONS
            .iter()
            .map(|mode| {
                let text = words::completion_text(*mode, view.daily_target, language);
                choice(&text, "", *mode == completion)
            })
            .collect();
        model.set_modes(ModelRc::new(VecModel::from(modes)));
        let rotations: Vec<Choice> = ROTATIONS
            .iter()
            .map(|rotation| {
                let text = language.text(match rotation {
                    client_core::contracts::routines::RoutineRotation::Weekly => {
                        key!("routines.shared.rotations.weekly")
                    }
                    _ => key!("routines.shared.rotations.every_occurrence"),
                });
                choice(text, "", view.rotation == Some(*rotation))
            })
            .collect();
        model.set_rotations(ModelRc::new(VecModel::from(rotations)));
        model.set_mode_applies(
            words::applies(
                view.start_date.max(today),
                today,
                locale,
                key!("routines.shared.appliesToday"),
                key!("routines.shared.appliesFrom"),
            )
            .into(),
        );
        let name_of = |user: Uuid| -> String {
            if Some(user) == state.me {
                language.text(key!("routines.shared.you")).to_owned()
            } else {
                members
                    .and_then(|members| {
                        members.members.iter().find(|member| member.user_id == user)
                    })
                    .map_or_else(
                        || language.text(key!("routines.shared.former")).to_owned(),
                        |member| member.display_name.clone(),
                    )
            }
        };
        let rotation = state.rotation.as_deref().filter(|_| has_turns);
        let order: Vec<SharedString> = rotation
            .map(|rotation| {
                rotation
                    .members
                    .iter()
                    .map(|user| name_of(*user).into())
                    .collect()
            })
            .unwrap_or_default();
        model.set_order(ModelRc::new(VecModel::from(order)));
        let turns: Vec<Choice> = rotation
            .map(|rotation| {
                upcoming(rotation, today)
                    .map(|turn| {
                        let day = if turn.date == today {
                            language.text(key!("routines.today")).to_owned()
                        } else {
                            locale.day_with_weekday(turn.date)
                        };
                        let text = language.fill(
                            key!("routines.shared.turn"),
                            &[("day", &day), ("name", &name_of(turn.user_id))],
                        );
                        choice(&text, "", state.picked_turns.contains(&turn.date))
                    })
                    .collect()
            })
            .unwrap_or_default();
        model.set_upcoming(ModelRc::new(VecModel::from(turns)));
        model.set_picked_turns(i32::try_from(state.picked_turns.len()).unwrap_or(0));
        model.set_turns_failed(has_turns && state.rotation_failed);
        model.set_shared_busy(state.shared_busy);
        model.set_shared_problem(
            state
                .shared_problem
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
        let linked: Vec<SharedString> = state
            .linked
            .iter()
            .flat_map(|linked| linked.iter())
            .map(|tracker| {
                language
                    .fill(
                        key!("routines.amounts.field"),
                        &[("title", &tracker.item.title), ("unit", &tracker.unit)],
                    )
                    .into()
            })
            .collect();
        model.set_linked(ModelRc::new(VecModel::from(linked)));
        model.set_linked_failed(state.linked_failed);
        model.set_link_owner(
            live && state.editable && state.me.is_some_and(|me| turns::owns(&view.item, me)),
        );
        model.set_link_editing(state.link_editing);
        let choices: Vec<Choice> = state
            .link_choices
            .iter()
            .flatten()
            .map(|(item, chosen)| choice(&item.title, "", *chosen))
            .collect();
        let note = if state.link_choices_failed {
            language.text(key!("routines.linked.loadFailed"))
        } else if state.link_choices.is_none() {
            language.text(key!("common.loading"))
        } else if choices.is_empty() {
            language.text(key!("routines.linked.none"))
        } else {
            ""
        };
        model.set_link_choices(ModelRc::new(VecModel::from(choices)));
        model.set_link_note(note.into());
        model.set_link_busy(state.link_busy);
        model.set_link_problem(
            state
                .link_problem
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
    }
}

/// The next turns, from today on.
fn upcoming(
    rotation: &RotationView,
    today: NaiveDate,
) -> impl Iterator<Item = &client_core::contracts::routines::AssignmentView> {
    rotation
        .assignments
        .iter()
        .filter(move |turn| turn.date >= today)
        .take(TURNS_SHOWN)
}
