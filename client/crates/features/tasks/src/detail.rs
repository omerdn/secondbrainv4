//! A task's own part of the detail panel (T8.5.2, PRD `G1`–`G4`): its dates and its steps. The
//! part is `ui/slint/features/tasks/task-detail.slint`; the app says which task is open.
//!
//! - Checking, renaming, adding and deleting a step shows at once; the task is asked for again
//!   afterwards, so a refusal puts the server's version back and says so.
//! - The last step cannot be deleted (`G2`): it is said next to the row, nothing is sent.
//! - A step is given to the task's members (`G4`); who they are comes from the server.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use client_core::api::{ApiError, Change, Failure, Nothing, Submission};
use client_core::board;
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::ItemMembers;
use client_core::contracts::tasks::{
    CreateSubtaskRequest, SubtaskView, TaskView, UpdateSubtaskRequest,
};
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::state::{Mutation, Status, Store, Topic};
use client_core::task::{self, Problem};
use client_ui::tasks::{Choice, Day, TaskDetail, TaskStepRow};
use slint::{ComponentHandle, Global, Image, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

use crate::create::{at, date_of, day_of, whole};

/// What the task's part needs from the app.
pub struct DetailSurroundings {
    pub store: Store,
    pub localization: Localization,
}

/// Fills `TaskDetail` while a task is open. Clones share the same state.
pub struct TaskDetailPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TaskDetailPanel<W> {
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
    task: Option<std::sync::Arc<TaskView>>,
    members: Option<std::sync::Arc<ItemMembers>>,
    members_failed: bool,
    /// The step whose people are being chosen.
    assigning: Option<Uuid>,
    /// The step that could not be deleted, as the last one.
    last: Option<Uuid>,
    dates_problem: bool,
    problem: Option<Key>,
    /// The dates last put in the fields: they are set again only when the server's change.
    dates_shown: Option<(Option<chrono::NaiveDate>, Option<chrono::NaiveDate>)>,
    following: Vec<JoinHandle<()>>,
    submissions: HashMap<String, Submission>,
}

impl<W> TaskDetailPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> TaskDetail<'a>: Global<'a, W>,
{
    /// Connects `TaskDetail` in `window`.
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
        let model = window.global::<TaskDetail<'_>>();
        let on = with.clone();
        model.on_dates_edited(move |start, due| on(&|panel| panel.dates(&start, &due)));
        let on = with.clone();
        model.on_toggled(move |index| on(&|panel| panel.toggle(index)));
        let on = with.clone();
        model.on_renamed(move |index, title| on(&|panel| panel.rename(index, &title)));
        let on = with.clone();
        model.on_removed(move |index| on(&|panel| panel.remove(index)));
        let on = with.clone();
        model.on_added(move |title| on(&|panel| panel.add(&title)));
        let on = with.clone();
        model.on_assign(move |index| on(&|panel| panel.assign(index)));
        model.on_assigned(move |person, on| with(&|panel| panel.assigned(person, on)));
        panel
    }

    /// Whoever signed in comes first among the people.
    pub fn entered(&self, me: Uuid) {
        self.inner.state.borrow_mut().me = Some(me);
    }

    /// The detail shows `task` now, or no task. Its part follows the server while it is open.
    pub fn show_task(&self, task: Option<Uuid>, editable: bool) {
        {
            let mut state = self.inner.state.borrow_mut();
            if state.id == task && state.editable == editable {
                return;
            }
            for handle in state.following.drain(..) {
                handle.abort();
            }
            let me = state.me;
            *state = State {
                id: task,
                editable,
                me,
                ..State::default()
            };
        }
        self.show();
        let Some(id) = task else {
            return;
        };
        let mut observer = self.inner.around.store.observe(&board::task(id));
        let weak = Rc::downgrade(&self.inner);
        let task_loop = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                if snapshot.data.is_some() {
                    inner.state.borrow_mut().task = snapshot.data;
                }
                Self { inner }.show();
                if !observer.changed().await {
                    return;
                }
            }
        });
        let mut members = self.inner.around.store.observe(&task::members(id));
        let weak = Rc::downgrade(&self.inner);
        let members_loop = slint::spawn_local(async move {
            loop {
                let snapshot = members.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.members_failed = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() {
                        state.members = snapshot.data;
                    }
                }
                Self { inner }.show();
                if !members.changed().await {
                    return;
                }
            }
        });
        let mut state = self.inner.state.borrow_mut();
        for started in [task_loop, members_loop] {
            match started {
                Ok(handle) => state.following.push(handle),
                Err(error) => tracing::error!(%error, "the task cannot be followed"),
            }
        }
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    fn step_at(&self, index: i32) -> Option<(Uuid, SubtaskView)> {
        let state = self.inner.state.borrow();
        let task = state.task.as_ref()?;
        let step = task.subtasks.get(at(index)?)?.clone();
        Some((task.item.id, step))
    }

    // ---- Changes ----

    fn dates(&self, start: &Day, due: &Day) {
        let (start, due) = (date_of(start), date_of(due));
        let (id, patch) = {
            let mut state = self.inner.state.borrow_mut();
            let wrong = task::dates_problem(start, due) == Some(Problem::DueBeforeStart);
            state.dates_problem = wrong;
            let (Some(task), false) = (state.task.as_ref(), wrong) else {
                drop(state);
                self.show();
                return;
            };
            (task.item.id, task::dates_patch(task, start, due))
        };
        self.show();
        let Some(patch) = patch else {
            return;
        };
        let mutation = Mutation::new(Change::patch(format!("/tasks/{id}")).json(&patch))
            .edit(&board::task(id), move |task| {
                task.start_date = start;
                task.due_date = due;
            })
            .affects([Topic::Items, Topic::Board]);
        self.send(format!("dates {id}"), mutation);
    }

    fn toggle(&self, index: i32) {
        let Some((id, step)) = self.step_at(index) else {
            return;
        };
        let done = step.done_at.is_none();
        let action = if done { "complete" } else { "reopen" };
        let now = chrono::Utc::now();
        let mutation = Mutation::new(Change::post(format!(
            "/tasks/{id}/subtasks/{}/{action}",
            step.id
        )))
        .edit(&board::task(id), move |task| {
            if let Some(changed) = task.subtasks.iter_mut().find(|row| row.id == step.id) {
                changed.done_at = done.then_some(now);
            }
        })
        .affects([Topic::Items, Topic::Board]);
        self.send(format!("{action} {}", step.id), mutation);
    }

    fn rename(&self, index: i32, title: &str) {
        let title = title.trim().to_owned();
        let Some((id, step)) = self.step_at(index) else {
            return;
        };
        if title.is_empty() || title == step.title {
            return;
        }
        let body = UpdateSubtaskRequest {
            title: title.clone(),
        };
        let mutation =
            Mutation::new(Change::patch(format!("/tasks/{id}/subtasks/{}", step.id)).json(&body))
                .edit(&board::task(id), move |task| {
                    if let Some(changed) = task.subtasks.iter_mut().find(|row| row.id == step.id) {
                        changed.title.clone_from(&title);
                    }
                })
                .affects([Topic::Items]);
        self.send(format!("rename {} {}", step.id, body.title), mutation);
    }

    /// Deletes a step; the last one stays (`G2`).
    fn remove(&self, index: i32) {
        let Some((id, step)) = self.step_at(index) else {
            return;
        };
        let alone = self
            .inner
            .state
            .borrow()
            .task
            .as_ref()
            .is_some_and(|task| task.subtasks.len() <= 1);
        if alone {
            self.inner.state.borrow_mut().last = Some(step.id);
            self.show();
            return;
        }
        let mutation = Mutation::new(Change::delete(format!("/tasks/{id}/subtasks/{}", step.id)))
            .edit(&board::task(id), move |task| {
                task.subtasks.retain(|row| row.id != step.id);
            })
            .affects([Topic::Items, Topic::Board]);
        self.send(format!("remove {}", step.id), mutation);
    }

    fn add(&self, title: &str) {
        let title = title.trim().to_owned();
        let Some(id) = self.inner.state.borrow().id else {
            return;
        };
        if title.is_empty() || title.chars().count() > task::STEP_MAX_CHARS {
            return;
        }
        let body = CreateSubtaskRequest { title };
        // The new step's id comes from the server; asking again shows it.
        let mutation = Mutation::new(Change::post(format!("/tasks/{id}/subtasks")).json(&body))
            .edit(&board::task(id), |_| {})
            .affects([Topic::Items, Topic::Board]);
        // Each new step is its own request, even with the same title.
        let count = self.inner.state.borrow().submissions.len();
        self.send(format!("add {count} {}", body.title), mutation);
    }

    // ---- People (`G4`) ----

    fn assign(&self, index: i32) {
        let step = self.step_at(index).map(|(_, step)| step.id);
        self.inner.state.borrow_mut().assigning = step;
        self.show();
    }

    fn assigned(&self, person: i32, on: bool) {
        let (id, step, user) = {
            let state = self.inner.state.borrow();
            let (Some(id), Some(step), Some(members), Some(person)) = (
                state.id,
                state.assigning,
                state.members.as_ref(),
                at(person),
            ) else {
                return;
            };
            let me = state.me.unwrap_or_default();
            let Some(user) = task::assignable(&members.members, me)
                .get(person)
                .map(|member| member.user_id)
            else {
                return;
            };
            (id, step, user)
        };
        let path = format!("/tasks/{id}/subtasks/{step}/assignees/{user}");
        let change = if on {
            Change::put(path)
        } else {
            Change::delete(path)
        };
        let mutation = Mutation::new(change)
            .edit(&board::task(id), move |task| {
                if let Some(changed) = task.subtasks.iter_mut().find(|row| row.id == step) {
                    changed.assignee_ids.retain(|someone| *someone != user);
                    if on {
                        changed.assignee_ids.push(user);
                    }
                }
            })
            .affects([Topic::Items]);
        self.send(format!("assign {step} {user} {on}"), mutation);
    }

    /// Sends a change to the task. The same change again goes with the same key.
    fn send(&self, key: String, mutation: Mutation) {
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            state.problem = None;
            state.last = None;
            state.submissions.remove(&key).unwrap_or_default()
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer: Result<Nothing, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            if let Err(error) = &answer {
                tracing::warn!(area = "tasks", code = ?error.failure, "a task change failed");
                let denied = matches!(error.failure, Failure::Server(ErrorCode::Forbidden));
                let mut state = inner.state.borrow_mut();
                state.problem = Some(if denied {
                    key!("tasks.notAllowed")
                } else {
                    key!("tasks.saveFailed")
                });
                state.submissions.insert(key, submission);
            }
            Self { inner }.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a task change cannot be sent");
        }
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.language();
        let model = window.global::<TaskDetail<'_>>();
        let mut state = self.inner.state.borrow_mut();
        if let Some(task) = state.task.clone() {
            let dates = (task.start_date, task.due_date);
            if state.dates_shown != Some(dates) {
                state.dates_shown = Some(dates);
                state.dates_problem = false;
                model.set_start(day_of(dates.0));
                model.set_due(day_of(dates.1));
            }
        }
        let state = state;
        let Some(task) = state.task.as_ref() else {
            model.set_shown(false);
            return;
        };
        let me = state.me.unwrap_or_default();
        let names: HashMap<Uuid, &str> = state
            .members
            .iter()
            .flat_map(|members| members.members.iter())
            .map(|member| (member.user_id, member.display_name.as_str()))
            .collect();
        let steps: Vec<TaskStepRow> = task
            .subtasks
            .iter()
            .map(|step| TaskStepRow {
                title: step.title.as_str().into(),
                done: step.done_at.is_some(),
                assignees: step
                    .assignee_ids
                    .iter()
                    .filter_map(|someone| names.get(someone).copied())
                    .collect::<Vec<_>>()
                    .join(", ")
                    .into(),
            })
            .collect();
        let (done, total) = task::progress(task);
        let progress = language.fill(
            key!("board.progress"),
            &[("done", &done.to_string()), ("total", &total.to_string())],
        );
        let assigned: &[Uuid] = state
            .assigning
            .and_then(|step| task.subtasks.iter().find(|row| row.id == step))
            .map_or(&[], |step| step.assignee_ids.as_slice());
        let people: Vec<Choice> = state
            .members
            .as_ref()
            .map(|members| task::assignable(&members.members, me))
            .unwrap_or_default()
            .into_iter()
            .map(|member| Choice {
                text: member.display_name.as_str().into(),
                detail: SharedString::new(),
                picture: Image::default(),
                chosen: assigned.contains(&member.user_id),
            })
            .collect();
        let people_note = if state.members_failed && state.members.is_none() {
            language.text(key!("tasks.membersFailed"))
        } else if people.len() <= 1 && state.members.is_some() {
            language.text(key!("tasks.onlyYou"))
        } else {
            ""
        };
        let last = state
            .last
            .and_then(|step| task.subtasks.iter().position(|row| row.id == step))
            .map_or(-1, whole);
        model.set_editable(state.editable);
        model.set_due_before_start(state.dates_problem);
        model.set_progress(progress.into());
        model.set_steps(ModelRc::new(VecModel::from(steps)));
        model.set_people(ModelRc::new(VecModel::from(people)));
        model.set_people_note(people_note.into());
        model.set_last_step(last);
        model.set_problem(
            state
                .problem
                .map(|key| language.text(key))
                .unwrap_or_default()
                .into(),
        );
        model.set_shown(true);
    }
}
