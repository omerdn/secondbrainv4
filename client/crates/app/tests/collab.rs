//! Editing a page with others through `/collab` (T8.6.4): two windows on a local server that speaks
//! y-sync as the real one does (`notebooks::collab`), and can drop or refuse sockets.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, mpsc as std_mpsc};
use std::time::{Duration, Instant};

use client_core::api::{Api, Platform};
use client_core::collab::CollabTiming;
use client_core::session::{Session, Token};
use client_editor::caret::Keys;
use client_editor::collab::Me;
use client_editor::document::{Element, Kind, Node, Page, Run, Text};
use client_editor::live::{LivePage, LiveState};
use client_editor::view::PageView;
use client_ui::editor::PageEditor;
use client_ui::gallery::EditorTrial;
use futures_util::{SinkExt, StreamExt};
use slint::platform::Key;
use slint::{ComponentHandle, LogicalSize, Model};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use uuid::Uuid;
use yrs::sync::{Awareness, DefaultProtocol, Message, MessageReader, Protocol, SyncMessage};
use yrs::updates::decoder::{Decode, DecoderV1};
use yrs::updates::encoder::Encode;
use yrs::{ReadTxn, StateVector, Transact, Update};

/// Orders for the server's thread.
enum Order {
    /// Closes every open socket.
    HangUp,
}

/// The page's server on a thread of its own.
struct Server {
    origin: String,
    /// 101 opens sockets; anything else is the answer.
    status: Arc<AtomicU16>,
    /// Updates from clients are thrown away, as if lost on the way.
    deaf: Arc<AtomicBool>,
    orders: mpsc::UnboundedSender<Order>,
    /// The page as stored, on request.
    pages: std_mpsc::Receiver<Vec<u8>>,
    ask: mpsc::UnboundedSender<()>,
}

impl Server {
    fn start(content: &[Node]) -> Self {
        let page = Page::new();
        page.append(content);
        let state = page.save();
        let (ready_out, ready) = std_mpsc::channel();
        let status = Arc::new(AtomicU16::new(101));
        let deaf = Arc::new(AtomicBool::new(false));
        let (orders, orders_in) = mpsc::unbounded_channel();
        let (ask, asks) = mpsc::unbounded_channel();
        let (pages_out, pages) = std_mpsc::channel();
        let (status_in, deaf_in) = (status.clone(), deaf.clone());
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let local = tokio::task::LocalSet::new();
            local.block_on(
                &runtime,
                serve(
                    state, status_in, deaf_in, orders_in, asks, pages_out, ready_out,
                ),
            );
        });
        let origin = ready.recv().unwrap();
        Self {
            origin,
            status,
            deaf,
            orders,
            pages,
            ask,
        }
    }

    fn page(&self) -> String {
        self.ask.send(()).unwrap();
        let state = self.pages.recv_timeout(Duration::from_secs(5)).unwrap();
        text(&Page::open(&state).unwrap().read())
    }
}

type Room = Rc<RefCell<(Awareness, HashMap<u64, mpsc::UnboundedSender<Vec<u8>>>)>>;

#[allow(clippy::too_many_arguments)]
async fn serve(
    state: Vec<u8>,
    status: Arc<AtomicU16>,
    deaf: Arc<AtomicBool>,
    mut orders: mpsc::UnboundedReceiver<Order>,
    mut asks: mpsc::UnboundedReceiver<()>,
    pages: std_mpsc::Sender<Vec<u8>>,
    ready: std_mpsc::Sender<String>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    ready
        .send(format!("http://{}", listener.local_addr().unwrap()))
        .unwrap();
    let doc = yrs::Doc::new();
    doc.transact_mut()
        .apply_update(Update::decode_v1(&state).unwrap())
        .unwrap();
    let room: Room = Rc::new(RefCell::new((Awareness::new(doc), HashMap::new())));
    let mut next = 0;
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let (mut stream, _) = accepted.unwrap();
                let answer = status.load(Ordering::SeqCst);
                if answer != 101 {
                    let _ = stream.read(&mut [0; 2048]).await;
                    let reply = format!("HTTP/1.1 {answer} X\r\nconnection: close\r\ncontent-length: 2\r\n\r\n{{}}");
                    let _ = stream.write_all(reply.as_bytes()).await;
                    continue;
                }
                next += 1;
                tokio::task::spawn_local(connection(next, stream, room.clone(), deaf.clone()));
            }
            order = orders.recv() => match order {
                Some(Order::HangUp) => room.borrow_mut().1.clear(),
                None => return,
            },
            asked = asks.recv() => {
                if asked.is_none() { return; }
                let state = room.borrow().0.doc().transact().encode_state_as_update_v1(&StateVector::default());
                pages.send(state).unwrap();
            }
        }
    }
}

