//! The Takvim screen (T8.5.8, PRD `C1`, `E6`) against a fake server. The trial's clock is
//! 17 December 2026, 09:00 in Istanbul: a Thursday.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use client_core::route::Screen;
use client_core::tags::Filter;
use client_ui::calendar::{CalendarDayRow, CalendarPage};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use support::{Trial, sign_in, start};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const REPORT: &str = "0198f0a0-0000-7000-8000-0000000000e1";
const WALK: &str = "0198f0a0-0000-7000-8000-0000000000e2";
const YEAR: &str = "0198f0a0-0000-7000-8000-0000000000e3";
const BOOK: &str = "0198f0a0-0000-7000-8000-0000000000e4";
const MOVE: &str = "0198f0a0-0000-7000-8000-0000000000e5";

const MONTH: &str = "GET /calendar?from=2026-11-30&to=2027-01-03";
const WEEK: &str = "GET /calendar?from=2026-12-14&to=2026-12-20";
const LAST_WEEK: &str = "GET /calendar?from=2026-12-07&to=2026-12-13";
const TODAY: &str = "GET /calendar?from=2026-12-17&to=2026-12-17";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn calendar() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    c1_the_month_puts_each_thing_on_its_day();
    e6_the_tag_filter_narrows_the_days();
    c1_a_day_lists_everything_and_opens_it();
    c1_the_week_moves_by_weeks();
    c1_a_failed_read_can_be_tried_again();
}

fn page(trial: &Trial) -> CalendarPage<'_> {
    trial.window.global::<CalendarPage<'_>>()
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

fn calendar_of(from: &str, to: &str) -> Value {
    json!({
        "from": from, "to": to,
        "tasks": [
            { "item": item(REPORT, "task", "Rapor"), "start_date": "2026-12-15",
              "due_date": "2026-12-17", "done": false },
            { "item": item(MOVE, "task", "Taşınma"), "start_date": null,
              "due_date": "2026-12-17", "done": true }
        ],
        // In New York's dates: the server already moved them into the routine's own zone.
        "routines": [
            { "item": item(WALK, "routine", "Yürüyüş"), "timezone": "America/New_York",
              "dates": ["2026-12-14", "2026-12-16", "2026-12-17", "2026-12-20"] }
        ],
        "goals": [
            { "item": item(YEAR, "goal", "Yıl hedefi"), "start_date": "2026-11-01",
              "end_date": "2027-01-31" },
            { "item": item(BOOK, "goal", "Kitap"), "start_date": "2026-12-17",
              "end_date": "2026-12-17" }
        ]
    })
}

/// Signed in, the server answering every range the test reads.
fn screen() -> Rc<Trial> {
    let trial = start();
    trial
        .backend
        .set(MONTH, calendar_of("2026-11-30", "2027-01-03"));
    trial
        .backend
        .set(WEEK, calendar_of("2026-12-14", "2026-12-20"));
    trial
        .backend
        .set(LAST_WEEK, calendar_of("2026-12-07", "2026-12-13"));
    trial
        .backend
        .set(TODAY, calendar_of("2026-12-17", "2026-12-17"));
    sign_in(&trial);
    trial.navigator.open(Screen::Calendar);
    trial
}

fn days(trial: &Trial) -> Vec<CalendarDayRow> {
    page(trial).get_days().iter().collect()
}

fn titles(day: &CalendarDayRow) -> Vec<String> {
    day.entries
        .iter()
        .map(|entry| entry.title.to_string())
        .collect()
}

fn running(trial: &Trial) -> Vec<String> {
    page(trial)
        .get_running()
        .iter()
        .map(|entry| entry.title.to_string())
        .collect()
}

fn c1_the_month_puts_each_thing_on_its_day() {
    let trial = screen();
    trial.until(|trial| page(trial).get_days().row_count() == 35);
    assert_eq!(page(&trial).get_view(), 2);
    assert_eq!(page(&trial).get_title(), "Aralık 2026");
    let weekdays: Vec<String> = page(&trial)
        .get_weekdays()
        .iter()
        .map(|name| name.to_string())
        .collect();
    assert_eq!(weekdays[0], "Pzt");
    let days = days(&trial);
    // The month view starts on Monday 30 November, a day of the month before.
    assert_eq!(days[0].number, "30");
    assert!(days[0].outside);
    assert!(!days[1].outside);
    // Thursday 17 December is today: the task due, the routine, the one-day goal; one left out.
    let today = &days[17];
    assert!(today.today);
    assert_eq!(today.heading, "17 Aralık Perşembe");
    assert_eq!(titles(today), ["Rapor", "Taşınma", "Yürüyüş"]);
    assert_eq!(today.more, "+1 daha");
    assert_eq!(today.label, "17 Aralık Perşembe, 4 kayıt");
    assert_eq!(titles(&days[15]), ["Rapor"]);
    assert_eq!(
        days[15].entries.row_data(0).unwrap().label,
        "Görev başlıyor"
    );
    assert_eq!(titles(&days[14]), ["Yürüyüş"]);
    assert!(days[18].entries.row_count() == 0);
    // The year's goal neither starts nor ends in these weeks.
    assert_eq!(running(&trial), ["Yıl hedefi"]);
    assert!(trial.says("Bu dönem boyunca sürenler"));
    // A month cell opens its day (`C1`).
    page(&trial).invoke_open_day(17);
    trial.until(|trial| page(trial).get_view() == 0 && page(trial).get_days().row_count() == 1);
    assert_eq!(page(&trial).get_title(), "17 Aralık 2026 Perşembe");
}

