//! The new goal wizard (T8.5.6, PRD `D1`, `D8`, `UX2`, `UX11`): `ui/slint/features/goals/
//! goal-form.slint`. Each step is checked when "İleri" is pressed; what is wrong is said next to
//! its field. What is checked and sent is [`client_core::goal::form`].
//!
//! The goal is created, then tagged, then each chosen object is linked to it. Only the user's own
//! objects nobody else sees are offered, so a link needs no warning (`D8` K1); one that fails
//! anyway leaves the goal and is said.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Datelike, NaiveDate};
use client_core::api::{ApiError, Change, Submission};
use client_core::clock::Clock;
use client_core::contracts::goals::Goal;
use client_core::contracts::items::Item;
use client_core::contracts::items::Tag;
use client_core::contracts::page::Page;
use client_core::creation;
use client_core::goal::form::{Draft, PickKind, Problem, Step, matching, offered};
use client_core::goal::{self, DatesProblem};
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::state::{Mutation, Status, Store, Topic};
use client_core::tags;
use client_ui::goals::{Choice, Day, GoalPicked, NewGoal};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

use crate::{follow, today, whole};

/// What the wizard needs from the app.
pub struct FormSurroundings {
    pub store: Store,
    pub localization: Localization,
    pub clock: Arc<dyn Clock>,
    pub toasts: Toasts,
    /// Opens the new goal in the detail panel.
    pub open: Rc<dyn Fn(Uuid)>,
}

/// Fills `NewGoal` and answers it. Clones share the same state.
pub struct GoalFormPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for GoalFormPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: FormSurroundings,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    draft: Draft,
    problems: Vec<Problem>,
    step: Option<Step>,
    search: String,
    /// The objects of the step at hand, once read.
    offered: Option<Arc<Page<Item>>>,
    offered_failed: bool,
    following: Option<JoinHandle<()>>,
    /// The user's tags, and whether each is chosen.
    tags: Vec<(Tag, bool)>,
    busy: bool,
    failed: bool,
    submission: Submission,
}

