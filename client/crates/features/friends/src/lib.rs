//! The Arkadaşlar screen (T8.7.1, PRD `AK1`–`AK6`): asking someone by username, answering and
//! withdrawing requests, friends' completions with emoji reactions, nudging, unfriending and
//! blocking. The screen is `ui/slint/features/friends`.
//!
//! - What the lists already tell is said before anything is sent: one's own name, a friend, a
//!   request still waiting, someone blocked (`client_core::social::ahead`). The rest is the
//!   server's answer, each refusal in its own words, the cooldown included (`AK2`).
//! - Blocking takes the person out of the friends and the requests at once, and puts them among
//!   the blocked, before the server answers (`AK2`).
//! - The lists follow the notifications, so a request that arrives shows up while the screen is
//!   open.
//!
//! Everything here runs on the interface thread; the [`Store`] does the waiting.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Local, Utc};
use client_core::api::{ApiError, Change, Nothing, Submission};
use client_core::contracts::items::{Activity, ActivityKind, ReactRequest, ReactionCount};
use client_core::contracts::page::Page;
use client_core::contracts::social::{
    BlockedUser, Friend, IncomingRequest, OutgoingRequest, SendFriendRequest,
};
use client_core::i18n::{Locale, Localization};
use client_core::key;
use client_core::social::{self, Ahead, Nudge, Refused};
use client_core::state::{Data, Mutation, Query, Status, Store, Topic};
use client_ui::friends::{
    FriendActivityRow, FriendRow, Friends, NudgeNote, ReactionChip, RequestRow, SendNote,
};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, VecModel, Weak};
use uuid::Uuid;

/// What the screen needs from the app.
pub struct Surroundings {
    pub store: Store,
    pub localization: Localization,
}

/// Fills `Friends` and answers it. Clones share the same state.
pub struct FriendsPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for FriendsPanel<W> {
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
    me: Option<Uuid>,
    own_name: String,
    friends: Option<Arc<Vec<Friend>>>,
    incoming: Option<Arc<Vec<IncomingRequest>>>,
    outgoing: Option<Arc<Vec<OutgoingRequest>>>,
    blocked: Option<Arc<Vec<BlockedUser>>>,
    feed: Option<Arc<Page<Activity>>>,
    loading: bool,
    load_failed: bool,
    busy: bool,
    send_note: SendNote,
    failed: bool,
    nudging: bool,
    nudge_note: NudgeNote,
    react_failed: bool,
    sent: i32,
    parted: i32,
    following: Vec<JoinHandle<()>>,
    submissions: HashMap<String, Submission>,
}

/// What a change does to the screen when the server has answered.
#[derive(Clone, Copy)]
enum Kind {
    Send,
    /// Answering or withdrawing a request, unblocking.
    Plain,
    /// Unfriending or blocking: the friend's dialog closes.
    Parting,
    Nudge,
    React,
}

