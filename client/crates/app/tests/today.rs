//! The Bugün screen (T8.5.11, PRD `H1`–`H7`, `E6`) against a fake server. The trial's clock is
//! 17 December 2026, 09:00 in Istanbul.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::BTreeSet;
use std::rc::Rc;

use chrono::TimeDelta;
use client_core::route::Screen;
use client_core::tags::Filter;
use client_testing::ui;
use client_ui::goals::NewGoal;
use client_ui::shell::Navigation;
use client_ui::tasks::NewTask;
use client_ui::today::{TodayPage, TodayRow};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use support::{Trial, sign_in, start};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const WALK: &str = "0198f0a0-0000-7000-8000-0000000000f1";
const READ: &str = "0198f0a0-0000-7000-8000-0000000000f2";
const REPORT: &str = "0198f0a0-0000-7000-8000-0000000000f3";
const SLIDES: &str = "0198f0a0-0000-7000-8000-0000000000f4";
const YEAR: &str = "0198f0a0-0000-7000-8000-0000000000f5";
const NOTES: &str = "0198f0a0-0000-7000-8000-0000000000f6";
const OLD: &str = "0198f0a0-0000-7000-8000-0000000000f7";
const SESSION: &str = "0198f0a0-0000-7000-8000-0000000000f8";

const TODAY: &str = "GET /today?today=2026-12-17";
const TOMORROW: &str = "GET /today?today=2026-12-18";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn today() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    h1_h6_the_day_is_shown_at_a_glance();
    h1_a_routine_is_marked_and_taken_back_here();
    h7_quick_add_opens_a_new_task_with_the_title();
    h7_n_puts_the_keyboard_in_quick_add();
    h4_the_forgotten_threshold_is_changed_here();
    h2_rows_open_their_items_and_the_buttons_go_on();
    e6_the_tag_filter_narrows_the_lists();
    the_screen_reads_the_new_day_when_the_date_turns();
    a_failed_read_can_be_tried_again();
}

fn page(trial: &Trial) -> TodayPage<'_> {
    trial.window.global::<TodayPage<'_>>()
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

fn routine(id: &str, title: &str, done: i32, target: i32) -> Value {
    json!({
        "item": item(id, "routine", title), "timezone": "Europe/Istanbul",
        "day": { "date": "2026-12-17", "scheduled": true, "target": target, "done": done,
                 "complete": done >= target }
    })
}

/// The day: two routines, one late task, one coming, a goal, the resume and forgotten lists and
/// a paused pomodoro. `walked` is how many times the walk was done.
fn day(walked: i32) -> Value {
    json!({
        "today": "2026-12-17",
        "routines": [routine(WALK, "Yürüyüş", walked, 1), routine(READ, "Okuma", 0, 2)],
        "overdue": [{ "item": item(REPORT, "task", "Rapor"), "due_date": "2026-12-16",
                      "done": 1, "total": 3 }],
        "upcoming": [{ "item": item(SLIDES, "task", "Sunum"), "due_date": "2026-12-19",
                       "done": 0, "total": 2 }],
        "goals": [{ "item": item(YEAR, "goal", "Yıl hedefi"), "start_date": "2026-12-01",
                    "end_date": "2026-12-31", "actual": 0.4, "expected": 0.5, "pace": 0.8 }],
        "forgotten": [item(OLD, "tracker", "Su")],
        "forgotten_days": 7,
        "resume": [{ "item": item(NOTES, "task", "Notlar"),
                     "line": { "text": "Taslak bitti", "date": "2026-12-16" } }],
        "session": {
            "id": SESSION,
            "timer": { "state": "paused", "mode": "pomodoro", "item_id": null,
                       "started_at": null, "accumulated_ms": 600000, "planned_ms": 1500000 },
            "server_time": "2026-12-17T06:00:00Z"
        }
    })
}

/// Signed in on Bugün, the server answering the day.
fn screen() -> Rc<Trial> {
    let trial = start();
    trial.backend.set(TODAY, day(0));
    trial
        .backend
        .set(&format!("GET /routines/{WALK}/trackers"), json!([]));
    sign_in(&trial);
    trial.navigator.open(Screen::Today);
    trial.until(|trial| page(trial).get_known());
    trial
}

fn rows(rows: &slint::ModelRc<TodayRow>) -> Vec<(String, String)> {
    rows.iter()
        .map(|row| (row.title.to_string(), row.line.to_string()))
        .collect()
}

fn pair(title: &str, line: &str) -> (String, String) {
    (title.to_owned(), line.to_owned())
}

