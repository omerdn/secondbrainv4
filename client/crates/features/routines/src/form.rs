//! Creating a routine and changing its plan (T8.5.4, PRD `R1`–`R3`, `R11`, `R13`, `R14`, `D12`,
//! `V7`, `UX2`, `UX11`). The windows are `ui/slint/features/routines/routine-form.slint`; what is
//! checked and sent is [`client_core::routine::form`].
//!
//! - "İleri" checks the step it leaves; what is missing is said next to its field. The review
//!   checks everything again and goes back to the first step with a problem.
//! - The routine is created, then it gets its tags and its linked trackers (`R14`), then its
//!   goal: if the goal's members would see more, the warning comes first (`V7`). What fails after
//!   the routine exists is said, and the routine stays. It opens in the detail.
//! - Changing a routine sends its settings, then the plan as a new version, which counts from
//!   today (`R11`); the window says so.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Datelike, NaiveDate, NaiveTime};
use client_core::api::{ApiError, Change, Failure, Submission};
use client_core::clock::Clock;
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::{Item, Tag};
use client_core::contracts::page::Page;
use client_core::contracts::routines::{LinkedTracker, RoutineView, SetRoutineTrackersRequest};
use client_core::creation;
use client_core::i18n::{Key, Language, Localization, Width};
use client_core::key;
use client_core::routine::form::{self, Draft, Field, LAST_DAY, Problem};
use client_core::routine::{Frequency, turns};
use client_core::state::{Mutation, Store, Topic};
use client_core::tags;
use client_ui::routines::{Choice, Day, GoalWarned, RoutineForm, TimeOfDay};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Global, Image, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

use crate::words;

/// The steps of the new routine window: the name, the plan, the target, the review.
const STEPS: usize = 4;

const FREQUENCIES: [Frequency; 4] = [
    Frequency::Daily,
    Frequency::Weekly,
    Frequency::Monthly,
    Frequency::Yearly,
];

/// What the windows need from the app.
pub struct FormSurroundings {
    pub store: Store,
    pub localization: Localization,
    pub clock: Arc<dyn Clock>,
    pub toasts: Toasts,
    /// Opens the new routine in the detail.
    pub open: Rc<dyn Fn(Uuid)>,
}

/// Fills `RoutineForm` and answers it. Clones share the same state.
pub struct RoutineFormPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for RoutineFormPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: FormSurroundings,
    /// Who is signed in, and their time zone.
    me: Cell<Option<Uuid>>,
    zone: RefCell<String>,
    state: RefCell<State>,
}

/// The routine being changed.
struct Editing {
    id: Uuid,
    view: Arc<RoutineView>,
    opened: Draft,
    today: NaiveDate,
}

#[derive(Default)]
struct State {
    draft: Option<Draft>,
    editing: Option<Editing>,
    /// What is shown next to the fields, from the last check.
    problems: Vec<(Field, Problem)>,
    time_wrong: Option<Key>,
    date_wrong: bool,
    /// The month a yearly day is added for, from 1.
    month: u32,
    goals: Vec<(Uuid, String)>,
    goals_failed: bool,
    goal: Option<Uuid>,
    tags: Vec<(Tag, bool)>,
    /// "Takibe işle" is on, and the user's own trackers once read.
    recording: bool,
    trackers: Option<Vec<(Item, bool)>>,
    trackers_failed: bool,
    busy: bool,
    failed: Option<Key>,
    /// Kept while the window is, so a retry is the same request.
    creating: Submission,
    settings: Submission,
    replanning: Submission,
    /// Each opening counts, so that an answer for an older one is left.
    opening: u64,
    /// The routine waiting for the goal warning, and the goal.
    linking: Option<(Uuid, Uuid)>,
}

impl State {
    fn draft(&self) -> &Draft {
        static EMPTY: std::sync::OnceLock<Draft> = std::sync::OnceLock::new();
        self.draft
            .as_ref()
            .unwrap_or_else(|| EMPTY.get_or_init(|| Draft::new(NaiveDate::default(), "")))
    }