fn e6_the_tag_filter_narrows_the_days() {
    let trial = screen();
    trial.until(|trial| page(trial).get_days().row_count() == 35);
    let kept: HashSet<Uuid> = [Uuid::parse_str(WALK).unwrap()].into();
    trial.filter.set(Filter {
        selected: BTreeSet::from([Uuid::from_u128(7)]),
        kept: Some(Arc::new(kept)),
        truncated: false,
    });
    trial.until(|trial| titles(&days(trial)[17]) == ["Yürüyüş"]);
    assert_eq!(days(&trial)[17].more, "");
    assert!(running(&trial).is_empty());
    trial.filter.set(Filter::default());
    trial.until(|trial| days(trial)[17].more == "+1 daha");
}

fn c1_a_day_lists_everything_and_opens_it() {
    let trial = screen();
    trial.until(|trial| page(trial).get_days().row_count() == 35);
    page(&trial).invoke_view_chosen(0);
    trial.until(|trial| page(trial).get_days().row_count() == 1);
    let day = &days(&trial)[0];
    // Due first, then the routine, then the goal; the done task says so.
    assert_eq!(titles(day), ["Rapor", "Taşınma", "Yürüyüş", "Kitap"]);
    let done = day.entries.row_data(1).unwrap();
    assert!(done.done);
    assert_eq!(done.label, "Görev bitiyor");
    assert!(trial.says("Görev bitiyor: Taşınma · Tamamlandı"));
    assert_eq!(day.entries.row_data(3).unwrap().kind, "goal");
    assert_eq!(running(&trial), ["Yıl hedefi"]);
    assert!(trial.says("Süren görevler ve hedefler"));
    // An entry opens its item over its own screen.
    let index = day.entries.row_data(2).unwrap().index;
    page(&trial).invoke_open(index);
    trial.until(|trial| trial.navigator.current().detail == Uuid::parse_str(WALK).ok());
    assert_eq!(trial.navigator.current().screen, Screen::Routines);
}

fn c1_the_week_moves_by_weeks() {
    let trial = screen();
    trial.until(|trial| page(trial).get_days().row_count() == 35);
    page(&trial).invoke_view_chosen(1);
    trial.until(|trial| page(trial).get_days().row_count() == 7 && page(trial).get_view() == 1);
    assert_eq!(page(&trial).get_title(), "14 Ara – 20 Ara 2026");
    let week = days(&trial);
    assert_eq!(week[0].heading, "14 Aralık Pazartesi");
    // A week lists every entry of a day.
    assert_eq!(week[3].entries.row_count(), 4);
    assert_eq!(titles(&week[6]), ["Yürüyüş"]);
    assert!(trial.says("17 Aralık Perşembe gününü aç"));
    page(&trial).invoke_previous();
    trial.until(|trial| page(trial).get_title() == "7 Ara – 13 Ara 2026");
    trial.until(|trial| page(trial).get_days().row_count() == 7);
    assert!(days(&trial).iter().all(|day| !day.today));
    page(&trial).invoke_go_today();
    trial.until(|trial| page(trial).get_title() == "14 Ara – 20 Ara 2026");
    assert_eq!(trial.backend.asked(LAST_WEEK), 1);
}

fn c1_a_failed_read_can_be_tried_again() {
    let trial = start();
    trial.backend.refuse(MONTH, 500, "internal");
    sign_in(&trial);
    trial.navigator.open(Screen::Calendar);
    trial.until(|trial| page(trial).get_failed());
    trial.until(|trial| trial.says("Takvim yüklenemedi"));
    trial
        .backend
        .set(MONTH, calendar_of("2026-11-30", "2027-01-03"));
    page(&trial).invoke_retry();
    trial.until(|trial| !page(trial).get_failed() && page(trial).get_days().row_count() == 35);
}
