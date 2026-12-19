//! The personal task board (T8.5.1, PRD `G3a`, `G6`, `G6a`, `G7`, ADR-0014, ADR-0036). The
//! screen is in `ui/slint/features/tasks`; where a card lands is in [`client_core::board`].
//!
//! - The board follows the server; a move or a column change shows at once and the board is asked
//!   for again afterwards, so a refusal puts the server's order back. Changes made elsewhere come
//!   in through the live channel (every object change refreshes it).
//! - The tag filter (`E6`) and the quick filters hide cards; columns stay, and a card dropped on a
//!   filtered board lands after the card shown above it.
//! - The ring and X complete every open step of a task; "Geri al" reopens only those (`G3a`).
//!
//! Everything runs on the interface thread; the [`Store`] does the waiting.

mod create;
mod detail;

pub use create::{CreateSurroundings, NewTaskPanel};
pub use detail::{DetailSurroundings, TaskDetailPanel};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use chrono::NaiveDate;
use client_core::api::{ApiError, Change, Failure, Nothing, Submission};
use client_core::board::{self, Due, Metrics, Place, Quick};
use client_core::clock::Clock;
use client_core::colors;
use client_core::contracts::error::ErrorCode;
use client_core::contracts::notebooks::StatusLine;
use client_core::contracts::tasks::{
    Board as Data, BoardCard, CreateBoardColumnRequest, MoveBoardTaskRequest,
    UpdateBoardColumnRequest,
};
use client_core::i18n::{Language, Localization};
use client_core::key;
use client_core::process;
use client_core::state::{Mutation, Status, Store, Topic};
use client_core::tags::TagFilter;
use client_ui::tasks::{Board, BoardCardRow, BoardColumnRow};
use client_ui::toasts::{Toast, Toasts};
use slint::{Color, ComponentHandle, Global, JoinHandle, ModelRc, VecModel, Weak};
use uuid::Uuid;

/// The sizes in `ui/slint/features/tasks/board.slint` (`BoardMetrics`); the column's place comes
/// from the window, which knows its width. A card is taller when cards show a process line.
const CARD: f32 = 104.0;
const LINED_CARD: f32 = 126.0;
const LEFT: f32 = 16.0;
const TOP: f32 = 12.0 + 56.0;

/// What the board needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    pub clock: Arc<dyn Clock>,
    /// The tag filter the strip turns on (`E6`).
    pub filter: TagFilter,
    pub toasts: Toasts,
    /// Opens a task over the board.
    pub open: Rc<dyn Fn(Uuid)>,
}

/// Fills `Board` and answers it. Clones share the same state.
pub struct TasksPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for TasksPanel<W> {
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

struct State {
    board: Option<Arc<Data>>,
    /// The board as it is drawn: filtered, so rows on the screen are rows here.
    shown: Data,
    loading: bool,
    failed: bool,
    problem: bool,
    quick: Quick,
    scrolls: Vec<f32>,
    target: Option<Place>,
    /// The loops that follow the board and the tag filter.
    following: Vec<JoinHandle<()>>,
    submissions: HashMap<String, Submission>,
    /// The last process lines of the cards (`S3`), the ids they are for, and their follower.
    lines: HashMap<Uuid, StatusLine>,
    line_ids: Vec<Uuid>,
    lines_following: Option<JoinHandle<()>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            board: None,
            shown: empty(),
            loading: false,
            failed: false,
            problem: false,
            quick: Quick::All,
            scrolls: Vec::new(),
            target: None,
            following: Vec::new(),
            submissions: HashMap::new(),
            lines: HashMap::new(),
            line_ids: Vec::new(),
            lines_following: None,
        }
    }
}

fn empty() -> Data {
    Data {
        columns: Vec::new(),
    }
}

