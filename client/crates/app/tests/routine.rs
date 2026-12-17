//! The Rutinler screen and a routine's detail (T8.5.3, PRD `R3`–`R5`, `R7`–`R10`, `R15`) against a
//! fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::rc::Rc;

use client_core::route::Screen;
use client_ui::routines::{RoutineDetail, Routines, StripState};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use support::{Trial, sign_in, start};
use uuid::Uuid;

const WATER: &str = "0198f0a0-0000-7000-8000-0000000000e1";
const BOOK: &str = "0198f0a0-0000-7000-8000-0000000000e2";
const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const ZEYNEP: &str = "0198f0a0-0000-7000-8000-000000000002";
const TODAY: &str = "2026-12-17";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn routines() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    r4_r15_a_card_shows_today_the_week_and_the_streak();
    r3_the_last_plus_one_finishes_the_day();
    r5_a_card_says_how_a_shared_routine_is_completed();
    r7_only_the_last_three_days_take_a_mark_and_the_server_decides();
    r5_r10_the_detail_says_who_did_what();
}

fn list(trial: &Trial) -> Routines<'_> {
    trial.window.global::<Routines<'_>>()
}

fn part(trial: &Trial) -> RoutineDetail<'_> {
    trial.window.global::<RoutineDetail<'_>>()
}

fn item(id: &str, title: &str) -> Value {
    json!({
        "id": id, "kind": "routine", "title": title, "description": null,
        "owner": { "type": "user", "user_id": ADA }, "team_visibility": null,
        "created_by": ADA, "created_at": "2026-12-01T08:00:00Z",
        "updated_at": "2026-12-01T08:00:00Z", "last_touched_at": "2026-12-01T08:00:00Z",
        "archived_at": null, "deleted_at": null
    })
}

fn view(id: &str, title: &str, rrule: &str, target: i32, mode: &str) -> Value {
    json!({
        "item": item(id, title), "timezone": "Europe/Istanbul", "daily_target": target,
        "start_date": "2026-12-01", "end_date": null, "reminder_times": ["09:00"],
        "completion_mode": mode, "rotation": null,
        "versions": [{
            "id": id, "rrule": rrule, "daily_target": target,
            "valid_from": "2026-12-01", "valid_to": null
        }]
    })
}

/// A day of December.
fn day(date: u32, scheduled: bool, done: i32, target: i32) -> Value {
    json!({
        "date": format!("2026-12-{date:02}"), "scheduled": scheduled, "target": target,
        "done": done, "complete": scheduled && done >= target
    })
}

/// The address of the routines list.
fn list_request() -> String {
    let filter = r#"{"kinds":["routine"]}"#;
    let encoded: String = filter
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("GET /items/filter?filter={encoded}&limit=200")
}

/// The water routine: 3 a day, 2 done today; the days before are full, partial, missed and off.
fn serve_water(trial: &Trial, done_today: i32) {
    trial.backend.set(
        &format!("GET /routines/{WATER}"),
        view(WATER, "Su iç", "FREQ=DAILY", 3, "pool"),
    );
    let mut days: Vec<Value> = (1..=10).map(|date| day(date, true, 3, 3)).collect();
    days.extend([
        day(11, true, 3, 3),
        day(12, true, 1, 3),
        day(13, true, 0, 3),
        day(14, false, 0, 3),
        day(15, true, 3, 3),
        day(16, true, 2, 3),
        day(17, true, done_today, 3),
    ]);
    trial
        .backend
        .set(&format!("GET /routines/{WATER}/completions"), json!(days));
    trial.backend.set(
        &format!("GET /routines/{WATER}/completions?from=2026-09-07&to={TODAY}"),
        json!(days),
    );
    trial.backend.set(
        &format!("GET /routines/{WATER}/streak"),
        json!({ "current": 1, "today_pending": true }),
    );
}

/// Reading on Mondays and Thursdays, each of two people twice; nothing planned today.
fn serve_book(trial: &Trial) {
    trial.backend.set(
        &format!("GET /routines/{BOOK}"),
        view(
            BOOK,
            "Kitap oku",
            "FREQ=WEEKLY;BYDAY=MO,TH",
            2,
            "individual",
        ),
    );
    trial.backend.set(
        &format!("GET /routines/{BOOK}/completions"),
        json!([day(16, false, 0, 4), day(17, false, 0, 4)]),
    );
    trial.backend.set(
        &format!("GET /routines/{BOOK}/streak"),
        json!({ "current": 6, "today_pending": false }),
    );
}

