//! Slint spike (E8.1): one code base for macOS, Windows, Android and iOS.
pub mod editor;
mod net;
slint::include_modules!();

use std::rc::Rc;
use slint::{ComponentHandle, ModelRc, VecModel};

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("android backend");
    run().expect("app");
}

pub fn run() -> Result<(), slint::PlatformError> {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
    let app = App::new()?;
    // Test shortcut: SPIKE_LOGIN="server|email|password" fills the form and signs in.
    let auto = std::env::var("SPIKE_LOGIN").ok();
    if cfg!(target_os = "android") { app.set_server("http://10.0.2.2:8080".into()); }
    // The owner's Windows machine cannot reach this Mac's local server.
    if cfg!(target_os = "windows") { app.set_server("https://api.routune.dev".into()); }
    app.on_login({
        let weak = app.as_weak();
        let handle = runtime.handle().clone();
        let http = net::http();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_busy(true);
            app.set_message("".into());
            let (server, email, password) = (app.get_server().to_string(), app.get_email().to_string(), app.get_password().to_string());
            let (weak, http) = (weak.clone(), http.clone());
            handle.spawn(async move {
                let result = async {
                    let session = net::login(http, &server, &email, &password).await?;
                    let board = session.get("/board").await?;
                    let mut pages = Vec::new();
                    for notebook in session.get("/notebooks").await?.as_array().into_iter().flatten() {
                        let id = notebook["item"]["id"].as_str().or(notebook["id"].as_str()).unwrap_or_default();
                        let tree = session.get(&format!("/notebooks/{id}")).await?;
                        collect_pages(&tree, &mut pages);
                    }
                    Ok::<_, net::Failure>((session, board, pages))
                }.await;
                let _ = weak.upgrade_in_event_loop(move |app| {
                    app.set_busy(false);
                    match result {
                        Ok((session, board, pages)) => {
                            let ids: Vec<slint::SharedString> = pages.iter().map(|p: &PageRow| p.id.clone()).collect();
                            app.set_page_list(ModelRc::from(Rc::new(VecModel::from(pages))));
                            SESSION.set(Some(session));
                            app.set_password("".into());
                            app.set_tasks(task_rows(&board));
                            app.set_signed_in(true);
                            if let Some(id) = std::env::var("SPIKE_PAGE").ok().and_then(|n| ids.get(n.parse::<usize>().ok()?).cloned()) { app.set_page(1); app.invoke_open_page(id); }
                        }
                        Err(error) => app.set_message(error.to_string().into()),
                    }
                });
            });
        }
    });
    editor::view::bind(&app);
    app.on_open_page({
        let (weak, handle) = (app.as_weak(), runtime.handle().clone());
        move |id| if let (Some(app), Some(session)) = (weak.upgrade(), SESSION.with_borrow(Clone::clone)) { editor::view::open(&app, session, id.into(), &handle) }
    });
    // Skia on macOS accepts the notifier but never calls it; FemtoVG does (SLINT_BACKEND=winit-femtovg).
    slint::Timer::single_shot(std::time::Duration::from_secs(1), { let weak = app.as_weak(); move || if let Some(app) = weak.upgrade() {
        if let Err(error) = app.window().set_rendering_notifier(|state, _| if matches!(state, slint::RenderingState::AfterRendering) && let Some(e) = editor::view::current() { e.drawn(); }) { eprintln!("no frame times: {error}"); }
    }});
    let _demo = demo(&app);
    let _typing = typing_benchmark(&app);
    if let Some(auto) = auto {
        let mut parts = auto.splitn(3, '|');
        app.set_server(parts.next().unwrap_or_default().into());
        app.set_email(parts.next().unwrap_or_default().into());
        app.set_password(parts.next().unwrap_or_default().into());
        app.invoke_login();
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let _snapshot = snapshot_timer(&app);
    app.run()
}

/// Test aid: SPIKE_SNAPSHOT=path.png writes what is on screen after two seconds, then quits.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn snapshot_timer(app: &App) -> Option<slint::Timer> {
    let path = std::env::var("SPIKE_SNAPSHOT").ok()?;
    if std::env::var("SPIKE_DARK").is_ok() { app.global::<Theme>().set_dark(true); }
    let timer = slint::Timer::default();
    let weak = app.as_weak();
    timer.start(slint::TimerMode::SingleShot, std::time::Duration::from_secs(std::env::var("SPIKE_WAIT").ok().and_then(|s| s.parse().ok()).unwrap_or(3)), move || {
        let Some(app) = weak.upgrade() else { return };
        match app.window().take_snapshot() {
            Ok(buffer) => {
                let file = std::io::BufWriter::new(std::fs::File::create(&path).expect("file"));
                let mut encoder = png::Encoder::new(file, buffer.width(), buffer.height());
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                encoder.write_header().and_then(|mut w| w.write_image_data(buffer.as_bytes())).expect("png");
            }
            Err(error) => eprintln!("snapshot: {error}"),
        }
        let _ = slint::quit_event_loop();
    });
    Some(timer)
}

thread_local! { static SESSION: std::cell::RefCell<Option<net::Session>> = const { std::cell::RefCell::new(None) }; }

