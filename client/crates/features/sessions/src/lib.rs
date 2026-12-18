//! The Çalışma oturumu screen (T8.5.9, T8.5.10, PRD `W1`–`W10`, ADR-0015): the list of open
//! sessions and invitations (`W10`), then one session, personal or shared with friends (`W6`): the
//! clock of the slice at hand, the log of slices and the totals. The screen is in
//! `ui/slint/features/sessions`; the arithmetic is in [`client_core::work`]; the list and what is
//! shared are in `shared.rs`.
//!
//! - The server owns the timer. The panel keeps the offset of the server's clock from the last
//!   answer and works the face out again on every tick, so time in the background or asleep is
//!   counted like any other (ARCHITECTURE §11).
//! - The screen's timer asks for a tick once a second, only while a slice runs and the screen is
//!   shown; a tick changes only the clock's few properties.
//! - A countdown that reaches zero in a session that stops there is read again: the server stops
//!   it at zero (`W8`). Either way the end is told once with a toast (`W9`); the system
//!   notification and the chime are the platforms' (T8.8.2, T8.8.8).
//! - A shared session has one timer for everyone; each participant has their own item and log.
//!   Whoever opened it closes it for everyone, the others leave; when it closes under someone,
//!   they are told so and go back to the list.
//!
//! Everything runs on the interface thread; the [`Store`] does the waiting.

mod shared;
mod words;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use chrono::{DateTime, Local, TimeDelta, Utc};
use client_core::api::{ApiError, Submission};
use client_core::clock::Clock;
use client_core::contracts::items::Item;
use client_core::contracts::page::Page;
use client_core::contracts::sessions::{
    Command, ItemScope, ItemStatsList, OnEnd, SessionInvitation, SessionStats, SessionSummary,
    State, WorkSession,
};
use client_core::contracts::social::Friend;
use client_core::i18n::{Key, Language, Localization};
use client_core::key;
use client_core::state::{Data, Mutation, Query, Snapshot, Status, Store, Topic};
use client_core::work::{self, Preset};
use client_ui::sessions::{
    Bar, Choice, SessionItemRow, SessionPage, SessionPastRow, SessionPickRow, SessionPresetRow,
    TabItem,
};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, VecModel, Weak};
use uuid::Uuid;

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    pub toasts: Toasts,
    pub clock: Arc<dyn Clock>,
}

/// Fills `SessionPage` and answers it. Clones share the same state.
pub struct SessionPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for SessionPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: Surroundings,
    state: RefCell<Known>,
}

/// What the screen shows (`W10`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum View {
    /// The open sessions and invitations.
    #[default]
    List,
    /// The personal session, or the card that opens it.
    Personal,
    /// A shared session.
    Shared(Uuid),
}

#[derive(Default)]
#[allow(clippy::struct_excessive_bools)]
struct Known {
    me: Option<Uuid>,
    view: View,
    /// The session shown.
    session: Option<Arc<WorkSession>>,
    /// The open personal session, for the list; `None` when there is none.
    personal: Option<Arc<WorkSession>>,
    personal_loading: bool,
    shared: Option<Arc<Vec<WorkSession>>>,
    invitations: Option<Arc<Vec<SessionInvitation>>>,
    friends: Option<Arc<Vec<Friend>>>,
    /// The shared session shown was closed for everyone (`W10`).
    gone: bool,
    /// An invitation went out (`W6`).
    invited: bool,
    /// What the list's rows open, in order.
    opens: Vec<View>,
    /// The friends the invite buttons call, in order.
    invitable: Vec<Uuid>,
    session_following: Option<JoinHandle<()>>,
    /// The server's clock minus ours, from the session's last answer.
    offset: TimeDelta,
    none: bool,
    loading: bool,
    failed: bool,
    busy: bool,
    problem: Option<Key>,
    start_error: bool,
    settings_error: bool,
    /// What a pomodoro does at zero, as the settings window has it (`W8`).
    ending: OnEnd,
    items: Option<Arc<Page<Item>>>,
    search: String,
    /// What the picker shows, in order.
    picks: Vec<Uuid>,
    /// The countdown whose end was told, so it is told once (`W9`).
    told: Option<(Uuid, Option<DateTime<Utc>>, i64)>,
    /// The countdown that was read again at zero (`W8`).
    settled: Option<(Uuid, Option<DateTime<Utc>>, i64)>,
    stats: Option<Arc<SessionStats>>,
    stats_failed: bool,
    scope: ItemScope,
    item_stats: Option<Arc<ItemStatsList>>,
    history: Option<Arc<Vec<SessionSummary>>>,
    following: Vec<JoinHandle<()>>,
    scope_following: Option<JoinHandle<()>>,
}