    fn problems_now(&self) -> Vec<(Field, Problem)> {
        let draft = self.draft();
        match &self.editing {
            Some(editing) => draft.change_problems(&editing.opened, editing.today),
            None => draft.problems(),
        }
    }
}

impl<W> RoutineFormPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> RoutineForm<'a>: Global<'a, W>,
{
    /// Connects `RoutineForm` in `window`.
    pub fn attach(window: &W, around: FormSurroundings) -> Self {
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                me: Cell::new(None),
                zone: RefCell::new("Europe/Istanbul".to_owned()),
                state: RefCell::default(),
            }),
        };
        let weak = Rc::downgrade(&panel.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let model = window.global::<RoutineForm<'_>>();
        let on = with.clone();
        model.on_begin(move || on(&|panel| panel.begin()));
        let on = with.clone();
        model.on_title_edited(move |title| {
            on(&|panel| panel.edit(|draft| draft.title = title.to_string()));
        });
        let on = with.clone();
        model.on_frequency_chosen(move |index| {
            on(&|panel| {
                if let Some(frequency) = at(index).and_then(|index| FREQUENCIES.get(index)) {
                    panel.edit(|draft| draft.choose(*frequency));
                }
            });
        });
        let on = with.clone();
        model.on_interval_edited(move |text| {
            on(&|panel| panel.edit(|draft| draft.interval = text.to_string()));
        });
        let on = with.clone();
        model.on_weekday_toggled(move |index| {
            on(&|panel| {
                if let Some(day) = at(index).and_then(|index| u32::try_from(index).ok()) {
                    panel.edit(|draft| form::toggle(&mut draft.weekdays, day));
                }
            });
        });
        let on = with.clone();
        model.on_month_day_toggled(move |index| {
            on(&|panel| {
                let day = match at(index) {
                    Some(31) => Some(LAST_DAY),
                    Some(index) => i32::try_from(index + 1).ok(),
                    None => None,
                };
                if let Some(day) = day {
                    panel.edit(|draft| form::toggle(&mut draft.month_days, day));
                }
            });
        });
        let on = with.clone();
        model.on_month_chosen(move |index| {
            on(&|panel| {
                if let Some(month) = at(index).and_then(|index| u32::try_from(index + 1).ok()) {
                    panel.inner.state.borrow_mut().month = month;
                    panel.show();
                }
            });
        });
        let on = with.clone();
        model.on_date_added(move || on(&|panel| panel.add_date()));
        let on = with.clone();
        model.on_date_removed(move |index| {
            on(&|panel| {
                if let Some(index) = at(index) {
                    panel.edit(|draft| {
                        if index < draft.dates.len() {
                            draft.dates.remove(index);
                        }
                    });
                }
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
        model.on_target_edited(move |text| {
            on(&|panel| panel.edit(|draft| draft.target = text.to_string()));
        });
        let on = with.clone();
        model.on_target_stepped(move |by| {
            on(&|panel| {
                panel.edit(|draft| draft.step_target(by));
                panel.write_fields();
            });
        });
        let on = with.clone();
        model.on_time_added(move || on(&|panel| panel.add_time()));
        let on = with.clone();
        model.on_reminder_removed(move |index| {
            on(&|panel| {
                if let Some(index) = at(index) {
                    panel.edit(|draft| {
                        if index < draft.reminders.len() {
                            draft.reminders.remove(index);
                        }
                    });
                }
            });
        });
        let on = with.clone();
        model.on_zone_edited(move |text| {
            on(&|panel| panel.edit(|draft| draft.timezone = text.to_string()));
        });
        let on = with.clone();
        model.on_goal_chosen(move |index| on(&|panel| panel.choose_goal(index)));
        let on = with.clone();
        model.on_tag_toggled(move |index, chosen| {
            on(&|panel| {
                if let Some(index) = at(index)
                    && let Some(tag) = panel.inner.state.borrow_mut().tags.get_mut(index)
                {
                    tag.1 = chosen;
                }
                panel.show();
            });
        });
        let on = with.clone();
        model.on_recording_switched(move |recording| on(&|panel| panel.record(recording)));
        let on = with.clone();
        model.on_tracker_toggled(move |index, chosen| {
            on(&|panel| {
                if let Some(index) = at(index)
                    && let Some(tracker) = panel
                        .inner
                        .state
                        .borrow_mut()
                        .trackers
                        .as_mut()
                        .and_then(|trackers| trackers.get_mut(index))
                {
                    tracker.1 = chosen;
                }
                panel.show();
            });
        });
        let weak = Rc::downgrade(&panel.inner);
        model.on_check(move |step| {
            weak.upgrade()
                .is_some_and(|inner| Self { inner }.check(step))
        });
        let on = with.clone();
        model.on_create(move || on(&|panel| panel.create()));
        let on = with.clone();
        model.on_save(move || on(&|panel| panel.save()));
        let on = with.clone();
        model.on_warning_confirmed(move || on(&|panel| panel.link()));
        model.on_warning_cancelled(move || with(&|panel| panel.skip_link()));
        panel
    }

    /// Whoever signed in; a new routine is in their time zone, and the goals and trackers
    /// offered are theirs.
    pub fn entered(&self, me: Uuid, timezone: &str) {
        self.inner.me.set(Some(me));
        timezone.clone_into(&mut self.inner.zone.borrow_mut());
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

    fn model(&self, set: impl FnOnce(&RoutineForm<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            set(&window.global::<RoutineForm<'_>>());
        }
    }

    /// The new routine window opened: everything starts empty.
    fn begin(&self) {
        let draft = Draft::new(self.today(), &self.inner.zone.borrow());
        let opening = self.reset(draft, None);
        self.model(|model| {
            model.set_step(0);
            model.set_time(TimeOfDay::default());
        });
        self.write_fields();
        self.show();
        self.load(opening);
    }

    /// Opens the window that changes `view`; `today` is the routine's.
    pub fn edit_routine(&self, view: Arc<RoutineView>, today: NaiveDate) {
        let opened = Draft::of(&view, today);
        self.reset(
            opened.clone(),
            Some(Editing {
                id: view.item.id,
                view,
                opened,
                today,
            }),
        );
        self.model(|model| model.set_time(TimeOfDay::default()));
        self.write_fields();
        self.show();
        self.model(|model| model.set_editing(true));
    }

    fn reset(&self, draft: Draft, editing: Option<Editing>) -> u64 {
        let mut state = self.inner.state.borrow_mut();
        let opening = state.opening + 1;
        *state = State {
            opening,
            month: 1,
            draft: Some(draft),
            editing,
            ..State::default()
        };
        opening
    }

    /// The goals it may go to and the user's tags; the window does not wait for them.
    fn load(&self, opening: u64) {
        let store = self.inner.around.store.clone();
        let me = self.inner.me.get();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let goals = creation::offered_goals(&store, me).await;
            let own_tags = creation::once(&store, &tags::tags()).await;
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

    /// Changes the draft; a problem goes once it is fixed.
    fn edit(&self, change: impl FnOnce(&mut Draft)) {
        {
            let mut state = self.inner.state.borrow_mut();
            if let Some(draft) = state.draft.as_mut() {
                change(draft);
            }
            let now = state.problems_now();
            state.problems.retain(|problem| now.contains(problem));
            state.failed = None;
        }
        self.show();
    }

    fn add_date(&self) {
        let Some(typed) = self
            .inner
            .window
            .upgrade()
            .map(|window| window.global::<RoutineForm<'_>>().get_date_day())
        else {
            return;
        };
        let added = {
            let mut state = self.inner.state.borrow_mut();
            let month = state.month;
            let added = state
                .draft
                .as_mut()
                .is_some_and(|draft| draft.add_date(month, &typed));
            state.date_wrong = !added;
            added
        };
        if added {
            self.model(|model| model.set_date_day(SharedString::new()));
            self.edit(|_| {});
        } else {
            self.show();
        }
    }

    fn add_time(&self) {
        let Some(time) = self
            .inner
            .window
            .upgrade()
            .map(|window| window.global::<RoutineForm<'_>>().get_time())
        else {
            return;
        };
        let at = time_of(&time);
        let wrong = {
            let mut state = self.inner.state.borrow_mut();
            let wrong = match (at, state.draft.as_mut()) {
                (Some(at), Some(draft)) => {
                    (!draft.remind_at(at)).then_some(key!("routines.errors.tooManyReminders"))
                }
                _ => Some(key!("routines.errors.invalidTime")),
            };
            state.time_wrong = wrong;
            wrong
        };
        if wrong.is_none() {
            self.model(|model| model.set_time(TimeOfDay::default()));
        }
        self.show();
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

    /// "Takibe işle": the user's trackers are read the first time it is turned on.
    fn record(&self, recording: bool) {
        let read = {
            let mut state = self.inner.state.borrow_mut();
            state.recording = recording;
            recording && state.trackers.is_none()
        };
        self.show();
        if !read {
            return;
        }
        let store = self.inner.around.store.clone();
        let me = self.inner.me.get().unwrap_or_default();
        let opening = self.inner.state.borrow().opening;
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let page: Option<Arc<Page<Item>>> = creation::once(&store, &turns::trackers()).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                if state.opening != opening {
                    return;
                }
                match page {
                    Some(page) => {
                        state.trackers = Some(
                            turns::own_trackers(&page.items, me)
                                .into_iter()
                                .map(|item| (item.clone(), false))
                                .collect(),
                        );
                    }
                    None => state.trackers_failed = true,
                }
            }
            Self { inner }.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "the trackers cannot be read");
        }
    }

    /// May the window leave `step`? The review checks all and goes back to the first problem.
    fn check(&self, step: i32) -> bool {
        let Some(step) = at(step) else {
            return false;
        };
        let (passes, back) = {
            let mut state = self.inner.state.borrow_mut();
            let all = state.problems_now();
            let reviewing = step + 1 >= STEPS;
            let found: Vec<(Field, Problem)> = all
                .iter()
                .filter(|(field, _)| reviewing || field.step() == step)
                .copied()
                .collect();
            let back = if reviewing {
                all.first().map(|(field, _)| field.step())
            } else {
                None
            };
            let passes = found.is_empty();
            state.problems = found;
            (passes, back)
        };
        self.show();
        if let Some(back) = back {
            self.model(|model| model.set_step(whole(back)));
        }
        passes
    }

    // ---- Creating ----

    /// Creates the routine, then gives it its tags, trackers and goal.
    fn create(&self) {
        let (request, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            let Some(request) = state.draft().request() else {
                return;
            };
            if state.busy {
                return;
            }
            state.busy = true;
            state.failed = None;
            (request, std::mem::take(&mut state.creating))
        };
        self.show();
        let mutation = Mutation::new(Change::post("/routines").json(&request))
            .affects([Topic::Items, Topic::kind("routine")]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let answer: Result<RoutineView, ApiError> =
                store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            match answer {
                Ok(created) => panel.created(&created),
                Err(error) => {
                    tracing::warn!(area = "routines", code = ?error.failure, "creating a routine failed");
                    {
                        let mut state = panel.inner.state.borrow_mut();
                        state.busy = false;
                        state.creating = submission;
                        if error.field("timezone").is_some() {
                            state.problems = vec![(Field::Timezone, Problem::UnknownZone)];
                        } else {
                            state.failed = Some(key!("routines.saveFailed"));
                        }
                    }
                    if panel.inner.state.borrow().failed.is_none() {
                        panel.model(|model| model.set_step(whole(Field::Timezone.step())));
                    }
                    panel.show();
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "a routine cannot be created");
        }
    }

    fn created(&self, created: &RoutineView) {
        let id = created.item.id;
        let (chosen_tags, trackers, goal) = {
            let mut state = self.inner.state.borrow_mut();
            state.busy = false;
            let chosen_tags: Vec<Uuid> = state
                .tags
                .iter()
                .filter(|(_, chosen)| *chosen)
                .map(|(tag, _)| tag.id)
                .collect();
            let trackers: Vec<Uuid> = if state.recording {
                state
                    .trackers
                    .iter()
                    .flatten()
                    .filter(|(_, chosen)| *chosen)
                    .map(|(item, _)| item.id)
                    .collect()
            } else {
                Vec::new()
            };
            (chosen_tags, trackers, state.goal)
        };
        self.inner.around.toasts.show(Toast::done(
            self.language()
                .fill(key!("routines.created"), &[("title", &created.item.title)]),
        ));
        self.model(|model| model.set_open(false));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            if let Err(error) = creation::tag(&store, id, chosen_tags).await {
                tracing::warn!(area = "routines", code = ?error.failure, "tagging a routine failed");
                if let Some(inner) = weak.upgrade() {
                    let panel = Self { inner };
                    panel.inner.around.toasts.show(Toast::failed(
                        panel.language().text(key!("routines.saveFailed")),
                    ));
                }
            }
            if !trackers.is_empty() {
                let answer = link_trackers(&store, id, trackers).await;
                if let (Err(error), Some(inner)) = (answer, weak.upgrade()) {
                    let panel = Self { inner };
                    let language = panel.language();
                    let reason = language.text(link_refusal(&error));
                    panel.inner.around.toasts.show(Toast::failed(language.fill(
                        key!("routines.linked.createdWithout"),
                        &[("reason", reason)],
                    )));
                }
            }
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            match goal {
                Some(goal) => panel.preview(id, goal).await,
                None => (panel.inner.around.open)(id),
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "a new routine cannot be finished");
        }
    }

    // ---- The goal (`D8`, `D9`, `V7`) ----

    /// Asks who would see more; if nobody, it is linked without a question.
    async fn preview(&self, routine: Uuid, goal: Uuid) {
        let store = self.inner.around.store.clone();
        match creation::preview_goal(&store, goal, routine).await {
            Ok(preview) if preview.items.is_empty() => {
                self.inner.state.borrow_mut().linking = Some((routine, goal));
                self.link();
            }
            Ok(preview) => {
                let language = self.language();
                let people: Vec<SharedString> = preview
                    .people
                    .iter()
                    .map(|person| person.display_name.clone().unwrap_or_default().into())
                    .collect();
                let objects: Vec<GoalWarned> = preview
                    .items
                    .iter()
                    .map(|object| GoalWarned {
                        kind: Key::find(&format!("items.kinds.{}", object.kind))
                            .map_or("", |kind| language.text(kind))
                            .into(),
                        title: object.title.as_str().into(),
                    })
                    .collect();
                self.inner.state.borrow_mut().linking = Some((routine, goal));
                self.model(|model| {
                    model.set_warned_people(ModelRc::new(VecModel::from(people)));
                    model.set_warned_objects(ModelRc::new(VecModel::from(objects)));
                    model.set_linking(false);
                    model.set_warning(true);
                });
            }
            Err(error) => {
                tracing::warn!(area = "routines", code = ?error.failure, "the goal link was not previewed");
                self.link_failed(routine);
            }
        }
    }

    /// Links the waiting routine to its goal.
    fn link(&self) {
        let Some((routine, goal)) = self.inner.state.borrow().linking else {
            return;
        };
        self.model(|model| model.set_linking(true));
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let answer = creation::link_goal(&store, goal, routine).await;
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
                Ok(()) => (panel.inner.around.open)(routine),
                Err(error) => {
                    tracing::warn!(area = "routines", code = ?error.failure, "linking to the goal failed");
                    panel.link_failed(routine);
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "a goal link cannot be sent");
        }
    }

    /// The warning was turned down: the routine stays without the goal.
    fn skip_link(&self) {
        let Some((routine, _)) = self.inner.state.borrow_mut().linking.take() else {
            return;
        };
        self.model(|model| model.set_warning(false));
        self.inner.around.toasts.show(Toast::info(
            self.language().text(key!("creation.goal.skipped")),
        ));
        (self.inner.around.open)(routine);
    }

    fn link_failed(&self, routine: Uuid) {
        self.inner.state.borrow_mut().linking = None;
        self.model(|model| model.set_warning(false));
        self.inner.around.toasts.show(Toast::failed(
            self.language().text(key!("creation.goal.linkFailed")),
        ));
        (self.inner.around.open)(routine);
    }

    // ---- Changing (`R11`) ----

    /// Sends what changed: the settings first, then the plan.
    fn save(&self) {
        let (id, settings, plan, mut first, mut second) = {
            let mut state = self.inner.state.borrow_mut();
            if state.busy {
                return;
            }
            let found = state.problems_now();
            if !found.is_empty() {
                state.problems = found;
                drop(state);
                self.show();
                return;
            }
            let Some(editing) = state.editing.as_ref() else {
                return;
            };
            let id = editing.id;
            let (settings, plan) = state.draft().changes(&editing.opened);
            state.busy = true;
            state.failed = None;
            (
                id,
                settings,
                plan,
                std::mem::take(&mut state.settings),
                std::mem::take(&mut state.replanning),
            )
        };
        if settings.is_none() && plan.is_none() {
            self.inner.state.borrow_mut().busy = false;
            self.model(|model| model.set_editing(false));
            return;
        }
        self.show();
        let topics = move || [Topic::Item(id), Topic::Items, Topic::kind("routine")];
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let mut answer: Result<(), ApiError> = Ok(());
            if let Some(settings) = settings {
                let change = Change::patch(format!("/routines/{id}")).json(&settings);
                answer = store
                    .submit::<RoutineView>(&mut first, Mutation::new(change).affects(topics()))
                    .await
                    .map(drop);
            }
            if let (Ok(()), Some(plan)) = (&answer, plan) {
                let change = Change::post(format!("/routines/{id}/plan")).json(&plan);
                answer = store
                    .submit::<RoutineView>(&mut second, Mutation::new(change).affects(topics()))
                    .await
                    .map(drop);
            }
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                state.busy = false;
                state.settings = first;
                state.replanning = second;
                if let Err(error) = &answer {
                    tracing::warn!(area = "routines", code = ?error.failure, "changing a routine failed");
                    if error.field("timezone").is_some() {
                        state.problems = vec![(Field::Timezone, Problem::UnknownZone)];
                    } else if error.field("end_date").is_some() {
                        state.problems = vec![(Field::End, Problem::EndInPast)];
                    } else {
                        state.failed = Some(match error.failure {
                            Failure::Server(ErrorCode::Forbidden) => key!("tasks.notAllowed"),
                            _ => key!("routines.saveFailed"),
                        });
                    }
                }
            }
            if answer.is_ok() {
                panel.model(|model| model.set_editing(false));
                panel
                    .inner
                    .around
                    .toasts
                    .show(Toast::done(panel.language().text(key!("routines.saved"))));
            }
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "a routine cannot be changed");
        }
    }

    // ---- Drawing ----

    /// Writes what is typed into the fields: on opening, and after a button changed one.
    fn write_fields(&self) {
        let state = self.inner.state.borrow();
        let draft = state.draft();
        self.model(|model| {
            model.set_title(draft.title.as_str().into());
            model.set_interval(draft.interval.as_str().into());
            model.set_start(day_of(draft.start));
            model.set_end(day_of(draft.end));
            model.set_target(draft.target.as_str().into());
            model.set_zone(draft.timezone.as_str().into());
            model.set_date_day(SharedString::new());
        });
    }

    fn show(&self) {
        let locale = self.inner.around.localization.current();
        let language = locale.language;
        let state = self.inner.state.borrow();
        let draft = state.draft();
        let problem = |fields: &[Field]| -> SharedString {
            state
                .problems
                .iter()
                .find(|(field, _)| fields.contains(field))
                .map(|(_, problem)| language.text(problem_key(*problem)))
                .unwrap_or_default()
                .into()
        };
        let frequency = FREQUENCIES
            .iter()
            .position(|known| *known == draft.frequency)
            .unwrap_or(0);
        let unit = language.text(match draft.frequency {
            Frequency::Daily => key!("routines.intervalUnit.daily"),
            Frequency::Weekly => key!("routines.intervalUnit.weekly"),
            Frequency::Monthly => key!("routines.intervalUnit.monthly"),
            Frequency::Yearly => key!("routines.intervalUnit.yearly"),
        });
        let weekdays: Vec<Choice> = language
            .weekdays_from_monday()
            .iter()
            .zip(0_u32..)
            .map(|(name, day)| {
                let long = chrono::Weekday::try_from(u8::try_from(day).unwrap_or(0))
                    .map(|weekday| language.weekday(weekday, Width::Long))
                    .unwrap_or(name);
                choice(name, long, draft.weekdays.contains(&day))
            })
            .collect();
        let mut month_days: Vec<Choice> = (1..=31)
            .map(|day: i32| {
                let text = day.to_string();
                choice(&text, &text, draft.month_days.contains(&day))
            })
            .collect();
        let last = language.text(key!("routines.lastDay"));
        month_days.push(choice(last, last, draft.month_days.contains(&LAST_DAY)));
        let months: Vec<Choice> = (1..=12)
            .map(|month| choice(language.month(month, Width::Long), "", false))
            .collect();
        let dates: Vec<SharedString> = draft
            .dates
            .iter()
            .map(|(month, day)| words::year_day(*month, *day, language).into())
            .collect();
        let reminders: Vec<SharedString> = draft
            .reminder_texts()
            .into_iter()
            .map(SharedString::from)
            .collect();
        let today = state
            .editing
            .as_ref()
            .map_or_else(|| self.today(), |editing| editing.today);
        let plan = draft
            .rrule()
            .map(|rrule| words::plan_sentence(&rrule, language))
            .unwrap_or_default();
        let next = words::next_days(&draft.next(today), today, locale);
        let applies = state.editing.as_ref().map_or_else(String::new, |editing| {
            words::applies(
                form::applies_from(&editing.view.versions, editing.today),
                editing.today,
                locale,
                key!("routines.appliesToday"),
                key!("routines.appliesFrom"),
            )
        });
        let mut goals = vec![choice(
            language.text(key!("creation.goal.clear")),
            "",
            false,
        )];
        goals.extend(
            state
                .goals
                .iter()
                .map(|(_, title)| choice(title, "", false)),
        );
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
            .map(|(tag, chosen)| choice(&tag.name, "", *chosen))
            .collect();
        let trackers: Vec<Choice> = state
            .trackers
            .iter()
            .flatten()
            .map(|(item, chosen)| choice(&item.title, "", *chosen))
            .collect();
        let trackers_note = if state.trackers_failed {
            language.text(key!("routines.linked.loadFailed"))
        } else if state.trackers.is_none() {
            language.text(key!("common.loading"))
        } else if trackers.is_empty() {
            language.text(key!("routines.linked.none"))
        } else {
            ""
        };
        self.model(|model| {
            model.set_frequency(whole(frequency));
            model.set_interval_label(
                language
                    .fill(key!("routines.fields.interval"), &[("unit", unit)])
                    .into(),
            );
            model.set_weekdays(ModelRc::new(VecModel::from(weekdays)));
            model.set_month_days(ModelRc::new(VecModel::from(month_days)));
            model.set_months(ModelRc::new(VecModel::from(months)));
            model.set_month(i32::try_from(state.month).unwrap_or(1) - 1);
            model.set_dates(ModelRc::new(VecModel::from(dates)));
            model.set_reminders(ModelRc::new(VecModel::from(reminders)));
            model.set_title_error(problem(&[Field::Title]));
            model.set_interval_error(problem(&[Field::Interval]));
            model.set_days_error(problem(&[Field::Days]));
            model.set_date_error(if state.date_wrong {
                language.text(key!("routines.errors.invalidDate")).into()
            } else {
                SharedString::new()
            });
            model.set_start_error(problem(&[Field::Start]));
            model.set_end_error(problem(&[Field::End]));
            model.set_target_error(problem(&[Field::Target]));
            model.set_time_error(
                state
                    .time_wrong
                    .map(|key| language.text(key))
                    .unwrap_or_default()
                    .into(),
            );
            model.set_zone_error(problem(&[Field::Timezone]));
            model.set_plan(plan.into());
            model.set_next(ModelRc::new(VecModel::from(next)));
            model.set_applies(applies.into());
            model.set_goals(ModelRc::new(VecModel::from(goals)));
            model.set_goal(goal);
            model.set_goals_note(goals_note.into());
            model.set_tags(ModelRc::new(VecModel::from(own_tags)));
            model.set_recording(state.recording);
            model.set_trackers(ModelRc::new(VecModel::from(trackers)));
            model.set_trackers_note(trackers_note.into());
            model.set_busy(state.busy);
            model.set_failed(
                state
                    .failed
                    .map(|key| language.text(key))
                    .unwrap_or_default()
                    .into(),
            );
        });
    }
}

/// Links the trackers a new routine writes to (`R14`).
pub(crate) async fn link_trackers(
    store: &Store,
    routine: Uuid,
    trackers: Vec<Uuid>,
) -> Result<Vec<LinkedTracker>, ApiError> {
    let body = SetRoutineTrackersRequest {
        tracker_ids: trackers,
    };
    let change = Change::put(format!("/routines/{routine}/trackers")).json(&body);
    store
        .submit(
            &mut Submission::default(),
            Mutation::new(change).affects([
                Topic::Item(routine),
                Topic::Items,
                Topic::kind("tracker"),
            ]),
        )
        .await
}

/// Why the server refused a link (`R14`), in words.
pub(crate) fn link_refusal(error: &ApiError) -> Key {
    let message = error
        .field("tracker_ids")
        .map(|field| field.message.as_str())
        .unwrap_or_default();
    match error.failure {
        Failure::Server(ErrorCode::Forbidden) => key!("routines.linked.ownerOnly"),
        Failure::Server(ErrorCode::ValidationFailed) if message.contains("same owner") => {
            key!("routines.linked.sameOwner")
        }
        Failure::Server(ErrorCode::ValidationFailed) if message.contains("same members") => {
            key!("routines.linked.sameMembers")
        }
        Failure::Server(ErrorCode::ValidationFailed) if message.contains("at most") => {
            key!("routines.linked.tooMany")
        }
        Failure::Server(ErrorCode::ValidationFailed) => key!("routines.linked.rules"),
        _ => key!("routines.linked.failed"),
    }
}

fn problem_key(problem: Problem) -> Key {
    match problem {
        Problem::Required => key!("routines.errors.required"),
        Problem::WholeNumber => key!("routines.errors.wholeNumber"),
        Problem::IntervalRange => key!("routines.errors.intervalRange"),
        Problem::TargetRange => key!("routines.errors.targetRange"),
        Problem::PickDay => key!("routines.errors.pickWeekday"),
        Problem::PickDate => key!("routines.errors.pickDate"),
        Problem::EndBeforeStart => key!("routines.errors.endBeforeStart"),
        Problem::EndInPast => key!("routines.errors.endInPast"),
        Problem::UnknownZone => key!("routines.errors.unknownZone"),
    }
}

pub(crate) fn choice(text: &str, detail: &str, chosen: bool) -> Choice {
    Choice {
        text: text.into(),
        detail: detail.into(),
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

fn time_of(time: &TimeOfDay) -> Option<NaiveTime> {
    let part = |value| u32::try_from(value).ok();
    if !time.given {
        return None;
    }
    NaiveTime::from_hms_opt(part(time.hour)?, part(time.minute)?, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_and_a_time_go_both_ways() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 19);
        assert_eq!(date_of(&day_of(day)), day);
        assert_eq!(date_of(&Day::default()), None);
        let nine = TimeOfDay {
            given: true,
            hour: 9,
            minute: 30,
        };
        assert_eq!(time_of(&nine), NaiveTime::from_hms_opt(9, 30, 0));
        assert_eq!(time_of(&TimeOfDay::default()), None);
    }
}
