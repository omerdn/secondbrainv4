//! A goal's own part of the detail panel (T8.5.5): its dates, moved from the pencil next to them
//! (`D1`, `D7`); the actual progress and the pace together (`D4`); every linked object's part
//! (`D6`); and completing it or opening it again by hand (`D11`). The part is
//! `ui/slint/features/goals/goal-detail.slint`.
//!
//! Moving the dates asks for the progress again: the server works it out on the new range. Only
//! the goal's owner and assignees change it; the server decides, and a refusal is said.
//!
//! Linking (T8.5.6, `D8`–`D10`): a picked object is first shown to the server. If `D8` refuses
//! it, the reason is said under it and the picker stays open; if the goal's members would see
//! more, the warning comes first (`D9`, `V7`). Who waits for an object's owner is said only on
//! objects the user sees, so a hidden one is never named (`D10`, `V9`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{NaiveDate, Utc};
use client_core::api::{ApiError, Change, Failure, Submission};
use client_core::clock::Clock;
use client_core::contracts::error::ErrorCode;
use client_core::contracts::goals::{Goal, GoalProgress};
use client_core::contracts::items::{Item, ItemMembers};
use client_core::contracts::page::Page;
use client_core::contracts::templates::{CreateTemplateRequest, Template};
use client_core::creation;
use client_core::goal::{self, DatesProblem, LinkRefusal};
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::state::{Mutation, Status, Store, Topic};
use client_ui::goals::{Day, GoalCandidateRow, GoalDetail, GoalLinkRow, GoalWaiter, GoalWarned};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

use crate::form::{date_of, day_of};
use crate::{follow, today, words};

