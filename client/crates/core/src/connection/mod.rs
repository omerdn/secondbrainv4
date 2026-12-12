//! The connection to the server (T8.2.4, ARCHITECTURE §10): whether the app can be used, and what
//! changed on the server.
//!
//! - [`Connection::state`] decides between the app, the "no connection" screen (`BP1`) and the lock
//!   over the app (`BP2`).
//! - [`Connection::notices`] says what to fetch again and which open item is no longer visible
//!   (`V10`). Notices carry ids, never content.
//! - [`Connection::watch`] follows a channel for as long as the returned [`Watch`] lives. Watch
//!   first and fetch afterwards; otherwise a change in between is missed.
//!
//! Nothing is polled (`BP5`). When idle and signed in, one ping is sent every 25 seconds; signed
//! out, nothing runs. The operating system's news arrives through
//! [`network_changed`](Connection::network_changed) and [`resumed`](Connection::resumed).

mod link;
mod policy;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use contracts::ws::{ErrorCode, Event as ServerEvent, ServerMessage, UnsubscribeReason};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{broadcast, watch};
use tokio::time::{Instant, sleep_until};
use uuid::Uuid;

pub use contracts::ws::Channel;

use crate::api::Api;
use link::{Link, Report};
use policy::{Effect, Event, State, transition};

/// Notices kept for a listener that is busy. One that falls further behind refreshes everything.
const NOTICE_BUFFER: usize = 256;

/// What the shell shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    /// First attempt after the start: nothing to show yet.
    Starting,
    /// Started without a connection: the "no connection" screen with a retry button (`BP1`).
    Blocked,
    /// The app is usable.
    Online,
    /// The connection was lost: a lock covers the app until it is back (`BP2`).
    Reconnecting,
}

impl From<State> for ConnectionState {
    fn from(state: State) -> Self {
        match state {
            State::Starting => Self::Starting,
            State::Blocked => Self::Blocked,
            State::Online => Self::Online,
            State::Reconnecting { .. } => Self::Reconnecting,
        }
    }
}

/// What changed on the server.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// Changes may have been missed: everything on screen is out of date.
    RefreshAll,
    /// Something happened, such as `item.changed`.
    Event(ServerEvent),
    /// This item is no longer visible to the user: close it and forget its content (`V10`).
    AccessLost(Uuid),
}

/// How long to wait. The defaults are for the app; tests shorten them.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// For opening a link, an answer to a ping and a `/health` request.
    pub response: Duration,
    /// Before trying the socket again when only HTTP works; grows to 16 times this.
    pub socket_retry: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            response: Duration::from_secs(10),
            socket_retry: Duration::from_secs(60),
        }
    }
}

enum Command {
    Policy(Event),
    Watch(Channel),
    Unwatch(Channel),
}

/// Handle to the connection, which runs in a task of its own until the last handle is dropped.
#[derive(Clone)]
pub struct Connection {
    commands: UnboundedSender<Command>,
    state: watch::Receiver<ConnectionState>,
    notices: broadcast::Sender<Notice>,
    /// Server clock minus ours, in milliseconds.
    clock_offset: Arc<AtomicI64>,
}

impl Connection {
    /// Starts connecting. Follows the API's session: signing in opens the live channel, signing out
    /// closes it, and a session the server has ended ends here too. Needs a tokio runtime.
    pub fn start(api: Api, timing: Timing) -> Self {
        let (commands, commands_in) = unbounded_channel();
        let (state_out, state) = watch::channel(ConnectionState::Starting);
        let notices = broadcast::Sender::new(NOTICE_BUFFER);
        let clock_offset = Arc::new(AtomicI64::new(0));
        let task = Task {
            api,
            timing,
            state: State::Starting,
            state_out,
            notices: notices.clone(),
            clock_offset: Arc::clone(&clock_offset),
            watched: HashMap::new(),
            link: None,
            retry_at: None,
        };
        tokio::spawn(task.run(commands_in));
        Self {
            commands,
            state,
            notices,
            clock_offset,
        }
    }

    /// Follows the state.
    pub fn state(&self) -> watch::Receiver<ConnectionState> {
        self.state.clone()
    }

    /// Follows the notices from now on.
    pub fn notices(&self) -> Notices {
        Notices(self.notices.subscribe())
    }

    /// Receives the channel's events until the returned value is dropped. An open item is watched
    /// this way; losing access to it is reported as [`Notice::AccessLost`].
    pub fn watch(&self, channel: Channel) -> Watch {
        self.send(Command::Watch(channel));
        Watch {
            channel,
            commands: self.commands.clone(),
        }
    }

    /// The user pressed "retry".
    pub fn retry(&self) {
        self.send(Command::Policy(Event::Retry));
    }

    /// The operating system reports a network change.
    pub fn network_changed(&self, available: bool) {
        self.send(Command::Policy(if available {
            Event::NetworkBack
        } else {
            Event::NetworkLost
        }));
    }

    /// The app is in front again, or the computer woke up.
    pub fn resumed(&self) {
        self.send(Command::Policy(Event::Resumed));
    }

    /// The server's time at our time `now`, for Work Session timers (ARCHITECTURE §11).
    pub fn server_time(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        now + TimeDelta::milliseconds(self.clock_offset.load(Ordering::Relaxed))
    }

    fn send(&self, command: Command) {
        // The task lives as long as a handle does.
        let _ = self.commands.send(command);
    }
}

/// See [`Connection::notices`].
pub struct Notices(broadcast::Receiver<Notice>);

