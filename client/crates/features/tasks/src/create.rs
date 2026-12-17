//! Creating a task (T8.5.2, PRD `G1`, `G2`, `D12`, `V7`, `UX2`, `UX11`). The window is
//! `ui/slint/features/tasks/new-task.slint`; what it checks is [`client_core::task`].
//!
//! - "İleri" checks the step it leaves; what is missing is said next to its field. The review
//!   checks everything again and goes back to the first step with a problem.
//! - The task is created with its steps and dates; its tags follow. A goal is linked after: if
//!   the goal's members would see more, the warning comes first (`V7`). Cancelling it, or a link
//!   that fails, leaves the task as it is and says so.
//! - The new task opens in the detail, unless "Bir tane daha ekle" keeps the window for another.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Datelike, NaiveDate};
use client_core::api::{ApiError, Change, Nothing, Submission};
use client_core::clock::Clock;
use client_core::contracts::access::{AccessPreview, PreviewRequest};
use client_core::contracts::items::{Item, Tag};
use client_core::contracts::page::Page;
use client_core::contracts::tasks::TaskView;
use client_core::i18n::{Language, Localization};
use client_core::key;
use client_core::state::{Data, Mutation, Query, Status, Store, Topic};
use client_core::tags;
use client_core::task::{self, Draft, Problem};
use client_ui::tasks::{Choice, Day, GoalWarned, NewTask};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Global, Image, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

/// The steps of the window: the text, the steps, the plans and the review.
const STEPS: usize = 4;

/// What creating a task needs from the app.
pub struct CreateSurroundings {
    pub store: Store,
    pub localization: Localization,
    pub clock: Arc<dyn Clock>,
    pub toasts: Toasts,
    /// Opens the new task in the detail.
    pub open: Rc<dyn Fn(Uuid)>,
}

/// Fills `NewTask` and answers it. Clones share the same state.
pub struct NewTaskPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for NewTaskPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: CreateSurroundings,
    /// Who is signed in.
    me: Cell<Option<Uuid>>,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    draft: Draft,
    /// The goals offered, in the order of the list after "Hedefsiz".
    goals: Vec<(Uuid, String)>,
    goals_failed: bool,
    goal: Option<Uuid>,
    /// The user's own tags, and whether each is chosen.
    tags: Vec<(Tag, bool)>,
    /// What is shown next to the fields.
    problems: Vec<Problem>,
    busy: bool,
    failed: bool,
    /// Kept while the window is, so a retry is the same request.
    creating: Submission,
    /// Each opening counts, so that an answer for an older one is left.
    opening: u64,
    /// The task waiting for the goal warning, and the goal.
    linking: Option<Linking>,
}

#[derive(Clone)]
struct Linking {
    task: Uuid,
    goal: Uuid,
    /// Opened afterwards.
    open: bool,
}