/// What the goal's part needs from the app.
pub struct DetailSurroundings {
    pub store: Store,
    pub localization: Localization,
    pub toasts: Toasts,
    pub clock: Arc<dyn Clock>,
    /// Opens the template gallery.
    pub templates: Rc<dyn Fn()>,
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
    /// The goal's members, to name whoever waits (`D10`).
    members: Option<Arc<ItemMembers>>,
    /// The picker: what may be linked, the search, and what the server said of each.
    candidates: Option<Arc<Page<Item>>>,
    candidates_failed: bool,
    candidates_following: Option<JoinHandle<()>>,
    search: String,
    checking: Option<Uuid>,
    refusals: HashMap<Uuid, LinkRefusal>,
    /// The object waiting for the warning to be confirmed.
    linking: Option<Uuid>,
    link_busy: bool,
    link_problem: Option<Key>,
    /// Saving it as a template (`ŞB2`).
    template_busy: bool,
    template_saved: bool,
    template_failed: bool,
    template: Submission,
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
        let on = with.clone();
        model.on_link_asked(move || on(&|panel| panel.open_picker()));
        let on = with.clone();
        model.on_searched(move |text| {
            on(&|panel| {
                text.as_str()
                    .clone_into(&mut panel.inner.state.borrow_mut().search);
                panel.show();
            });
        });
        let on = with.clone();
        model.on_picked(move |index| on(&|panel| panel.pick(index)));
        let on = with.clone();
        model.on_unlink(move |index| on(&|panel| panel.unlink(index)));
        let on = with.clone();
        model.on_warning_confirmed(move || on(&|panel| panel.confirm_link()));
        let on = with.clone();
        model.on_warning_cancelled(move || {
            on(&|panel| {
                panel.inner.state.borrow_mut().linking = None;
                panel.model(|model| model.set_warning(false));
            });
        });
        let on = with.clone();
        model.on_save_template(move || on(&|panel| panel.save_template()));
        let on = with.clone();
        model.on_open_templates(move || on(&|panel| (panel.inner.around.templates)()));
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
            for handle in state
                .following
                .drain(..)
                .chain(state.measuring.take())
                .chain(state.candidates_following.take())
            {
                handle.abort();
            }
            *state = State {
                id: goal,
                editable,
                ..State::default()
            };
        }
        self.close_dates();
        self.model(|model| {
            model.set_picker_open(false);
            model.set_warning(false);
        });
        self.show();
        let Some(id) = goal else {
            return;
        };
        let weak = Rc::downgrade(&self.inner);
        let members = follow(
            &self.inner.around.store,
            &goal::members(id),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                if snapshot.data.is_some() {
                    inner.state.borrow_mut().members = snapshot.data;
                }
                Self { inner }.show();
                true
            },
        );
        self.inner.state.borrow_mut().following.extend(members);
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

    // ---- Saving as a template (`ŞB1`, `ŞB2`) ----

    /// Keeps the goal's structure as a template, private until shared from the gallery.
    fn save_template(&self) {
        let (id, mut submission) = {
            let mut state = self.inner.state.borrow_mut();
            let Some(id) = state.id else {
                return;
            };
            if state.template_busy || state.template_saved {
                return;
            }
            state.template_busy = true;
            state.template_failed = false;
            (id, std::mem::take(&mut state.template))
        };
        self.show();
        let request = CreateTemplateRequest {
            item_id: id,
            title: None,
            description: None,
            visibility: None,
            shared_with: None,
        };
        let mutation =
            Mutation::new(Change::post("/templates").json(&request)).affects([Topic::Templates]);
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer: Result<Template, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                // Another goal may be open by now.
                if state.id == Some(id) {
                    state.template_busy = false;
                    match answer {
                        Ok(_) => state.template_saved = true,
                        Err(error) => {
                            tracing::warn!(area = "goals", code = ?error.failure, "a template was not saved");
                            state.template_failed = true;
                            state.template = submission;
                        }
                    }
                }
            }
            Self { inner }.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a template cannot be saved");
        }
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

    fn model(&self, change: impl FnOnce(&GoalDetail<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            change(&window.global::<GoalDetail<'_>>());
        }
    }

    // ---- Linking (`D8`–`D10`) ----

    /// Opens the picker and reads what may be linked.
    fn open_picker(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.search.clear();
            state.refusals.clear();
            state.link_problem = None;
            state.candidates_failed = false;
            if let Some(handle) = state.candidates_following.take() {
                handle.abort();
            }
        }
        let weak = Rc::downgrade(&self.inner);
        let following = follow(
            &self.inner.around.store,
            &goal::candidates(),
            move |snapshot| {
                let Some(inner) = weak.upgrade() else {
                    return false;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.candidates_failed = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() {
                        state.candidates = snapshot.data;
                    }
                }
                Self { inner }.show();
                true
            },
        );
        self.inner.state.borrow_mut().candidates_following = following;
        self.model(|model| {
            model.set_picker_search(SharedString::new());
            model.set_picker_open(true);
        });
        self.show();
    }

    /// What the picker lists now.
    fn shown_candidates(state: &State) -> Vec<Item> {
        let links = state
            .goal
            .as_ref()
            .map(|goal| goal.links.as_slice())
            .unwrap_or_default();
        state
            .candidates
            .as_ref()
            .map(|page| {
                goal::link_candidates(&page.items, links, &state.search)
                    .into_iter()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Shows the picked object to the server: refused, linked at once, or warned about first.
    fn pick(&self, index: i32) {
        let (goal_id, item) = {
            let mut state = self.inner.state.borrow_mut();
            if state.checking.is_some() || state.link_busy {
                return;
            }
            let shown = Self::shown_candidates(&state);
            let (Some(goal_id), Some(item)) = (
                state.id,
                usize::try_from(index)
                    .ok()
                    .and_then(|index| shown.get(index).cloned()),
            ) else {
                return;
            };
            state.checking = Some(item.id);
            state.link_problem = None;
            state.refusals.remove(&item.id);
            (goal_id, item)
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let answer = creation::preview_goal(&store, goal_id, item.id).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            panel.inner.state.borrow_mut().checking = None;
            match answer {
                Ok(preview) if preview.items.is_empty() => {
                    panel.inner.state.borrow_mut().linking = Some(item.id);
                    panel.confirm_link();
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
                            kind: words::kind(&object.kind, language).into(),
                            title: object.title.as_str().into(),
                        })
                        .collect();
                    panel.inner.state.borrow_mut().linking = Some(item.id);
                    panel.model(|model| {
                        model.set_warned_people(ModelRc::new(VecModel::from(people)));
                        model.set_warned_objects(ModelRc::new(VecModel::from(objects)));
                        model.set_picker_open(false);
                        model.set_warning(true);
                    });
                }
                Err(error) => panel.refused(item.id, &error),
            }
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "a goal link cannot be checked");
        }
    }

    /// Says why a link did not happen: next to the object when `D8` names a reason.
    fn refused(&self, item: Uuid, error: &ApiError) {
        tracing::warn!(area = "goals", code = ?error.failure, "a goal link was refused");
        let mut state = self.inner.state.borrow_mut();
        match goal::link_refusal(error) {
            Some(refusal) => {
                state.refusals.insert(item, refusal);
            }
            None => state.link_problem = Some(key!("goals.linkFailed")),
        }
    }

    /// Links the object the warning was about, or the one that needed none.
    fn confirm_link(&self) {
        let (goal_id, item) = {
            let mut state = self.inner.state.borrow_mut();
            let (Some(goal_id), Some(item), false) = (state.id, state.linking, state.link_busy)
            else {
                return;
            };
            state.link_busy = true;
            (goal_id, item)
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let answer: Result<Goal, ApiError> = store
                .submit(&mut Submission::default(), goal::link(goal_id, item))
                .await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                state.link_busy = false;
                state.linking = None;
            }
            match answer {
                Ok(_) => panel.model(|model| {
                    model.set_warning(false);
                    model.set_picker_open(false);
                }),
                Err(error) => {
                    panel.refused(item, &error);
                    // The reason is said next to the object, in the picker.
                    let reopen = panel.inner.state.borrow().refusals.contains_key(&item);
                    panel.model(|model| {
                        model.set_warning(false);
                        if reopen {
                            model.set_picker_open(true);
                        }
                    });
                }
            }
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "a goal link cannot be sent");
        }
    }

    fn unlink(&self, index: i32) {
        let (goal_id, item) = {
            let mut state = self.inner.state.borrow_mut();
            if state.link_busy {
                return;
            }
            let Some(goal) = state.goal.clone() else {
                return;
            };
            let Some(link) = usize::try_from(index)
                .ok()
                .and_then(|index| goal.links.get(index))
            else {
                return;
            };
            state.link_busy = true;
            state.link_problem = None;
            (goal.item.id, link.item.id)
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let answer: Result<Goal, ApiError> = store
                .submit(&mut Submission::default(), goal::unlink(goal_id, item))
                .await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            {
                let mut state = panel.inner.state.borrow_mut();
                state.link_busy = false;
                if let Err(error) = &answer {
                    tracing::warn!(area = "goals", code = ?error.failure, "unlinking failed");
                    state.link_problem = Some(key!("goals.linkFailed"));
                }
            }
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "a goal link cannot be removed");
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
        model.set_template_busy(state.template_busy);
        model.set_template_saved(state.template_saved);
        model.set_template_failed(state.template_failed);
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
        model.set_links(ModelRc::new(VecModel::from(links(
            goal,
            state.members.as_deref(),
            language,
        ))));
        model.set_link_busy(state.link_busy);
        model.set_link_problem(
            state
                .link_problem
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
        let candidates: Vec<GoalCandidateRow> = Self::shown_candidates(&state)
            .iter()
            .map(|item| GoalCandidateRow {
                kind: words::kind(&item.kind, language).into(),
                title: item.title.as_str().into(),
                checking: state.checking == Some(item.id),
                refusal: state
                    .refusals
                    .get(&item.id)
                    .map(|refusal| language.text(refusal_text(*refusal)))
                    .unwrap_or_default()
                    .into(),
            })
            .collect();
        let note = if state.candidates.is_none() && state.candidates_failed {
            language.text(key!("goals.pickFailed"))
        } else if state.candidates.is_none() {
            language.text(key!("common.loading"))
        } else if candidates.is_empty() {
            language.text(key!("goals.noCandidates"))
        } else {
            ""
        };
        model.set_candidates(ModelRc::new(VecModel::from(candidates)));
        model.set_candidates_note(note.into());
        model.set_dates_failed(
            state
                .dates_failed
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
    }
}

/// The linked objects with their shares, and who waits for each one's owner (`D3`, `D10`).
fn links(
    goal: Option<&Goal>,
    members: Option<&ItemMembers>,
    language: Language,
) -> Vec<GoalLinkRow> {
    let Some(goal) = goal else {
        return Vec::new();
    };
    let name_of = |user: Uuid| {
        members
            .and_then(|members| members.members.iter().find(|member| member.user_id == user))
            .map(|member| member.display_name.clone())
            .unwrap_or_else(|| language.text(key!("goals.someone")).to_owned())
    };
    goal.links
        .iter()
        .map(|link| {
            let title = link.item.title.as_str();
            let waiting: Vec<GoalWaiter> = goal::waiting(goal, link.item.id)
                .into_iter()
                .map(|user| {
                    let name = name_of(user);
                    GoalWaiter {
                        initial: name
                            .chars()
                            .next()
                            .map(|first| first.to_uppercase().collect::<String>())
                            .unwrap_or_default()
                            .into(),
                        text: language
                            .fill(key!("goals.waiting"), &[("name", &name), ("title", title)])
                            .into(),
                    }
                })
                .collect();
            GoalLinkRow {
                kind: words::kind(&link.item.kind, language).into(),
                title: title.into(),
                share: goal::share_of(&goal.links, link.item.id)
                    .map(|share| {
                        language.fill(
                            key!("goals.share"),
                            &[("percent", &goal::percent(share).to_string())],
                        )
                    })
                    .unwrap_or_default()
                    .into(),
                page: !link.contributes,
                waiting: ModelRc::new(VecModel::from(waiting)),
            }
        })
        .collect()
}

fn refusal_text(refusal: LinkRefusal) -> Key {
    match refusal {
        LinkRefusal::NotManager => key!("links.refusals.not_goal_manager"),
        LinkRefusal::OutsideGoal => key!("links.refusals.outside_goal"),
        LinkRefusal::MembersDiffer => key!("links.refusals.members_differ"),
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
