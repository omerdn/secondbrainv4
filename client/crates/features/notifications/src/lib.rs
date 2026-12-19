//! The notification center (T8.7.2, PRD `BL1`–`BL4`): the unread notifications, the read ones under
//! their own tab, invitations answered where they are told, and the channels of every type. The
//! screen is `ui/slint/features/notifications`.
//!
//! - Pressing a notification marks it read and opens what it is about. The unread list is the one
//!   the badge follows, so the badge drops at once.
//! - What the user can no longer see is not shown: the screen it opens asks the server, and an
//!   object whose kind has to be read first is not opened at all if the server will not say.
//! - An answered invitation states its answer (`BL4`). It stays in sight until the screen is left,
//!   although answering marks it read.
//! - The read list and the preferences are read only when they are first looked at.
//!
//! Everything here runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Local, Utc};
use client_core::api::{ApiError, Change, Nothing, Submission};
use client_core::contracts::items::Item;
use client_core::contracts::notifications::{
    Channel, InvitationAnswer, Notification, NotificationKind, NotificationList,
    NotificationPayload, NotificationPreference, UpdatePreferenceRequest,
};
use client_core::i18n::{Locale, Localization};
use client_core::notifications::{self as center, Invitation, Target};
use client_core::route::Route;
use client_core::search::screen_of;
use client_core::state::{Data, Mutation, Query, Status, Store, Topic};
use client_ui::notifications::{
    ChannelChip, NotificationCenter, NotificationRow, PreferenceRow, SummaryPartRow,
};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel, Weak};
use uuid::Uuid;

/// Opens a screen, maybe with an object over it.
pub type Open = Rc<dyn Fn(Route)>;

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
    pub open: Open,
}

/// Fills `NotificationCenter` and answers it. Clones share the same state.
pub struct NotificationsPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for NotificationsPanel<W> {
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

#[derive(Default)]
struct State {
    signed_in: bool,
    read_tab: bool,
    unread: Option<Arc<NotificationList>>,
    unread_status: Option<Status>,
    read: Option<Arc<NotificationList>>,
    read_status: Option<Status>,
    preferences: Option<Arc<Vec<NotificationPreference>>>,
    preferences_status: Option<Status>,
    /// Answered here and so read; they stay in the unread list until the screen is left (`BL4`).
    kept: Vec<Notification>,
    answers: HashMap<Uuid, InvitationAnswer>,
    /// Being answered, and whether the answer is yes.
    answering: HashMap<Uuid, bool>,
    answer_failed: HashSet<Uuid>,
    reading_all: bool,
    read_failed: bool,
    gone: bool,
    saving: bool,
    save_failed: bool,
    following: Vec<JoinHandle<()>>,
    reading_read: bool,
    reading_preferences: bool,
    submissions: HashMap<String, Submission>,
}

/// What a change does to the screen when the server has answered.
#[derive(Clone, Copy)]
enum Kind {
    Read,
    ReadAll,
    Answer {
        notification: Uuid,
        answer: InvitationAnswer,
    },
    Save,
}

impl<W> NotificationsPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> NotificationCenter<'a>: Global<'a, W>,
{
    /// Connects `NotificationCenter` in `window`. Nothing is read until [`follow`](Self::follow).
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
        let model = window.global::<NotificationCenter<'_>>();
        let on = with.clone();
        model.on_tab_chosen(move |tab| on(&|panel| panel.choose(tab == 1)));
        let on = with.clone();
        model.on_pressed(move |id| on(&|panel| panel.pressed(&id)));
        let on = with.clone();
        model.on_answer(move |id, yes| on(&|panel| panel.answer(&id, yes)));
        let on = with.clone();
        model.on_read_all(move || on(&|panel| panel.read_all()));
        let on = with.clone();
        model.on_preferences_opened(move || on(&|panel| panel.preferences_opened()));
        let on = with.clone();
        model.on_toggle(move |kind, channel| on(&|panel| panel.toggle(&kind, &channel)));
        model.on_retry(move || with(&|panel| panel.retry()));
        panel
    }

    /// Starts with a user signed in.
    pub fn follow(&self) {
        self.stop();
        *self.inner.state.borrow_mut() = State {
            signed_in: true,
            ..State::default()
        };
        let watched = self.watch(center::list(false), |state, status, data| {
            state.unread_status = Some(status);
            if data.is_some() {
                state.unread = data;
            }
        });
        self.inner.state.borrow_mut().following.extend(watched);
        self.show();
    }