impl<W> TasksPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Board<'a>: Global<'a, W>,
{
    /// Connects `Board` in `window`.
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
        let model = window.global::<Board<'_>>();
        let on = with.clone();
        model.on_choose_quick(move |index| on(&|panel| panel.choose_quick(index)));
        let on = with.clone();
        model
            .on_pointer(move |x, y, across, place| on(&|panel| panel.pointer(x, y, across, place)));
        let on = with.clone();
        model.on_scrolled(move |column, y| on(&|panel| panel.scrolled(column, y)));
        let weak = Rc::downgrade(&panel.inner);
        model.on_commit(move |column, row| {
            weak.upgrade()
                .is_some_and(|inner| Self { inner }.commit(column, row))
        });
        let on = with.clone();
        model.on_move_to(move |column, row, to| on(&|panel| panel.move_to(column, row, to)));
        let on = with.clone();
        model.on_step(move |column, row, by| on(&|panel| panel.step(column, row, by)));
        let on = with.clone();
        model.on_complete(move |column, row| on(&|panel| panel.complete_at(column, row)));
        let on = with.clone();
        model.on_open(move |column, row| on(&|panel| panel.open(column, row)));
        let on = with.clone();
        model.on_add_column(move |name| on(&|panel| panel.add_column(&name)));
        let on = with.clone();
        model.on_rename(move |column, name| on(&|panel| panel.rename(column, &name)));
        let on = with.clone();
        model.on_paint(move |column, code| on(&|panel| panel.paint(column, &code)));
        let on = with.clone();
        model.on_shift(move |column, by| on(&|panel| panel.shift(column, by)));
        let on = with.clone();
        model.on_remove(move |column| on(&|panel| panel.remove(column)));
        model.on_retry(move || with(&|panel| panel.follow()));
        panel
    }

    /// Follows the board of whoever is signed in, and the tag filter.
    pub fn follow(&self) {
        for handle in self.inner.state.borrow_mut().following.drain(..) {
            handle.abort();
        }
        {
            let mut state = self.inner.state.borrow_mut();
            state.loading = true;
            state.failed = false;
        }
        let mut observer = self.inner.around.store.observe(&board::board());
        let weak = Rc::downgrade(&self.inner);
        let board_loop = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                {
                    let mut state = inner.state.borrow_mut();
                    state.loading = matches!(snapshot.status, Status::Loading);
                    state.failed = matches!(snapshot.status, Status::Failed(_));
                    if snapshot.data.is_some() || state.failed {
                        state.board = snapshot.data;
                    }
                }
                Self { inner }.show();
                if !observer.changed().await {
                    break;
                }
            }
            // The session ended: nothing of it stays.
            if let Some(inner) = weak.upgrade() {
                *inner.state.borrow_mut() = State::default();
                Self { inner }.show();
            }
        });
        let mut filter = self.inner.around.filter.subscribe();
        let weak = Rc::downgrade(&self.inner);
        let filter_loop = slint::spawn_local(async move {
            while filter.changed().await.is_ok() {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                Self { inner }.show();
            }
        });
        let mut state = self.inner.state.borrow_mut();
        for started in [board_loop, filter_loop] {
            match started {
                Ok(handle) => state.following.push(handle),
                Err(error) => tracing::error!(%error, "the board cannot be followed"),
            }
        }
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

    fn choose_quick(&self, index: i32) {
        let quick = usize::try_from(index)
            .ok()
            .and_then(|index| Quick::ALL.get(index).copied())
            .unwrap_or_default();
        self.inner.state.borrow_mut().quick = quick;
        self.show();
    }

    /// The card shown at `column`, `row`.
    fn card_at(&self, column: i32, row: i32) -> Option<BoardCard> {
        let (column, row) = (usize::try_from(column).ok()?, usize::try_from(row).ok()?);
        let state = self.inner.state.borrow();
        state.shown.columns.get(column)?.cards.get(row).cloned()
    }

    fn column_id(&self, column: i32) -> Option<Uuid> {
        let column = usize::try_from(column).ok()?;
        let state = self.inner.state.borrow();
        state.shown.columns.get(column).map(|column| column.id)
    }

    // ---- Dragging (ADR-0036) ----

    fn pointer(&self, x: f32, y: f32, across: f32, place: f32) {
        let metrics = Metrics {
            card: self.card_height(),
            column: place,
            left: LEFT,
            top: TOP,
        };
        let (target, scroll) = {
            let mut state = self.inner.state.borrow_mut();
            let counts: Vec<usize> = state
                .shown
                .columns
                .iter()
                .map(|column| column.cards.len())
                .collect();
            state.target = board::drop_target(metrics, (x, y), across, &state.scrolls, &counts);
            let scroll = state
                .target
                .and_then(|(column, _)| state.scrolls.get(column).copied())
                .unwrap_or_default();
            (state.target, scroll)
        };
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<Board<'_>>();
        let (column, row) = target.map_or((-1, -1), |(column, row)| (whole(column), whole(row)));
        model.set_drop_column(column);
        model.set_drop_row(row);
        model.set_landing_y(TOP + row.max(0) as f32 * self.card_height() - scroll);
    }

    /// What `BoardMetrics.card` is now.
    fn card_height(&self) -> f32 {
        if self.lined() { LINED_CARD } else { CARD }
    }

    /// Some card on the board has a process line (`S3`).
    fn lined(&self) -> bool {
        let state = self.inner.state.borrow();
        state.shown.columns.iter().any(|column| {
            column
                .cards
                .iter()
                .any(|card| state.lines.contains_key(&card.task_id))
        })
    }

    fn scrolled(&self, column: i32, y: f32) {
        let Ok(column) = usize::try_from(column) else {
            return;
        };
        let mut state = self.inner.state.borrow_mut();
        if state.scrolls.len() <= column {
            state.scrolls.resize(column + 1, 0.0);
        }
        state.scrolls[column] = y;
    }

    /// The card at `column`, `row` was let go; `true` when it moves.
    fn commit(&self, column: i32, row: i32) -> bool {
        let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row)) else {
            return false;
        };
        let (moved, scroll) = {
            let state = self.inner.state.borrow();
            let Some(to) = state.target else {
                return false;
            };
            let landing = board::landing((column, row), to).unwrap_or(row);
            let scroll = state.scrolls.get(to.0).copied().unwrap_or_default();
            (
                board::drop_request(&state.shown, (column, row), to)
                    .map(|(task, request)| (task, request, landing)),
                scroll,
            )
        };
        let Some((task, request, landing)) = moved else {
            return false;
        };
        if let Some(window) = self.inner.window.upgrade() {
            window
                .global::<Board<'_>>()
                .set_landing_y(TOP + landing as f32 * self.card_height() - scroll);
        }
        self.send_move(task, request);
        true
    }

    fn move_to(&self, column: i32, row: i32, to: i32) {
        let (Some(card), Some(target)) = (self.card_at(column, row), self.column_id(to)) else {
            return;
        };
        self.send_move(card.task_id, board::to_column(target));
    }

    fn step(&self, column: i32, row: i32, by: i32) {
        let Some(card) = self.card_at(column, row) else {
            return;
        };
        let request = board::step_request(&self.inner.state.borrow().shown, card.task_id, by);
        if let Some(request) = request {
            self.send_move(card.task_id, request);
        }
    }

    fn send_move(&self, task: Uuid, request: MoveBoardTaskRequest) {
        let shown = request.clone();
        let mutation = Mutation::new(Change::put(format!("/board/tasks/{task}")).json(&request))
            .edit(&board::board(), move |data| {
                board::moved(data, task, &shown)
            });
        self.send(format!("move {task}"), mutation);
    }

    // ---- Columns (`G6a`) ----

    fn add_column(&self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let body = CreateBoardColumnRequest {
            name: name.to_owned(),
        };
        // The new column's id comes from the server; asking again shows it.
        let mutation =
            Mutation::new(Change::post("/board/columns").json(&body)).edit(&board::board(), |_| {});
        self.send(format!("add {name}"), mutation);
    }

    fn update_column(
        &self,
        column: i32,
        body: UpdateBoardColumnRequest,
        edit: impl Fn(&mut Data, Uuid) + Send + Sync + 'static,
    ) {
        let Some(id) = self.column_id(column) else {
            return;
        };
        let key = format!(
            "column {id} {}",
            serde_json::to_string(&body).unwrap_or_default()
        );
        let mutation = Mutation::new(Change::patch(format!("/board/columns/{id}")).json(&body))
            .edit(&board::board(), move |data| edit(data, id));
        self.send(key, mutation);
    }

    fn rename(&self, column: i32, name: &str) {
        let name = name.trim().to_owned();
        let same = usize::try_from(column).ok().is_some_and(|index| {
            self.inner
                .state
                .borrow()
                .shown
                .columns
                .get(index)
                .is_some_and(|column| column.name == name)
        });
        if name.is_empty() || same {
            return;
        }
        let body = UpdateBoardColumnRequest {
            name: Some(name.clone()),
            ..UpdateBoardColumnRequest::default()
        };
        self.update_column(column, body, move |data, id| {
            if let Some(column) = data.columns.iter_mut().find(|column| column.id == id) {
                column.name.clone_from(&name);
            }
        });
    }

    fn paint(&self, column: i32, code: &str) {
        let code = code.to_owned();
        let body = UpdateBoardColumnRequest {
            // Empty takes the color away.
            color: Some(code.clone()),
            ..UpdateBoardColumnRequest::default()
        };
        self.update_column(column, body, move |data, id| {
            if let Some(column) = data.columns.iter_mut().find(|column| column.id == id) {
                column.color = (!code.is_empty()).then(|| code.clone());
            }
        });
    }

    fn shift(&self, column: i32, by: i32) {
        let Ok(index) = usize::try_from(column) else {
            return;
        };
        let ids: Vec<Uuid> = self
            .inner
            .state
            .borrow()
            .shown
            .columns
            .iter()
            .map(|column| column.id)
            .collect();
        let Some(after) = board::column_step(&ids, index, by) else {
            return;
        };
        let body = UpdateBoardColumnRequest {
            after_column_id: Some(after),
            ..UpdateBoardColumnRequest::default()
        };
        self.update_column(column, body, move |data, id| {
            let Some(from) = data.columns.iter().position(|column| column.id == id) else {
                return;
            };
            let moving = data.columns.remove(from);
            let at = data
                .columns
                .iter()
                .position(|column| column.id == after)
                .map_or(data.columns.len(), |at| at + 1);
            data.columns.insert(at, moving);
        });
    }

    /// Deletes a column; its cards go to the inbox (`G6a`).
    fn remove(&self, column: i32) {
        let Some(id) = self.column_id(column) else {
            return;
        };
        let mutation = Mutation::new(Change::delete(format!("/board/columns/{id}"))).edit(
            &board::board(),
            move |data| {
                let Some(from) = data.columns.iter().position(|column| column.id == id) else {
                    return;
                };
                let gone = data.columns.remove(from);
                if let Some(inbox) = data.columns.iter_mut().find(|column| column.is_inbox) {
                    inbox.cards.extend(gone.cards);
                }
            },
        );
        self.send(format!("remove {id}"), mutation);
    }

    /// Sends a board change. The same change again goes with the same key.
    fn send(&self, key: String, mutation: Mutation) {
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            state.problem = false;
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
                tracing::warn!(area = "board", code = ?error.failure, "a board change failed");
                let mut state = inner.state.borrow_mut();
                state.problem = true;
                state.submissions.insert(key, submission);
            }
            Self { inner }.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a board change cannot be sent");
        }
    }

    // ---- Opening and completing ----

    fn open(&self, column: i32, row: i32) {
        if let Some(card) = self.card_at(column, row) {
            (self.inner.around.open)(card.task_id);
        }
    }

    fn complete_at(&self, column: i32, row: i32) {
        if let Some(card) = self.card_at(column, row) {
            self.complete(card.task_id, card.title);
        }
    }

    /// Completes every open step of `task` and offers to take back only those (`G3a`).
    pub fn complete(&self, task: Uuid, title: String) {
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let steps = match open_steps(&store, task).await {
                Ok(steps) => steps,
                Err(error) => {
                    if let Some(inner) = weak.upgrade() {
                        Self { inner }.failed(&error);
                    }
                    return;
                }
            };
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            let language = panel.language();
            if steps.is_empty() {
                panel.inner.around.toasts.show(Toast::info(
                    language.fill(key!("tasks.alreadyDone"), &[("title", &title)]),
                ));
                return;
            }
            drop(panel);
            if let Err(error) = each_step(&store, task, &steps, "complete").await {
                if let Some(inner) = weak.upgrade() {
                    Self { inner }.failed(&error);
                }
                return;
            }
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            let undo = {
                let store = store.clone();
                let weak = weak.clone();
                move || {
                    let started = slint::spawn_local(async move {
                        if let Err(error) = each_step(&store, task, &steps, "reopen").await
                            && let Some(inner) = weak.upgrade()
                        {
                            Self { inner }.failed(&error);
                        }
                    });
                    if let Err(error) = started {
                        tracing::error!(%error, "the steps cannot be reopened");
                    }
                }
            };
            panel.inner.around.toasts.show(
                Toast::done(language.fill(key!("tasks.completed"), &[("title", &title)]))
                    .action(language.text(key!("tasks.undo")), undo),
            );
        });
        if let Err(error) = started {
            tracing::error!(%error, "a task cannot be completed");
        }
    }

    fn failed(&self, error: &ApiError) {
        let denied = matches!(error.failure, Failure::Server(ErrorCode::Forbidden));
        let key = if denied {
            key!("tasks.notAllowed")
        } else {
            key!("tasks.saveFailed")
        };
        tracing::warn!(area = "board", code = ?error.failure, "completing a task failed");
        self.inner
            .around
            .toasts
            .show(Toast::failed(self.language().text(key)));
    }

    // ---- Drawing ----

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.language();
        let today = self.today();
        let filter = self.inner.around.filter.current();
        let kept = filter.is_on().then_some(filter.kept.as_deref()).flatten();
        let mut state = self.inner.state.borrow_mut();
        let full = state.board.as_deref().cloned().unwrap_or_else(empty);
        let tagged = board::shown(&full, kept, Quick::All, today);
        state.shown = board::shown(&full, kept, state.quick, today);
        let (total, late) = board::summary(&tagged, today);
        let columns: Vec<BoardColumnRow> = state
            .shown
            .columns
            .iter()
            .map(|column| {
                let cards: Vec<BoardCardRow> = column
                    .cards
                    .iter()
                    .map(|card| {
                        let line = state
                            .lines
                            .get(&card.task_id)
                            .map(|line| process::line_text(line, today, language))
                            .unwrap_or_default();
                        card_row(card, language, today, line)
                    })
                    .collect();
                BoardColumnRow {
                    id: column.id.to_string().into(),
                    name: if column.is_inbox {
                        language.text(key!("board.inbox")).into()
                    } else {
                        column.name.as_str().into()
                    },
                    inbox: column.is_inbox,
                    code: column.color.clone().unwrap_or_default().into(),
                    tint: column
                        .color
                        .as_deref()
                        .and_then(colors::channels)
                        .map_or(Color::from_argb_u8(0, 0, 0, 0), |[red, green, blue]| {
                            Color::from_rgb_u8(red, green, blue)
                        }),
                    cards: ModelRc::new(VecModel::from(cards)),
                }
            })
            .collect();
        let summary = if state.board.is_none() {
            String::new()
        } else if late == 0 {
            language.count(key!("tasks.summary"), count(total), &[])
        } else {
            let late_text = late.to_string();
            language.count(
                key!("tasks.summaryLate"),
                count(total),
                &[("late", &late_text)],
            )
        };
        let model = window.global::<Board<'_>>();
        model.set_columns(ModelRc::new(VecModel::from(columns)));
        model.set_loading(state.loading);
        model.set_failed(state.failed);
        model.set_problem(state.problem);
        model.set_summary(summary.into());
        model.set_quick(whole(
            Quick::ALL
                .iter()
                .position(|quick| *quick == state.quick)
                .unwrap_or_default(),
        ));
        model.set_late(whole(late));
        drop(state);
        model.set_lined(self.lined());
        self.follow_lines();
    }

    /// Follows the last process lines of the cards on the screen (`S3`); a new set of cards asks
    /// again, the same set keeps what it follows.
    fn follow_lines(&self) {
        let ids: Vec<Uuid> = {
            let state = self.inner.state.borrow();
            let mut ids: Vec<Uuid> = state
                .shown
                .columns
                .iter()
                .flat_map(|column| column.cards.iter().map(|card| card.task_id))
                .collect();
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
}

/// The open steps of `task`, as the server has them now.
async fn open_steps(store: &Store, task: Uuid) -> Result<Vec<Uuid>, ApiError> {
    let mut observer = store.observe(&board::task(task));
    loop {
        let snapshot = observer.snapshot();
        match (snapshot.status, snapshot.data) {
            (Status::Failed(error), _) => return Err(error),
            (Status::Ready, Some(task)) => return Ok(board::open_steps(&task)),
            _ => {}
        }
        if !observer.changed().await {
            return Ok(Vec::new());
        }
    }
}

/// Completes or reopens (`action`) each of `steps`, one after the other.
async fn each_step(
    store: &Store,
    task: Uuid,
    steps: &[Uuid],
    action: &str,
) -> Result<(), ApiError> {
    for step in steps {
        let mutation = Mutation::new(Change::post(format!(
            "/tasks/{task}/subtasks/{step}/{action}"
        )))
        .affects([Topic::Item(task), Topic::Items]);
        let mut submission = Submission::default();
        let _: Nothing = store.submit(&mut submission, mutation).await?;
    }
    Ok(())
}

/// A card as `BoardCardRow` draws it.
fn card_row(card: &BoardCard, language: Language, today: NaiveDate, line: String) -> BoardCardRow {
    let done = card.subtasks_done.to_string();
    let total = card.subtasks_total.to_string();
    let finished = board::is_done(card);
    let progress = language.fill(
        if finished {
            key!("board.progressDone")
        } else {
            key!("board.progress")
        },
        &[("done", &done), ("total", &total)],
    );
    let due = board::due(card.due_date, today);
    let due_text = match due {
        Due::None => language.text(key!("board.noDate")).to_owned(),
        Due::Yesterday => language.text(key!("board.due.yesterday")).to_owned(),
        Due::Today => language.text(key!("board.due.today")).to_owned(),
        Due::Tomorrow => language.text(key!("board.due.tomorrow")).to_owned(),
        Due::Late(days) => language.count(key!("board.due.late"), days, &[]),
        Due::On(day, month) => format!(
            "{day} {}",
            language.month(month, client_core::i18n::Width::Short)
        ),
    };
    BoardCardRow {
        id: card.task_id.to_string().into(),
        title: card.title.as_str().into(),
        progress: progress.into(),
        share: if card.subtasks_total > 0 {
            card.subtasks_done as f32 / card.subtasks_total as f32
        } else {
            0.0
        },
        done: finished,
        late: board::is_late(card, today),
        due: due_text.into(),
        dated: due != Due::None,
        line: line.into(),
    }
}

fn whole(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn count(number: usize) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_says_its_steps_and_its_day() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let card = BoardCard {
            task_id: Uuid::from_u128(1),
            title: "Rapor".into(),
            start_date: None,
            due_date: NaiveDate::from_ymd_opt(2026, 12, 14),
            subtasks_done: 1,
            subtasks_total: 4,
        };
        let row = card_row(&card, Language::Turkish, today, String::new());
        assert_eq!(row.progress, "1/4 alt adım");
        assert_eq!(row.due, "3 gün geçti");
        assert!(row.late && row.dated && !row.done);
        assert!((row.share - 0.25).abs() < f32::EPSILON);
        let done = BoardCard {
            subtasks_done: 4,
            due_date: NaiveDate::from_ymd_opt(2027, 1, 2),
            ..card
        };
        let row = card_row(&done, Language::Turkish, today, String::new());
        assert_eq!(row.progress, "4/4 · tamam");
        assert_eq!(row.due, "2 Oca");
        assert!(row.done && !row.late);
    }
}