impl Notices {
    /// The next notice; `None` when the connection is gone.
    pub async fn next(&mut self) -> Option<Notice> {
        match self.0.recv().await {
            Ok(notice) => Some(notice),
            // Some were dropped, so what they said is unknown.
            Err(broadcast::error::RecvError::Lagged(_)) => Some(Notice::RefreshAll),
            Err(broadcast::error::RecvError::Closed) => None,
        }
    }
}

/// A followed channel; see [`Connection::watch`].
#[must_use = "the channel is followed only while this lives"]
pub struct Watch {
    channel: Channel,
    commands: UnboundedSender<Command>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Unwatch(self.channel));
    }
}

struct Task {
    api: Api,
    timing: Timing,
    state: State,
    state_out: watch::Sender<ConnectionState>,
    notices: broadcast::Sender<Notice>,
    clock_offset: Arc<AtomicI64>,
    /// How many [`Watch`]es there are per channel.
    watched: HashMap<Channel, usize>,
    link: Option<Link>,
    retry_at: Option<Instant>,
}

impl Task {
    async fn run(mut self, mut commands: UnboundedReceiver<Command>) {
        let mut session = self.api.session().subscribe();
        session.mark_unchanged();
        let unanswered = self.api.unanswered();
        self.open();
        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Policy(event)) => self.on(event),
                    Some(Command::Watch(channel)) => self.watch(channel),
                    Some(Command::Unwatch(channel)) => self.unwatch(channel),
                    None => return,
                },
                report = next_report(&mut self.link) => self.on_report(report),
                // The API holds the session, so this cannot fail while `self` lives.
                Ok(()) = session.changed() => self.on(Event::SessionChanged),
                () = unanswered.notified() => self.on(Event::RequestFailed),
                () = until(self.retry_at) => {
                    self.retry_at = None;
                    self.on(Event::Retry);
                }
            }
        }
    }

    fn on(&mut self, event: Event) {
        let (next, effects) = transition(self.state, event, fastrand::f64());
        if next != self.state {
            tracing::info!(?event, from = ?self.state, to = ?next, "connection");
        }
        self.state = next;
        for effect in effects {
            match effect {
                Effect::Open => self.open(),
                Effect::Close => self.link = None,
                Effect::Check => {
                    if let Some(link) = &self.link {
                        link.check();
                    }
                }
                Effect::RetryAfter(delay) => self.retry_at = Some(Instant::now() + delay),
                Effect::CancelRetry => self.retry_at = None,
                Effect::RefreshAll => self.notify(Notice::RefreshAll),
            }
        }
        // After the effects: whoever sees "online" also finds the refresh notice.
        let shown = ConnectionState::from(next);
        self.state_out.send_if_modified(|current| {
            let changed = *current != shown;
            *current = shown;
            changed
        });
    }

    fn open(&mut self) {
        let channels = self.watched.keys().copied().collect();
        self.link = Some(Link::open(&self.api, channels, self.timing));
    }

    fn on_report(&mut self, report: Report) {
        match report {
            Report::Up => self.on(Event::LinkUp),
            Report::Failed => {
                self.link = None;
                self.on(Event::LinkFailed);
            }
            Report::Lost => {
                self.link = None;
                self.on(Event::LinkLost);
            }
            Report::Recovered => self.notify(Notice::RefreshAll),
            // Ending the session changes it, which opens the signed-out link.
            Report::SessionEnded => {
                if let Some(token) = self.link.take().and_then(|mut link| link.token.take()) {
                    self.api.session().refused(&token);
                }
            }
            Report::ServerTime(time) => {
                let offset = (time - Utc::now()).num_milliseconds();
                self.clock_offset.store(offset, Ordering::Relaxed);
            }
            Report::Message(message) => self.on_message(message),
        }
    }

    fn on_message(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Event { event, .. } => self.notify(Notice::Event(event)),
            ServerMessage::Unsubscribed {
                channel,
                reason: Some(UnsubscribeReason::AccessRevoked),
            }
            // Lost while we were away: the server refuses to follow it again.
            | ServerMessage::Error {
                code: ErrorCode::Forbidden,
                channel: Some(channel),
                ..
            } => {
                if let Ok(Channel::Item(item)) = channel.parse() {
                    self.notify(Notice::AccessLost(item));
                }
            }
            ServerMessage::Error { code, .. } => tracing::warn!(?code, "live channel refused"),
            ServerMessage::Hello { .. }
            | ServerMessage::Pong { .. }
            | ServerMessage::Subscribed { .. }
            | ServerMessage::Unsubscribed { .. }
            | ServerMessage::Unknown => {}
        }
    }

    fn watch(&mut self, channel: Channel) {
        let count = self.watched.entry(channel).or_default();
        *count += 1;
        if *count == 1
            && let Some(link) = &self.link
        {
            link.watch(channel);
        }
    }

    fn unwatch(&mut self, channel: Channel) {
        let Some(count) = self.watched.get_mut(&channel) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            self.watched.remove(&channel);
            if let Some(link) = &self.link {
                link.unwatch(channel);
            }
        }
    }

    fn notify(&self, notice: Notice) {
        // Nobody may be listening.
        let _ = self.notices.send(notice);
    }
}

/// Without a link there is nothing to wait for.
async fn next_report(link: &mut Option<Link>) -> Report {
    match link {
        Some(link) => link.next().await,
        None => std::future::pending().await,
    }
}

/// No timer exists while there is nothing to repeat.
async fn until(time: Option<Instant>) {
    match time {
        Some(time) => sleep_until(time).await,
        None => std::future::pending().await,
    }
}
