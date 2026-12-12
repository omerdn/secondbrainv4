//! The connection against a local server that can hang up, refuse or fall silent (T8.2.4).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use client_core::api::{Api, Platform};
use client_core::connection::{Channel, Connection, ConnectionState, Notice, Notices, Timing};
use client_core::session::{Session, SessionState, Token};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use uuid::Uuid;

const PATIENCE: Duration = Duration::from_secs(5);

/// The server side of an open socket.
struct Peer(WebSocketStream<TcpStream>);

impl Peer {
    async fn read(&mut self) -> Value {
        let message = timeout(PATIENCE, self.0.next()).await.expect("a message");
        serde_json::from_str(message.unwrap().unwrap().to_text().unwrap()).unwrap()
    }

    async fn write(&mut self, message: Value) {
        self.0
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }

    async fn close(mut self, code: u16) {
        let frame = CloseFrame {
            code: code.into(),
            reason: "".into(),
        };
        self.0.close(Some(frame)).await.unwrap();
    }
}

struct Server {
    api: Api,
    peers: mpsc::UnboundedReceiver<Peer>,
    /// Status of `/health`, and of `/ws` (101: open it).
    health: Arc<AtomicU16>,
    socket: Arc<AtomicU16>,
    requests: Arc<AtomicUsize>,
    heads: Arc<Mutex<Vec<String>>>,
}

impl Server {
    async fn start() -> Self {
        Self::on(TcpListener::bind("127.0.0.1:0").await.unwrap(), 25)
    }

    fn on(listener: TcpListener, heartbeat: u32) -> Self {
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let (peers_out, peers) = mpsc::unbounded_channel();
        let server = Self {
            api: Api::new(&origin, Platform::MacOs, Session::new()).unwrap(),
            peers,
            health: Arc::new(AtomicU16::new(200)),
            socket: Arc::new(AtomicU16::new(101)),
            requests: Arc::default(),
            heads: Arc::default(),
        };
        let (health, socket) = (server.health.clone(), server.socket.clone());
        let (requests, heads) = (server.requests.clone(), server.heads.clone());
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let (health, socket) = (health.clone(), socket.clone());
                let (requests, heads) = (requests.clone(), heads.clone());
                let peers = peers_out.clone();
                tokio::spawn(async move {
                    let mut head = [0; 2048];
                    let length = stream.peek(&mut head).await.unwrap();
                    let head = String::from_utf8_lossy(&head[..length]).into_owned();
                    requests.fetch_add(1, Ordering::SeqCst);
                    let is_socket = head.starts_with("GET /ws ");
                    heads.lock().unwrap().push(head);
                    let status = if is_socket { &socket } else { &health }.load(Ordering::SeqCst);
                    if status == 101 {
                        let opened = tokio_tungstenite::accept_async(stream).await.unwrap();
                        let mut peer = Peer(opened);
                        let hello = json!({
                            "type": "hello", "server_time": Utc::now() + chrono::TimeDelta::hours(1),
                            "heartbeat_secs": heartbeat, "idle_timeout_secs": 60
                        });
                        peer.write(hello).await;
                        let _ = peers.send(peer);
                    } else if status != 0 {
                        let _ = stream.read(&mut [0; 2048]).await;
                        let answer = format!(
                            "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: 2\r\n\r\n{{}}"
                        );
                        let _ = stream.write_all(answer.as_bytes()).await;
                    }
                });
            }
        });
        server
    }

    fn sign_in(&self) {
        self.api.session().sign_in(Token::new("tok"));
    }

    fn connect(&self) -> Client {
        let timing = Timing {
            response: Duration::from_millis(300),
            socket_retry: Duration::from_millis(200),
        };
        let connection = Connection::start(self.api.clone(), timing);
        Client {
            state: connection.state(),
            notices: connection.notices(),
            connection,
        }
    }

    async fn peer(&mut self) -> Peer {
        timeout(PATIENCE, self.peers.recv())
            .await
            .expect("a socket")
            .unwrap()
    }
}

struct Client {
    connection: Connection,
    state: watch::Receiver<ConnectionState>,
    notices: Notices,
}

impl Client {
    async fn becomes(&mut self, expected: ConnectionState) {
        let reached = timeout(PATIENCE, self.state.wait_for(|state| *state == expected)).await;
        reached
            .unwrap_or_else(|_| panic!("never became {expected:?}"))
            .unwrap();
    }

    async fn notice(&mut self) -> Notice {
        timeout(PATIENCE, self.notices.next())
            .await
            .expect("a notice")
            .unwrap()
    }
}

