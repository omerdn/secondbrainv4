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
            let _ = slint::quit_event_loop();
            return;
        }
        left -= 1;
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