async fn connection(id: u64, stream: tokio::net::TcpStream, room: Room, deaf: Arc<AtomicBool>) {
    let socket = tokio_tungstenite::accept_async(stream).await.unwrap();
    let (mut sink, mut source) = socket.split();
    let (out, mut outgoing) = mpsc::unbounded_channel::<Vec<u8>>();
    {
        let mut room = room.borrow_mut();
        let state_vector = room.0.doc().transact().state_vector();
        let _ = out.send(Message::Sync(SyncMessage::SyncStep1(state_vector)).encode_v1());
        if let Ok(present) = room.0.update() {
            let _ = out.send(Message::Awareness(present).encode_v1());
        }
        room.1.insert(id, out);
    }
    let mut clients = Vec::new();
    loop {
        tokio::select! {
            frame = outgoing.recv() => match frame {
                Some(frame) => if sink.send(WsMessage::Binary(frame.into())).await.is_err() { break },
                // Hung up by the server.
                None => break,
            },
            incoming = source.next() => {
                let data = match incoming {
                    Some(Ok(WsMessage::Binary(data))) => data,
                    Some(Ok(WsMessage::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => continue,
                };
                let mut decoder = DecoderV1::from(data.as_ref());
                let messages: Vec<Message> = MessageReader::new(&mut decoder).filter_map(Result::ok).collect();
                let mut room = room.borrow_mut();
                for message in messages {
                    match message {
                        Message::Sync(SyncMessage::SyncStep2(update) | SyncMessage::Update(update)) => {
                            if deaf.load(Ordering::SeqCst) {
                                continue;
                            }
                            let decoded = Update::decode_v1(&update).unwrap();
                            room.0.doc().transact_mut().apply_update(decoded).unwrap();
                            let forward = Message::Sync(SyncMessage::Update(update)).encode_v1();
                            for (other, sender) in &room.1 {
                                if *other != id { let _ = sender.send(forward.clone()); }
                            }
                        }
                        Message::Awareness(update) => {
                            clients.extend(update.clients.keys().copied());
                            let forward = Message::Awareness(update.clone()).encode_v1();
                            let _ = room.0.apply_update(update);
                            for (other, sender) in &room.1 {
                                if *other != id { let _ = sender.send(forward.clone()); }
                            }
                        }
                        other => {
                            if let Ok(Some(reply)) = DefaultProtocol.handle_message(&mut room.0, other)
                                && let Some(sender) = room.1.get(&id)
                            {
                                let _ = sender.send(reply.encode_v1());
                            }
                        }
                    }
                }
            }
        }
    }
    let _ = sink.close().await;
    let mut room = room.borrow_mut();
    room.1.remove(&id);
    for client in &clients {
        room.0.remove_state(*client);
    }
    // As the server does: the gone clients' states, now empty.
    if let Ok(update) = room.0.update_with_clients(clients) {
        let gone = Message::Awareness(update).encode_v1();
        for sender in room.1.values() {
            let _ = sender.send(gone.clone());
        }
    }
}

/// One person's window on the page.
struct Person {
    window: EditorTrial,
    view: PageView<EditorTrial>,
    live: LivePage<EditorTrial>,
}

fn open(
    server: &Server,
    runtime: &tokio::runtime::Runtime,
    page: Uuid,
    name: &str,
    may_edit: bool,
) -> Person {
    let window = EditorTrial::new().unwrap();
    window.window().set_size(LogicalSize::new(900.0, 700.0));
    window.show().unwrap();
    let view = PageView::attach(&window, Keys::Apple);
    let session = Session::new();
    session.sign_in(Token::new("tok"));
    let api = Api::new(&server.origin, Platform::MacOs, session).unwrap();
    let me = Me {
        id: format!("{name}-id"),
        name: name.to_owned(),
    };
    let timing = CollabTiming {
        response: Duration::from_millis(500),
        heartbeat: Duration::from_secs(5),
        retry: Duration::from_millis(100),
    };
    let live =
        LivePage::open_with(&view, &api, runtime.handle(), page, me, may_edit, timing).unwrap();
    Person { window, view, live }
}

impl Person {
    fn text(&self) -> String {
        text(&self.view.tree())
    }

    fn type_text(&self, text: &str) {
        for letter in text.chars() {
            let text: slint::SharedString = letter.to_string().into();
            self.window
                .window()
                .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
            self.window
                .window()
                .dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
        }
    }

    fn end_of_page(&self) {
        for key in [Key::Control, Key::DownArrow] {
            self.window
                .window()
                .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: key.into() });
        }
        for key in [Key::DownArrow, Key::Control] {
            self.window
                .window()
                .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: key.into() });
        }
    }

    fn peers(&self) -> Vec<String> {
        self.window
            .global::<PageEditor<'_>>()
            .get_peers()
            .iter()
            .map(|peer| peer.name.to_string())
            .collect()
    }
}

/// The text of a page, its paragraphs one per line.
fn text(tree: &[Node]) -> String {
    let mut lines = Vec::new();
    for node in tree {
        if let Node::Element(element) = node {
            let mut line = String::new();
            for child in &element.children {
                if let Node::Text(text) = child {
                    for run in &text.runs {
                        if let client_editor::document::Insert::Text(piece) = &run.insert {
                            line.push_str(piece);
                        }
                    }
                }
            }
            lines.push(line);
        }
    }
    lines.join("\n")
}