/// BP1: no connection at the start blocks the app until the user, or the system, tries again.
#[tokio::test]
async fn starting_without_a_connection_waits_for_a_retry() {
    let server = Server::start().await;
    server.health.store(503, Ordering::SeqCst);
    let mut client = server.connect();
    client.becomes(ConnectionState::Blocked).await;
    let asked = server.requests.load(Ordering::SeqCst);

    server.health.store(200, Ordering::SeqCst);
    sleep(Duration::from_millis(300)).await;
    assert_eq!(
        server.requests.load(Ordering::SeqCst),
        asked,
        "nothing is polled"
    );
    client.connection.retry();
    client.becomes(ConnectionState::Online).await;
}

/// BP2, BP5: changes that happened meanwhile are fetched, and the open item is followed again.
#[tokio::test]
async fn a_lost_connection_comes_back_and_refreshes_everything() {
    let mut server = Server::start().await;
    server.sign_in();
    let mut client = server.connect();
    let item = Uuid::new_v4();
    let channel = format!("item:{item}");
    let open_item = client.connection.watch(Channel::Item(item));
    let also_open = client.connection.watch(Channel::Item(item));

    let mut peer = server.peer().await;
    assert_eq!(
        peer.read().await,
        json!({ "type": "subscribe", "channel": channel })
    );
    client.becomes(ConnectionState::Online).await;
    let event = json!({ "name": "item.changed", "data": { "id": item, "kind": "task" } });
    peer.write(json!({ "type": "from_the_future" })).await;
    peer.write(json!({ "type": "event", "channel": channel, "event": event }))
        .await;
    let Notice::Event(received) = client.notice().await else {
        panic!("expected the event");
    };
    assert_eq!(serde_json::to_value(received).unwrap(), event);

    drop(peer);
    client.becomes(ConnectionState::Reconnecting).await;
    let mut peer = server.peer().await;
    assert_eq!(
        peer.read().await,
        json!({ "type": "subscribe", "channel": channel })
    );
    client.becomes(ConnectionState::Online).await;
    assert_eq!(client.notice().await, Notice::RefreshAll);

    // Followed until the last screen that shows it is closed.
    drop(open_item);
    drop(also_open);
    assert_eq!(
        peer.read().await,
        json!({ "type": "unsubscribe", "channel": channel })
    );

    let head = server.heads.lock().unwrap()[0].to_lowercase();
    assert!(head.contains("authorization: bearer tok") && head.contains("user-agent: routune/"));
}

/// BP2: the waits between attempts do not stop the app from coming back.
#[tokio::test]
async fn attempts_repeat_while_the_server_is_down() {
    let mut server = Server::start().await;
    server.sign_in();
    let mut client = server.connect();
    let peer = server.peer().await;
    client.becomes(ConnectionState::Online).await;
    server.socket.store(0, Ordering::SeqCst);
    server.health.store(503, Ordering::SeqCst);
    drop(peer);
    client.becomes(ConnectionState::Reconnecting).await;
    sleep(Duration::from_millis(200)).await;
    server.socket.store(101, Ordering::SeqCst);
    let _peer = server.peer().await;
    client.becomes(ConnectionState::Online).await;
}

#[tokio::test]
async fn losing_access_is_reported_for_the_item() {
    let mut server = Server::start().await;
    server.sign_in();
    let mut client = server.connect();
    let item = Uuid::new_v4();
    let channel = format!("item:{item}");
    let _open = client.connection.watch(Channel::Item(item));
    let mut peer = server.peer().await;
    peer.read().await;
    peer.write(json!({ "type": "unsubscribed", "channel": channel, "reason": "access_revoked" }))
        .await;
    assert_eq!(client.notice().await, Notice::AccessLost(item));

    // Lost while the connection was down: the server refuses to follow it again.
    drop(peer);
    let mut peer = server.peer().await;
    peer.read().await;
    peer.write(json!({ "type": "error", "code": "forbidden", "message": "m", "channel": channel }))
        .await;
    assert_eq!(client.notice().await, Notice::RefreshAll);
    assert_eq!(client.notice().await, Notice::AccessLost(item));
}

