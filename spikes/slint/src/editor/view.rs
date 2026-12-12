//! Connects the editor to the window and to `/collab`.
use super::core::{Core, Mirror};
use super::doc::{Kind, Marker};
use super::layout::{Ink, Motion, Typesetter};
use crate::{Ends, App, Box as Rect, Foreign, RunView, TaskBox, net::Session};
use futures_util::{SinkExt, StreamExt};
use slint::language::KeyEvent;
use slint::platform::Key;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::{Message as Ws, client::IntoClientRequest};

pub struct Editor {
    core: RefCell<Core>,
    app: slint::Weak<App>,
    shown: RefCell<Range<usize>>,
    /// What the platform field holds, as last seen or written.
    mirror: RefCell<Mirror>,
    /// Length of the text still being composed; the field is left alone meanwhile.
    composing: Cell<usize>,
    pub latency: RefCell<Latency>,
    status: RefCell<String>,
    send: UnboundedSender<Vec<u8>>,
}

#[derive(Default)]
pub struct Latency { pub started: Option<Instant>, pub model: Vec<f32>, pub frame: Vec<f32>, pub frames: usize }

thread_local! { static CURRENT: RefCell<Option<Rc<Editor>>> = const { RefCell::new(None) }; }
pub fn current() -> Option<Rc<Editor>> { CURRENT.with_borrow(Clone::clone) }

fn fonts() -> parley::FontContext {
    parley::FontContext { collection: slint::fontique_012::shared_collection(), source_cache: Default::default() }
}
fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> { ModelRc::from(Rc::new(VecModel::from(rows))) }

