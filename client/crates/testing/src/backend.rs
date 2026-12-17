//! A local server with data in it: `GET` by path, changes, and the live channel.
//!
//! For scripted answers to single requests see [`server`](crate::server).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, watch};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

use crate::server::{HANG_UP, answer, read_request, refusal};

/// Longest wait in a test before it fails.
const PATIENCE: Duration = Duration::from_secs(10);

/// Handle to the running server; clones share it.
#[derive(Clone)]
pub struct Backend {
    origin: String,
    shared: Arc<Shared>,
}

struct Shared {
    /// By `METHOD /path?query`; what is not here is answered with 404.
    answers: Mutex<HashMap<String, String>>,
    /// How often each was asked for. Counted when the request arrives.
    asked: watch::Sender<HashMap<String, usize>>,
    held: watch::Sender<HashSet<String>>,
    /// Frames for everybody on the live channel; `None` hangs up.
    frames: broadcast::Sender<Option<String>>,
    sockets: watch::Sender<usize>,
    offline: AtomicBool,
    /// The last body each request came with.
    bodies: Mutex<HashMap<String, String>>,
}

impl Backend {
    /// Starts with no data. `/health` and `/ws` work.
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let backend = Self {
            origin: format!("http://{}", listener.local_addr().unwrap()),
            shared: Arc::new(Shared {
                answers: Mutex::new(HashMap::from([("GET /health".into(), answer(200, "{}"))])),
                asked: watch::Sender::default(),
                held: watch::Sender::default(),
                frames: broadcast::Sender::new(64),
                sockets: watch::Sender::default(),
                offline: AtomicBool::new(false),
                bodies: Mutex::default(),
            }),
        };
        let shared = Arc::clone(&backend.shared);
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                tokio::spawn(Arc::clone(&shared).serve(stream));
            }
        });
        backend
    }

    /// Address for `Api::new`.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// From now on `request`, such as `GET /tasks?done=true`, is answered with `body`.
    pub fn set(&self, request: &str, body: Value) {
        self.put(request, answer(200, &body.to_string()));
    }

    /// Any answer: a status with a JSON body.
    pub fn reply(&self, request: &str, status: u16, body: Value) {
        self.put(request, answer(status, &body.to_string()));
    }

    /// From now on `request` is refused with this status and error code.
    pub fn refuse(&self, request: &str, status: u16, code: &str) {
        self.put(request, refusal(status, code));
    }

    /// From now on `request` gets no answer: the connection is closed.
    pub fn hang_up(&self, request: &str) {
        self.put(request, HANG_UP.to_owned());
    }

    /// Keeps answers to `request` back until [`release`](Self::release). They are the ones from the
    /// moment the request arrived.
    pub fn hold(&self, request: &str) {
        self.shared.held.send_modify(|held| {
            held.insert(request.to_owned());
        });
    }

    /// Lets the held answers go.
    pub fn release(&self, request: &str) {
        self.shared.held.send_modify(|held| {
            held.remove(request);
        });
    }

    /// The body `request` last came with, as JSON; `Null` if it has not come or had none.
    pub fn body(&self, request: &str) -> Value {
        self.shared
            .bodies
            .lock()
            .unwrap()
            .get(request)
            .and_then(|body| serde_json::from_str(body).ok())
            .unwrap_or(Value::Null)
    }

    /// How often `request` has arrived.
    pub fn asked(&self, request: &str) -> usize {
        count(&self.shared.asked.borrow(), request)
    }

    /// Waits until `request` has arrived `times` times in all.
    pub async fn wait_asked(&self, request: &str, times: usize) {
        let mut asked = self.shared.asked.subscribe();
        let done = asked.wait_for(|asked| count(asked, request) >= times);
        timeout(PATIENCE, done).await.expect(request).unwrap();
    }

    /// Waits until someone is on the live channel.
    pub async fn wait_live(&self) {
        let mut sockets = self.shared.sockets.subscribe();
        let open = sockets.wait_for(|open| *open > 0);
        timeout(PATIENCE, open).await.expect("/ws").unwrap();
    }

    /// Sends a live event, such as `item.changed`, to everybody.
    pub fn event(&self, name: &str, data: Value) {
        self.frame(json!({
            "type": "event", "channel": "user:x", "event": { "name": name, "data": data }
        }));
    }

    /// Sends any live message.
    pub fn frame(&self, message: Value) {
        let _ = self.shared.frames.send(Some(message.to_string()));
    }

    /// Closes the live channel of everybody.
    pub fn drop_live(&self) {
        let _ = self.shared.frames.send(None);
    }

    /// While `true`, the live channel cannot be opened, an open one is closed and `/health` gets no
    /// answer: to the client the network is gone. Other requests are still answered.
    pub fn offline(&self, offline: bool) {
        self.shared.offline.store(offline, Ordering::SeqCst);
        if offline {
            self.drop_live();
        }
    }

    fn put(&self, request: &str, answer: String) {
        let mut answers = self.shared.answers.lock().unwrap();
        answers.insert(request.to_owned(), answer);
    }
}

fn count(asked: &HashMap<String, usize>, request: &str) -> usize {
    asked.get(request).copied().unwrap_or_default()
}

impl Shared {
    async fn serve(self: Arc<Self>, mut stream: TcpStream) {
        let mut start = [0; 8];
        // Not read yet: the handshake belongs to the WebSocket library.
        let length = stream.peek(&mut start).await.unwrap_or_default();
        if start[..length].starts_with(b"GET /ws ") {
            if self.offline.load(Ordering::SeqCst) {
                return;
            }
            return self.live(stream).await;
        }
        let request = read_request(&mut stream).await;
        let name = request.0.split(" HTTP/").next().unwrap().to_owned();
        if name == "GET /health" && self.offline.load(Ordering::SeqCst) {
            return;
        }
        self.bodies
            .lock()
            .unwrap()
            .insert(name.clone(), request.body().to_owned());
        let answer = self.answers.lock().unwrap().get(&name).cloned();
        self.asked
            .send_modify(|asked| *asked.entry(name.clone()).or_default() += 1);
        let mut held = self.held.subscribe();
        let _ = held.wait_for(|held| !held.contains(&name)).await;
        let answer = answer.unwrap_or_else(|| refusal(404, "not_found"));
        // The client may have given up.
        let _ = stream.write_all(answer.as_bytes()).await;
    }

    async fn live(&self, stream: TcpStream) {
        let mut frames = self.frames.subscribe();
        let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
            return;
        };
        let hello = json!({
            "type": "hello", "server_time": "2026-12-13T06:30:00Z", "heartbeat_secs": 25,
            "idle_timeout_secs": 60
        });
        if socket.send(Message::text(hello.to_string())).await.is_err() {
            return;
        }
        self.sockets.send_modify(|open| *open += 1);
        loop {
            tokio::select! {
                frame = frames.recv() => match frame {
                    Ok(Some(frame)) => if socket.send(Message::text(frame)).await.is_err() { break },
                    _ => break,
                },
                message = socket.next() => if !matches!(message, Some(Ok(_))) { break },
            }
        }
        self.sockets.send_modify(|open| *open -= 1);
    }
}