/// Signed in with `items` as the routines; `serve` sets the rest up first, since the cards are
/// asked for as soon as the user is in.
fn screen(items: &[Value], serve: impl FnOnce(&Trial)) -> Rc<Trial> {
    let trial = start();
    trial.backend.set(
        &list_request(),
        json!({ "items": items, "next_cursor": null }),
    );
    serve(&trial);
    sign_in(&trial);
    trial
}

fn r4_r15_a_card_shows_today_the_week_and_the_streak() {
    let trial = screen(&[item(WATER, "Su iç"), item(BOOK, "Kitap oku")], |trial| {
        serve_water(trial, 1);
        serve_book(trial);
    });
    trial.navigator.open(Screen::Routines);
    trial.until(|trial| {
        list(trial).get_rows().row_count() == 2
            && (0..2).all(|index| {
                let row = list(trial).get_rows().row_data(index).unwrap();
                row.known && row.streak != "Seri"
            })
    });
    let water = list(&trial).get_rows().row_data(0).unwrap();
    // `R4`: a partial day counts as what was done.
    assert!(water.scheduled && !water.complete);
    assert_eq!((water.done, water.target), (1, 3));
    assert_eq!(water.plan, "Her gün · günde 3 kez");
    assert_eq!(water.streak, "Seri: 1 tekrar");
    assert!(water.pending);
    assert!(trial.says("Su iç: bir tekrar ekle"));
    // `R15`: seven days ending today, each with its own shape.
    let strip: Vec<StripState> = water.strip.iter().map(|day| day.state).collect();
    assert_eq!(
        strip,
        [
            StripState::Full,
            StripState::Partial,
            StripState::Missed,
            StripState::Off,
            StripState::Full,
            StripState::Partial,
            StripState::Partial,
        ]
    );
    assert!(water.strip.row_data(6).unwrap().today);
    assert_eq!(water.strip.row_data(6).unwrap().name, "Bugün");
    let book = list(&trial).get_rows().row_data(1).unwrap();
    assert!(book.known && !book.scheduled);
    assert_eq!(book.plan, "Her hafta: Pzt, Per · günde 2 kez");
    assert_eq!(book.streak, "Seri: 6 tekrar");
    // Only the water routine is planned today, and it is started.
    assert_eq!(list(&trial).get_summary(), "2 rutin · bugün 0 / 1 tamam");
    // Two columns on a wide screen, filled in turn.
    assert_eq!(list(&trial).get_left().row_count(), 1);
    assert_eq!(list(&trial).get_right().row_count(), 1);
    // Opening a card opens the routine.
    list(&trial).invoke_open(1);
    trial.until(|trial| trial.navigator.current().detail == Uuid::parse_str(BOOK).ok());
}

fn r3_the_last_plus_one_finishes_the_day() {
    let trial = screen(&[item(WATER, "Su iç")], |trial| {
        serve_water(trial, 2);
        trial.backend.set(
            &format!("POST /routines/{WATER}/completions"),
            day(17, true, 3, 3),
        );
    });
    trial.navigator.open(Screen::Routines);
    trial.until(|trial| {
        list(trial)
            .get_rows()
            .row_data(0)
            .is_some_and(|row| row.known)
    });
    list(&trial).invoke_plus(0);
    trial.until(|trial| list(trial).get_rows().row_data(0).unwrap().celebrate);
    assert_eq!(
        trial
            .backend
            .body(&format!("POST /routines/{WATER}/completions")),
        json!({ "date": TODAY })
    );
    assert!(trial.says("\"Su iç\" için +1 işlendi."));
    assert!(trial.says("Bugünkü hedef tamam!"));
}

fn r5_a_card_says_how_a_shared_routine_is_completed() {
    let trial = screen(&[item(BOOK, "Kitap oku")], serve_book);
    trial.navigator.open(Screen::Routines);
    trial.until(|trial| {
        list(trial)
            .get_rows()
            .row_data(0)
            .is_some_and(|row| !row.mode.is_empty())
    });
    // Each of the two people has their own target of 2.
    assert_eq!(
        list(&trial).get_rows().row_data(0).unwrap().mode,
        "Herkes 2'şer kez"
    );
}