impl<W> NewTaskPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> NewTask<'a>: Global<'a, W>,
{
    /// Connects `NewTask` in `window`.
    pub fn attach(window: &W, around: CreateSurroundings) -> Self {
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                me: Cell::new(None),
                state: RefCell::default(),
            }),
        };
        let weak = Rc::downgrade(&panel.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let model = window.global::<NewTask<'_>>();
        let on = with.clone();
        model.on_begin(move || on(&|panel| panel.begin()));
        let on = with.clone();
        model.on_text_edited(move |title, description| {
            on(&|panel| {
                panel.edit(|draft| {
                    draft.title = title.to_string();
                    draft.description = description.to_string();
                })
            });
        });
        let on = with.clone();
        model.on_step_edited(move |index, text| {
            on(&|panel| {
                panel.edit(|draft| {
                    if let Some(step) = at(index).and_then(|index| draft.steps.get_mut(index)) {
                        *step = text.to_string();
                    }
                });
            });
        });
        let on = with.clone();
        model.on_step_added(move || {
            on(&|panel| {
                panel.edit(|draft| draft.steps.push(String::new()));
                panel.show_steps();
            });
        });
        let on = with.clone();
        model.on_step_removed(move |index| {
            on(&|panel| {
                panel.edit(|draft| {
                    if let Some(index) = at(index).filter(|index| *index < draft.steps.len()) {
                        draft.steps.remove(index);
                    }
                    if draft.steps.is_empty() {
                        draft.steps.push(String::new());
                    }
                });
                panel.show_steps();
            });
        });
        let on = with.clone();
        model.on_step_moved(move |index, by| {
            on(&|panel| {
                panel.edit(|draft| {
                    if let Some(index) = at(index) {
                        task::move_row(&mut draft.steps, index, by);
                    }
                });
                panel.show_steps();
            });
        });
        let on = with.clone();
        model.on_dates_edited(move |start, due| {
            on(&|panel| {
                panel.edit(|draft| {
                    draft.start = date_of(&start);
                    draft.due = date_of(&due);
                });
            });
        });
        let on = with.clone();
        model.on_quick_chosen(move |index| on(&|panel| panel.quick(index)));
        let on = with.clone();
        model.on_goal_chosen(move |index| on(&|panel| panel.choose_goal(index)));
        let on = with.clone();
        model.on_tag_toggled(move |index, chosen| on(&|panel| panel.toggle_tag(index, chosen)));
        let weak = Rc::downgrade(&panel.inner);
        model.on_check(move |step| {
            weak.upgrade()
                .is_some_and(|inner| Self { inner }.check(step))
        });
        let on = with.clone();
        model.on_create(move || on(&|panel| panel.create()));
        let on = with.clone();
        model.on_warning_confirmed(move || on(&|panel| panel.link()));
        model.on_warning_cancelled(move || with(&|panel| panel.skip_link()));
        panel
    }

    /// Whoever signed in; the goals offered are theirs or ones they may link to (`D8`).
    pub fn entered(&self, me: Uuid) {
        self.inner.me.set(Some(me));
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    fn today(&self) -> NaiveDate {
        self.inner
            .around
            .clock
            .now()
            .with_timezone(&chrono::Local)
            .date_naive()
    }

    fn model(&self, set: impl FnOnce(&NewTask<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            set(&window.global::<NewTask<'_>>());
        }
    }

    /// The window opened: everything starts empty.
    fn begin(&self) {
        let opening = {
            let mut state = self.inner.state.borrow_mut();
            let opening = state.opening + 1;
            *state = State {
                opening,
                ..State::default()
            };
            state.draft.steps.push(String::new());
            opening
        };
        let language = self.language();
        let quick: Vec<SharedString> = task::quick_due(self.today())
            .into_iter()
            .enumerate()
            .map(|(index, _)| {
                SharedString::from(language.text(match index {
                    0 => key!("tasks.quickDue.today"),
                    1 => key!("tasks.quickDue.tomorrow"),
                    _ => key!("tasks.quickDue.weekend"),
                }))
            })
            .collect();
        self.model(|model| {
            model.set_step(0);
            model.set_title("".into());
            model.set_description("".into());
            model.set_start(Day::default());
            model.set_due(Day::default());
            model.set_another(false);
            model.set_quick(ModelRc::new(VecModel::from(quick)));
        });
        self.show();
        self.show_steps();
        self.load(opening);
    }

    /// The goals it may go to and the user's tags; the window does not wait for them.
    fn load(&self, opening: u64) {
        let store = self.inner.around.store.clone();
        let me = self.inner.me.get();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let goals = offered(&store, me).await;
            let own_tags = once(&store, &tags::tags()).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                if state.opening != opening {
                    return;
                }
                match goals {
                    Some(goals) => state.goals = goals,
                    None => state.goals_failed = true,
                }
                if let Some(own) = own_tags {
                    state.tags = own
                        .iter()
                        .filter(|tag| tag.team_id.is_none())
                        .map(|tag| (tag.clone(), false))
                        .collect();
                }
            }
            Self { inner }.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "the goals cannot be read");
        }
    }

    /// Changes what is typed; a problem goes once it is fixed.
    fn edit(&self, change: impl FnOnce(&mut Draft)) {
        {
            let mut state = self.inner.state.borrow_mut();
            change(&mut state.draft);
            let draft = state.draft.clone();
            state.problems.retain(|problem| match problem {
                Problem::NoTitle => draft.text_problem().is_some(),
                Problem::NoStep => draft.steps_problem().is_some(),
                Problem::DueBeforeStart => draft.dates_problem().is_some(),
            });
            state.failed = false;
        }
        self.show();
    }

    fn quick(&self, index: i32) {
        let Some(day) =
            at(index).and_then(|index| task::quick_due(self.today()).get(index).copied())
        else {
            return;
        };
        self.edit(|draft| draft.due = Some(day));
        self.model(|model| model.set_due(day_of(Some(day))));
    }

    fn choose_goal(&self, index: i32) {
        {
            let mut state = self.inner.state.borrow_mut();
            // The first is "Hedefsiz".
            state.goal = at(index)
                .and_then(|index| index.checked_sub(1))
                .and_then(|index| state.goals.get(index))
                .map(|(id, _)| *id);
        }
        self.show();
    }

    fn toggle_tag(&self, index: i32, chosen: bool) {
        if let Some(index) = at(index) {
            let mut state = self.inner.state.borrow_mut();
            if let Some(tag) = state.tags.get_mut(index) {
                tag.1 = chosen;
            }
        }
        self.show();
    }

    /// May the window leave `step`? The review checks all and goes back to the first problem.
    fn check(&self, step: i32) -> bool {
        let Some(step) = at(step) else {
            return false;
        };
        let (passes, back) = {
            let mut state = self.inner.state.borrow_mut();
            let draft = &state.draft;
            let problems: Vec<Problem> = if step + 1 >= STEPS {
                [
                    draft.text_problem(),
                    draft.steps_problem(),
                    draft.dates_problem(),
                ]
                .into_iter()
                .flatten()
                .collect()
            } else {
                match step {
                    0 => draft.text_problem(),
                    1 => draft.steps_problem(),
                    _ => draft.dates_problem(),
                }
                .into_iter()
                .collect()
            };
            let back = if step + 1 >= STEPS {
                draft.first_problem().map(|(back, _)| back)
            } else {
                None
            };
            let passes = problems.is_empty();
            state.problems = problems;
            (passes, back)
        };
        self.show();
        if let Some(back) = back {
            self.model(|model| model.set_step(whole(back)));
        }
        passes
    }

    /// Creates the task with its steps and dates, then gives it its tags and its goal.
    fn create(&self) {
        let (request, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            if state.busy || state.draft.first_problem().is_some() {
                return;
            }
            state.busy = true;
            state.failed = false;
            (state.draft.request(), std::mem::take(&mut state.creating))
        };
        self.show();
        let mutation = Mutation::new(Change::post("/tasks").json(&request)).affects([
            Topic::Items,
            Topic::kind("task"),
            Topic::Board,
        ]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let answer: Result<TaskView, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            match answer {
                Ok(created) => panel.created(&created),
                Err(error) => {
                    tracing::warn!(area = "tasks", code = ?error.failure, "creating a task failed");
                    let mut state = panel.inner.state.borrow_mut();
                    state.busy = false;
                    state.failed = true;
                    state.creating = submission;
                    drop(state);
                    panel.show();
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "a task cannot be created");
        }
    }

    fn created(&self, created: &TaskView) {
        let id = created.item.id;
        let title = created.item.title.clone();
        let another = self
            .inner
            .window
            .upgrade()
            .is_some_and(|window| window.global::<NewTask<'_>>().get_another());
        let (tags, goal) = {
            let state = self.inner.state.borrow();
            let tags: Vec<Uuid> = state
                .tags
                .iter()
                .filter(|(_, chosen)| *chosen)
                .map(|(tag, _)| tag.id)
                .collect();
            (tags, state.goal)
        };
        self.tag(id, tags);
        self.inner.around.toasts.show(Toast::done(
            self.language()
                .fill(key!("tasks.created"), &[("title", &title)]),
        ));
        if another {
            // A new, empty window; the tags and goals stay as they were read.
            let (goals, own_tags) = {
                let state = self.inner.state.borrow();
                (state.goals.clone(), state.tags.clone())
            };
            self.begin();
            let mut state = self.inner.state.borrow_mut();
            state.goals = goals;
            state.tags = own_tags.into_iter().map(|(tag, _)| (tag, false)).collect();
            drop(state);
            self.show();
        } else {
            self.inner.state.borrow_mut().busy = false;
            self.model(|model| model.set_open(false));
        }
        match goal {
            Some(goal) => self.preview(Linking {
                task: id,
                goal,
                open: !another,
            }),
            None if !another => (self.inner.around.open)(id),
            None => {}
        }
    }

    /// Gives the new task its tags; one that fails is said, the task stays.
    fn tag(&self, task: Uuid, chosen: Vec<Uuid>) {
        if chosen.is_empty() {
            return;
        }
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            for tag in chosen {
                let mutation = Mutation::new(Change::put(format!("/items/{task}/tags/{tag}")))
                    .affects([Topic::Item(task), Topic::Items, Topic::Tags]);
                let answer: Result<Nothing, ApiError> =
                    store.submit(&mut Submission::default(), mutation).await;
                if let Err(error) = answer {
                    tracing::warn!(area = "tasks", code = ?error.failure, "tagging a task failed");
                    if let Some(inner) = weak.upgrade() {
                        let panel = Self { inner };
                        panel.inner.around.toasts.show(Toast::failed(
                            panel.language().text(key!("tasks.saveFailed")),
                        ));
                    }
                    return;
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "a task cannot be tagged");
        }
    }

    // ---- The goal (`D8`, `D9`, `V7`) ----

    /// Asks who would see more; if nobody, it is linked without a question.
    fn preview(&self, linking: Linking) {
        let body = PreviewRequest::GoalLink {
            goal_id: linking.goal,
            item_id: linking.task,
        };
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let mutation = Mutation::new(Change::post("/access/preview").json(&body));
            let answer: Result<AccessPreview, ApiError> =
                store.submit(&mut Submission::default(), mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            match answer {
                Ok(preview) if preview.items.is_empty() => {
                    panel.inner.state.borrow_mut().linking = Some(linking);
                    panel.link();
                }
                Ok(preview) => {
                    let language = panel.language();
                    let people: Vec<SharedString> = preview
                        .people
                        .iter()
                        .map(|person| person.display_name.clone().unwrap_or_default().into())
                        .collect();
                    let objects: Vec<GoalWarned> = preview
                        .items
                        .iter()
                        .map(|object| GoalWarned {
                            kind: client_core::i18n::Key::find(&format!(
                                "items.kinds.{}",
                                object.kind
                            ))
                            .map_or("", |kind| language.text(kind))
                            .into(),
                            title: object.title.as_str().into(),
                        })
                        .collect();
                    panel.inner.state.borrow_mut().linking = Some(linking);
                    panel.model(|model| {
                        model.set_warned_people(ModelRc::new(VecModel::from(people)));
                        model.set_warned_objects(ModelRc::new(VecModel::from(objects)));
                        model.set_linking(false);
                        model.set_warning(true);
                    });
                }
                Err(error) => {
                    tracing::warn!(area = "tasks", code = ?error.failure, "the goal link was not previewed");
                    panel.link_failed(&linking);
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "a goal link cannot be previewed");
        }
    }

    /// Links the waiting task to its goal.
    fn link(&self) {
        let Some(linking) = self.inner.state.borrow().linking.clone() else {
            return;
        };
        self.model(|model| model.set_linking(true));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let mutation = Mutation::new(Change::put(format!(
                "/goals/{}/links/{}",
                linking.goal, linking.task
            )))
            .affects([
                Topic::Item(linking.goal),
                Topic::Item(linking.task),
                Topic::Items,
            ]);
            let answer: Result<Nothing, ApiError> =
                store.submit(&mut Submission::default(), mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            panel.inner.state.borrow_mut().linking = None;
            panel.model(|model| {
                model.set_linking(false);
                model.set_warning(false);
            });
            match answer {
                Ok(_) => {
                    if linking.open {
                        (panel.inner.around.open)(linking.task);
                    }
                }
                Err(error) => {
                    tracing::warn!(area = "tasks", code = ?error.failure, "linking to the goal failed");
                    panel.link_failed(&linking);
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "a goal link cannot be sent");
        }
    }

    /// The warning was turned down: the task stays without the goal.
    fn skip_link(&self) {
        let Some(linking) = self.inner.state.borrow_mut().linking.take() else {
            return;
        };
        self.model(|model| model.set_warning(false));
        self.inner.around.toasts.show(Toast::info(
            self.language().text(key!("creation.goal.skipped")),
        ));
        if linking.open {
            (self.inner.around.open)(linking.task);
        }
    }

    fn link_failed(&self, linking: &Linking) {
        self.inner.state.borrow_mut().linking = None;
        self.model(|model| model.set_warning(false));
        self.inner.around.toasts.show(Toast::failed(
            self.language().text(key!("creation.goal.linkFailed")),
        ));
        if linking.open {
            (self.inner.around.open)(linking.task);
        }
    }

    // ---- Drawing ----

    fn show_steps(&self) {
        let steps: Vec<SharedString> = self
            .inner
            .state
            .borrow()
            .draft
            .steps
            .iter()
            .map(|step| step.as_str().into())
            .collect();
        self.model(|model| model.set_steps(ModelRc::new(VecModel::from(steps))));
    }

    fn show(&self) {
        let language = self.language();
        let state = self.inner.state.borrow();
        let mut goals = vec![choice(language.text(key!("creation.goal.clear")), false)];
        goals.extend(state.goals.iter().map(|(_, title)| choice(title, false)));
        let goal = state
            .goal
            .and_then(|goal| state.goals.iter().position(|(id, _)| *id == goal))
            .map_or(0, |index| whole(index + 1));
        let goals_note = if state.goals_failed {
            language.text(key!("creation.goal.failed"))
        } else if state.goals.is_empty() {
            language.text(key!("creation.goal.none"))
        } else {
            ""
        };
        let own_tags: Vec<Choice> = state
            .tags
            .iter()
            .map(|(tag, chosen)| choice(&tag.name, *chosen))
            .collect();
        self.model(|model| {
            model.set_no_title(state.problems.contains(&Problem::NoTitle));
            model.set_no_step(state.problems.contains(&Problem::NoStep));
            model.set_due_before_start(state.problems.contains(&Problem::DueBeforeStart));
            model.set_goals(ModelRc::new(VecModel::from(goals)));
            model.set_goal(goal);
            model.set_goals_note(goals_note.into());
            model.set_tags(ModelRc::new(VecModel::from(own_tags)));
            model.set_busy(state.busy);
            model.set_failed(state.failed);
        });
    }
}

/// The goals a new task may go to (`D8`, `D12`).
async fn offered(store: &Store, me: Option<Uuid>) -> Option<Vec<(Uuid, String)>> {
    let page: Arc<Page<Item>> = once(store, &task::open_goals()).await?;
    let me = me.unwrap_or_default();
    // Another's goal is offered only if the server says the user may link to it.
    let mut linkable = Vec::new();
    for goal in &page.items {
        let others = matches!(goal.owner, client_core::contracts::items::Owner::User { user_id } if user_id != me);
        if others
            && once(store, &task::explanation(goal.id))
                .await
                .is_some_and(|explanation| task::links(&explanation.permissions))
        {
            linkable.push(goal.id);
        }
    }
    Some(
        task::offered_goals(&page.items, me, |id| linkable.contains(&id))
            .into_iter()
            .map(|goal| (goal.id, goal.title.clone()))
            .collect(),
    )
}

/// The first answer to `query`; `None` when it failed or the session ended.
async fn once<T: Data>(store: &Store, query: &Query<T>) -> Option<Arc<T>> {
    let mut observer = store.observe(query);
    loop {
        let snapshot = observer.snapshot();
        match (snapshot.status, snapshot.data) {
            (Status::Failed(_), _) => return None,
            (Status::Ready, Some(data)) => return Some(data),
            _ => {}
        }
        if !observer.changed().await {
            return None;
        }
    }
}

fn choice(text: &str, chosen: bool) -> Choice {
    Choice {
        text: text.into(),
        detail: SharedString::new(),
        picture: Image::default(),
        chosen,
    }
}

pub(crate) fn at(index: i32) -> Option<usize> {
    usize::try_from(index).ok()
}

pub(crate) fn whole(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_goes_both_ways() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 19);
        assert_eq!(date_of(&day_of(day)), day);
        assert_eq!(date_of(&Day::default()), None);
        assert_eq!(day_of(None), Day::default());
    }
}
