//! The Çalışma oturumu screen (T8.5.9, T8.5.10, PRD `W1`–`W10`) against a fake server. The panel
//! runs on the real clock, so the timers here are set around the moment the test runs.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use crate::support::{Trial, sign_in, start};
use chrono::{DateTime, Local, TimeDelta, Utc};
use client_core::route::Screen;
use client_ui::sessions::SessionPage;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const SESSION: &str = "0198f0a0-0000-7000-8000-0000000000f1";
const REPORT: &str = "0198f0a0-0000-7000-8000-0000000000f2";
const WALK: &str = "0198f0a0-0000-7000-8000-0000000000f3";

const CURRENT: &str = "GET /sessions/current";
const TIMER: &str = "POST /sessions/0198f0a0-0000-7000-8000-0000000000f1/timer";

const MINUTE: i64 = 60_000;

const ADA_FRIEND: &str = "0198f0a0-0000-7000-8000-000000000002";
const CAN_FRIEND: &str = "0198f0a0-0000-7000-8000-000000000003";
const STRANGER: &str = "0198f0a0-0000-7000-8000-000000000009";
const TOGETHER: &str = "0198f0a0-0000-7000-8000-0000000000e1";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn sessions() {
    if !crate::support::own_process() {
        return;
    }
    w1_a_session_is_opened_with_its_lengths();
    w2_the_clock_runs_from_the_servers_timer_once_a_second();
    w3_the_item_changes_only_while_the_timer_stands();
    w8_a_countdown_stops_at_zero_or_keeps_counting();
    w4_the_log_has_every_slice_with_its_moments();
    w5_w7_the_totals_stand_beside_the_session();
    w2_w8_settings_change_the_lengths_and_the_end();
    w1_a_session_is_closed_and_focus_mode_shows_the_clock();
    w10_the_screen_opens_on_the_open_sessions_and_invitations();
    w6_a_shared_session_has_one_timer_and_everyone_s_own_item();
    w6_a_friend_s_shared_session_is_left_and_one_s_own_closed_for_all();
    w10_a_session_closed_by_someone_else_says_so();
    w6_a_shared_session_is_opened_and_an_invitation_joined();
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

/// Signed in on the personal session, the server holding `current` (or none).
fn screen(current: Option<Value>) -> Rc<Trial> {
    let trial = list(current, json!([]), json!([]));
    page(&trial).invoke_start_personal();
    trial
}

/// A shared session of `created_by` with these people in it.
fn together(created_by: &str, people: &[&str], timer: Value, open: bool) -> Value {
    let mut value = session(timer, json!([]), "stop", open);
    value["id"] = json!(TOGETHER);
    value["shared"] = json!(true);
    value["created_by"] = json!(created_by);
    value["participants"] = json!(people);
    value
}

/// Signed in on the list of open sessions (`W10`).
fn list(current: Option<Value>, shared: Value, invitations: Value) -> Rc<Trial> {
    let trial = start();
    trial.backend.set("GET /sessions/shared", shared);
    trial.backend.set("GET /sessions/invitations", invitations);
    trial.backend.set(
        "GET /friends",
        json!([
            { "user_id": ADA_FRIEND, "display_name": "Ada", "since": "2026-12-01T08:00:00Z" },
            { "user_id": CAN_FRIEND, "display_name": "Can", "since": "2026-12-01T08:00:00Z" }
        ]),
    );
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
    // The item's title is read on its own and may come a moment later.
    trial.until(|trial| page(trial).get_item_title() == "Rapor");
    assert!(page(&trial).get_clock_label().ends_with("kaldı · Pomodoro"));
    // The screen is there (its timer with it).
    trial.until(|trial| trial.says("Duraklat"));
    // The face changes at most once a second, and it moves. A slow machine takes longer than the
    // pauses add up to, so the real time counts.
    let mut faces = BTreeSet::new();
    let started = std::time::Instant::now();
    for _ in 0..50 {
        faces.insert(page(&trial).get_clock().to_string());
        trial.pause(Duration::from_millis(50));
    }
    let most = usize::try_from(started.elapsed().as_secs()).unwrap() + 2;
    assert!(
        (2..=most).contains(&faces.len()),
        "{faces:?} in {:?}",
        started.elapsed()
    );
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
    // The item's title is read on its own and may come a moment later.
    trial.until(|trial| {
        let log = page(trial).get_log();
        log.row_count() == 2 && log.row_data(0).unwrap().title == "25 dk · Rapor"
    });
    let rows: Vec<_> = page(&trial).get_log().iter().collect();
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
        let items = page(trial).get_items();
        // Item titles are read on their own and may come a moment later.
        items.row_count() == 2
            && items.row_data(0).unwrap().title == "Rapor"
            && page(trial).get_work_total() != "0 dk"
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
    // The settings open once the session is read.
    trial.until(|trial| {
        page(trial).invoke_open_settings();
        page(trial).get_settings_open()
    });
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
    trial.until(|trial| trial.says("Odak modundan çık") && trial.says("Rapor"));
    let close = format!("POST /sessions/{SESSION}/close");
    trial
        .backend
        .set(&close, session(stopped(None), json!([]), "stop", false));
    trial.backend.refuse(CURRENT, 404, "not_found");
    page(&trial).set_closing(true);
    page(&trial).invoke_close_session();
    // Then the list (`W10`).
    trial.until(|trial| page(trial).get_listing() && !page(trial).get_busy());
    assert!(!page(&trial).get_focus());
    assert!(!page(&trial).get_running());
    assert_eq!(trial.backend.asked(&close), 1);
}

fn w10_the_screen_opens_on_the_open_sessions_and_invitations() {
    let trial = list(
        Some(session(
            json!({ "state": "paused", "mode": "pomodoro", "item_id": null, "started_at": null,
                    "accumulated_ms": 2 * MINUTE, "planned_ms": 25 * MINUTE }),
            json!([]),
            "stop",
            true,
        )),
        json!([together(
            ADA_FRIEND,
            &[ADA_FRIEND, ADA, STRANGER],
            stopped(None),
            true
        )]),
        json!([{ "session_id": "0198f0a0-0000-7000-8000-0000000000e2", "invited_by": CAN_FRIEND,
                 "created_at": "2026-12-18T08:00:00Z" }]),
    );
    // The names of friends are read on their own and may come a moment later.
    trial.until(|trial| {
        let opens = page(trial).get_opens();
        opens.row_count() == 2
            && opens.row_data(1).unwrap().title == "Katılımcılar: Ada, Sen, Katılımcı"
    });
    assert!(page(&trial).get_listing());
    let rows: Vec<_> = page(&trial).get_opens().iter().collect();
    assert_eq!(rows[0].title, "Kişisel oturum");
    assert_eq!(rows[0].line, "Pomodoro · Duraklatıldı");
    assert_eq!(rows[0].label, "Kişisel oturumu aç");
    assert_eq!(rows[1].title, "Katılımcılar: Ada, Sen, Katılımcı");
    assert_eq!(rows[1].line, "Durduruldu");
    // A personal session is open: no button starts another.
    assert!(page(&trial).get_has_personal());
    assert!(page(&trial).get_can_share());
    trial.until(|trial| page(trial).get_invites().row_count() == 1);
    let invite = page(&trial).get_invites().row_data(0).unwrap();
    assert_eq!(invite.text, "Can seni ortak oturuma çağırıyor.");
    assert_eq!(invite.label, "Can kişisinin oturumuna katıl");
    assert!(trial.says("Can kişisinin oturumuna katıl"));
    // The personal row opens the personal session; back is the list again.
    page(&trial).invoke_open_row(0);
    trial.until(|trial| !page(trial).get_listing() && page(trial).get_state() == 1);
    assert!(!page(&trial).get_shared());
    page(&trial).invoke_back();
    assert!(page(&trial).get_listing());
}

fn w6_a_shared_session_has_one_timer_and_everyone_s_own_item() {
    let ago = TimeDelta::minutes(5);
    let shared = together(
        ADA_FRIEND,
        &[ADA_FRIEND, ADA],
        running(ago, Some(REPORT)),
        true,
    );
    let trial = list(None, json!([shared.clone()]), json!([]));
    trial
        .backend
        .set(&format!("GET /sessions/{TOGETHER}"), shared);
    trial.until(|trial| page(trial).get_opens().row_count() == 1);
    // No personal session: it can be started from the list.
    assert!(!page(&trial).get_has_personal());
    page(&trial).invoke_open_row(0);
    trial.until(|trial| page(trial).get_running());
    assert!(page(&trial).get_shared());
    // The same timer as everyone's, and the user's own item.
    let shown = page(&trial).get_clock().to_string();
    assert!(shown == "20:00" || shown == "19:59", "{shown}");
    // The item's title is read on its own and may come a moment later.
    trial.until(|trial| page(trial).get_item_title() == "Rapor");
    let people: Vec<String> = page(&trial)
        .get_people()
        .iter()
        .map(|name| name.to_string())
        .collect();
    assert_eq!(people, ["Ada", "Sen"]);
    // Friends who are not in it can be called.
    let outside: Vec<String> = page(&trial)
        .get_invitable()
        .iter()
        .map(|row| row.title.to_string())
        .collect();
    assert_eq!(outside, ["Can"]);
    let invite = format!("POST /sessions/{TOGETHER}/invitations");
    trial.backend.reply(&invite, 204, Value::Null);
    page(&trial).invoke_invite(0);
    trial.until(|trial| page(trial).get_invite_note() == "Davet gönderildi.");
    assert_eq!(
        trial.backend.body(&invite),
        json!({ "user_id": CAN_FRIEND })
    );
    // Anyone pauses it for everyone.
    let timer = format!("POST /sessions/{TOGETHER}/timer");
    trial.backend.set(
        &timer,
        together(
            ADA_FRIEND,
            &[ADA_FRIEND, ADA],
            json!({ "state": "paused", "mode": "pomodoro", "item_id": REPORT, "started_at": null,
                    "accumulated_ms": 5 * MINUTE, "planned_ms": 25 * MINUTE }),
            true,
        ),
    );
    page(&trial).invoke_pause();
    trial.until(|trial| page(trial).get_state() == 1 && !page(trial).get_busy());
    assert_eq!(trial.backend.body(&timer), json!({ "command": "pause" }));
}

fn w6_a_friend_s_shared_session_is_left_and_one_s_own_closed_for_all() {
    // Someone else opened it: the user leaves, the others keep it.
    let shared = together(ADA_FRIEND, &[ADA_FRIEND, ADA], stopped(None), true);
    let trial = list(None, json!([shared.clone()]), json!([]));
    trial
        .backend
        .set(&format!("GET /sessions/{TOGETHER}"), shared);
    trial.until(|trial| page(trial).get_opens().row_count() == 1);
    page(&trial).invoke_open_row(0);
    trial.until(|trial| page(trial).get_people().row_count() == 2);
    assert!(page(&trial).get_leaves());
    assert!(trial.says("Oturumdan ayrıl"));
    let leave = format!("POST /sessions/{TOGETHER}/leave");
    trial.backend.reply(&leave, 204, Value::Null);
    trial.backend.set("GET /sessions/shared", json!([]));
    page(&trial).invoke_close_session();
    trial.until(|trial| page(trial).get_listing() && !page(trial).get_busy());
    assert_eq!(trial.backend.asked(&leave), 1);
    trial.until(|trial| page(trial).get_opens().row_count() == 0);
    // The user opened it: closing ends it for everyone.
    let shared = together(ADA, &[ADA, ADA_FRIEND], stopped(None), true);
    let trial = list(None, json!([shared.clone()]), json!([]));
    trial
        .backend
        .set(&format!("GET /sessions/{TOGETHER}"), shared);
    trial.until(|trial| page(trial).get_opens().row_count() == 1);
    page(&trial).invoke_open_row(0);
    trial.until(|trial| page(trial).get_people().row_count() == 2);
    assert!(!page(&trial).get_leaves());
    assert!(trial.says("Herkes için kapat"));
    let close = format!("POST /sessions/{TOGETHER}/close");
    trial.backend.set(
        &close,
        together(ADA, &[ADA, ADA_FRIEND], stopped(None), false),
    );
    page(&trial).invoke_close_session();
    trial.until(|trial| page(trial).get_listing() && !page(trial).get_busy());
    assert_eq!(trial.backend.asked(&close), 1);
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /sessions/{TOGETHER}/leave")),
        0
    );
}