pub fn open(app: &App, session: Session, page: String, runtime: &tokio::runtime::Handle) {
    let (send, mut outbox) = unbounded_channel::<Vec<u8>>();
    let core = Core::new(Typesetter::new(fonts()), { let send = send.clone(); move |m| { let _ = send.send(m); } });
    let editor = Rc::new(Editor { core: RefCell::new(core), app: app.as_weak(), shown: RefCell::default(), mirror: RefCell::default(), composing: Cell::new(0), latency: RefCell::default(), status: RefCell::new("Bağlanıyor…".into()), send });
    CURRENT.set(Some(editor.clone()));
    app.set_editing(true);
    editor.show(true);
    let user = serde_json::json!({"id": session.user.id, "name": session.user.username.clone().unwrap_or("native".into()), "color": "#16a34a"});
    let url = format!("{}/collab/{page}", session.server.replacen("http", "ws", 1));
    runtime.spawn(async move {
        loop {
            let mut request = url.as_str().into_client_request().expect("url");
            request.headers_mut().insert("Authorization", format!("Bearer {}", session.token).parse().expect("header"));
            match tokio_tungstenite::connect_async(request).await {
                Err(error) => status(format!("Bağlantı yok: {error}")),
                Ok((socket, _)) => {
                    status("Bağlı".into());
                    let (mut sink, mut stream) = socket.split();
                    // Changes made while offline go out with the sync reply, not one by one.
                    while outbox.try_recv().is_ok() {}
                    let user = user.clone();
                    let _ = slint::invoke_from_event_loop(move || if let Some(e) = current() { for m in e.core.borrow_mut().hello(user) { let _ = e.send.send(m); } });
                    loop {
                        tokio::select! {
                            Some(bytes) = outbox.recv() => if sink.send(Ws::Binary(bytes.into())).await.is_err() { break },
                            incoming = stream.next() => match incoming {
                                Some(Ok(Ws::Binary(bytes))) => { let _ = slint::invoke_from_event_loop(move || if let Some(e) = current() { e.receive(&bytes); }); }
                                Some(Ok(Ws::Close(_)) | Err(_)) | None => break,
                                _ => {}
                            },
                        }
                    }
                    status("Bağlantı koptu, yeniden deneniyor".into());
                }
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

fn status(text: String) {
    let _ = slint::invoke_from_event_loop(move || if let Some(e) = current() { *e.status.borrow_mut() = text; e.show_status(); });
}

impl Editor {
    fn receive(&self, bytes: &[u8]) {
        for reply in self.core.borrow_mut().receive(bytes) { let _ = self.send.send(reply); }
        self.show(false);
    }
    fn show_status(&self) {
        let Some(app) = self.app.upgrade() else { return };
        let core = self.core.borrow();
        let words: usize = core.blocks.iter().map(|b| b.text.split_whitespace().count()).sum();
        let people = core.people();
        let people = if people.is_empty() { String::new() } else { format!(" · sayfada: {}", people.join(", ")) };
        app.set_editor_status(format!("{} · {words} kelime · {} blok{people}", self.status.borrow(), core.blocks.len()).into());
    }

    /// Sends what is on screen to Slint. `caret`: also bring the caret into view.
    fn show(&self, caret: bool) {
        let Some(app) = self.app.upgrade() else { return };
        let core = self.core.borrow();
        let visible = core.visible(app.get_view_top(), app.get_view_height());
        self.show_blocks(&app, &core, visible.clone());
        app.set_selection(model(core.selection(visible).into_iter().map(|(x, y, w, h)| Rect { x, y, w, h }).collect()));
        let (x, y, h) = core.caret();
        app.set_caret_x(x); app.set_caret_y(y); app.set_caret_h(h);
        let (a, b) = core.ordered();
        let ((ax, ay, ah), (bx, by, bh)) = (core.caret_at(a), core.caret_at(b));
        app.set_ends(Ends { some: !core.collapsed(), ax, ay, ah, bx, by, bh });
        app.set_bold(core.active("bold")); app.set_italic(core.active("italic"));
        app.set_heading(match core.block().map(|b| &b.kind) { Some(Kind::Heading(n)) => (*n).into(), _ => 0 });
        app.set_list(core.block().is_some_and(|b| b.marker == Marker::Bullet));
        let composing = self.composing.get();
        if composing > 0 && let Some(laid) = core.laid.get(core.focus.block) {
            let from = laid.caret(core.focus.offset.saturating_sub(composing)).0 + laid.indent;
            app.set_composing_x(from); app.set_composing_w((x - from).max(0.0));
        } else { app.set_composing_w(0.0); }
        // The platform field mirrors the focused block.
        let mirror = core.mirror();
        drop(core);
        if composing == 0 && *self.mirror.borrow() != mirror {
            *self.mirror.borrow_mut() = mirror.clone();
            app.invoke_push_field(mirror.text.into(), mirror.anchor as i32, mirror.cursor as i32);
        }
        if caret { app.invoke_reveal_caret(); }
        self.show_status();
        app.window().request_redraw();
    }

    fn show_blocks(&self, app: &App, core: &Core, visible: Range<usize>) {
        let (mut runs, mut tasks, mut foreign, mut quotes) = (vec![], vec![], vec![], vec![]);
        for i in visible.clone() {
            let (block, laid, top) = (&core.blocks[i], &core.laid[i], core.tops[i]);
            if let Kind::Foreign(tag) = &block.kind { foreign.push(Foreign { x: laid.indent, y: top, h: laid.height, label: format!("Bu içerik henüz burada gösterilmiyor: {tag}").into() }); }
            if block.quote { quotes.push(Rect { x: laid.indent - 14.0, y: top, w: 3.0, h: laid.height }); }
            let row = |x: f32, y: f32, text: &str, ink: Ink, muted: bool, width: f32| RunView {
                x, y, size: laid.size, text: SharedString::from(text), bold: ink.bold, italic: ink.italic, mono: ink.mono, link: ink.link, underline: ink.underline, strike: ink.strike, muted, width };
            let baseline = laid.runs.first().map_or(2.0, |r| r.y);
            match &block.marker {
                Marker::Bullet => runs.push(row(laid.indent - 17.0, top + baseline, "•", Ink::default(), true, 0.0)),
                Marker::Number(n) => runs.push(row(laid.indent - 22.0, top + baseline, &format!("{n}."), Ink::default(), true, 0.0)),
                Marker::Task(done) => tasks.push(TaskBox { x: laid.indent - 25.0, y: top, block: i as i32, done: *done }),
                Marker::None => {}
            }
            runs.extend(laid.runs.iter().map(|r| row(laid.indent + r.x, top + r.y, &r.text, r.ink, false, r.width)));
        }
        app.set_runs(model(runs)); app.set_task_boxes(model(tasks)); app.set_foreign(model(foreign)); app.set_quotes(model(quotes));
        app.set_page_height(core.height());
        *self.shown.borrow_mut() = visible;
    }

    fn act(&self, change: impl FnOnce(&mut Core)) {
        let start = Instant::now();
        change(&mut self.core.borrow_mut());
        self.show(true);
        let mut latency = self.latency.borrow_mut();
        latency.model.push(start.elapsed().as_secs_f32() * 1000.0);
        latency.started = Some(start);
    }
    /// One line per block: kind, marker and text with bold between asterisks.
    pub fn plain(&self) -> String {
        let core = self.core.borrow();
        core.blocks.iter().map(|b| {
            let text: String = b.spans.iter().map(|s| if s.marks.contains_key("bold") { format!("*{}*", &b.text[s.range.clone()]) } else { b.text[s.range.clone()].to_owned() }).collect();
            format!("{}{}|{text}\n", match &b.kind { Kind::Paragraph => "p".to_owned(), Kind::Heading(n) => format!("h{n}"), Kind::Code => "code".into(), Kind::Foreign(t) => t.clone() }, if b.marker == Marker::Bullet { "•" } else { "" })
        }).collect()
    }
    /// Called after the window has drawn.
    pub fn drawn(&self) {
        let mut latency = self.latency.borrow_mut();
        latency.frames += 1;
        if let Some(start) = latency.started.take() { latency.frame.push(start.elapsed().as_secs_f32() * 1000.0); }
    }

    fn key(&self, event: &KeyEvent) -> bool {
        let is = |key: Key| event.text == SharedString::from(char::from(key));
        // Slint swaps Control and Meta on macOS, so `control` is ⌘ there.
        let (shift, command, alt) = (event.modifiers.shift, event.modifiers.control, event.modifiers.alt);
        let mac = cfg!(target_os = "macos");
        let by_word = if mac { alt } else { command };
        let motion = if is(Key::LeftArrow) { Some(if mac && command { Motion::LineStart } else if by_word { Motion::WordLeft } else { Motion::Left }) }
            else if is(Key::RightArrow) { Some(if mac && command { Motion::LineEnd } else if by_word { Motion::WordRight } else { Motion::Right }) }
            else if is(Key::Home) { Some(Motion::LineStart) } else if is(Key::End) { Some(Motion::LineEnd) } else { None };
        if let Some(motion) = motion { self.act(|c| c.motion(motion, shift)); return true; }
        if is(Key::UpArrow) || is(Key::DownArrow) { let d = if is(Key::UpArrow) { -10.0 } else { 10.0 }; self.act(|c| c.vertical(d, shift)); return true; }
        if is(Key::PageUp) || is(Key::PageDown) { let d = if is(Key::PageUp) { -500.0 } else { 500.0 }; self.act(|c| c.vertical(d, shift)); return true; }
        if is(Key::Return) { self.act(Core::enter); return true; }
        if is(Key::Backspace) { self.act(Core::backspace); return true; }
        if is(Key::Delete) { self.act(Core::delete_forward); return true; }
        if command {
            match event.text.as_str() {
                "b" => self.act(|c| c.toggle_mark("bold")),
                "i" => self.act(|c| c.toggle_mark("italic")),
                "u" => self.act(|c| c.toggle_mark("underline")),
                "a" => self.act(Core::select_all),
                "z" | "Z" => self.act(|c| c.undo(shift)),
                "y" => self.act(|c| c.undo(true)),
                // Through a helper field: the keyboard's field holds only one block.
                "c" | "x" if !self.core.borrow().collapsed() => {
                    if let Some(app) = self.app.upgrade() { app.invoke_copy(); }
                    if event.text == "x" { self.act(|c| { c.delete_selection(); }); }
                }
                "v" => if let Some(app) = self.app.upgrade() { app.invoke_paste() },
                _ => return false,
            }
            return true;
        }
        // Typing over a selection that spans blocks: the field knows only one of them.
        if !event.text.is_empty() && !event.text.chars().any(|c| c.is_control() || ('\u{f700}'..='\u{f8ff}').contains(&c)) {
            let spans = { let c = self.core.borrow(); c.anchor.block != c.focus.block };
            if spans { let text = event.text.to_string(); self.act(|c| c.insert(&text)); return true; }
        }
        false
    }
}

pub fn bind(app: &App) {
    let with = |f: &dyn Fn(&Editor)| if let Some(e) = current() { f(&e) };
    app.on_field_state(move |text, preedit, anchor, cursor| with(&|e| {
        let (anchor, cursor) = (anchor.max(0) as usize, (cursor.max(0) as usize).min(text.len()));
        let new = if preedit.is_empty() { Mirror { text: text.to_string(), anchor, cursor } } else {
            let end = cursor + preedit.len();
            Mirror { text: format!("{}{preedit}{}", &text[..cursor], &text[cursor..]), anchor: end, cursor: end }
        };
        let was_composing = e.composing.replace(preedit.len());
        let old = e.mirror.replace(new.clone());
        if old != new { e.act(|c| c.field_changed(&old, &new)); } else if was_composing != preedit.len() { e.show(false); }
    }));
    app.on_editor_key(|event| current().map_or(false, |e| e.key(&event)));
    app.on_press(move |x, y, extend| with(&|e| e.act(|c| c.press(x, y, extend))));
    app.on_drag(move |x, y| with(&|e| e.act(|c| c.press(x, y, true))));
    app.on_word(move |x, y| with(&|e| e.act(|c| c.select_word(x, y))));
    app.on_grab_end(move |start| with(&|e| e.core.borrow_mut().grab_end(start)));
    app.on_selected_text(|| current().map_or(SharedString::default(), |e| e.core.borrow().selected_text().into()));
    app.on_paste_text(move |text| with(&|e| e.act(|c| if text.is_empty() { c.delete_selection(); } else { c.insert(&text); })));
    app.on_toggle_task(move |i| with(&|e| e.act(|c| c.toggle_task(i as usize))));
    app.on_command(move |name| with(&|e| e.act(|c| match name.as_str() {
        "bold" | "italic" => c.toggle_mark(&name),
        "h1" => c.toggle_kind(Kind::Heading(1)), "h2" => c.toggle_kind(Kind::Heading(2)),
        "selectAll" => c.select_all(),
        "undo" => c.undo(false), "redo" => c.undo(true),
        list => c.toggle_list(list),
    })));
    let weak = app.as_weak();
    app.on_view_changed(move || {
        let (Some(e), Some(app)) = (current(), weak.upgrade()) else { return };
        let Ok(mut core) = e.core.try_borrow_mut() else { return };
        let width = core.width;
        core.set_width(app.get_page_width());
        let visible = core.visible(app.get_view_top(), app.get_view_height());
        let moved = { let shown = e.shown.borrow(); let mid = core.visible(app.get_view_top(), 0.0); mid.start < shown.start || mid.end.max(visible.end.saturating_sub((visible.end - mid.end) / 2)) > shown.end };
        let resized = width != core.width;
        if resized { drop(core); e.show(false); } else if moved { e.show_blocks(&app, &core, visible); }
    });
}