/// Opens the water routine in the detail panel.
fn open_water(trial: &Rc<Trial>, members: Value) {
    trial
        .backend
        .set(&format!("GET /items/{WATER}"), item(WATER, "Su iç"));
    trial.backend.set(
        &format!("GET /access/items/{WATER}/explanation"),
        json!({ "permissions": ["view", "edit"], "reasons": [{ "kind": "owner" }] }),
    );
    trial
        .backend
        .set(&format!("GET /items/{WATER}/members"), members);
    trial.navigator.open(Screen::Routines);
    trial.navigator.show_detail(Uuid::parse_str(WATER).unwrap());
    trial.until(|trial| part(trial).get_shown() && part(trial).get_cells().row_count() > 0);
}

fn only_me() -> Value {
    json!({
        "members": [{ "user_id": ADA, "display_name": "ada", "roles": ["owner"], "via_goal": false }],
        "pending": [], "can_manage": true, "synced_with": []
    })
}

/// The heat map's index of a December day: it starts on Monday, 7 September.
fn index_of(date: u32) -> i32 {
    // 7 September to 30 November, then the day of December.
    (24 + 31 + 30) + i32::try_from(date).unwrap() - 1
}

fn r7_only_the_last_three_days_take_a_mark_and_the_server_decides() {
    let trial = screen(&[item(WATER, "Su iç")], |trial| serve_water(trial, 1));
    open_water(&trial, only_me());
    // Today is picked first.
    assert_eq!(part(&trial).get_selected(), index_of(17));
    assert_eq!(part(&trial).get_day(), "Bugün");
    assert!(part(&trial).get_markable());
    assert_eq!((part(&trial).get_done(), part(&trial).get_target()), (1, 3));
    assert_eq!(part(&trial).get_streak(), "Seri: 1 tekrar");
    assert_eq!(part(&trial).get_plan(), "Her gün");
    assert!(!part(&trial).get_shared());
    // Four days back: said, and no +1.
    part(&trial).invoke_picked(index_of(13));
    trial.until(|trial| part(trial).get_too_old());
    assert!(!part(&trial).get_markable());
    // Three days back still takes one; the server has the last word.
    part(&trial).invoke_picked(index_of(14));
    trial.until(|trial| !part(trial).get_too_old());
    assert!(!part(&trial).get_markable(), "nothing was planned that day");
    part(&trial).invoke_picked(index_of(15));
    trial.until(|trial| part(trial).get_markable());
    trial.backend.refuse(
        &format!("POST /routines/{WATER}/completions"),
        422,
        "validation_failed",
    );
    part(&trial).invoke_plus();
    trial.until(|trial| part(trial).get_problem() == "Sadece son 3 gün işaretlenebilir.");
    assert_eq!(
        trial
            .backend
            .body(&format!("POST /routines/{WATER}/completions")),
        json!({ "date": "2026-12-15" })
    );
    // Taking back goes for the picked day.
    trial.backend.set(
        &format!("DELETE /routines/{WATER}/completions?date=2026-12-15"),
        day(15, true, 2, 3),
    );
    part(&trial).invoke_undo();
    trial.until(|trial| {
        trial.backend.asked(&format!(
            "DELETE /routines/{WATER}/completions?date=2026-12-15"
        )) == 1
            && part(trial).get_problem() == ""
    });
}

fn r5_r10_the_detail_says_who_did_what() {
    let trial = screen(&[item(WATER, "Su iç")], |trial| serve_water(trial, 1));
    trial.backend.set(
        &format!("GET /routines/{WATER}/completions/people?from=2026-12-11&to={TODAY}"),
        json!({
            "responsible": [ADA, ZEYNEP],
            "days": [
                { "date": "2026-12-16", "user_id": ZEYNEP, "done": 2 },
                { "date": TODAY, "user_id": ADA, "done": 1 }
            ]
        }),
    );
    open_water(
        &trial,
        json!({
            "members": [
                { "user_id": ADA, "display_name": "ada", "roles": ["owner"], "via_goal": false },
                { "user_id": ZEYNEP, "display_name": "zeynep", "roles": ["assignee"], "via_goal": false }
            ],
            "pending": [], "can_manage": true, "synced_with": []
        }),
    );
    trial.until(|trial| part(trial).get_people().row_count() == 7);
    assert!(part(&trial).get_shared());
    // `R5`: one counter, whoever does it.
    assert_eq!(part(&trial).get_mode(), "Toplam 3 kez (kim yaparsa)");
    let today = part(&trial).get_people().row_data(0).unwrap();
    assert_eq!(today.day, "Bugün");
    assert_eq!(today.lines, "Sen: 1 · zeynep: 0");
    let yesterday = part(&trial).get_people().row_data(1).unwrap();
    assert_eq!(yesterday.lines, "Sen: 0 · zeynep: 2");
}
