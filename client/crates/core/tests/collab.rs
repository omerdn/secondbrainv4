//! A page's live editing channel against a local server that can hang up, refuse or fall silent
//! (T8.6.4).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::time::Duration;

use client_core::api::{Api, Platform};
use client_core::collab::{CollabEvent, CollabLink, CollabTiming};
use client_core::session::{Session, Token};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

const PATIENCE: Duration = Duration::from_secs(5);

struct Server {
    api: Api,
    peers: mpsc::UnboundedReceiver<(String, WebSocketStream<TcpStream>)>,
    /// 101 opens the socket; anything else is the answer.
    status: Arc<AtomicU16>,
    attempts: Arc<AtomicUsize>,
}

impl Server {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let session = Session::new();
        session.sign_in(Token::new("tok"));
        let (peers_out, peers) = mpsc::unbounded_channel();
        let status = Arc::new(AtomicU16::new(101));
        let attempts = Arc::new(AtomicUsize::new(0));
        let (answer, count) = (status.clone(), attempts.clone());
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let (answer, count, peers) = (answer.clone(), count.clone(), peers_out.clone());
                tokio::spawn(async move {
                    let mut head = [0; 2048];
                    let length = stream.peek(&mut head).await.unwrap();
                    let head = String::from_utf8_lossy(&head[..length]).into_owned();
                    count.fetch_add(1, Ordering::SeqCst);
                    let status = answer.load(Ordering::SeqCst);
                    if status == 101 {
                        let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
                        let opened = tokio_tungstenite::accept_async(stream).await.unwrap();
                        let _ = peers.send((path, opened));
                    } else {
                        let _ = stream.read(&mut [0; 2048]).await;
                        let answer = format!(
                            "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: 2\r\n\r\n{{}}"
                        );
                        let _ = stream.write_all(answer.as_bytes()).await;
                    }
                });
            }
        });
        Self {
            api: Api::new(&origin, Platform::MacOs, session).unwrap(),
            peers,
            status,
            attempts,
        }
    }

    fn open(&self, page: Uuid) -> CollabLink {
        let timing = CollabTiming {
            response: Duration::from_millis(300),
            heartbeat: Duration::from_millis(200),
            retry: Duration::from_millis(100),
        };
        CollabLink::open(&self.api, &tokio::runtime::Handle::current(), page, timing)
    }

    async fn peer(&mut self) -> (String, WebSocketStream<TcpStream>) {
        timeout(PATIENCE, self.peers.recv())
            .await
            .expect("a socket")
            .unwrap()
    }
}

async fn event(link: &mut CollabLink) -> CollabEvent {
    timeout(PATIENCE, link.next())
        .await
        .expect("an event")
        .expect("the channel is open")
}

#[tokio::test]
async fn frames_go_both_ways_and_a_drop_opens_a_new_socket() {
    let mut server = Server::start().await;
    let page = Uuid::new_v4();
    let mut link = server.open(page);
    let (path, mut peer) = server.peer().await;
    assert_eq!(path, format!("/collab/{page}"));
    assert_eq!(event(&mut link).await, CollabEvent::Opened);

    link.send(vec![0, 1, 2]);
    let received = timeout(PATIENCE, peer.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(received, Message::Binary(vec![0, 1, 2].into()));
    peer.send(Message::Binary(vec![9].into())).await.unwrap();
    assert_eq!(event(&mut link).await, CollabEvent::Frame(vec![9]));

    // The server hangs up: a new socket follows by itself.
    peer.close(None).await.unwrap();
    assert_eq!(event(&mut link).await, CollabEvent::Dropped);
    let _again = server.peer().await;
    assert_eq!(event(&mut link).await, CollabEvent::Opened);
}

#[tokio::test]
async fn a_page_out_of_sight_ends_the_channel() {
    let mut server = Server::start().await;
    let mut link = server.open(Uuid::new_v4());
    let (_, peer) = server.peer().await;
    assert_eq!(event(&mut link).await, CollabEvent::Opened);

    // Access removed: the server closes the socket and refuses the next one (V10).
    server.status.store(404, Ordering::SeqCst);
    drop(peer);
    assert_eq!(event(&mut link).await, CollabEvent::Dropped);
    assert_eq!(event(&mut link).await, CollabEvent::AccessLost);
    assert_eq!(timeout(PATIENCE, link.next()).await.unwrap(), None);
    let attempts = server.attempts.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(server.attempts.load(Ordering::SeqCst), attempts);
}

#[tokio::test]
async fn a_refused_session_ends_the_channel() {
    let server = Server::start().await;
    server.status.store(401, Ordering::SeqCst);
    let mut link = server.open(Uuid::new_v4());
    assert_eq!(event(&mut link).await, CollabEvent::SessionEnded);
}

#[tokio::test]
async fn attempts_repeat_while_the_server_is_down_and_retry_tries_at_once() {
    let mut server = Server::start().await;
    server.status.store(503, Ordering::SeqCst);
    let mut link = server.open(Uuid::new_v4());
    timeout(PATIENCE, async {
        while server.attempts.load(Ordering::SeqCst) < 3 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("repeated attempts");

    // The waits have grown; a retry does not wait for them.
    tokio::time::sleep(Duration::from_millis(500)).await;
    server.status.store(101, Ordering::SeqCst);
    link.retry();
    let _peer = timeout(Duration::from_millis(400), server.peers.recv())
        .await
        .expect("an attempt at once");
    assert_eq!(event(&mut link).await, CollabEvent::Opened);
}

#[tokio::test]
async fn a_silent_server_is_noticed_by_the_heartbeat() {
    let mut server = Server::start().await;
    let mut link = server.open(Uuid::new_v4());
    // The socket is open but nobody reads it, so pings go unanswered.
    let (_, _silent) = server.peer().await;
    assert_eq!(event(&mut link).await, CollabEvent::Opened);
    assert_eq!(event(&mut link).await, CollabEvent::Dropped);
}