/// Follows `query`, giving each snapshot to `put` until the panel is gone.
fn follow<W, T>(
    inner: &Rc<Inner<W>>,
    query: &Query<T>,
    put: impl Fn(&SessionPanel<W>, Snapshot<T>) + 'static,
) -> Option<JoinHandle<()>>
where
    W: ComponentHandle + 'static,
    T: Data,
    for<'a> SessionPage<'a>: Global<'a, W>,
{
    let mut observer = inner.around.store.observe(query);
    let weak = Rc::downgrade(inner);
    let started = slint::spawn_local(async move {
        loop {
            let Some(inner) = weak.upgrade() else {
                return;
            };
            put(&SessionPanel { inner }, observer.snapshot());
            if !observer.changed().await {
                return;
            }
        }
    });
    match started {
        Ok(handle) => Some(handle),
        Err(error) => {
            tracing::error!(%error, "the session cannot be followed");
            None
        }
    }
}

const SCOPES: [ItemScope; 3] = [ItemScope::Today, ItemScope::Week, ItemScope::All];

fn scope_index(scope: ItemScope) -> i32 {
    match scope {
        ItemScope::Today => 0,
        ItemScope::Week => 1,
        ItemScope::All => 2,
    }
}

/// The countdown at hand, to tell its end once.
fn countdown_of(session: &WorkSession) -> (Uuid, Option<DateTime<Utc>>, i64) {
    (
        session.id,
        session.timer.started_at,
        session.timer.accumulated_ms,
    )
}

