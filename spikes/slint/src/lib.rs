//! Slint spike (E8.1): one code base for macOS, Windows, Android and iOS.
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
                    Ok::<_, net::Failure>((session, board))
                }.await;
                let _ = weak.upgrade_in_event_loop(move |app| {
                    app.set_busy(false);
                    match result {
                        Ok((_session, board)) => {
                            app.set_password("".into());
                            app.set_tasks(task_rows(&board));
                            app.set_signed_in(true);
                        }
                        Err(error) => app.set_message(error.to_string().into()),
                    }
                });
            });
        }
    });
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
    timer.start(slint::TimerMode::SingleShot, std::time::Duration::from_secs(3), move || {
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
