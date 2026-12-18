//! The Çalışma oturumu screen (T8.5.9, PRD `W1`–`W5`, `W7`–`W9`) against a fake server. The panel
//! runs on the real clock, so the timers here are set around the moment the test runs.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use chrono::{DateTime, Local, TimeDelta, Utc};
use client_core::route::Screen;
use client_ui::sessions::SessionPage;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use support::{Trial, sign_in, start};

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const SESSION: &str = "0198f0a0-0000-7000-8000-0000000000f1";
const REPORT: &str = "0198f0a0-0000-7000-8000-0000000000f2";
const WALK: &str = "0198f0a0-0000-7000-8000-0000000000f3";

const CURRENT: &str = "GET /sessions/current";
const TIMER: &str = "POST /sessions/0198f0a0-0000-7000-8000-0000000000f1/timer";

const MINUTE: i64 = 60_000;

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn sessions() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    w1_a_session_is_opened_with_its_lengths();
    w2_the_clock_runs_from_the_servers_timer_once_a_second();
    w3_the_item_changes_only_while_the_timer_stands();
    w8_a_countdown_stops_at_zero_or_keeps_counting();
    w4_the_log_has_every_slice_with_its_moments();
    w5_w7_the_totals_stand_beside_the_session();
    w2_w8_settings_change_the_lengths_and_the_end();
    w1_a_session_is_closed_and_focus_mode_shows_the_clock();
}

fn page(trial: &Trial) -> SessionPage<'_> {
    trial.window.global::<SessionPage<'_>>()
}