impl<W> SessionPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> SessionPage<'a>: Global<'a, W>,
{
    /// Connects `SessionPage` in `window`.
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
        let model = window.global::<SessionPage<'_>>();
        let on = with.clone();
        model.on_tick(move || on(&|panel| panel.tick()));
        let on = with.clone();
        model.on_open_session(move || on(&|panel| panel.open()));
        let on = with.clone();
        model.on_start(move || on(&|panel| panel.start()));
        let on = with.clone();
        model.on_pause(move || on(&|panel| panel.send(Command::Pause)));
        let on = with.clone();
        model.on_resume(move || on(&|panel| panel.send(Command::Resume)));
        let on = with.clone();
        model.on_stop(move || on(&|panel| panel.send(Command::Stop)));
        let on = with.clone();
        model.on_open_settings(move || on(&|panel| panel.open_settings()));
        let on = with.clone();
        model.on_ending_chosen(move |index| on(&|panel| panel.choose_ending(index)));
        let on = with.clone();
        model.on_save_settings(move || on(&|panel| panel.save_settings()));
        let on = with.clone();
        model.on_pick(move || on(&|panel| panel.open_picker()));
        let on = with.clone();
        model.on_searched(move |text| on(&|panel| panel.searched(text.as_str())));
        let on = with.clone();
        model.on_picked(move |index| on(&|panel| panel.picked(index)));
        let on = with.clone();
        model.on_clear_item(move || on(&|panel| panel.switch_item(None)));
        let on = with.clone();
        model.on_close_session(move || on(&|panel| panel.close()));
        let on = with.clone();
        model.on_scope_chosen(move |index| on(&|panel| panel.choose_scope(index)));
        let on = with.clone();
        model.on_open_row(move |index| on(&|panel| panel.open_row(index)));
        let on = with.clone();
        model.on_start_personal(move || on(&|panel| panel.start_personal()));
        let on = with.clone();
        model.on_start_shared(move || on(&|panel| panel.start_shared()));
        let on = with.clone();
        model.on_join(move |index| on(&|panel| panel.join(index)));
        let on = with.clone();
        model.on_back(move || on(&|panel| panel.back()));
        let on = with.clone();
        model.on_invite(move |index| on(&|panel| panel.invite(index)));
        model.on_retry(move || with(&|panel| panel.retry()));
        model.set_start_work("25".into());
        model.set_start_short("5".into());
        model.set_start_long("15".into());
        panel.show();
        panel
    }

    /// Follows the sessions of `me`, who signed in, their totals and the items they can go to. The
    /// screen starts on the list (`W10`).
    pub fn follow(&self, me: Uuid) {
        {
            let mut state = self.inner.state.borrow_mut();
            if let Some(handle) = state.session_following.take() {
                handle.abort();
            }
            state.me = Some(me);
            state.view = View::List;
            state.session = None;
            state.personal = None;
            state.gone = false;
        }
        self.follow_all();
    }

    fn retry(&self) {
        let view = self.inner.state.borrow().view;
        self.follow_all();
        if let View::Shared(id) = view {
            self.follow_session(id);
        }
    }

    fn follow_all(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            for handle in state.following.drain(..) {
                handle.abort();
            }
            state.personal_loading = true;
            state.loading = state.view == View::Personal;
            state.failed = false;
        }
        let today = self.today();
        let mut handles = Vec::new();
        handles.extend(follow(&self.inner, &work::current(), |panel, snapshot| {
            panel.answered(snapshot);
        }));
        handles.extend(follow(
            &self.inner,
            &work::stats(work::stats_from(today), today),
            |panel, snapshot| {
                {
                    let mut state = panel.inner.state.borrow_mut();
                    state.stats_failed =
                        matches!(snapshot.status, Status::Failed(_)) && snapshot.data.is_none();
                    if snapshot.data.is_some() {
                        state.stats = snapshot.data;
                    }
                }
                panel.show();
            },
        ));
        handles.extend(follow(&self.inner, &work::history(), |panel, snapshot| {
            if snapshot.data.is_some() {
                panel.inner.state.borrow_mut().history = snapshot.data;
                panel.show();
            }
        }));
        handles.extend(self.follow_list());
        handles.extend(follow(&self.inner, &work::items(), |panel, snapshot| {
            if snapshot.data.is_some() {
                panel.inner.state.borrow_mut().items = snapshot.data;
                panel.show();
            }
        }));
        self.inner.state.borrow_mut().following = handles;
        self.follow_scope();
    }

    fn follow_scope(&self) {
        let scope = {
            let mut state = self.inner.state.borrow_mut();
            if let Some(handle) = state.scope_following.take() {
                handle.abort();
            }
            state.item_stats = None;
            state.scope
        };
        let handle = follow(&self.inner, &work::item_stats(scope), |panel, snapshot| {
            if snapshot.data.is_some() {
                panel.inner.state.borrow_mut().item_stats = snapshot.data;
                panel.show();
            }
        });
        self.inner.state.borrow_mut().scope_following = handle;
        self.show();
    }

    /// The personal session: for the list, and for the screen while it is shown.
    fn answered(&self, snapshot: Snapshot<WorkSession>) {
        let now = self.inner.around.clock.now();
        {
            let mut state = self.inner.state.borrow_mut();
            let shown = state.view == View::Personal;
            state.personal_loading = matches!(snapshot.status, Status::Loading);
            if shown {
                state.loading = state.personal_loading;
            }
            match (&snapshot.status, snapshot.data) {
                (Status::Failed(error), _) if work::is_none(error) => {
                    state.personal = None;
                    if shown {
                        state.none = true;
                        state.failed = false;
                        state.session = None;
                    }
                }
                (Status::Failed(_), None) => {
                    if shown {
                        state.failed = true;
                    }
                }
                (_, Some(session)) => {
                    state.personal = session.open.then(|| Arc::clone(&session));
                    if shown {
                        state.none = !session.open;
                        state.failed = false;
                        Self::take(&mut state, session, now);
                    }
                }
                (_, None) => {}
            }
        }
        self.show();
    }

    /// Keeps the newer of what is known and `session`, with the server clock's offset.
    fn take(state: &mut Known, session: Arc<WorkSession>, now: DateTime<Utc>) {
        let newer = state
            .session
            .as_ref()
            .is_none_or(|known| known.id != session.id || known.server_time <= session.server_time);
        if newer {
            state.offset = work::offset(session.server_time, now);
            if !session.open {
                state.none = true;
            }
            state.session = Some(session);
        }
    }

    fn server_now(&self) -> DateTime<Utc> {
        let offset = self.inner.state.borrow().offset;
        self.inner.around.clock.now() + offset
    }

    fn today(&self) -> chrono::NaiveDate {
        self.inner
            .around
            .clock
            .now()
            .with_timezone(&Local)
            .date_naive()
    }

    fn language(&self) -> Language {
        self.inner.around.localization.current().language
    }

    /// A second went by: the clock again, and the end of a countdown (`W8`, `W9`).
    fn tick(&self) {
        let server_now = self.server_now();
        let (tell, settle) = {
            let mut state = self.inner.state.borrow_mut();
            let Some(session) = state.session.clone() else {
                return;
            };
            let face = work::face(&session.timer, server_now);
            let running = session.timer.state == State::Running;
            let countdown = countdown_of(&session);
            let tell = running && face.overtime && state.told != Some(countdown);
            if tell {
                state.told = Some(countdown);
            }
            let settle = work::ran_out(&session.timer, server_now, session.pomodoro.on_end)
                && state.settled != Some(countdown);
            if settle {
                state.settled = Some(countdown);
            }
            (tell.then_some(session.timer.mode), settle)
        };
        if let Some(mode) = tell {
            let language = self.language();
            let text = if mode == Some(client_core::contracts::sessions::Mode::Break) {
                key!("sessions.endNotice.rest")
            } else {
                key!("sessions.endNotice.work")
            };
            self.inner
                .around
                .toasts
                .show(Toast::info(language.text(text)));
        }
        if settle {
            // The server stops it at zero when it is read.
            self.inner.around.store.invalidate(&[Topic::Sessions]);
        }
        self.show_clock();
    }

    fn open(&self) {
        let config = {
            let Some(window) = self.inner.window.upgrade() else {
                return;
            };
            let model = window.global::<SessionPage<'_>>();
            work::config_of(
                &model.get_start_work(),
                &model.get_start_short(),
                &model.get_start_long(),
                OnEnd::Stop,
            )
        };
        let Some(config) = config else {
            self.inner.state.borrow_mut().start_error = true;
            self.show();
            return;
        };
        self.inner.state.borrow_mut().start_error = false;
        self.submit(work::open(config), |_| {});
    }

    fn start(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let preset =
            Preset::at(window.global::<SessionPage<'_>>().get_preset()).unwrap_or(Preset::Pomodoro);
        let command = {
            let state = self.inner.state.borrow();
            let Some(session) = &state.session else {
                return;
            };
            preset.start(&session.pomodoro, session.timer.item_id)
        };
        self.send(command);
    }

    fn send(&self, command: Command) {
        let Some(id) = self
            .inner
            .state
            .borrow()
            .session
            .as_ref()
            .map(|session| session.id)
        else {
            return;
        };
        self.submit(work::command(id, command), |_| {});
    }

    /// Sends a change to the session; its answer is the session as it is now.
    fn submit(&self, mutation: Mutation, done: impl FnOnce(&Self) + 'static) {
        self.run(mutation, move |panel, session: WorkSession| {
            let now = panel.inner.around.clock.now();
            {
                let mut state = panel.inner.state.borrow_mut();
                if !session.shared {
                    state.none = !session.open;
                }
                Self::take(&mut state, Arc::new(session), now);
            }
            done(panel);
        });
    }

    /// Sends a change; `done` takes its answer. A failure is told under the session.
    fn run<T: serde::de::DeserializeOwned + Send + 'static>(
        &self,
        mutation: Mutation,
        done: impl FnOnce(&Self, T) + 'static,
    ) {
        {
            let mut state = self.inner.state.borrow_mut();
            if state.busy {
                return;
            }
            state.busy = true;
            state.problem = None;
        }
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            let answer: Result<T, ApiError> =
                store.submit(&mut Submission::default(), mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            let panel = Self { inner };
            panel.inner.state.borrow_mut().busy = false;
            match answer {
                Ok(answer) => done(&panel, answer),
                Err(error) => {
                    tracing::warn!(area = "sessions", code = ?error.failure, "a session change failed");
                    panel.inner.state.borrow_mut().problem = Some(key!("sessions.saveFailed"));
                }
            }
            panel.show();
        });
        if let Err(error) = started {
            tracing::error!(%error, "a session change cannot be sent");
            self.inner.state.borrow_mut().busy = false;
        }
    }

    fn open_settings(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let pomodoro = {
            let mut state = self.inner.state.borrow_mut();
            let Some(session) = &state.session else {
                return;
            };
            let pomodoro = session.pomodoro;
            state.ending = pomodoro.on_end;
            state.settings_error = false;
            pomodoro
        };
        let model = window.global::<SessionPage<'_>>();
        let minutes = |ms: i64| (ms / 60_000).to_string();
        model.set_set_work(minutes(pomodoro.work_ms).into());
        model.set_set_short(minutes(pomodoro.short_break_ms).into());
        model.set_set_long(minutes(pomodoro.long_break_ms).into());
        model.set_settings_open(true);
        self.show();
    }

    fn choose_ending(&self, index: i32) {
        self.inner.state.borrow_mut().ending = if index == 1 {
            OnEnd::Continue
        } else {
            OnEnd::Stop
        };
        self.show();
    }

    fn save_settings(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<SessionPage<'_>>();
        let (id, ending) = {
            let state = self.inner.state.borrow();
            let Some(session) = &state.session else {
                return;
            };
            (session.id, state.ending)
        };
        let Some(config) = work::config_of(
            &model.get_set_work(),
            &model.get_set_short(),
            &model.get_set_long(),
            ending,
        ) else {
            self.inner.state.borrow_mut().settings_error = true;
            self.show();
            return;
        };
        self.inner.state.borrow_mut().settings_error = false;
        let weak = self.inner.window.clone();
        self.submit(work::settings(id, config), move |_| {
            if let Some(window) = weak.upgrade() {
                window.global::<SessionPage<'_>>().set_settings_open(false);
            }
        });
    }

    fn open_picker(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            let running = state
                .session
                .as_ref()
                .is_some_and(|session| session.timer.state == State::Running);
            if running {
                return;
            }
            state.search.clear();
        }
        if let Some(window) = self.inner.window.upgrade() {
            let model = window.global::<SessionPage<'_>>();
            model.set_search("".into());
            model.set_picker_open(true);
        }
        self.show();
    }

    fn searched(&self, text: &str) {
        text.clone_into(&mut self.inner.state.borrow_mut().search);
        self.show();
    }

    fn picked(&self, index: i32) {
        let item = {
            let state = self.inner.state.borrow();
            usize::try_from(index)
                .ok()
                .and_then(|index| state.picks.get(index).copied())
        };
        if item.is_some() {
            self.switch_item(item);
        }
    }

    /// Another item, or none (`W3`): a new slice while paused, the next start's item while stopped.
    fn switch_item(&self, item: Option<Uuid>) {
        let weak = self.inner.window.clone();
        let Some(id) = self
            .inner
            .state
            .borrow()
            .session
            .as_ref()
            .map(|session| session.id)
        else {
            return;
        };
        self.submit(
            work::command(id, Command::SwitchItem { item_id: item }),
            move |_| {
                if let Some(window) = weak.upgrade() {
                    window.global::<SessionPage<'_>>().set_picker_open(false);
                }
            },
        );
    }

    /// Closes the session, or leaves a friend's shared one (`W1`, `W6`); then the list.
    fn close(&self) {
        let (id, leaves) = {
            let state = self.inner.state.borrow();
            let Some(session) = state.session.as_deref() else {
                return;
            };
            let leaves = state.me.is_some_and(|me| work::leaves(session, me));
            (session.id, leaves)
        };
        if leaves {
            self.run(work::leave(id), |panel, _: client_core::api::Nothing| {
                panel.back();
            });
        } else {
            self.submit(work::close(id), Self::back);
        }
    }

    fn choose_scope(&self, index: i32) {
        let Some(scope) = usize::try_from(index)
            .ok()
            .and_then(|index| SCOPES.get(index).copied())
        else {
            return;
        };
        self.inner.state.borrow_mut().scope = scope;
        self.follow_scope();
    }

    /// The names of what time went to; an item the user cannot see stays unnamed.
    fn titles(&self) -> HashMap<Uuid, (String, String)> {
        let language = self.language();
        self.inner
            .state
            .borrow()
            .items
            .iter()
            .flat_map(|page| page.items.iter())
            .map(|item| {
                (
                    item.id,
                    (item.title.clone(), words::kind(&item.kind, language)),
                )
            })
            .collect()
    }

    /// Only what a tick changes.
    fn show_clock(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.language();
        let server_now = self.server_now();
        let state = self.inner.state.borrow();
        let model = window.global::<SessionPage<'_>>();
        let Some(session) = state.session.as_deref() else {
            model.set_running(false);
            return;
        };
        let timer = &session.timer;
        let face = work::face(timer, server_now);
        let clock = work::clock_text(face.ms, face.countdown);
        let mode = words::mode_name(timer.mode, language);
        model.set_clock(clock.as_str().into());
        model.set_mode_name(mode.as_str().into());
        model.set_clock_label(words::clock_label(&mode, &clock, face.countdown, language).into());
        model.set_countdown(face.countdown);
        model.set_overtime(face.overtime && timer.state != State::Stopped);
        model.set_share(match timer.planned_ms {
            Some(planned) if planned > 0 => {
                work::bar_share(work::elapsed_ms(timer, server_now), planned)
            }
            _ => 0.0,
        });
        model.set_status(words::status(timer.state, face, language).into());
        model.set_running(timer.state == State::Running);
        model.set_state(match timer.state {
            State::Running => 0,
            State::Paused => 1,
            State::Stopped => 2,
        });
        let log = work::log(&session.segments, timer, server_now);
        if log.iter().any(|entry| entry.current) {
            let titles = self.titles_of(&state);
            model.set_log(ModelRc::new(VecModel::from(words::log_rows(
                &log, &titles, language,
            ))));
        }
    }

    fn titles_of(&self, state: &Known) -> HashMap<Uuid, String> {
        state
            .items
            .iter()
            .flat_map(|page| page.items.iter())
            .map(|item| (item.id, item.title.clone()))
            .collect()
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let language = self.language();
        let locale = self.inner.around.localization.current();
        let server_now = self.server_now();
        let today = self.today();
        let names = self.titles();
        let model = window.global::<SessionPage<'_>>();
        {
            let mut state = self.inner.state.borrow_mut();
            model.set_loading(state.loading);
            model.set_failed(state.failed);
            model.set_none(state.none);
            model.set_busy(state.busy);
            model.set_problem(
                state
                    .problem
                    .map(|key| language.text(key))
                    .unwrap_or_default()
                    .into(),
            );
            let wrong = language.text(key!("sessions.errors.minutes"));
            model.set_start_error(if state.start_error { wrong } else { "" }.into());
            model.set_settings_error(if state.settings_error { wrong } else { "" }.into());
            model.set_endings(ModelRc::new(VecModel::from(
                [
                    key!("sessions.settings.stop"),
                    key!("sessions.settings.continue"),
                ]
                .map(|key| Choice {
                    text: language.text(key).into(),
                    ..Choice::default()
                })
                .to_vec(),
            )));
            model.set_ending(i32::from(state.ending == OnEnd::Continue));
            let pomodoro = state
                .session
                .as_ref()
                .map(|session| session.pomodoro)
                .unwrap_or_default();
            model.set_presets(ModelRc::new(VecModel::from(
                Preset::ALL
                    .iter()
                    .map(|preset| SessionPresetRow {
                        name: words::preset_name(*preset, language).into(),
                        detail: preset
                            .planned_ms(&pomodoro)
                            .map(|ms| {
                                language.fill(
                                    key!("sessions.stats.minutes"),
                                    &[("minutes", &(ms / 60_000).to_string())],
                                )
                            })
                            .unwrap_or_default()
                            .into(),
                    })
                    .collect::<Vec<_>>(),
            )));
            let item = state
                .session
                .as_ref()
                .and_then(|session| session.timer.item_id);
            model.set_has_item(item.is_some());
            model.set_item_title(
                match item {
                    None => language.text(key!("sessions.noItem")).to_owned(),
                    Some(id) => names.get(&id).map_or_else(
                        || language.text(key!("sessions.hiddenItem")).to_owned(),
                        |(title, _)| title.clone(),
                    ),
                }
                .into(),
            );
            // The picker: what time can go to, matching what was typed.
            let needle = state.search.trim().to_lowercase();
            let picks: Vec<&Item> = state
                .items
                .iter()
                .flat_map(|page| page.items.iter())
                .filter(|candidate| candidate.deleted_at.is_none())
                .filter(|candidate| Some(candidate.id) != item)
                .filter(|candidate| {
                    needle.is_empty() || candidate.title.to_lowercase().contains(&needle)
                })
                .collect();
            model.set_picks(ModelRc::new(VecModel::from(
                picks
                    .iter()
                    .map(|candidate| SessionPickRow {
                        title: candidate.title.as_str().into(),
                        kind: words::kind(&candidate.kind, language).into(),
                    })
                    .collect::<Vec<_>>(),
            )));
            state.picks = picks.iter().map(|candidate| candidate.id).collect();
            // The log (`W4`).
            let titles: HashMap<Uuid, String> = names
                .iter()
                .map(|(id, (title, _))| (*id, title.clone()))
                .collect();
            let rows = state.session.as_deref().map_or_else(Vec::new, |session| {
                let log = work::log(&session.segments, &session.timer, server_now);
                words::log_rows(&log, &titles, language)
            });
            model.set_log(ModelRc::new(VecModel::from(rows)));
            // The totals (`W5`).
            model.set_stats_failed(state.stats_failed);
            let stats = state.stats.as_deref();
            model.set_work_total(
                words::total(stats.map_or(0, |stats| stats.work_ms), language).into(),
            );
            model.set_break_total(
                words::total(stats.map_or(0, |stats| stats.break_ms), language).into(),
            );
            let days = work::last_days(today, stats.map_or(&[], |stats| &stats.days));
            let busiest = days.iter().map(|(_, ms)| *ms).max().unwrap_or(0);
            model.set_bars(ModelRc::new(VecModel::from(
                days.iter()
                    .map(|(day, ms)| Bar {
                        given: true,
                        share: work::bar_share(*ms, busiest),
                        name: language
                            .weekday(
                                chrono::Datelike::weekday(day),
                                client_core::i18n::Width::Short,
                            )
                            .into(),
                        label: format!("{}: {}", locale.day(*day), words::total(*ms, language))
                            .into(),
                        strong: *day == today,
                    })
                    .collect::<Vec<_>>(),
            )));
            model.set_bars_label(
                language
                    .count(
                        key!("sessions.stats.lastDays"),
                        i64::try_from(work::STATS_DAYS).unwrap_or(7),
                        &[],
                    )
                    .into(),
            );
            model.set_scopes(ModelRc::new(VecModel::from(
                [
                    key!("sessions.stats.scopes.today"),
                    key!("sessions.stats.scopes.week"),
                    key!("sessions.stats.scopes.all"),
                ]
                .map(|key| TabItem {
                    text: language.text(key).into(),
                    ..TabItem::default()
                })
                .to_vec(),
            )));
            model.set_scope(scope_index(state.scope));
            model.set_items(ModelRc::new(VecModel::from(
                state
                    .item_stats
                    .iter()
                    .flat_map(|list| list.items.iter())
                    .map(|totals| SessionItemRow {
                        title: match totals.item_id {
                            None => language.text(key!("sessions.stats.noItem")).to_owned(),
                            Some(id) => titles.get(&id).cloned().unwrap_or_else(|| {
                                language.text(key!("sessions.hiddenItem")).to_owned()
                            }),
                        }
                        .into(),
                        total: words::total(totals.work_ms, language).into(),
                        line: language
                            .count(
                                key!("sessions.stats.itemLine"),
                                totals.sessions,
                                &[("average", &words::total(totals.average_ms, language))],
                            )
                            .into(),
                    })
                    .collect::<Vec<_>>(),
            )));
            model.set_past(ModelRc::new(VecModel::from(
                state
                    .history
                    .iter()
                    .flat_map(|history| history.iter())
                    .take(10)
                    .map(|past| SessionPastRow {
                        title: words::day_of(past.created_at, language).into(),
                        line: language
                            .count(
                                key!("sessions.stats.sessionLine"),
                                past.segments,
                                &[
                                    ("work", &words::total(past.work_ms, language)),
                                    ("breaks", &words::total(past.break_ms, language)),
                                ],
                            )
                            .into(),
                        open: past.open,
                    })
                    .collect::<Vec<_>>(),
            )));
        }
        self.show_list(&model, language);
        self.show_clock();
    }
}