    /// The screen came into sight: what was answered here leaves the unread list, and what is said
    /// about the last press goes.
    pub fn refresh(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.kept.clear();
            state.gone = false;
            state.read_failed = false;
            state.answer_failed.clear();
        }
        self.inner.around.store.invalidate(&[Topic::Notifications]);
        self.show();
    }

    /// Follows `query` for as long as the session lasts; at its end everything is forgotten.
    fn watch<T: Data>(
        &self,
        query: Query<T>,
        arrived: fn(&mut State, Status, Option<Arc<T>>),
    ) -> Option<JoinHandle<()>> {
        let mut observer = self.inner.around.store.observe(&query);
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                arrived(
                    &mut inner.state.borrow_mut(),
                    snapshot.status,
                    snapshot.data,
                );
                Self { inner }.show();
                if !observer.changed().await {
                    break;
                }
            }
            // The session changed: nothing of it stays.
            if let Some(inner) = weak.upgrade() {
                Self { inner }.forget();
            }
        });
        match started {
            Ok(handle) => Some(handle),
            Err(error) => {
                tracing::error!(%error, "the notifications cannot be followed");
                None
            }
        }
    }

    fn stop(&self) {
        for handle in self.inner.state.borrow_mut().following.drain(..) {
            handle.abort();
        }
    }

    fn forget(&self) {
        self.stop();
        *self.inner.state.borrow_mut() = State::default();
        self.show();
    }

    fn retry(&self) {
        if self.inner.state.borrow().signed_in {
            self.inner.around.store.invalidate(&[Topic::Notifications]);
        }
    }

    /// The unread ones, or the read ones (`BL4`); the read list is read when it is first chosen.
    fn choose(&self, read: bool) {
        let start = {
            let mut state = self.inner.state.borrow_mut();
            state.read_tab = read;
            let start = read && state.signed_in && !state.reading_read;
            state.reading_read |= start;
            start
        };
        if start {
            let watched = self.watch(center::list(true), |state, status, data| {
                state.read_status = Some(status);
                if data.is_some() {
                    state.read = data;
                }
            });
            self.inner.state.borrow_mut().following.extend(watched);
        }
        self.show();
    }

    fn preferences_opened(&self) {
        let start = {
            let mut state = self.inner.state.borrow_mut();
            state.save_failed = false;
            let start = state.signed_in && !state.reading_preferences;
            state.reading_preferences |= start;
            start
        };
        if start {
            let watched = self.watch(center::preferences(), |state, status, data| {
                state.preferences_status = Some(status);
                if data.is_some() {
                    state.preferences = data;
                }
            });
            self.inner.state.borrow_mut().following.extend(watched);
        }
        self.show();
    }

    /// The notification `id`, wherever it is shown.
    fn find(&self, id: Uuid) -> Option<Notification> {
        let state = self.inner.state.borrow();
        [state.unread.as_deref(), state.read.as_deref()]
            .into_iter()
            .flatten()
            .flat_map(|list| list.notifications.iter())
            .chain(state.kept.iter())
            .find(|notification| notification.id == id)
            .cloned()
    }

    /// Marks it read and opens what it is about (`BL1`).
    fn pressed(&self, id: &str) {
        let Some(notification) = Uuid::parse_str(id).ok().and_then(|id| self.find(id)) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            state.gone = false;
        }
        if notification.read_at.is_none() {
            self.mark_read(notification.id);
        }
        match center::target(&notification.payload) {
            Some(Target::Route(route)) => (self.inner.around.open)(route),
            Some(Target::Item(item)) => self.look_up(item),
            None => self.show(),
        }
    }

    fn mark_read(&self, id: Uuid) {
        self.submit::<Nothing>(
            Kind::Read,
            format!("read {id}"),
            Mutation::new(Change::post(format!("/notifications/{id}/read")))
                .edit(&center::list(false), move |list| {
                    let before = list.notifications.len();
                    list.notifications
                        .retain(|notification| notification.id != id);
                    if list.notifications.len() < before {
                        list.unread = (list.unread - 1).max(0);
                    }
                })
                .affects([Topic::Notifications]),
        );
    }

    /// Reads the object to find its screen; if the server does not give it, nothing of it shows.
    fn look_up(&self, item: Uuid) {
        let query: Query<Item> = Query::new(format!("/items/{item}")).about(Topic::Item(item));
        let mut observer = self.inner.around.store.observe(&query);
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let panel = Self { inner };
                if let Some(found) = snapshot.data {
                    match screen_of(&found.kind) {
                        Some(screen) => (panel.inner.around.open)(Route {
                            screen,
                            detail: Some(item),
                        }),
                        None => panel.show(),
                    }
                    return;
                }
                if matches!(snapshot.status, Status::Failed(_)) {
                    panel.inner.state.borrow_mut().gone = true;
                    panel.show();
                    return;
                }
                drop(panel);
                if !observer.changed().await {
                    return;
                }
            }
        });
        if let Err(error) = started {
            tracing::error!(%error, "an object cannot be looked up");
        }
    }

    /// Answers the invitation in notification `id` (`BL4`); accepted, a shared object opens.
    fn answer(&self, id: &str, yes: bool) {
        let Some(notification) = Uuid::parse_str(id).ok().and_then(|id| self.find(id)) else {
            return;
        };
        let Some((invitation, None)) = Invitation::of(&notification.payload) else {
            return;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            if state.answers.contains_key(&notification.id)
                || state.answering.insert(notification.id, yes).is_some()
            {
                return;
            }
            state.answer_failed.remove(&notification.id);
        }
        let answer = if yes {
            InvitationAnswer::Accepted
        } else {
            InvitationAnswer::Declined
        };
        self.submit::<Nothing>(
            Kind::Answer {
                notification: notification.id,
                answer,
            },
            format!("answer {} {yes}", notification.id),
            Mutation::new(Change::post(invitation.path(yes))).affects([
                Topic::Notifications,
                Topic::Items,
                Topic::kind("teams"),
            ]),
        );
    }

    /// The notification was answered: it is read, stays in sight, and an accepted object opens.
    fn answered(&self, id: Uuid, answer: InvitationAnswer) {
        let Some(mut notification) = self.find(id) else {
            return;
        };
        let unread = notification.read_at.is_none();
        {
            let mut state = self.inner.state.borrow_mut();
            state.answers.insert(id, answer);
            if unread && !state.kept.iter().any(|kept| kept.id == id) {
                notification.read_at = Some(Utc::now());
                state.kept.push(notification.clone());
            }
        }
        if unread {
            self.mark_read(id);
        }
        if let (
            InvitationAnswer::Accepted,
            NotificationPayload::Invitation {
                item_id, item_kind, ..
            },
        ) = (answer, &notification.payload)
            && let Some(screen) = screen_of(item_kind)
        {
            (self.inner.around.open)(Route {
                screen,
                detail: Some(*item_id),
            });
        }
    }

    fn read_all(&self) {
        self.submit::<Nothing>(
            Kind::ReadAll,
            "read all".to_owned(),
            Mutation::new(Change::post("/notifications/read-all"))
                .edit(&center::list(false), |list| {
                    list.notifications.clear();
                    list.unread = 0;
                })
                .affects([Topic::Notifications]),
        );
    }

    /// Turns a channel of a type on or off (`BL3`).
    fn toggle(&self, kind: &str, channel: &str) {
        let (Some(kind), Some(channel)) = (NotificationKind::parse(kind), Channel::parse(channel))
        else {
            return;
        };
        let channels = {
            let state = self.inner.state.borrow();
            let Some(current) = state
                .preferences
                .as_deref()
                .and_then(|all| all.iter().find(|preference| preference.kind == kind))
            else {
                return;
            };
            center::toggled(&current.channels, channel)
        };
        let body = UpdatePreferenceRequest {
            channels: channels.clone(),
        };
        self.submit::<NotificationPreference>(
            Kind::Save,
            format!("preference {} {channels:?}", kind.as_str()),
            Mutation::new(
                Change::put(format!("/notifications/preferences/{}", kind.as_str())).json(&body),
            )
            .edit(&center::preferences(), move |all| {
                for preference in all.iter_mut().filter(|p| p.kind == kind) {
                    preference.channels.clone_from(&channels);
                    preference.default = false;
                }
            })
            .affects([center::preferences_topic()]),
        );
    }

    /// Sends a change; reading, answering and saving each go one at a time, and the same change
    /// again goes with the same key.
    fn submit<R: Data>(&self, kind: Kind, key: String, mutation: Mutation) {
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            match kind {
                Kind::ReadAll if state.reading_all => return,
                Kind::Save if state.saving => return,
                Kind::ReadAll => state.reading_all = true,
                Kind::Save => {
                    state.saving = true;
                    state.save_failed = false;
                }
                Kind::Read => state.read_failed = false,
                Kind::Answer { .. } => {}
            }
            state.submissions.remove(&key).unwrap_or_default()
        };
        self.show();
        let store = self.inner.around.store.clone();
        let weak = Rc::downgrade(&self.inner);
        let sent = slint::spawn_local(async move {
            let answer: Result<R, ApiError> = store.submit(&mut submission, mutation).await;
            let Some(inner) = weak.upgrade() else {
                return;
            };
            {
                let mut state = inner.state.borrow_mut();
                settled(&mut state, kind, answer.as_ref().map(|_| ()));
                if answer.is_err() {
                    state.submissions.insert(key, submission);
                }
            }
            if let Err(error) = &answer {
                tracing::warn!(area = "notifications", code = ?error.failure, "a notification change failed");
            }
            let panel = Self { inner };
            if let (
                Kind::Answer {
                    notification,
                    answer: given,
                },
                Ok(_),
            ) = (kind, &answer)
            {
                panel.answered(notification, given);
            }
            panel.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a notification change cannot be sent");
            let mut state = self.inner.state.borrow_mut();
            settled(&mut state, kind, Ok(()));
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let state = self.inner.state.borrow();
        let locale = self.inner.around.localization.current();
        let model = window.global::<NotificationCenter<'_>>();
        let (list, status) = if state.read_tab {
            (state.read.as_deref(), state.read_status.as_ref())
        } else {
            (state.unread.as_deref(), state.unread_status.as_ref())
        };
        let mut shown: Vec<&Notification> = list
            .map(|list| list.notifications.iter().collect())
            .unwrap_or_default();
        if !state.read_tab {
            for kept in &state.kept {
                if !shown.iter().any(|notification| notification.id == kept.id) {
                    shown.push(kept);
                }
            }
            shown.sort_by_key(|notification| std::cmp::Reverse(notification.created_at));
        }
        model.set_tab(i32::from(state.read_tab));
        model.set_rows(rows(
            shown
                .into_iter()
                .map(|notification| row(notification, &state, locale)),
        ));
        model.set_loading(state.signed_in && list.is_none() && !is_failed(status));
        model.set_load_failed(is_failed(status));
        let unread = state.unread.as_deref().map_or(0, |list| list.unread);
        model.set_unread(i32::try_from(unread).unwrap_or(i32::MAX));
        model.set_reading_all(state.reading_all);
        model.set_read_failed(state.read_failed);
        model.set_gone(state.gone);
        model.set_preferences(rows(
            state
                .preferences
                .as_deref()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .filter_map(|preference| preference_row(preference, locale)),
        ));
        model.set_preferences_loading(state.reading_preferences && state.preferences.is_none());
        model.set_preferences_failed(is_failed(state.preferences_status.as_ref()));
        model.set_saving(state.saving);
        model.set_save_failed(state.save_failed);
    }
}