fn w10_a_session_closed_by_someone_else_says_so() {
    let shared = together(
        ADA_FRIEND,
        &[ADA_FRIEND, ADA],
        running(TimeDelta::minutes(3), None),
        true,
    );
    let trial = list(None, json!([shared.clone()]), json!([]));
    let read = format!("GET /sessions/{TOGETHER}");
    trial.backend.set(&read, shared);
    trial.until(|trial| page(trial).get_opens().row_count() == 1);
    page(&trial).invoke_open_row(0);
    trial.until(|trial| page(trial).get_running());
    page(&trial).set_focus(true);
    // Ada closes it for everyone; the server says the timer changed.
    trial.backend.set(
        &read,
        together(ADA_FRIEND, &[ADA_FRIEND, ADA], stopped(None), false),
    );
    trial.backend.set("GET /sessions/shared", json!([]));
    trial.backend.event(
        "session.timer",
        json!({ "session_id": TOGETHER, "open": false, "timer": stopped(None),
                "participants": [ADA_FRIEND, ADA], "server_time": iso(Utc::now()) }),
    );
    trial.until(|trial| page(trial).get_gone());
    assert!(trial.says("Oturum kapandı"));
    assert!(!page(&trial).get_focus());
    assert!(!page(&trial).get_running());
    page(&trial).invoke_back();
    assert!(page(&trial).get_listing());
    trial.until(|trial| page(trial).get_opens().row_count() == 0);
}