fn paragraph(value: &str) -> Node {
    Node::Element(Element {
        children: vec![Node::Text(Text {
            runs: vec![Run::text(value)],
            ..Text::default()
        })],
        ..Element::new(Kind::Paragraph)
    })
}

/// Runs the event loop until `done`, at most 10 seconds.
#[track_caller]
fn until(done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "it did not get there"
        );
        let stop = slint::Timer::default();
        stop.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(20),
            || {
                let _ = slint::quit_event_loop();
            },
        );
        slint::run_event_loop_until_quit().unwrap();
    }
}

#[test]
fn y3_bp4_v10_a_page_edited_together() {
    if !crate::support::own_process() {
        return;
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    two_people_edit_one_page(&runtime);
    without_the_right_to_edit_nothing_is_typed(&runtime);
    what_was_typed_before_a_drop_arrives_after_it(&runtime);
    losing_access_closes_the_page(&runtime);
}

fn two_people_edit_one_page(runtime: &tokio::runtime::Runtime) {
    let server = Server::start(&[paragraph("merhaba")]);
    let page = Uuid::new_v4();
    let ayşe = open(&server, runtime, page, "Ayşe", true);
    let ali = open(&server, runtime, page, "Ali", true);
    until(|| ayşe.live.state() == LiveState::Live && ali.live.state() == LiveState::Live);
    assert_eq!(ayşe.text(), "merhaba");
    assert!(ayşe.view.is_editable());

    ayşe.end_of_page();
    ayşe.type_text(" dünya");
    until(|| ali.text() == "merhaba dünya");
    until(|| server.page() == "merhaba dünya");
    // Each sees the other's caret, with their name.
    until(|| ali.peers() == ["Ayşe"] && ayşe.peers() == ["Ali"]);

    drop(ayşe);
    until(|| ali.peers().is_empty());
}

fn without_the_right_to_edit_nothing_is_typed(runtime: &tokio::runtime::Runtime) {
    let server = Server::start(&[paragraph("oku")]);
    let reader = open(&server, runtime, Uuid::new_v4(), "Okur", false);
    until(|| reader.live.state() == LiveState::Live);
    assert!(!reader.view.is_editable());
    reader.end_of_page();
    reader.type_text("x");
    assert_eq!(reader.text(), "oku");
    assert!(!reader.window.global::<PageEditor<'_>>().get_editable());

    // The right comes back: typing works.
    reader.live.set_may_edit(true);
    reader.type_text("!");
    until(|| server.page() == "oku!");
}

fn what_was_typed_before_a_drop_arrives_after_it(runtime: &tokio::runtime::Runtime) {
    let server = Server::start(&[paragraph("bir")]);
    let ayşe = open(&server, runtime, Uuid::new_v4(), "Ayşe", true);
    until(|| ayşe.live.state() == LiveState::Live);

    // The connection is dying: what is typed now never reaches the server.
    server.deaf.store(true, Ordering::SeqCst);
    ayşe.end_of_page();
    ayşe.type_text(" iki");
    assert_eq!(ayşe.text(), "bir iki");
    // It drops, and the server is away for a while.
    server.status.store(503, Ordering::SeqCst);
    server.orders.send(Order::HangUp).unwrap();
    until(|| ayşe.live.state() == LiveState::Reconnecting);
    // Only to read until the channel is back.
    assert!(!ayşe.view.is_editable());
    ayşe.type_text("x");
    assert_eq!(ayşe.text(), "bir iki");

    server.deaf.store(false, Ordering::SeqCst);
    server.status.store(101, Ordering::SeqCst);
    until(|| ayşe.live.state() == LiveState::Live);
    until(|| server.page() == "bir iki");
    assert!(ayşe.view.is_editable());
}

fn losing_access_closes_the_page(runtime: &tokio::runtime::Runtime) {
    let server = Server::start(&[paragraph("gizli")]);
    let ayşe = open(&server, runtime, Uuid::new_v4(), "Ayşe", true);
    until(|| ayşe.live.state() == LiveState::Live);
    assert_eq!(ayşe.text(), "gizli");

    server.status.store(404, Ordering::SeqCst);
    server.orders.send(Order::HangUp).unwrap();
    until(|| ayşe.live.state() == LiveState::AccessLost);
    assert_eq!(ayşe.text(), "");
    assert_eq!(
        ayşe
            .window
            .global::<PageEditor<'_>>()
            .get_pieces()
            .row_count(),
        0
    );

    // From the live events, without the channel's word.
    let ali = open(&server, runtime, Uuid::new_v4(), "Ali", true);
    ali.live.access_lost();
    assert_eq!(ali.live.state(), LiveState::AccessLost);
    assert_eq!(ali.text(), "");
}
