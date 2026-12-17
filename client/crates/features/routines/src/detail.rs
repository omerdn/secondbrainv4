//! A routine's own part of the detail panel (T8.5.3): the heat map of the last weeks (`R8`), where
//! a day is picked and marked (`R4`, `R7`), the streak (`R9`, `R10`), who did what on a shared
//! routine (`R5`) and the plan. The part is `ui/slint/features/routines/routine-detail.slint`.
//!
//! The routine's today is the last day the server gives without a range; the heat map's days are
//! asked for from there. Only the last 3 days offer a +1, and the server decides: a refusal is said
//! under the buttons.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Days, NaiveDate};
use client_core::api::Submission;
use client_core::charts::Grid;
use client_core::contracts::items::ItemMembers;
use client_core::contracts::routines::{PeopleDays, RoutineDay, RoutineStreak, RoutineView};
use client_core::i18n::{Key, Localization};
use client_core::key;
use client_core::routine::{self, HEAT_WEEKS, STRIP_DAYS};
use client_core::state::{Status, Store};
use client_ui::routines::{PeopleDayRow, RoutineDetail};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

use crate::{follow, mark, words};

/// What the routine's part needs from the app.
pub struct DetailSurroundings {
    pub store: Store,
    pub localization: Localization,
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
        model.on_plus(move || on(&|panel| panel.mark(true)));
        model.on_undo(move || with(&|panel| panel.mark(false)));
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
        let view = self.follow_into(store, &routine::routine(id), |state, data| {
            state.view = data;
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
        self.inner
            .state
            .borrow_mut()
            .following
            .extend([view, streak, members, recent].into_iter().flatten());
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

    /// +1 or "Geri al" on the picked day.
    fn mark(&self, plus: bool) {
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
                mark::plus(&store, &mut submission, id, date).await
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
        model.set_shown(true);
    }
}