fn h1_h6_the_day_is_shown_at_a_glance() {
    let trial = screen();
    let page = page(&trial);
    assert_eq!(page.get_greeting(), "Günaydın, ada");
    assert_eq!(page.get_date_line(), "17 Aralık Perşembe");
    assert_eq!(
        page.get_summary(),
        "Bugün seni 2 rutin ve 1 geciken görev bekliyor. Küçük bir adımla başla."
    );
    assert_eq!(
        page.get_progress_label(),
        "Bugünün ilerlemesi: 3 işten 0 tamamlandı"
    );
    // H1: today's routines with their counts.
    let routines: Vec<(String, String)> = page
        .get_routines()
        .iter()
        .map(|row| (row.title.to_string(), row.line.to_string()))
        .collect();
    assert_eq!(
        routines,
        [pair("Yürüyüş", "0 / 1 bugün"), pair("Okuma", "0 / 2 bugün")]
    );
    assert_eq!(page.get_routines_count(), "0 / 2 tamamlandı");
    // H2: the late task and the coming one.
    assert_eq!(
        rows(&page.get_overdue()),
        [pair("Rapor", "Dün bitecekti · 1/3 alt adım")]
    );
    assert!(page.get_overdue().row_data(0).unwrap().late);
    assert_eq!(page.get_overdue_count(), "Dünden kaldı");
    assert_eq!(
        rows(&page.get_upcoming()),
        [pair("Sunum", "2 gün sonra bitecek · 0/2 alt adım")]
    );
    // H3: actual progress and pace.
    assert_eq!(
        rows(&page.get_goals()),
        [pair("Yıl hedefi", "Gerçekleşen %40 · tempo %80")]
    );
    // H4 and H5.
    assert_eq!(page.get_forgotten_heading(), "7 gündür dokunulmayanlar");
    assert_eq!(rows(&page.get_forgotten()), [pair("Su", "Takip")]);
    assert_eq!(rows(&page.get_resume()), [pair("Notlar", "Taslak bitti")]);
    // H6: the open session at a glance.
    assert!(page.get_has_session());
    assert_eq!(page.get_session_line(), "Pomodoro · Duraklatıldı");
}

fn h1_a_routine_is_marked_and_taken_back_here() {
    let trial = screen();
    let completions = format!("POST /routines/{WALK}/completions");
    let taken = format!("DELETE /routines/{WALK}/completions?date=2026-12-17");
    let answer = json!({ "date": "2026-12-17", "scheduled": true, "target": 1, "done": 1,
                         "complete": true });
    trial.backend.set(&completions, answer.clone());
    trial.backend.set(&taken, answer);
    // The day as the server tells it after the +1.
    trial.backend.set(TODAY, day(1));
    page(&trial).invoke_mark(0);
    trial.until(move |trial| trial.backend.asked(&completions) == 1);
    let completions = format!("POST /routines/{WALK}/completions");
    assert_eq!(
        trial.backend.body(&completions),
        json!({ "date": "2026-12-17" })
    );
    // The answer is about every object, so the day is read again.
    trial.until(|trial| {
        page(trial)
            .get_routines()
            .row_data(0)
            .is_some_and(|row| row.complete)
    });
    let walk = page(&trial).get_routines().row_data(0).unwrap();
    assert_eq!(walk.line, "1 / 1 · tamam");
    assert_eq!(page(&trial).get_routines_count(), "1 / 2 tamamlandı");
    trial.until(|trial| trial.says("\"Yürüyüş\" için +1 işlendi."));

    trial.backend.set(TODAY, day(0));
    page(&trial).invoke_undo(0);
    trial.until(move |trial| trial.backend.asked(&taken) == 1);
    trial.until(|trial| {
        page(trial)
            .get_routines()
            .row_data(0)
            .is_some_and(|row| row.done == 0)
    });
}

