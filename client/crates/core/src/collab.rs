//! The live editing channel of one page (`/collab/{page}`, ARCHITECTURE §9, §10.2): a socket that
//! carries the y-sync protocol's binary frames. What the frames say is the editor's business;
//! this module opens the socket, keeps it open and says what happened to it.
//!
//! - It opens as soon as it is created and opens again after a drop, at growing intervals (up to
//!   16 times [`CollabTiming::retry`]) or at once on [`CollabLink::retry`]. Every new socket is
//!   [`CollabEvent::Opened`]: the editor starts the sync from the beginning there, which also
//!   sends what was typed while the socket was down (`BP4`).
//! - The server refuses a page the user can no longer see: that is [`CollabEvent::AccessLost`]
//!   and nothing is tried again (`V10`). It closes an open socket when access is removed; the next
//!   attempt then finds the page gone.
//! - A ping goes out every [`CollabTiming::heartbeat`]; a socket that answers nothing within
//!   [`CollabTiming::response`] counts as dropped.

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderValue, USER_AGENT};
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::AbortHandle;
use tokio::time::{Instant, sleep_until, timeout};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Bytes, Error as SocketError, Message};
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream};
use uuid::Uuid;

use crate::api::Api;

/// A whole page arrives in one frame when the socket opens.
const LARGEST_MESSAGE: usize = 64 * 1024 * 1024;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// How long to wait. The defaults are for the app; tests shorten them.
#[derive(Debug, Clone, Copy)]
pub struct CollabTiming {
    /// For opening the socket and for an answer to a ping.
    pub response: Duration,
    /// Between pings while nothing else is said.
    pub heartbeat: Duration,
    /// Before the first new attempt after a drop; doubles up to 16 times this.
    pub retry: Duration,
}

impl Default for CollabTiming {
    fn default() -> Self {
        Self {
            response: Duration::from_secs(10),
            heartbeat: Duration::from_secs(25),
            retry: Duration::from_secs(1),
        }
    }
}

/// What happened to the page's channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabEvent {
    /// A new socket is open: start the sync.
    Opened,
    /// A frame from the server.
    Frame(Vec<u8>),
    /// The socket dropped; a new one is on its way.
    Dropped,
    /// The page is no longer visible to the user (`V10`). The channel is over.
    AccessLost,
    /// The server no longer accepts the session. The channel is over.
    SessionEnded,
}

/// The channel of one page, open for as long as this lives.
pub struct CollabLink {
    frames: UnboundedSender<Vec<u8>>,
    events: UnboundedReceiver<CollabEvent>,
    retry: Arc<Notify>,
    task: AbortHandle,
}

impl std::fmt::Debug for CollabLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CollabLink").finish_non_exhaustive()
    }
}

impl CollabLink {
    /// Opens `page`'s channel on `runtime` for the current session.
    #[must_use]
    pub fn open(api: &Api, runtime: &Handle, page: Uuid, timing: CollabTiming) -> Self {
        let (frames, frames_in) = unbounded_channel();
        let (events_out, events) = unbounded_channel();
        let retry = Arc::new(Notify::new());
        let worker = Worker {
            api: api.clone(),
            page,
            timing,
            frames: frames_in,
            events: events_out,
            retry: retry.clone(),
        };
        Self {
            frames,
            events,
            retry,
            task: runtime.spawn(worker.run()).abort_handle(),
        }
    }

    /// Sends a frame on the open socket. One sent while it is down is dropped: the next sync
    /// carries its content.
    pub fn send(&self, frame: Vec<u8>) {
        let _ = self.frames.send(frame);
    }

    /// Tries again at once if the socket is down, as when the network comes back.
    pub fn retry(&self) {
        self.retry.notify_one();
    }

    /// The next event; `None` once the channel is over.
    pub async fn next(&mut self) -> Option<CollabEvent> {
        self.events.recv().await
    }

    /// Splits off the events, for a listener on another task. The link keeps sending.
    #[must_use]
    pub fn take_events(&mut self) -> UnboundedReceiver<CollabEvent> {
        let (_, empty) = unbounded_channel();
        std::mem::replace(&mut self.events, empty)
    }
}

impl Drop for CollabLink {
    fn drop(&mut self) {
        self.task.abort();
    }
}

enum Refused {
    AccessLost,
    SessionEnded,
    /// Anything else: try again later.
    Unavailable,
}

struct Worker {
    api: Api,
    page: Uuid,
    timing: CollabTiming,
    frames: UnboundedReceiver<Vec<u8>>,
    events: UnboundedSender<CollabEvent>,
    retry: Arc<Notify>,
}