impl<W> FriendsPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Friends<'a>: Global<'a, W>,
{
    /// Connects `Friends` in `window`. Nothing is read until [`follow`](Self::follow).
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
        let model = window.global::<Friends<'_>>();
        let on = with.clone();
        model.on_send(move |name| on(&|panel| panel.send(&name)));
        let on = with.clone();
        model.on_typed(move || on(&|panel| panel.typed()));
        let on = with.clone();
        model.on_accept(move |id| on(&|panel| panel.accept(&id)));
        let on = with.clone();
        model.on_decline(move |id| on(&|panel| panel.decline(&id)));
        let on = with.clone();
        model.on_cancel(move |id| on(&|panel| panel.cancel(&id)));
        let on = with.clone();
        model.on_block(move |user, name| on(&|panel| panel.block(&user, &name)));
        let on = with.clone();
        model.on_unblock(move |user| on(&|panel| panel.unblock(&user)));
        let on = with.clone();
        model.on_unfriend(move |user| on(&|panel| panel.unfriend(&user)));
        let on = with.clone();
        model.on_nudge(move |user| on(&|panel| panel.nudge(&user)));
        let on = with.clone();
        model.on_opened(move || on(&|panel| panel.opened()));
        let on = with.clone();
        model.on_react(move |event, emoji| on(&|panel| panel.react(&event, &emoji)));
        model.on_retry(move || with(&|panel| panel.retry()));
        panel
    }

    /// Starts with the user `me`, whose username is `own_name`, signed in.
    pub fn follow(&self, me: Uuid, own_name: &str) {
        self.stop();
        {
            let mut state = self.inner.state.borrow_mut();
            *state = State {
                me: Some(me),
                own_name: own_name.to_owned(),
                loading: true,
                ..State::default()
            };
        }
        let loops = [
            self.watch(social::friends(), |panel, status, data| {
                let mut state = panel.inner.state.borrow_mut();
                state.loading = *status == Status::Loading;
                state.load_failed = matches!(status, Status::Failed(_));
                if data.is_some() {
                    state.friends = data;
                }
            }),
            self.watch(social::incoming(), |panel, _, data| {
                if data.is_some() {
                    panel.inner.state.borrow_mut().incoming = data;
                }
            }),
            self.watch(social::outgoing(), |panel, _, data| {
                if data.is_some() {
                    panel.inner.state.borrow_mut().outgoing = data;
                }
            }),
            self.watch(social::blocked(), |panel, _, data| {
                if data.is_some() {
                    panel.inner.state.borrow_mut().blocked = data;
                }
            }),
            self.watch(social::feed(), |panel, _, data| {
                if data.is_some() {
                    panel.inner.state.borrow_mut().feed = data;
                }
            }),
        ];
        self.inner.state.borrow_mut().following = loops.into_iter().flatten().collect();
        self.show();
    }

    /// The screen came into sight: what changed elsewhere is read again.
    pub fn refresh(&self) {
        self.inner.around.store.invalidate(&[social::topic()]);
    }

    /// Follows `query` for as long as the session lasts; at its end everything is forgotten.
    fn watch<T: Data>(
        &self,
        query: Query<T>,
        arrived: fn(&Self, &Status, Option<Arc<T>>),
    ) -> Option<JoinHandle<()>> {
        let mut observer = self.inner.around.store.observe(&query);
        let weak = Rc::downgrade(&self.inner);
        let started = slint::spawn_local(async move {
            loop {
                let snapshot = observer.snapshot();
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let panel = Self { inner };
                arrived(&panel, &snapshot.status, snapshot.data);
                panel.show();
                drop(panel);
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
                tracing::error!(%error, "the friends cannot be followed");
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
        let (me, name) = {
            let state = self.inner.state.borrow();
            (state.me, state.own_name.clone())
        };
        if let Some(me) = me {
            self.follow(me, &name);
        }
    }

    fn typed(&self) {
        let mut state = self.inner.state.borrow_mut();
        if state.send_note != SendNote::None {
            state.send_note = SendNote::None;
            drop(state);
            self.show();
        }
    }

    fn opened(&self) {
        self.inner.state.borrow_mut().nudge_note = NudgeNote::None;
        self.show();
    }

    /// Asks `name` to be friends (`AK1`), unless the lists already say it cannot go.
    fn send(&self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let ahead = {
            let state = self.inner.state.borrow();
            social::ahead(
                name,
                &state.own_name,
                list(state.friends.as_deref()),
                list(state.outgoing.as_deref()),
                list(state.blocked.as_deref()),
            )
        };
        let note = match ahead {
            Ahead::Open => None,
            Ahead::Oneself => Some(SendNote::Oneself),
            Ahead::Friends => Some(SendNote::Friends),
            Ahead::Waiting => Some(SendNote::Waiting),
            Ahead::Blocked => Some(SendNote::Blocked),
        };
        if let Some(note) = note {
            self.inner.state.borrow_mut().send_note = note;
            self.show();
            return;
        }
        let body = SendFriendRequest {
            username: name.to_owned(),
        };
        self.submit::<OutgoingRequest>(
            Kind::Send,
            format!("send {}", social::key(name)),
            Mutation::new(Change::post("/friend-requests").json(&body)).affects([social::topic()]),
        );
    }

    fn accept(&self, id: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        self.submit::<Friend>(
            Kind::Plain,
            format!("accept {id}"),
            Mutation::new(Change::post(format!("/friend-requests/{id}/accept")))
                .edit(&social::incoming(), move |list| {
                    list.retain(|request| request.id != id);
                })
                .affects([social::topic(), Topic::Items]),
        );
    }

    fn decline(&self, id: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Plain,
            format!("decline {id}"),
            Mutation::new(Change::post(format!("/friend-requests/{id}/decline")))
                .edit(&social::incoming(), move |list| {
                    list.retain(|request| request.id != id);
                })
                .affects([social::topic()]),
        );
    }

    fn cancel(&self, id: &str) {
        let Ok(id) = Uuid::parse_str(id) else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Plain,
            format!("cancel {id}"),
            Mutation::new(Change::delete(format!("/friend-requests/{id}")))
                .edit(&social::outgoing(), move |list| {
                    list.retain(|request| request.id != id);
                })
                .affects([social::topic()]),
        );
    }

    /// Blocks `user`: gone from the friends and the requests at once (`AK2`).
    fn block(&self, user: &str, name: &str) {
        let Ok(user) = Uuid::parse_str(user) else {
            return;
        };
        let name = name.to_owned();
        let since = Utc::now();
        self.submit::<Nothing>(
            Kind::Parting,
            format!("block {user}"),
            Mutation::new(Change::put(format!("/blocks/{user}")))
                .edit(&social::friends(), move |list| {
                    list.retain(|friend| friend.user_id != user);
                })
                .edit(&social::incoming(), move |list| {
                    list.retain(|request| request.from_user != user);
                })
                .edit(&social::blocked(), move |list| {
                    if !list.iter().any(|blocked| blocked.user_id == user) {
                        list.insert(
                            0,
                            BlockedUser {
                                user_id: user,
                                display_name: name.clone(),
                                since,
                            },
                        );
                    }
                })
                .affects([social::topic(), Topic::Items]),
        );
    }

    fn unblock(&self, user: &str) {
        let Ok(user) = Uuid::parse_str(user) else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Plain,
            format!("unblock {user}"),
            Mutation::new(Change::delete(format!("/blocks/{user}")))
                .edit(&social::blocked(), move |list| {
                    list.retain(|blocked| blocked.user_id != user);
                })
                .affects([social::topic()]),
        );
    }

    fn unfriend(&self, user: &str) {
        let Ok(user) = Uuid::parse_str(user) else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Parting,
            format!("unfriend {user}"),
            Mutation::new(Change::delete(format!("/friends/{user}")))
                .edit(&social::friends(), move |list| {
                    list.retain(|friend| friend.user_id != user);
                })
                .affects([social::topic(), Topic::Items]),
        );
    }

    /// Nudges a friend; once a day (`AK3`).
    fn nudge(&self, user: &str) {
        let Ok(user) = Uuid::parse_str(user) else {
            return;
        };
        self.submit::<Nothing>(
            Kind::Nudge,
            format!("nudge {user}"),
            Mutation::new(Change::post(format!("/friends/{user}/nudges"))),
        );
    }

    /// Sets the user's reaction to a friend's completion, or takes it back (`AK4`).
    fn react(&self, event: &str, emoji: &str) {
        let Ok(event) = Uuid::parse_str(event) else {
            return;
        };
        let back = {
            let state = self.inner.state.borrow();
            let feed = state.feed.as_deref().map_or(&[][..], |page| &page.items);
            feed.iter()
                .find(|activity| activity.id == event)
                .is_some_and(|activity| social::takes_back(&activity.reactions, emoji))
        };
        let path = format!("/activity/{event}/reaction");
        let change = if back {
            Change::delete(path)
        } else {
            Change::put(path).json(&ReactRequest {
                emoji: emoji.to_owned(),
            })
        };
        self.submit::<Vec<ReactionCount>>(
            Kind::React,
            format!("react {event} {emoji} {back}"),
            Mutation::new(change).affects([social::topic()]),
        );
    }

    /// Sends a change; one at a time, and the same change again goes with the same key.
    fn submit<R: Data>(&self, kind: Kind, key: String, mutation: Mutation) {
        let mut submission = {
            let mut state = self.inner.state.borrow_mut();
            let busy = match kind {
                Kind::Nudge => state.nudging,
                _ => state.busy,
            };
            if busy {
                return;
            }
            match kind {
                Kind::Nudge => {
                    state.nudging = true;
                    state.nudge_note = NudgeNote::None;
                }
                Kind::React => {
                    state.busy = true;
                    state.react_failed = false;
                }
                Kind::Send => {
                    state.busy = true;
                    state.send_note = SendNote::None;
                }
                Kind::Plain | Kind::Parting => {
                    state.busy = true;
                    state.failed = false;
                }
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
                answered(&mut state, kind, answer.as_ref().map(|_| ()));
                if answer.is_err() {
                    state.submissions.insert(key, submission);
                }
            }
            if let Err(error) = &answer {
                tracing::warn!(area = "friends", code = ?error.failure, "a friends change failed");
            }
            Self { inner }.show();
        });
        if let Err(error) = sent {
            tracing::error!(%error, "a friends change cannot be sent");
            let mut state = self.inner.state.borrow_mut();
            state.busy = false;
            state.nudging = false;
        }
    }

    fn show(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let state = self.inner.state.borrow();
        let locale = self.inner.around.localization.current();
        let model = window.global::<Friends<'_>>();
        let friends = list(state.friends.as_deref());
        model.set_friends(rows(
            friends.iter().map(|friend| friend_row(friend, locale)),
        ));
        model.set_incoming(rows(list(state.incoming.as_deref()).iter().map(
            |request| RequestRow {
                id: request.id.to_string().into(),
                user: request.from_user.to_string().into(),
                name: request.from_name.as_str().into(),
            },
        )));
        model.set_outgoing(rows(list(state.outgoing.as_deref()).iter().map(
            |request| RequestRow {
                id: request.id.to_string().into(),
                user: "".into(),
                name: request.to.as_str().into(),
            },
        )));
        model.set_blocked(rows(list(state.blocked.as_deref()).iter().map(|user| {
            FriendRow {
                id: user.user_id.to_string().into(),
                name: user.display_name.as_str().into(),
                since: "".into(),
            }
        })));
        let feed = state.feed.as_deref().map_or(&[][..], |page| &page.items);
        model.set_activity(rows(activity(feed, friends, state.me, locale)));
        model.set_loading(state.loading);
        model.set_load_failed(state.load_failed);
        model.set_busy(state.busy);
        model.set_send_note(state.send_note);
        model.set_failed(state.failed);
        model.set_nudging(state.nudging);
        model.set_nudge_note(state.nudge_note);
        model.set_react_failed(state.react_failed);
        model.set_sent(state.sent);
        model.set_parted(state.parted);
    }
}

