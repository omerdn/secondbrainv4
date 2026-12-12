//! One link to the server: the `/ws` socket when signed in, otherwise a single `/health` request
//! (the socket needs a session).
//!
//! A link reports [`Report::Up`] or [`Report::Failed`] once, and [`Report::Lost`] at most once
//! after being up. Dropping it closes the connection; it reports nothing afterwards.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use contracts::ws::{Channel, ClientMessage, ServerMessage};
use futures_util::{SinkExt, StreamExt};
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderValue, USER_AGENT};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::AbortHandle;
use tokio::time::{Instant, sleep_until, timeout};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream};

use super::Timing;
use crate::api::Api;
use crate::session::Token;

/// The server ends the socket with this code when the session is over (T0.5.6).
const CLOSE_SESSION_ENDED: u16 = 4003;
/// Events carry ids, never content: at most 8 KB.
const LARGEST_MESSAGE: usize = 64 * 1024;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Debug)]
pub(super) enum Report {
    /// The link works.
    Up,
    /// It could not be opened.
    Failed,
    /// It worked and is dead now.
    Lost,
    /// Live messages flow again after a time without them, during which some may have been missed.
    Recovered,
    /// The server no longer accepts this session.
    SessionEnded,
    /// The server's clock.
    ServerTime(DateTime<Utc>),
    Message(ServerMessage),
}

enum Order {
    Check,
    Watch(Channel),
    Unwatch(Channel),
}

pub(super) struct Link {
    orders: UnboundedSender<Order>,
    reports: UnboundedReceiver<Report>,
    task: AbortHandle,
    /// The session it was opened for.
    pub(super) token: Option<Token>,
}

impl Link {
    /// Opens a link for the current session that follows `channels`.
    pub(super) fn open(api: &Api, channels: Vec<Channel>, timing: Timing) -> Self {
        let (orders, orders_in) = unbounded_channel();
        let (reports_out, reports) = unbounded_channel();
        let token = api.session().token();
        let worker = Worker {
            api: api.clone(),
            channels,
            orders: orders_in,
            reports: reports_out,
            timing,
        };
        Self {
            orders,
            reports,
            task: tokio::spawn(worker.run(token.clone())).abort_handle(),
            token,
        }
    }

    /// Makes the link prove that it works.
    pub(super) fn check(&self) {
        self.order(Order::Check);
    }

    pub(super) fn watch(&self, channel: Channel) {
        self.order(Order::Watch(channel));
    }

    pub(super) fn unwatch(&self, channel: Channel) {
        self.order(Order::Unwatch(channel));
    }

    /// The next report; waits for ever once the link is over.
    pub(super) async fn next(&mut self) -> Report {
        match self.reports.recv().await {
            Some(report) => report,
            None => std::future::pending().await,
        }
    }

    /// A link that has ended needs no orders.
    fn order(&self, order: Order) {
        let _ = self.orders.send(order);
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort();
    }
}

enum ConnectError {
    /// The server answered that the session is over.
    SessionEnded,
    /// Anything else.
    Unavailable,
}

/// Why the socket is over.
enum End {
    SessionEnded,
    Lost,
}

struct Worker {
    api: Api,
    channels: Vec<Channel>,
    orders: UnboundedReceiver<Order>,
    reports: UnboundedSender<Report>,
    timing: Timing,
}

impl Worker {
    async fn run(mut self, token: Option<Token>) {
        let last = match token {
            Some(token) => self.signed_in(&token).await,
            None => self.signed_out().await,
        };
        self.report(last);
    }

    /// Nothing runs between checks (`BP5`).
    async fn signed_out(&mut self) -> Report {
        if !self.api.is_reachable(self.timing.response).await {
            return Report::Failed;
        }
        self.report(Report::Up);
        while let Some(order) = self.orders.recv().await {
            self.remember(&order);
            if matches!(order, Order::Check) && !self.api.is_reachable(self.timing.response).await {
                break;
            }
        }
        Report::Lost
    }

    async fn signed_in(&mut self, token: &Token) -> Report {
        let socket = match self.connect(token).await {
            Ok(connected) => {
                self.report(Report::Up);
                connected
            }
            Err(ConnectError::SessionEnded) => return Report::SessionEnded,
            Err(ConnectError::Unavailable) => match self.without_socket(token).await {
                Ok(connected) => {
                    self.report(Report::Recovered);
                    connected
                }
                Err(last) => return last,
            },
        };
        match self.live(socket).await {
            End::SessionEnded => Report::SessionEnded,
            End::Lost => Report::Lost,
        }
    }

    /// The server may be reachable although the socket is not (a proxy that blocks it): the app
    /// works without live updates, and the socket is tried again now and then.
    async fn without_socket(&mut self, token: &Token) -> Result<(Socket, Duration), Report> {
        if !self.api.is_reachable(self.timing.response).await {
            return Err(Report::Failed);
        }
        tracing::warn!("no live updates: the server answers but the socket does not open");
        self.report(Report::Up);
        let mut wait = self.timing.socket_retry;
        let mut next = Instant::now() + wait;
        loop {
            tokio::select! {
                () = sleep_until(next) => match self.connect(token).await {
                    Ok(connected) => return Ok(connected),
                    Err(ConnectError::SessionEnded) => return Err(Report::SessionEnded),
                    Err(ConnectError::Unavailable) => {
                        wait = (wait * 2).min(self.timing.socket_retry * 16);
                        next = Instant::now() + wait;
                    }
                },
                order = self.orders.recv() => {
                    let Some(order) = order else { return Err(Report::Lost) };
                    self.remember(&order);
                    if matches!(order, Order::Check)
                        && !self.api.is_reachable(self.timing.response).await
                    {
                        return Err(Report::Lost);
                    }
                }
            }
        }
    }