impl Worker {
    async fn run(mut self) {
        let mut wait = self.timing.retry;
        loop {
            match self.connect().await {
                Ok(socket) => {
                    wait = self.timing.retry;
                    // Frames meant for the last socket: the new sync carries their content.
                    while self.frames.try_recv().is_ok() {}
                    if !self.report(CollabEvent::Opened) {
                        return;
                    }
                    self.live(socket).await;
                    if !self.report(CollabEvent::Dropped) {
                        return;
                    }
                }
                Err(Refused::AccessLost) => {
                    self.report(CollabEvent::AccessLost);
                    return;
                }
                Err(Refused::SessionEnded) => {
                    self.report(CollabEvent::SessionEnded);
                    return;
                }
                Err(Refused::Unavailable) => {
                    tokio::select! {
                        () = tokio::time::sleep(wait) => {}
                        () = self.retry.notified() => {}
                    }
                    wait = (wait * 2).min(self.timing.retry * 16);
                }
            }
        }
    }

    async fn connect(&self) -> Result<Socket, Refused> {
        timeout(self.timing.response, self.handshake())
            .await
            .unwrap_or(Err(Refused::Unavailable))
    }

    async fn handshake(&self) -> Result<Socket, Refused> {
        let Some(token) = self.api.session().token() else {
            return Err(Refused::SessionEnded);
        };
        let mut request = self
            .api
            .collab_url(self.page)
            .as_str()
            .into_client_request()
            .map_err(|_| Refused::Unavailable)?;
        let mut bearer = HeaderValue::try_from(format!("Bearer {}", token.expose()))
            .map_err(|_| Refused::SessionEnded)?;
        bearer.set_sensitive(true);
        request.headers_mut().insert(AUTHORIZATION, bearer);
        if let Ok(agent) = HeaderValue::try_from(self.api.user_agent()) {
            request.headers_mut().insert(USER_AGENT, agent);
        }
        let config = WebSocketConfig::default()
            .max_message_size(Some(LARGEST_MESSAGE))
            .max_frame_size(Some(LARGEST_MESSAGE));
        let tls = Connector::Rustls(Arc::clone(self.api.tls()));
        let opened = tokio_tungstenite::connect_async_tls_with_config(
            request,
            Some(config),
            true,
            Some(tls),
        )
        .await;
        match opened {
            Ok((socket, _)) => Ok(socket),
            Err(SocketError::Http(answer)) => Err(match answer.status() {
                StatusCode::UNAUTHORIZED => Refused::SessionEnded,
                StatusCode::NOT_FOUND | StatusCode::FORBIDDEN => Refused::AccessLost,
                _ => Refused::Unavailable,
            }),
            Err(_) => Err(Refused::Unavailable),
        }
    }

    /// Passes frames both ways until the socket ends or falls silent.
    async fn live(&mut self, mut socket: Socket) {
        let mut next_ping = Instant::now() + self.timing.heartbeat;
        // Set while an answer to a ping is due.
        let mut deadline: Option<Instant> = None;
        loop {
            let wake = deadline.map_or(next_ping, |deadline| deadline.min(next_ping));
            let outgoing = tokio::select! {
                frame = socket.next() => {
                    // Anything from the server proves that the socket works.
                    deadline = None;
                    next_ping = Instant::now() + self.timing.heartbeat;
                    match frame {
                        Some(Ok(Message::Binary(data))) => {
                            if !self.report(CollabEvent::Frame(data.to_vec())) {
                                return;
                            }
                            None
                        }
                        Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                        Some(Ok(_)) => None,
                    }
                }
                frame = self.frames.recv() => match frame {
                    Some(frame) => Some(Message::Binary(frame.into())),
                    None => return,
                },
                () = sleep_until(wake) => {
                    if deadline.is_some_and(|deadline| deadline <= Instant::now()) {
                        return;
                    }
                    deadline.get_or_insert_with(|| Instant::now() + self.timing.response);
                    next_ping = Instant::now() + self.timing.heartbeat;
                    Some(Message::Ping(Bytes::new()))
                }
            };
            if let Some(message) = outgoing {
                let sent = timeout(self.timing.response, socket.send(message)).await;
                if !matches!(sent, Ok(Ok(()))) {
                    return;
                }
            }
        }
    }

    /// Whether anybody still listens.
    fn report(&self, event: CollabEvent) -> bool {
        self.events.send(event).is_ok()
    }
}