fn iso(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn item(id: &str, kind: &str, title: &str) -> Value {
    json!({
        "id": id, "kind": kind, "title": title, "description": null,
        "owner": { "type": "user", "user_id": ADA }, "team_visibility": null,
        "created_by": ADA, "created_at": "2026-12-01T08:00:00Z",
        "updated_at": "2026-12-01T08:00:00Z", "last_touched_at": "2026-12-01T08:00:00Z",
        "archived_at": null, "deleted_at": null
    })
}

/// A session whose timer is `timer`, with `segments` and the server's clock at now.
fn session(timer: Value, segments: Value, on_end: &str, open: bool) -> Value {
    json!({
        "id": SESSION, "open": open, "shared": false, "created_by": ADA, "participants": [ADA],
        "timer": timer,
        "pomodoro": { "work_ms": 25 * MINUTE, "short_break_ms": 5 * MINUTE,
                      "long_break_ms": 15 * MINUTE, "on_end": on_end },
        "segments": segments,
        "created_at": "2026-12-01T08:00:00Z", "closed_at": null,
        "server_time": iso(Utc::now())
    })
}

fn stopped(item: Option<&str>) -> Value {
    json!({ "state": "stopped", "mode": null, "item_id": item, "started_at": null,
            "accumulated_ms": 0, "planned_ms": null })
}

/// A pomodoro of 25 minutes that started `ago` minutes and `seconds` seconds before now.
fn running(ago: TimeDelta, item: Option<&str>) -> Value {
    json!({ "state": "running", "mode": "pomodoro", "item_id": item,
            "started_at": iso(Utc::now() - ago), "accumulated_ms": 0,
            "planned_ms": 25 * MINUTE })
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn items_request() -> String {
    let filter = r#"{"kinds":["task","routine","tracker"]}"#;
    format!("GET /items/filter?filter={}&limit=200", encoded(filter))
}

fn stats_request() -> String {
    let today = Local::now().date_naive();
    let from = today - TimeDelta::days(6);
    format!("GET /sessions/stats?from={from}&to={today}")
}

/// Signed in on the screen, the server holding `current` (or none).
fn screen(current: Option<Value>) -> Rc<Trial> {
    let trial = start();
    match current {
        Some(session) => trial.backend.set(CURRENT, session),
        None => trial.backend.refuse(CURRENT, 404, "not_found"),
    }
    trial.backend.set(
        &items_request(),
        json!({ "items": [item(REPORT, "task", "Rapor"), item(WALK, "routine", "Yürüyüş")],
                "next_cursor": null }),
    );
    let today = Local::now().date_naive();
    let days: Vec<Value> = (0..7)
        .map(|back| {
            let date = today - TimeDelta::days(6 - back);
            let work = if back == 6 { 125 * MINUTE } else { 0 };
            json!({ "date": date.to_string(), "work_ms": work, "break_ms": 0 })
        })
        .collect();
    trial.backend.set(
        &stats_request(),
        json!({ "from": (today - TimeDelta::days(6)).to_string(), "to": today.to_string(),
                "days": days, "items": [], "work_ms": 125 * MINUTE, "break_ms": 10 * MINUTE }),
    );
    trial.backend.set(
        "GET /sessions/stats/items?scope=week",
        json!({ "scope": "week", "items": [
            { "item_id": REPORT, "work_ms": 126 * MINUTE, "sessions": 3, "average_ms": 42 * MINUTE },
            { "item_id": null, "work_ms": 30_000, "sessions": 1, "average_ms": 30_000 }
        ]}),
    );
    trial.backend.set(
        "GET /sessions",
        json!([{ "id": SESSION, "open": true, "created_at": "2026-12-17T08:00:00Z",
                 "closed_at": null, "work_ms": 50 * MINUTE, "break_ms": 10 * MINUTE,
                 "segments": 3 }]),
    );
    sign_in(&trial);
    trial.navigator.open(Screen::Session);
    trial
}

fn w1_a_session_is_opened_with_its_lengths() {
    let trial = screen(None);
    trial.until(|trial| page(trial).get_none());
    assert!(trial.says("Oturum başlat"));
    // Lengths are whole minutes from 1 to 240.
    page(&trial).set_start_work("0".into());
    page(&trial).invoke_open_session();
    assert_eq!(
        page(&trial).get_start_error(),
        "Süreler 1 ile 240 dakika arasında tam sayı olmalı."
    );
    assert_eq!(trial.backend.asked("POST /sessions"), 0);
    page(&trial).set_start_work("45".into());
    trial.backend.set(
        "POST /sessions",
        session(stopped(None), json!([]), "stop", true),
    );
    trial
        .backend
        .set(CURRENT, session(stopped(None), json!([]), "stop", true));
    page(&trial).invoke_open_session();
    trial.until(|trial| !page(trial).get_none() && !page(trial).get_busy());
    assert_eq!(
        trial.backend.body("POST /sessions"),
        json!({ "pomodoro": { "work_ms": 45 * MINUTE, "short_break_ms": 5 * MINUTE,
                              "long_break_ms": 15 * MINUTE, "on_end": "stop" } })
    );
    assert_eq!(page(&trial).get_state(), 2);
    assert!(!page(&trial).get_running());
    let presets: Vec<(String, String)> = page(&trial)
        .get_presets()
        .iter()
        .map(|row| (row.name.to_string(), row.detail.to_string()))
        .collect();
    assert_eq!(presets[0], ("Pomodoro".to_owned(), "25 dk".to_owned()));
    assert_eq!(presets[3], ("Kronometre".to_owned(), String::new()));
    assert_eq!(page(&trial).get_item_title(), "Bağlı nesne yok");
    // A stopped timer starts the chosen slice with the item chosen for it.
    page(&trial).set_preset(1);
    trial.backend.set(
        TIMER,
        session(running(TimeDelta::zero(), None), json!([]), "stop", true),
    );
    page(&trial).invoke_start();
    trial.until(|trial| trial.backend.asked(TIMER) == 1 && !page(trial).get_busy());
    assert_eq!(
        trial.backend.body(TIMER),
        json!({ "command": "start", "mode": "break", "item_id": null,
                "planned_ms": 5 * MINUTE })
    );
}

fn w2_the_clock_runs_from_the_servers_timer_once_a_second() {
    // Two minutes in, plus a little, so the face is between seconds.
    let ago = TimeDelta::minutes(2) + TimeDelta::milliseconds(300);
    let trial = screen(Some(session(
        running(ago, Some(REPORT)),
        json!([]),
        "stop",
        true,
    )));
    trial.until(|trial| page(trial).get_running());
    let shown = page(&trial).get_clock().to_string();
    assert!(shown == "23:00" || shown == "22:59", "{shown}");
    assert!(page(&trial).get_countdown());
    assert_eq!(page(&trial).get_mode_name(), "Pomodoro");
    assert_eq!(page(&trial).get_item_title(), "Rapor");
    assert!(page(&trial).get_clock_label().ends_with("kaldı · Pomodoro"));
    // The screen is there (its timer with it).
    trial.until(|trial| trial.says("Duraklat"));
    // The face changes at most once a second: over 2.5 s, three faces at most, and it moves.
    let mut faces = BTreeSet::new();
    for _ in 0..50 {
        faces.insert(page(&trial).get_clock().to_string());
        trial.pause(Duration::from_millis(50));
    }
    assert!((2..=4).contains(&faces.len()), "{faces:?}");
    // Paused: the face stands and the tick stops.
    trial.backend.set(
        TIMER,
        session(
            json!({ "state": "paused", "mode": "pomodoro", "item_id": REPORT, "started_at": null,
                    "accumulated_ms": 2 * MINUTE, "planned_ms": 25 * MINUTE }),
            json!([]),
            "stop",
            true,
        ),
    );
    page(&trial).invoke_pause();
    trial.until(|trial| page(trial).get_state() == 1 && !page(trial).get_busy());
    assert_eq!(trial.backend.body(TIMER), json!({ "command": "pause" }));
    assert!(!page(&trial).get_running());
    assert_eq!(page(&trial).get_clock(), "23:00");
    assert_eq!(page(&trial).get_status(), "Duraklatıldı");
}

fn w3_the_item_changes_only_while_the_timer_stands() {
    let trial = screen(Some(session(
        running(TimeDelta::minutes(1), Some(REPORT)),
        json!([]),
        "stop",
        true,
    )));
    trial.until(|trial| page(trial).get_running());
    // Running: pause first.
    page(&trial).invoke_pick();
    assert!(!page(&trial).get_picker_open());
    assert!(trial.says("Nesneyi değiştirmek için önce duraklat."));
    let trial = screen(Some(session(
        stopped(Some(REPORT)),
        json!([]),
        "stop",
        true,
    )));
    trial.until(|trial| page(trial).get_item_title() == "Rapor");
    page(&trial).invoke_pick();
    assert!(page(&trial).get_picker_open());
    // The item at hand is not offered again; the search narrows the rest.
    let picks: Vec<String> = page(&trial)
        .get_picks()
        .iter()
        .map(|row| format!("{}: {}", row.kind, row.title))
        .collect();
    assert_eq!(picks, ["Rutin: Yürüyüş"]);
    page(&trial).invoke_searched("xyz".into());
    assert_eq!(page(&trial).get_picks().row_count(), 0);
    page(&trial).invoke_searched("yürü".into());
    trial
        .backend
        .set(TIMER, session(stopped(Some(WALK)), json!([]), "stop", true));
    page(&trial).invoke_picked(0);
    trial.until(|trial| page(trial).get_item_title() == "Yürüyüş");
    assert_eq!(
        trial.backend.body(TIMER),
        json!({ "command": "switch_item", "item_id": WALK })
    );
    trial.until(|trial| !page(trial).get_picker_open());
}

fn w8_a_countdown_stops_at_zero_or_keeps_counting() {
    // Ran out a minute and a half ago, in a session that stops there.
    let late = TimeDelta::minutes(26) + TimeDelta::seconds(30);
    let trial = screen(Some(session(running(late, None), json!([]), "stop", true)));
    trial.until(|trial| page(trial).get_running());
    assert_eq!(page(&trial).get_clock(), "00:00");
    // The next tick tells it once and reads the session again: the server stops it there.
    let read = trial.backend.asked(CURRENT);
    trial.until(|trial| trial.says("Pomodoro bitti"));
    trial.until(move |trial| trial.backend.asked(CURRENT) > read);
    // Read once: the same countdown is not read again on every tick.
    let read = trial.backend.asked(CURRENT);
    trial.pause(Duration::from_millis(2500));
    assert_eq!(trial.backend.asked(CURRENT), read);
    // Keeps counting: the overtime is shown apart.
    let trial = screen(Some(session(
        running(late, None),
        json!([]),
        "continue",
        true,
    )));
    trial.until(|trial| page(trial).get_status() == "Süre doldu · +1 dk");
    assert!(page(&trial).get_overtime());
    assert_eq!(page(&trial).get_clock(), "00:00");
    trial.pause(Duration::from_millis(1500));
    assert_eq!(trial.backend.asked(CURRENT), 1);
    assert!(page(&trial).get_running());
}

fn w4_the_log_has_every_slice_with_its_moments() {
    let start = Utc::now() - TimeDelta::minutes(40);
    let segments = json!([
        { "id": "0198f0a0-0000-7000-8000-0000000000a1", "mode": "pomodoro", "item_id": REPORT,
          "started_at": iso(start), "ended_at": iso(start + TimeDelta::minutes(30)),
          "active_ms": 25 * MINUTE,
          "pauses": [{ "paused_at": iso(start + TimeDelta::minutes(10)),
                       "resumed_at": iso(start + TimeDelta::minutes(15)) }] },
        { "id": "0198f0a0-0000-7000-8000-0000000000a2", "mode": "break", "item_id": null,
          "started_at": iso(start + TimeDelta::minutes(30)), "ended_at": iso(start + TimeDelta::minutes(35)),
          "active_ms": 5 * MINUTE, "pauses": [] }
    ]);
    let trial = screen(Some(session(stopped(None), segments, "stop", true)));
    trial.until(|trial| page(trial).get_log().row_count() == 2);
    let rows: Vec<_> = page(&trial).get_log().iter().collect();
    assert_eq!(rows[0].title, "25 dk · Rapor");
    assert_eq!(rows[0].paused, "5 dk duraklatıldı");
    let detail = rows[0].detail.to_string();
    for word in ["başladı", "duraklatıldı", "devam", "durdu"] {
        assert!(detail.contains(word), "{detail}");
    }
    assert_eq!(rows[1].title, "5 dk mola");
    assert!(rows[1].rest && !rows[1].current);
}

fn w5_w7_the_totals_stand_beside_the_session() {
    let trial = screen(Some(session(stopped(None), json!([]), "stop", true)));
    trial.until(|trial| {
        page(trial).get_items().row_count() == 2 && page(trial).get_work_total() != "0 dk"
    });
    assert_eq!(page(&trial).get_work_total(), "2 sa 5 dk");
    assert_eq!(page(&trial).get_break_total(), "10 dk");
    let bars: Vec<_> = page(&trial).get_bars().iter().collect();
    assert_eq!(bars.len(), 7);
    assert!(bars[6].strong && (bars[6].share - 1.0).abs() < f32::EPSILON);
    assert_eq!(page(&trial).get_bars_label(), "Son 7 gün");
    let items: Vec<_> = page(&trial).get_items().iter().collect();
    assert_eq!(items[0].title, "Rapor");
    assert_eq!(items[0].total, "2 sa 6 dk");
    assert_eq!(items[0].line, "3 oturum · ortalama 42 dk");
    assert_eq!(items[1].title, "Nesnesiz");
    assert_eq!(items[1].total, "1 dk'dan az");
    let past: Vec<_> = page(&trial).get_past().iter().collect();
    assert_eq!(past[0].line, "50 dk çalışma · 10 dk mola · 3 dilim");
    assert!(past[0].open);
    // Another scope reads its own totals.
    trial.backend.set(
        "GET /sessions/stats/items?scope=all",
        json!({ "scope": "all", "items": [] }),
    );
    page(&trial).invoke_scope_chosen(2);
    trial.until(|trial| page(trial).get_scope() == 2 && page(trial).get_items().row_count() == 0);
}

fn w2_w8_settings_change_the_lengths_and_the_end() {
    let trial = screen(Some(session(stopped(None), json!([]), "stop", true)));
    trial.until(|trial| page(trial).get_presets().row_count() == 5 && !page(trial).get_none());
    page(&trial).invoke_open_settings();
    assert!(page(&trial).get_settings_open());
    assert_eq!(page(&trial).get_set_work(), "25");
    assert_eq!(page(&trial).get_ending(), 0);
    page(&trial).set_set_work("50".into());
    page(&trial).set_set_long("300".into());
    page(&trial).invoke_save_settings();
    assert!(!page(&trial).get_settings_error().is_empty());
    page(&trial).set_set_long("20".into());
    page(&trial).invoke_ending_chosen(1);
    assert_eq!(page(&trial).get_ending(), 1);
    let patch = format!("PATCH /sessions/{SESSION}");
    trial
        .backend
        .set(&patch, session(stopped(None), json!([]), "continue", true));
    page(&trial).invoke_save_settings();
    trial.until(|trial| !page(trial).get_settings_open());
    assert_eq!(
        trial.backend.body(&patch),
        json!({ "pomodoro": { "work_ms": 50 * MINUTE, "short_break_ms": 5 * MINUTE,
                              "long_break_ms": 20 * MINUTE, "on_end": "continue" } })
    );
}

fn w1_a_session_is_closed_and_focus_mode_shows_the_clock() {
    let trial = screen(Some(session(
        running(TimeDelta::minutes(5), Some(REPORT)),
        json!([]),
        "stop",
        true,
    )));
    trial.until(|trial| page(trial).get_running());
    page(&trial).set_focus(true);
    trial.until(|trial| trial.says("Odak modundan çık"));
    assert!(trial.says("Rapor"));
    let close = format!("POST /sessions/{SESSION}/close");
    trial
        .backend
        .set(&close, session(stopped(None), json!([]), "stop", false));
    trial.backend.refuse(CURRENT, 404, "not_found");
    page(&trial).set_closing(true);
    page(&trial).invoke_close_session();
    trial.until(|trial| page(trial).get_none() && !page(trial).get_busy());
    assert!(!page(&trial).get_focus());
    assert!(!page(&trial).get_running());
    assert_eq!(trial.backend.asked(&close), 1);
}