    /// Opens the socket, waits for `hello` and follows the channels. Also returns how often to ping.
    async fn connect(&mut self, token: &Token) -> Result<(Socket, Duration), ConnectError> {
        let opened = timeout(self.timing.response, self.handshake(token)).await;
        opened.unwrap_or(Err(ConnectError::Unavailable))
    }

    async fn handshake(&mut self, token: &Token) -> Result<(Socket, Duration), ConnectError> {
        let unavailable = |_| ConnectError::Unavailable;
        let mut request = self
            .api
            .socket_url()
            .as_str()
            .into_client_request()
            .map_err(unavailable)?;
        let mut bearer = HeaderValue::try_from(format!("Bearer {}", token.expose()))
            .map_err(|_| ConnectError::SessionEnded)?;
        bearer.set_sensitive(true);
        request.headers_mut().insert(AUTHORIZATION, bearer);
        if let Ok(agent) = HeaderValue::try_from(self.api.user_agent()) {
            request.headers_mut().insert(USER_AGENT, agent);
        }

        // Small buffers: the messages are tiny and the connection stays open all day.
        let config = WebSocketConfig::default()
            .read_buffer_size(8 * 1024)
            .write_buffer_size(0)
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
        let mut socket = match opened {
            Ok((socket, _)) => socket,
            Err(SocketError::Http(answer)) if answer.status() == StatusCode::UNAUTHORIZED => {
                return Err(ConnectError::SessionEnded);
            }
            Err(_) => return Err(ConnectError::Unavailable),
        };

        let every = loop {
            match socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(ServerMessage::Hello {
                        server_time,
                        heartbeat_secs,
                        ..
                    }) = serde_json::from_str(&text)
                    {
                        self.report(Report::ServerTime(server_time));
                        break Duration::from_secs(heartbeat_secs.max(1).into());
                    }
                }
                Some(Ok(Message::Close(frame))) if ends_session(frame.as_ref()) => {
                    return Err(ConnectError::SessionEnded);
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => {
                    return Err(ConnectError::Unavailable);
                }
                Some(Ok(_)) => {}
            }
        };
        for channel in &self.channels {
            let subscribe = ClientMessage::Subscribe {
                channel: channel.to_string(),
            };
            write(&mut socket, &subscribe).await.map_err(unavailable)?;
        }
        Ok((socket, every))
    }

    /// Passes messages on and pings every `every` until the socket ends or falls silent.
    async fn live(&mut self, (mut socket, every): (Socket, Duration)) -> End {
        let mut next_ping = Instant::now() + every;
        // Set while an answer is due.
        let mut deadline: Option<Instant> = None;
        loop {
            let wake = deadline.map_or(next_ping, |deadline| deadline.min(next_ping));
            let outgoing = tokio::select! {
                frame = socket.next() => {
                    // Anything from the server proves that the link works.
                    deadline = None;
                    match frame {
                        Some(Ok(Message::Text(text))) => self.receive(&text),
                        Some(Ok(Message::Close(frame))) => {
                            return if ends_session(frame.as_ref()) {
                                End::SessionEnded
                            } else {
                                End::Lost
                            };
                        }
                        Some(Ok(_)) => {}
                        Some(Err(_)) | None => return End::Lost,
                    }
                    None
                }
                order = self.orders.recv() => {
                    let Some(order) = order else { return End::Lost };
                    self.remember(&order);
                    Some(match order {
                        Order::Check => ClientMessage::Ping,
                        Order::Watch(channel) => ClientMessage::Subscribe {
                            channel: channel.to_string(),
                        },
                        Order::Unwatch(channel) => ClientMessage::Unsubscribe {
                            channel: channel.to_string(),
                        },
                    })
                }
                () = sleep_until(wake) => {
                    if deadline.is_some_and(|deadline| deadline <= Instant::now()) {
                        return End::Lost;
                    }
                    next_ping = Instant::now() + every;
                    Some(ClientMessage::Ping)
                }
            };
            if let Some(message) = outgoing {
                // All of them are answered.
                deadline.get_or_insert_with(|| Instant::now() + self.timing.response);
                let sent = timeout(self.timing.response, write(&mut socket, &message)).await;
                if !matches!(sent, Ok(Ok(()))) {
                    return End::Lost;
                }
            }
        }
    }

    fn receive(&self, text: &str) {
        match serde_json::from_str(text) {
            Ok(ServerMessage::Hello { .. } | ServerMessage::Pong { .. }) => {}
            Ok(message) => self.report(Report::Message(message)),
            Err(_) => tracing::warn!("unreadable live message"),
        }
    }

    /// Keeps the list for the next time the socket opens.
    fn remember(&mut self, order: &Order) {
        match order {
            Order::Check => {}
            Order::Watch(channel) => self.channels.push(*channel),
            Order::Unwatch(channel) => self.channels.retain(|known| known != channel),
        }
    }

    fn report(&self, report: Report) {
        // Nobody listens once the link is dropped.
        let _ = self.reports.send(report);
    }
}

fn ends_session(frame: Option<&tokio_tungstenite::tungstenite::protocol::CloseFrame>) -> bool {
    frame.is_some_and(|frame| u16::from(frame.code) == CLOSE_SESSION_ENDED)
}

async fn write(socket: &mut Socket, message: &ClientMessage) -> Result<(), SocketError> {
    let text = serde_json::to_string(message).unwrap_or_default();
    socket.send(Message::text(text)).await
}