#[tokio::test]
async fn a_session_the_server_ends_is_over_without_a_lock() {
    let mut server = Server::start().await;
    server.sign_in();
    let mut client = server.connect();
    let peer = server.peer().await;
    client.becomes(ConnectionState::Online).await;
    client.state.mark_unchanged();
    let mut session = server.api.session().subscribe();
    peer.close(4003).await;
    timeout(
        PATIENCE,
        session.wait_for(|state| *state == SessionState::Ended),
    )
    .await
    .unwrap()
    .unwrap();

    // The handshake can say the same.
    server.socket.store(401, Ordering::SeqCst);
    server.sign_in();
    timeout(
        PATIENCE,
        session.wait_for(|state| *state == SessionState::Ended),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        !client.state.has_changed().unwrap(),
        "not a connection problem"
    );
}

/// The link may have died while the app was in the background or the computer slept.
#[tokio::test]
async fn coming_back_from_the_background_verifies_the_link() {
    let mut server = Server::start().await;
    server.sign_in();
    let mut client = server.connect();
    let mut peer = server.peer().await;
    client.becomes(ConnectionState::Online).await;

    client.connection.resumed();
    assert_eq!(peer.read().await, json!({ "type": "ping" }));
    peer.write(json!({ "type": "pong", "server_time": Utc::now() }))
        .await;
    sleep(Duration::from_millis(400)).await;
    assert_eq!(*client.state.borrow(), ConnectionState::Online);

    // This time nobody answers.
    client.connection.resumed();
    client.becomes(ConnectionState::Reconnecting).await;
    let _second = server.peer().await;
    client.becomes(ConnectionState::Online).await;
}

/// BP5: a request without an answer is a reason to look, not proof.
#[tokio::test]
async fn an_unanswered_request_verifies_the_link() {
    let mut server = Server::start().await;
    server.sign_in();
    let mut client = server.connect();
    let mut peer = server.peer().await;
    client.becomes(ConnectionState::Online).await;
    server.health.store(0, Ordering::SeqCst);
    assert!(server.api.get::<Value>("/me", &[]).await.is_err());
    assert_eq!(peer.read().await, json!({ "type": "ping" }));
}

#[tokio::test]
async fn a_silent_server_is_noticed_by_the_heartbeat_alone() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut server = Server::on(listener, 1);
    server.sign_in();
    let mut client = server.connect();
    let mut peer = server.peer().await;
    client.becomes(ConnectionState::Online).await;
    assert_eq!(peer.read().await, json!({ "type": "ping" }));
    client.becomes(ConnectionState::Reconnecting).await;
}

/// The default heartbeat is 25 s; in between nothing is sent at all.
#[tokio::test]
async fn an_idle_connection_is_silent() {
    let mut server = Server::start().await;
    server.sign_in();
    let mut client = server.connect();
    let mut peer = server.peer().await;
    client.becomes(ConnectionState::Online).await;
    let asked = server.requests.load(Ordering::SeqCst);
    let sent = timeout(Duration::from_millis(1500), peer.0.next()).await;
    assert!(sent.is_err(), "{sent:?}");
    assert_eq!(server.requests.load(Ordering::SeqCst), asked);
}

/// A proxy may let HTTP through but not the socket: usable without live updates.
#[tokio::test]
async fn without_a_socket_the_app_still_works() {
    let mut server = Server::start().await;
    server.socket.store(400, Ordering::SeqCst);
    server.sign_in();
    let mut client = server.connect();
    client.becomes(ConnectionState::Online).await;
    let item = Uuid::new_v4();
    let _open = client.connection.watch(Channel::Item(item));
    server.socket.store(101, Ordering::SeqCst);
    let mut peer = server.peer().await;
    let channel = format!("item:{item}");
    assert_eq!(
        peer.read().await,
        json!({ "type": "subscribe", "channel": channel })
    );
    assert_eq!(client.notice().await, Notice::RefreshAll);
}

#[tokio::test]
async fn signing_in_and_out_changes_the_link_without_a_lock() {
    let mut server = Server::start().await;
    let mut client = server.connect();
    client.becomes(ConnectionState::Online).await;
    client.state.mark_unchanged();
    server.sign_in();
    let mut peer = server.peer().await;
    // The server's clock is an hour ahead.
    let now = Utc::now();
    let mut ahead = 0;
    for _ in 0..50 {
        ahead = (client.connection.server_time(now) - now).num_minutes();
        if ahead != 0 {
            break;
        }
        sleep(Duration::from_millis(20)).await;
    }
    assert!((59..=60).contains(&ahead), "{ahead}");

    server.api.session().sign_out();
    let end = timeout(PATIENCE, peer.0.next())
        .await
        .expect("the socket is closed");
    assert!(!matches!(end, Some(Ok(Message::Text(_)))));
    assert!(!client.state.has_changed().unwrap());
}