impl<W> GoalFormPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> NewGoal<'a>: Global<'a, W>,
{
    /// Connects `NewGoal` in `window`.
    pub fn attach(window: &W, around: FormSurroundings) -> Self {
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
        let model = window.global::<NewGoal<'_>>();
        let on = with.clone();
        model.on_begin(move || on(&|panel| panel.begin()));
        let on = with.clone();
        model.on_text_edited(move |title, description| {
            on(&|panel| {
                panel.edit(|draft| {
                    title.as_str().clone_into(&mut draft.title);
                    description.as_str().clone_into(&mut draft.description);
                });
            });
        });
        let on = with.clone();
        model.on_dates_edited(move |start, end| {
            on(&|panel| {
                panel.edit(|draft| {
                    draft.start = date_of(&start);
                    draft.end = date_of(&end);
                });
            });
        });
        let on = with.clone();
        model.on_searched(move |text| {
            on(&|panel| {
                text.as_str()
                    .clone_into(&mut panel.inner.state.borrow_mut().search);
                panel.show();
            });
        });
        let on = with.clone();
        model.on_pick_toggled(move |index, _| on(&|panel| panel.toggle_pick(index)));
        let on = with.clone();
        model.on_tag_toggled(move |index, chosen| {
            on(&|panel| {
                if let Ok(index) = usize::try_from(index)
                    && let Some(tag) = panel.inner.state.borrow_mut().tags.get_mut(index)
                {
                    tag.1 = chosen;
                }
                panel.show();
            });
        });
        let on = with.clone();
        model.on_moved(move |step| on(&|panel| panel.moved(step)));
        let checking = Rc::new(with.clone());
        model.on_check(move |step| {
            let allowed = std::cell::Cell::new(false);
            checking(&|panel| allowed.set(panel.check(step)));
            allowed.get()
        });
        model.on_create(move || with(&|panel| panel.create()));
        panel
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    /// The window opened: an empty goal starting today, and the user's tags.
    fn begin(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            if let Some(handle) = state.following.take() {
                handle.abort();
            }
            let tags = std::mem::take(&mut state.tags);
            *state = State {
                draft: Draft::new(today(self.inner.around.clock.as_ref())),
                step: Some(Step::Text),
                tags: tags.into_iter().map(|(tag, _)| (tag, false)).collect(),
                ..State::default()
            };
        }
        if let Some(window) = self.inner.window.upgrade() {
            let model = window.global::<NewGoal<'_>>();
            model.set_step(0);
            model.set_title(SharedString::new());
            model.set_description(SharedString::new());
            model.set_search(SharedString::new());
        }
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let own = creation::once(&store, &tags::tags()).await;
            let (Some(own), Some(inner)) = (own, weak.upgrade()) else {
                return;
            };
            inner.state.borrow_mut().tags = own.iter().cloned().map(|tag| (tag, false)).collect();
            Self { inner }.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "the tags cannot be read");
        }
    }

    fn edit(&self, change: impl FnOnce(&mut Draft)) {
        {
            let mut state = self.inner.state.borrow_mut();
            change(&mut state.draft);
            // A problem said stays only while it is still there.
            if !state.problems.is_empty() {
                state.problems = state.draft.check(Step::Review);
            }
        }
        self.show();
    }

    /// The wizard is on `step` now: a pick step reads the user's objects of its kind.
    fn moved(&self, step: i32) {
        let step = usize::try_from(step).ok().and_then(Step::at);
        {
            let mut state = self.inner.state.borrow_mut();
            if state.step == step {
                return;
            }
            state.step = step;
            state.search.clear();
            state.offered = None;
            state.offered_failed = false;
            if let Some(handle) = state.following.take() {
                handle.abort();
            }
        }
        if let Some(window) = self.inner.window.upgrade() {
            window
                .global::<NewGoal<'_>>()
                .set_search(SharedString::new());
        }
        if let Some(Step::Pick(kind)) = step {
            let weak = Rc::downgrade(&self.inner);
            let following = follow(&self.inner.around.store, &offered(kind), move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.offered_failed = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() {
                        state.offered = snapshot.data;
                    }
                }
                Self { inner }.show();
                true
            });
            self.inner.state.borrow_mut().following = following;
        }
        self.show();
    }

    /// The objects of the step at hand that match the search.
    fn shown_picks(state: &State) -> Vec<Item> {
        state
            .offered
            .as_ref()
            .map(|page| {
                matching(&page.items, &state.search)
                    .into_iter()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn toggle_pick(&self, index: i32) {
        {
            let mut state = self.inner.state.borrow_mut();
            let Some(Step::Pick(kind)) = state.step else {
                return;
            };
            let shown = Self::shown_picks(&state);
            let Some(item) = usize::try_from(index)
                .ok()
                .and_then(|index| shown.get(index))
            else {
                return;
            };
            state.draft.toggle(kind, item);
        }
        self.show();
    }

    /// May the wizard leave `step`? On the review, may it create. If not, it goes back to the
    /// first step with a problem.
    fn check(&self, step: i32) -> bool {
        let Some(step) = usize::try_from(step).ok().and_then(Step::at) else {
            return false;
        };
        let problems = self.inner.state.borrow().draft.check(step);
        let back = problems.first().map(|problem| problem.step());
        self.inner.state.borrow_mut().problems = problems;
        if let (Some(back), Some(window)) = (back, self.inner.window.upgrade()) {
            window.global::<NewGoal<'_>>().set_step(whole(back.index()));
        }
        self.show();
        back.is_none()
    }

    /// Creates the goal, then tags it and links what was chosen.
    fn create(&self) {
        let (request, links, tags, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            if state.busy || !state.draft.check(Step::Review).is_empty() {
                return;
            }
            state.busy = true;
            state.failed = false;
            let tags: Vec<Uuid> = state
                .tags
                .iter()
                .filter(|(_, chosen)| *chosen)
                .map(|(tag, _)| tag.id)
                .collect();
            (
                state.draft.request(),
                state.draft.links(),
                tags,
                std::mem::take(&mut state.submission),
            )
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let mutation = Mutation::new(Change::post("/goals").json(&request))
                .affects([Topic::kind("goal"), Topic::Items]);
            let answer: Result<Goal, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            let goal = match answer {
                Ok(goal) => goal,
                Err(error) => {
                    tracing::warn!(area = "goals", code = ?error.failure, "creating a goal failed");
                    let mut state = panel.inner.state.borrow_mut();
                    state.busy = false;
                    state.failed = true;
                    state.submission = submission;
                    drop(state);
                    panel.show();
                    return;
                }
            };
            let id = goal.item.id;
            if let Err(error) = creation::tag(&store, id, tags).await {
                tracing::warn!(area = "goals", code = ?error.failure, "tagging a goal failed");
            }
            let mut failed = false;
            for item in links {
                let mut each = Submission::default();
                let linked: Result<Goal, ApiError> =
                    store.submit(&mut each, goal::link(id, item)).await;
                if let Err(error) = linked {
                    tracing::warn!(area = "goals", code = ?error.failure, "linking to a new goal failed");
                    failed = true;
                }
            }
            {
                let mut state = panel.inner.state.borrow_mut();
                state.busy = false;
                state.submission = Submission::default();
            }
            if failed {
                let language = panel.language();
                panel
                    .inner
                    .around
                    .toasts
                    .show(Toast::failed(language.text(key!("goals.linksFailed"))));
            }
            if let Some(window) = panel.inner.window.upgrade() {
                window.global::<NewGoal<'_>>().set_open(false);
            }
            (panel.inner.around.open)(id);
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "a goal cannot be created");
        }
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.language();
        let state = self.inner.state.borrow();
        let model = window.global::<NewGoal<'_>>();
        let problem = |wanted: &dyn Fn(Problem) -> bool| -> SharedString {
            state
                .problems
                .iter()
                .find(|problem| wanted(**problem))
                .map(|problem| language.text(problem_text(*problem)))
                .unwrap_or_default()
                .into()
        };
        model.set_title_error(problem(&|problem| problem == Problem::NoTitle));
        model.set_start_error(problem(&|problem| {
            problem == Problem::Dates(DatesProblem::StartMissing)
        }));
        model.set_end_error(problem(&|problem| {
            matches!(
                problem,
                Problem::Dates(DatesProblem::EndMissing | DatesProblem::EndBeforeStart)
            )
        }));
        model.set_start(day_of(state.draft.start));
        model.set_end(day_of(state.draft.end));
        let kind = match state.step {
            Some(Step::Pick(kind)) => Some(kind),
            _ => None,
        };
        let shown = Self::shown_picks(&state);
        let picks: Vec<Choice> = shown
            .iter()
            .map(|item| Choice {
                text: item.title.as_str().into(),
                chosen: state.draft.is_picked(item.id),
                ..Choice::default()
            })
            .collect();
        model.set_picks(ModelRc::new(VecModel::from(picks)));
        model.set_search_label(
            kind.map(|kind| language.text(search_label(kind)))
                .unwrap_or_default()
                .into(),
        );
        let note = match kind {
            Some(_) if state.offered_failed && state.offered.is_none() => {
                language.text(key!("goals.pickFailed"))
            }
            Some(_) if state.offered.is_none() => language.text(key!("common.loading")),
            Some(kind)
                if state
                    .offered
                    .as_ref()
                    .is_some_and(|page| page.items.is_empty()) =>
            {
                language.text(none_text(kind))
            }
            _ => "",
        };
        model.set_picks_note(note.into());
        let picked: Vec<GoalPicked> = PickKind::ALL
            .iter()
            .map(|kind| {
                let titles = state.draft.picked(*kind);
                GoalPicked {
                    name: language.text(step_name(*kind)).into(),
                    text: if titles.is_empty() {
                        language.text(key!("goals.nothingPicked")).into()
                    } else {
                        titles.join(", ").into()
                    },
                }
            })
            .collect();
        model.set_picked(ModelRc::new(VecModel::from(picked)));
        let tags: Vec<Choice> = state
            .tags
            .iter()
            .map(|(tag, chosen)| Choice {
                text: tag.name.as_str().into(),
                chosen: *chosen,
                ..Choice::default()
            })
            .collect();
        model.set_tags(ModelRc::new(VecModel::from(tags)));
        model.set_busy(state.busy);
        model.set_failed(state.failed);
    }
}

fn problem_text(problem: Problem) -> Key {
    match problem {
        Problem::NoTitle
        | Problem::Dates(DatesProblem::StartMissing | DatesProblem::EndMissing) => {
            key!("goals.errors.required")
        }
        Problem::Dates(DatesProblem::EndBeforeStart) => key!("goals.errors.endBeforeStart"),
    }
}

fn step_name(kind: PickKind) -> Key {
    match kind {
        PickKind::Task => key!("goals.steps.task"),
        PickKind::Routine => key!("goals.steps.routine"),
        PickKind::Tracker => key!("goals.steps.tracker"),
    }
}

fn search_label(kind: PickKind) -> Key {
    match kind {
        PickKind::Task => key!("goals.pickSearch.task"),
        PickKind::Routine => key!("goals.pickSearch.routine"),
        PickKind::Tracker => key!("goals.pickSearch.tracker"),
    }
}

fn none_text(kind: PickKind) -> Key {
    match kind {
        PickKind::Task => key!("goals.noPicks.task"),
        PickKind::Routine => key!("goals.noPicks.routine"),
        PickKind::Tracker => key!("goals.noPicks.tracker"),
    }
}

pub(crate) fn date_of(day: &Day) -> Option<NaiveDate> {
    let part = |value| u32::try_from(value).ok();
    NaiveDate::from_ymd_opt(day.year, part(day.month)?, part(day.day)?).filter(|_| day.year > 0)
}

pub(crate) fn day_of(date: Option<NaiveDate>) -> Day {
    let part = |value: u32| i32::try_from(value).unwrap_or_default();
    date.map_or_else(Day::default, |date| Day {
        year: date.year(),
        month: part(date.month()),
        day: part(date.day()),
    })
}