/// What the server's answer does to the screen's state.
fn settled(state: &mut State, kind: Kind, answer: Result<(), &ApiError>) {
    match kind {
        Kind::Read => state.read_failed = answer.is_err(),
        Kind::ReadAll => {
            state.reading_all = false;
            state.read_failed = answer.is_err();
        }
        Kind::Answer { notification, .. } => {
            state.answering.remove(&notification);
            if answer.is_err() {
                state.answer_failed.insert(notification);
            }
        }
        Kind::Save => {
            state.saving = false;
            state.save_failed = answer.is_err();
        }
    }
}

fn is_failed(status: Option<&Status>) -> bool {
    matches!(status, Some(Status::Failed(_)))
}

fn rows<T: Clone + 'static>(rows: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

fn row(notification: &Notification, state: &State, locale: Locale) -> NotificationRow {
    let language = locale.language;
    let payload = &notification.payload;
    let invitation = Invitation::of(payload);
    let answer =
        invitation.and_then(|(_, stored)| state.answers.get(&notification.id).copied().or(stored));
    let answered: SharedString = match (invitation, answer) {
        (Some((invitation, _)), Some(answer)) => {
            language.text(invitation.answered_key(answer)).into()
        }
        _ => SharedString::new(),
    };
    let parts = match payload {
        NotificationPayload::WeeklySummary(summary) => center::summary_parts(summary, language)
            .into_iter()
            .map(|part| SummaryPartRow {
                title: part.title.into(),
                lines: rows(part.lines.into_iter().map(SharedString::from)),
            })
            .collect(),
        _ => Vec::new(),
    };
    NotificationRow {
        id: notification.id.to_string().into(),
        text: center::text(payload, language).into(),
        when: locale
            .moment(&notification.created_at.with_timezone(&Local))
            .into(),
        unread: notification.read_at.is_none(),
        opens: center::target(payload).is_some(),
        asks: invitation.is_some() && answer.is_none(),
        accept: invitation
            .map(|(invitation, _)| language.text(invitation.accept_key()))
            .unwrap_or_default()
            .into(),
        answered,
        answering: state.answering.get(&notification.id).copied() == Some(true),
        declining: state.answering.get(&notification.id).copied() == Some(false),
        answer_failed: state.answer_failed.contains(&notification.id),
        parts: rows(parts.into_iter()),
    }
}

/// A type with its three channels; a type this client does not know is left out.
fn preference_row(preference: &NotificationPreference, locale: Locale) -> Option<PreferenceRow> {
    let language = locale.language;
    let name = language.text(center::kind_name(preference.kind)?);
    let channels = center::CHANNELS.into_iter().filter_map(|channel| {
        Some(ChannelChip {
            channel: channel.as_str().into(),
            name: language.text(center::channel_name(channel)?).into(),
            on: preference.channels.contains(&channel),
        })
    });
    Some(PreferenceRow {
        kind: preference.kind.as_str().into(),
        name: name.into(),
        channels: rows(channels),
    })
}

#[cfg(test)]
mod tests;