fn w6_a_shared_session_is_opened_and_an_invitation_joined() {
    let invited = "0198f0a0-0000-7000-8000-0000000000e2";
    let trial = list(
        None,
        json!([]),
        json!([{ "session_id": invited, "invited_by": CAN_FRIEND,
                 "created_at": "2026-12-18T08:00:00Z" }]),
    );
    trial.until(|trial| page(trial).get_invites().row_count() == 1 && page(trial).get_can_share());
    // Opening one: the user is in it, with the server's lengths.
    let opened = together(ADA, &[ADA], stopped(None), true);
    trial.backend.set("POST /sessions/shared", opened.clone());
    trial
        .backend
        .set(&format!("GET /sessions/{TOGETHER}"), opened);
    page(&trial).invoke_start_shared();
    trial.until(|trial| page(trial).get_shared() && page(trial).get_people().row_count() == 1);
    assert_eq!(trial.backend.body("POST /sessions/shared"), json!({}));
    assert!(!page(&trial).get_listing());
    // Joining an invitation, without an item yet.
    page(&trial).invoke_back();
    let mut joined = together(CAN_FRIEND, &[CAN_FRIEND, ADA], stopped(None), true);
    joined["id"] = json!(invited);
    let join = format!("POST /sessions/{invited}/join");
    trial.backend.set(&join, joined.clone());
    trial
        .backend
        .set(&format!("GET /sessions/{invited}"), joined);
    page(&trial).invoke_join(0);
    trial.until(|trial| page(trial).get_shared() && page(trial).get_people().row_count() == 2);
    assert_eq!(trial.backend.body(&join), json!({}));
    let people: Vec<String> = page(&trial)
        .get_people()
        .iter()
        .map(|name| name.to_string())
        .collect();
    assert_eq!(people, ["Can", "Sen"]);
}