/// What the server's answer does to the screen's state.
fn answered(state: &mut State, kind: Kind, answer: Result<(), &ApiError>) {
    match kind {
        Kind::Nudge => {
            state.nudging = false;
            state.nudge_note = match social::nudged(answer) {
                Nudge::Sent => NudgeNote::Sent,
                Nudge::Today => NudgeNote::Today,
                Nudge::Failed => NudgeNote::Failed,
            };
            return;
        }
        Kind::Send => {
            state.send_note = match answer {
                Ok(()) => {
                    state.sent += 1;
                    SendNote::Sent
                }
                Err(error) => match social::refused(error) {
                    Refused::TooMany => SendNote::TooMany,
                    Refused::Cooling => SendNote::Cooling,
                    Refused::Name => SendNote::Name,
                    Refused::Failed => SendNote::Failed,
                },
            };
        }
        Kind::React => state.react_failed = answer.is_err(),
        Kind::Plain => state.failed = answer.is_err(),
        Kind::Parting => {
            state.failed = answer.is_err();
            if answer.is_ok() {
                state.parted += 1;
            }
        }
    }
    state.busy = false;
}

fn list<T>(data: Option<&Vec<T>>) -> &[T] {
    data.map_or(&[][..], Vec::as_slice)
}

fn rows<T: Clone + 'static>(rows: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