fn h7_quick_add_opens_a_new_task_with_the_title() {
    let trial = screen();
    // Nothing typed opens nothing.
    page(&trial).invoke_quick_add("   ".into());
    assert!(!trial.window.global::<NewTask<'_>>().get_open());
    page(&trial).set_quick_text("Süt al #ev @yarın".into());
    page(&trial).invoke_quick_add("Süt al #ev @yarın".into());
    trial.until(|trial| trial.window.global::<NewTask<'_>>().get_open());
    // The whole line is the title: nothing is parsed.
    trial.until(|trial| trial.window.global::<NewTask<'_>>().get_title() == "Süt al #ev @yarın");
    assert_eq!(page(&trial).get_quick_text(), "");
    // The steps are still asked for (`G2`): nothing was created.
    assert_eq!(trial.backend.asked("POST /tasks"), 0);
}

fn h7_n_puts_the_keyboard_in_quick_add() {
    let trial = screen();
    ui::press(&trial.window, "n");
    trial.pause(std::time::Duration::from_millis(50));
    // N itself is not typed; what comes after it is.
    ui::press(&trial.window, "S");
    trial.until(|trial| page(trial).get_quick_text() == "S");
    assert!(!trial.window.global::<NewTask<'_>>().get_open());
}

fn h4_the_forgotten_threshold_is_changed_here() {
    let trial = screen();
    trial
        .backend
        .set("PUT /today/preferences", json!({ "forgotten_days": 10 }));
    page(&trial).invoke_edit_days();
    assert!(page(&trial).get_editing_days());
    assert_eq!(page(&trial).get_days_text(), "7");
    page(&trial).set_days_text("400".into());
    page(&trial).invoke_save_days();
    assert_eq!(
        page(&trial).get_days_problem(),
        "1 ile 365 arasında bir tam sayı gir."
    );
    assert_eq!(trial.backend.asked("PUT /today/preferences"), 0);
    page(&trial).set_days_text("10".into());
    page(&trial).invoke_save_days();
    trial.until(|trial| !page(trial).get_editing_days());
    assert_eq!(
        trial.backend.body("PUT /today/preferences"),
        json!({ "forgotten_days": 10 })
    );
    assert_eq!(page(&trial).get_days_problem(), "");
}

fn h2_rows_open_their_items_and_the_buttons_go_on() {
    let trial = screen();
    // The late task, then the goal: each over its own screen.
    let report = page(&trial).get_overdue().row_data(0).unwrap().index;
    page(&trial).invoke_open(report);
    assert_eq!(trial.navigator.current().screen, Screen::Tasks);
    assert_eq!(
        trial.navigator.current().detail,
        Some(Uuid::parse_str(REPORT).unwrap())
    );
    trial.navigator.open(Screen::Today);
    trial.until(|trial| page(trial).get_known());
    let year = page(&trial).get_goals().row_data(0).unwrap().index;
    page(&trial).invoke_open(year);
    assert_eq!(trial.navigator.current().screen, Screen::Goals);
    trial.navigator.open(Screen::Today);
    trial.until(|trial| page(trial).get_known());
    page(&trial).invoke_open_routine(1);
    assert_eq!(trial.navigator.current().screen, Screen::Routines);
    assert_eq!(
        trial.navigator.current().detail,
        Some(Uuid::parse_str(READ).unwrap())
    );
    trial.navigator.open(Screen::Today);
    page(&trial).invoke_open_session();
    assert_eq!(
        trial.window.global::<Navigation<'_>>().get_screen(),
        "session"
    );
    trial.navigator.open(Screen::Today);
    page(&trial).invoke_all_routines();
    assert_eq!(trial.navigator.current().screen, Screen::Routines);
    trial.navigator.open(Screen::Today);
    trial.until(|trial| page(trial).get_known());
    page(&trial).invoke_create_goal();
    trial.until(|trial| trial.window.global::<NewGoal<'_>>().get_open());
}

fn e6_the_tag_filter_narrows_the_lists() {
    let trial = screen();
    let tag = Uuid::from_u128(77);
    trial.filter.set(Filter::on(BTreeSet::from([tag])).answered(
        &client_core::contracts::items::TaggedItemIds {
            item_ids: vec![Uuid::parse_str(READ).unwrap()],
            truncated: false,
        },
    ));
    trial.until(|trial| page(trial).get_routines().row_count() == 1);
    assert_eq!(
        page(&trial).get_routines().row_data(0).unwrap().title,
        "Okuma"
    );
    assert_eq!(page(&trial).get_overdue().row_count(), 0);
    assert_eq!(page(&trial).get_goals().row_count(), 0);
    // The session is no list and stays.
    assert!(page(&trial).get_has_session());
    // +1 goes to the routine shown, not to the first of the day.
    trial
        .backend
        .set(&format!("GET /routines/{READ}/trackers"), json!([]));
    let completions = format!("POST /routines/{READ}/completions");
    trial.backend.set(
        &completions,
        json!({ "date": "2026-12-17", "scheduled": true, "target": 2, "done": 1,
                "complete": false }),
    );
    page(&trial).invoke_mark(0);
    trial.until(move |trial| trial.backend.asked(&completions) == 1);
}

fn the_screen_reads_the_new_day_when_the_date_turns() {
    let trial = screen();
    let mut next = day(0);
    next["today"] = json!("2026-12-18");
    next["routines"] = json!([]);
    trial.backend.set(TOMORROW, next);
    // Still the same day: nothing is read again.
    trial.today.check_day();
    assert_eq!(trial.backend.asked(TOMORROW), 0);
    trial.clock.advance(TimeDelta::days(1));
    trial.today.check_day();
    trial.until(|trial| trial.backend.asked(TOMORROW) == 1);
    trial.until(|trial| page(trial).get_routines().row_count() == 0);
    assert_eq!(page(&trial).get_date_line(), "18 Aralık Cuma");
}

fn a_failed_read_can_be_tried_again() {
    let trial = start();
    trial.backend.refuse(TODAY, 500, "internal");
    sign_in(&trial);
    trial.navigator.open(Screen::Today);
    trial.until(|trial| page(trial).get_failed());
    assert!(!page(&trial).get_known());
    trial.backend.set(TODAY, day(0));
    page(&trial).invoke_retry();
    trial.until(|trial| page(trial).get_known());
    assert!(!page(&trial).get_failed());
}