/// SPIKE_DEMO: drags over words with the mouse, makes them bold, then clicks elsewhere and types.
fn demo(app: &App) -> Option<slint::Timer> {
    use slint::platform::{Key, PointerEventButton, WindowEvent as E};
    std::env::var("SPIKE_DEMO").ok()?;
    let at = |x: f32, y: f32| slint::LogicalPosition::new(x, y);
    let key = |k: Key| E::KeyPressed { text: char::from(k).into() };
    let (left, weak, mut step) = (PointerEventButton::Left, app.as_weak(), 0);
    let mut events: Vec<E> = vec![E::PointerMoved { position: at(310.0, 190.0) }, E::PointerPressed { position: at(310.0, 190.0), button: left }, E::PointerMoved { position: at(420.0, 190.0) }, E::PointerMoved { position: at(520.0, 216.0) }, E::PointerReleased { position: at(520.0, 216.0), button: left }];
    if std::env::var("SPIKE_DEMO").is_ok_and(|v| v == "hold") {
        // Long press as a finger would do it, then take the second handle and pull it down.
        app.set_touch(true);
        events = vec![E::PointerMoved { position: at(310.0, 190.0) }, E::PointerPressed { position: at(310.0, 190.0), button: left }];
        events.extend((0..12).map(|_| E::PointerMoved { position: at(310.0, 190.0) }));
        events.push(E::PointerReleased { position: at(310.0, 190.0), button: left });
    } else if std::env::var("SPIKE_DEMO").is_ok_and(|v| v == "type") {
        // ⌘B, then a click at the end of a list item, Enter and text.
        events.extend([key(Key::Control), E::KeyPressed { text: "b".into() }, E::KeyReleased { text: "b".into() }, E::KeyReleased { text: char::from(Key::Control).into() },
            E::PointerMoved { position: at(700.0, 350.0) }, E::PointerPressed { position: at(700.0, 350.0), button: left }, E::PointerReleased { position: at(700.0, 350.0), button: left }, key(Key::Return)]);
        events.extend("Yeni madde: ığüşöç".chars().map(|c| E::KeyPressed { text: c.into() }));
    }
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(80), move || {
        let Some(app) = weak.upgrade() else { return };
        step += 1;
        if step > 40 && let Some(event) = events.get(step - 41) { app.window().dispatch_event(event.clone()); }
    });
    Some(timer)
}

/// Pages anywhere in a notebook's answer: objects with a title below a `pages` list.
fn collect_pages(value: &serde_json::Value, out: &mut Vec<PageRow>) {
    for page in value["pages"].as_array().into_iter().flatten() {
        let item = if page["item"].is_object() { &page["item"] } else { page };
        if let (Some(id), Some(title)) = (item["id"].as_str(), item["title"].as_str()) { out.push(PageRow { id: id.into(), title: title.into() }); }
        collect_pages(page, out);
    }
}

/// SPIKE_TYPE=n: types n letters through the window's own key events and prints the latency.
fn typing_benchmark(app: &App) -> Option<slint::Timer> {
    let mut left: usize = std::env::var("SPIKE_TYPE").ok()?.parse().ok()?;
    let timer = slint::Timer::default();
    let weak = app.as_weak();
    let started = std::time::Instant::now();
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(60), move || {
        let (Some(app), Some(editor)) = (weak.upgrade(), editor::view::current()) else { return };
        if started.elapsed().as_secs() < 6 { return; }
        if left == 0 {
            let latency = editor.latency.borrow();
            let stats = |name: &str, v: &[f32]| { let mut v = v.to_vec(); v.sort_by(f32::total_cmp); if !v.is_empty() { println!("{name}: n={} median={:.2}ms p95={:.2}ms max={:.2}ms", v.len(), v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]); } };
            stats("document+layout+model", &latency.model); stats("until drawn", &latency.frame);
            println!("frames {} · {}", latency.frames, app.get_editor_status());
            if let Ok(path) = std::env::var("SPIKE_DUMP") { std::fs::write(path, editor.plain()).expect("dump"); }
            let _ = slint::quit_event_loop();
            return;
        }
        // Let the last remote changes arrive.
        if left <= 60 { left -= 1; return; }
        left -= 1;
        // SPIKE_STORM: also new lines, deletions, marks, headings, lists and undo.
        if std::env::var("SPIKE_STORM").is_ok() {
            let key = match left % 29 { 3 | 17 => Some(slint::platform::Key::Return), 8 | 9 => Some(slint::platform::Key::Backspace), 12 => Some(slint::platform::Key::DownArrow), _ => None };
            if let Some(key) = key { app.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: char::from(key).into() }); return; }
            // Undo takes back the whole uninterrupted burst; leave it out (SPIKE_STORM=keep) to count letters.
            let keep = std::env::var("SPIKE_STORM").is_ok_and(|v| v == "keep");
            match left % 31 { 4 | 15 => app.invoke_command("bold".into()), 20 => app.invoke_command("h2".into()), 25 => app.invoke_command("bulletList".into()), 30 if !keep => app.invoke_command("undo".into()), _ => {} }
        }
        // SPIKE_COUNT=enter|letters: only Q (and new lines), so nothing typed may be missing at the end.
        if let Ok(mode) = std::env::var("SPIKE_COUNT") {
            let text: slint::SharedString = if mode == "enter" && left % 12 == 0 { char::from(slint::platform::Key::Return).into() } else { "Q".into() };
            app.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text });
            return;
        }
        let text: slint::SharedString = ["ı", "ş", "a", " ", "e", "l"][left % 6].into();
        app.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        app.window().dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    });
    Some(timer)
}

fn task_rows(board: &serde_json::Value) -> ModelRc<TaskRow> {
    let mut rows = Vec::new();
    for column in board["columns"].as_array().into_iter().flatten() {
        let name = column["name"].as_str().unwrap_or_default();
        for card in column["cards"].as_array().into_iter().flatten() {
            let (done, total) = (card["subtasks_done"].as_i64().unwrap_or(0), card["subtasks_total"].as_i64().unwrap_or(0));
            rows.push(TaskRow {
                title: card["title"].as_str().unwrap_or_default().into(),
                meta: format!("{name} · {done}/{total} alt adım").into(),
                done: total > 0 && done == total,
            });
        }
    }
    ModelRc::from(Rc::new(VecModel::from(rows)))
}