/// "19.12.2026 tarihinden beri arkadaş", in the device's day.
fn friend_row(friend: &Friend, locale: Locale) -> FriendRow {
    let day = friend.since.with_timezone(&Local).date_naive();
    FriendRow {
        id: friend.user_id.to_string().into(),
        name: friend.display_name.as_str().into(),
        since: locale
            .language
            .fill(key!("friends.since"), &[("date", &locale.day(day))])
            .into(),
    }
}

/// Friends' completions with every reaction there is to give (`AK4`).
fn activity(
    feed: &[Activity],
    friends: &[Friend],
    me: Option<Uuid>,
    locale: Locale,
) -> impl Iterator<Item = FriendActivityRow> {
    let names: HashMap<Uuid, &str> = friends
        .iter()
        .map(|friend| (friend.user_id, friend.display_name.as_str()))
        .collect();
    let ids: HashSet<Uuid> = names.keys().copied().collect();
    let Some(me) = me else {
        return Vec::new().into_iter();
    };
    social::completions(feed, &ids, me)
        .map(|event| {
            let name = event
                .actor_id
                .and_then(|actor| names.get(&actor).copied())
                .unwrap_or_default();
            let said = if event.kind == ActivityKind::Recorded {
                key!("social.recorded")
            } else {
                key!("social.completed")
            };
            FriendActivityRow {
                id: event.id.to_string().into(),
                text: locale
                    .language
                    .fill(said, &[("name", name), ("title", &event.item_title)])
                    .into(),
                when: locale
                    .moment(&event.created_at.with_timezone(&Local))
                    .into(),
                title: event.item_title.as_str().into(),
                reactions: rows(social::REACTIONS.iter().map(|emoji| ReactionChip {
                    emoji: (*emoji).into(),
                    count:
                        i32::try_from(social::count(&event.reactions, emoji)).unwrap_or(i32::MAX),
                    mine: social::takes_back(&event.reactions, emoji),
                })),
            }
        })
        .collect::<Vec<_>>()
        .into_iter()
}

#[cfg(test)]
mod tests;
