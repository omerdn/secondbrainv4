//! The Rutinler screen and a routine's detail (T8.5.3, PRD `R3`–`R5`, `R7`–`R10`, `R15`), and
//! creating and changing routines (T8.5.4, `R1`, `R5a`, `R6`, `R11`, `R14`), against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::Screen;
use client_ui::routines::{
    RoutineAmounts, RoutineDetail, RoutineForm, Routines, StripState, TimeOfDay,
};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const WATER: &str = "0198f0a0-0000-7000-8000-0000000000e1";
const BOOK: &str = "0198f0a0-0000-7000-8000-0000000000e2";
const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const ZEYNEP: &str = "0198f0a0-0000-7000-8000-000000000002";
const NEW: &str = "0198f0a0-0000-7000-8000-0000000000e3";
const GLASSES: &str = "0198f0a0-0000-7000-8000-0000000000f1";
const TODAY: &str = "2026-12-17";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn routines() {
    if !crate::support::own_process() {
        return;
    }
    r4_r15_a_card_shows_today_the_week_and_the_streak();
    r3_the_last_plus_one_finishes_the_day();
    r5_a_card_says_how_a_shared_routine_is_completed();
    r7_only_the_last_three_days_take_a_mark_and_the_server_decides();
    r5_r10_the_detail_says_who_did_what();
    r1_a_routine_is_created_step_by_step();
    r1_every_kind_of_plan_is_said_with_its_next_days();
    r11_a_changed_plan_counts_from_today();
    r14_a_refused_link_says_which_rule();
    r14_a_plus_one_writes_to_the_linked_trackers();
    r5a_r6_turns_are_chosen_ordered_and_swapped();
}

fn form(trial: &Trial) -> RoutineForm<'_> {
    trial.window.global::<RoutineForm<'_>>()
}

fn texts(model: slint::ModelRc<slint::SharedString>) -> Vec<String> {
    model.iter().map(|text| text.to_string()).collect()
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
    filter_request("routine")
}

/// The address of the list of one kind of items.
fn filter_request(kind: &str) -> String {
    let filter = format!(r#"{{"kinds":["{kind}"]}}"#);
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
                // The plan and the streak are read on their own and may come later.
                row.known && row.streak != "Seri" && !row.plan.is_empty()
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
    // Whether it may be changed comes with the detail, maybe after the days.
    trial.until(|trial| part(trial).get_markable());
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

fn r1_a_routine_is_created_step_by_step() {
    let trial = screen(&[], |trial| {
        trial.backend.set(
            "POST /routines",
            view(NEW, "Kitap oku", "FREQ=WEEKLY;BYDAY=MO,TH", 2, "pool"),
        );
    });
    trial.navigator.open(Screen::Routines);
    trial.press("Yeni rutin");
    trial.until(|trial| form(trial).get_open() && trial.says("Ad"));
    // `UX2`: what is missing is said next to its field, and the step stays.
    assert!(!form(&trial).invoke_check(0));
    assert_eq!(form(&trial).get_title_error(), "Bu alan gerekli.");
    trial.fill("Ad", "Kitap oku");
    trial.until(|trial| form(trial).get_title_error().is_empty());
    assert!(form(&trial).invoke_check(0));
    // Weekly starts on the start's weekday: Thursday.
    form(&trial).invoke_frequency_chosen(1);
    assert_eq!(form(&trial).get_plan(), "Her hafta: Per");
    form(&trial).invoke_weekday_toggled(0);
    assert_eq!(form(&trial).get_plan(), "Her hafta: Pzt, Per");
    assert_eq!(form(&trial).get_next().row_count(), 5);
    form(&trial).invoke_weekday_toggled(0);
    form(&trial).invoke_weekday_toggled(3);
    assert!(!form(&trial).invoke_check(1));
    assert_eq!(form(&trial).get_days_error(), "En az bir gün seç.");
    form(&trial).invoke_weekday_toggled(0);
    form(&trial).invoke_weekday_toggled(3);
    assert!(form(&trial).invoke_check(1));
    // Twice a day, reminded at nine.
    form(&trial).invoke_target_stepped(1);
    assert_eq!(form(&trial).get_target(), "2");
    form(&trial).set_time(TimeOfDay {
        given: true,
        hour: 9,
        minute: 0,
    });
    form(&trial).invoke_time_added();
    assert_eq!(texts(form(&trial).get_reminders()), ["09:00"]);
    assert_eq!(form(&trial).get_zone(), "Europe/Istanbul");
    assert!(form(&trial).invoke_check(2));
    assert!(form(&trial).invoke_check(3));
    form(&trial).invoke_create();
    trial.until(|trial| trial.navigator.current().detail == Uuid::parse_str(NEW).ok());
    let sent = trial.backend.body("POST /routines");
    assert_eq!(sent["title"], "Kitap oku");
    assert_eq!(sent["rrule"], "FREQ=WEEKLY;BYDAY=MO,TH");
    assert_eq!(sent["daily_target"], 2);
    assert_eq!(sent["start_date"], TODAY);
    assert_eq!(sent["timezone"], "Europe/Istanbul");
    assert_eq!(sent["reminder_times"], json!(["09:00"]));
    assert!(!form(&trial).get_open());
    assert!(trial.says("\"Kitap oku\" oluşturuldu."));
}

fn r1_every_kind_of_plan_is_said_with_its_next_days() {
    let trial = screen(&[], |_| {});
    trial.navigator.open(Screen::Routines);
    trial.until(|trial| trial.says("Yeni rutin"));
    form(&trial).set_open(true);
    trial.until(|trial| form(trial).get_plan() == "Her gün");
    // Today first, then the next days.
    let next = texts(form(&trial).get_next());
    assert_eq!(next.len(), 5);
    assert_eq!(next[0], "Bugün");
    form(&trial).set_interval("3".into());
    form(&trial).invoke_interval_edited("3".into());
    assert_eq!(form(&trial).get_plan(), "3 günde bir");
    assert_eq!(form(&trial).get_interval_label(), "Kaç günde bir");
    // Monthly: the start's day, then the last day too.
    form(&trial).set_interval("1".into());
    form(&trial).invoke_interval_edited("1".into());
    form(&trial).invoke_frequency_chosen(2);
    assert_eq!(form(&trial).get_plan(), "Her ay: 17");
    form(&trial).invoke_month_day_toggled(31);
    assert_eq!(form(&trial).get_plan(), "Her ay: 17, Son gün");
    // Yearly: 29 February is a day of some years.
    form(&trial).invoke_frequency_chosen(3);
    form(&trial).invoke_month_chosen(1);
    form(&trial).set_date_day("29".into());
    form(&trial).invoke_date_added();
    assert!(texts(form(&trial).get_dates()).contains(&"29 Şubat".to_owned()));
    form(&trial).set_date_day("31".into());
    form(&trial).invoke_date_added();
    assert_eq!(form(&trial).get_date_error(), "Geçerli bir ay ve gün seç.");
    // A time zone is needed; the server knows which exist.
    form(&trial).invoke_zone_edited(String::new().into());
    assert!(!form(&trial).invoke_check(2));
    assert_eq!(form(&trial).get_zone_error(), "Bu alan gerekli.");
    form(&trial).invoke_zone_edited("Mars/Olympus".into());
    form(&trial).invoke_title_edited("Doğum günü".into());
    trial.backend.reply(
        "POST /routines",
        422,
        json!({ "error": { "code": "validation_failed", "message": "m",
            "fields": [{ "field": "timezone", "code": "invalid", "message": "m" }] } }),
    );
    form(&trial).set_step(3);
    assert!(form(&trial).invoke_check(3));
    form(&trial).invoke_create();
    trial.until(|trial| {
        form(trial).get_zone_error() == "Böyle bir saat dilimi yok. Örn. Europe/Istanbul"
    });
    // Back on the step with the zone; the routine was not created.
    assert_eq!(form(&trial).get_step(), 2);
    assert!(form(&trial).get_open());
}

fn r11_a_changed_plan_counts_from_today() {
    let trial = screen(&[item(WATER, "Su iç")], |trial| serve_water(trial, 1));
    trial.backend.set(
        &format!("POST /routines/{WATER}/plan"),
        view(WATER, "Su iç", "FREQ=DAILY", 4, "pool"),
    );
    open_water(&trial, only_me());
    trial.until(|trial| part(trial).get_manage());
    assert_eq!(part(&trial).get_next().row_data(0).unwrap(), "Bugün");
    part(&trial).invoke_edit();
    trial.until(|trial| form(trial).get_editing());
    assert_eq!(
        form(&trial).get_applies(),
        "Değişiklikler bugünden geçerli olur; geçmiş günler eski planla kalır."
    );
    assert_eq!(form(&trial).get_target(), "3");
    form(&trial).invoke_target_stepped(1);
    form(&trial).invoke_save();
    trial.until(|trial| !form(trial).get_editing());
    // Only the plan changed: the settings are not sent.
    assert_eq!(
        trial.backend.body(&format!("POST /routines/{WATER}/plan")),
        json!({ "rrule": "FREQ=DAILY", "daily_target": 4 })
    );
    assert_eq!(trial.backend.asked(&format!("PATCH /routines/{WATER}")), 0);
    // An end before today is said before anything is sent.
    part(&trial).invoke_edit();
    trial.until(|trial| form(trial).get_editing());
    form(&trial).invoke_dates_edited(
        client_ui::routines::Day::default(),
        client_ui::routines::Day {
            year: 2026,
            month: 12,
            day: 10,
        },
    );
    form(&trial).invoke_save();
    assert_eq!(form(&trial).get_end_error(), "Bitiş bugünden önce olamaz.");
}

fn tracker(id: &str, title: &str) -> Value {
    let mut tracker = item(id, title);
    tracker["kind"] = json!("tracker");
    tracker
}

fn r14_a_refused_link_says_which_rule() {
    let trial = screen(&[item(WATER, "Su iç")], |trial| {
        serve_water(trial, 1);
        trial
            .backend
            .set(&format!("GET /routines/{WATER}/trackers"), json!([]));
        trial.backend.set(
            &filter_request("tracker"),
            json!({ "items": [tracker(GLASSES, "Bardak")], "next_cursor": null }),
        );
    });
    open_water(&trial, only_me());
    trial.until(|trial| part(trial).get_link_owner());
    assert!(trial.says("Bu rutin bir takibe işlemiyor."));
    part(&trial).invoke_link_edit();
    trial.until(|trial| part(trial).get_link_choices().row_count() == 1);
    part(&trial).invoke_link_toggled(0, true);
    trial.backend.reply(
        &format!("PUT /routines/{WATER}/trackers"),
        422,
        json!({ "error": { "code": "validation_failed", "message": "m",
            "fields": [{ "field": "tracker_ids", "code": "invalid",
                "message": "the routine and the tracker must have the same members" }] } }),
    );
    part(&trial).invoke_link_save();
    trial.until(|trial| {
        part(trial).get_link_problem()
            == "Takibin üyeleri rutinin üyeleriyle aynı değil. Önce üyeleri eşitle."
    });
    assert_eq!(
        trial
            .backend
            .body(&format!("PUT /routines/{WATER}/trackers")),
        json!({ "tracker_ids": [GLASSES] })
    );
    assert!(part(&trial).get_link_editing());
}

fn r14_a_plus_one_writes_to_the_linked_trackers() {
    let trial = screen(&[item(WATER, "Su iç")], |trial| {
        serve_water(trial, 1);
        trial.backend.set(
            &format!("GET /routines/{WATER}/trackers"),
            json!([{ "item": tracker(GLASSES, "Su"), "unit": "ml",
                "aggregation": "sum", "last_value": "250" }]),
        );
        trial.backend.set(
            &format!("POST /routines/{WATER}/completions"),
            day(17, true, 2, 3),
        );
    });
    trial.navigator.open(Screen::Routines);
    trial.until(|trial| {
        list(trial)
            .get_rows()
            .row_data(0)
            .is_some_and(|row| row.known)
    });
    let amounts = || trial.window.global::<RoutineAmounts<'_>>();
    list(&trial).invoke_plus(0);
    trial.until(|trial| trial.window.global::<RoutineAmounts<'_>>().get_open());
    assert!(!amounts().get_in_detail());
    // The last value is offered.
    let row = amounts().get_rows().row_data(0).unwrap();
    assert_eq!((row.label.as_str(), row.text.as_str()), ("Su (ml)", "250"));
    amounts().invoke_edited(0, "yarım".into());
    amounts().invoke_save();
    assert!(amounts().get_rows().row_data(0).unwrap().invalid);
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /routines/{WATER}/completions")),
        0
    );
    amounts().invoke_edited(0, "300".into());
    amounts().invoke_save();
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("POST /routines/{WATER}/completions"))
            == 1
    });
    assert_eq!(
        trial
            .backend
            .body(&format!("POST /routines/{WATER}/completions")),
        json!({ "date": TODAY, "entries": [{ "tracker_id": GLASSES, "value": "300" }] })
    );
    // "Kaydetme" completes without amounts.
    list(&trial).invoke_plus(0);
    trial.until(|trial| trial.window.global::<RoutineAmounts<'_>>().get_open());
    amounts().invoke_skip();
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("POST /routines/{WATER}/completions"))
            == 2
    });
    assert_eq!(
        trial
            .backend
            .body(&format!("POST /routines/{WATER}/completions")),
        json!({ "date": TODAY })
    );
    // Closing it completes nothing.
    list(&trial).invoke_plus(0);
    trial.until(|trial| trial.window.global::<RoutineAmounts<'_>>().get_open());
    amounts().invoke_dismissed();
    assert!(!amounts().get_open());
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /routines/{WATER}/completions")),
        2
    );
}

fn r5a_r6_turns_are_chosen_ordered_and_swapped() {
    let trial = screen(&[item(WATER, "Su iç")], |trial| {
        serve_water(trial, 1);
        let mut turns = view(WATER, "Su iç", "FREQ=DAILY", 3, "pool");
        turns["rotation"] = json!("every_occurrence");
        trial
            .backend
            .set(&format!("GET /routines/{WATER}"), turns.clone());
        trial
            .backend
            .set(&format!("PATCH /routines/{WATER}"), turns);
        trial.backend.set(
            &format!("GET /routines/{WATER}/rotation"),
            json!({
                "rotation": "every_occurrence", "members": [ADA, ZEYNEP],
                "assignments": [
                    { "date": "2026-12-16", "user_id": ZEYNEP },
                    { "date": TODAY, "user_id": ADA },
                    { "date": "2026-12-18", "user_id": ZEYNEP }
                ]
            }),
        );
        trial.backend.set(
            &format!("GET /routines/{WATER}/completions/people?from=2026-12-11&to={TODAY}"),
            json!({ "responsible": [ADA, ZEYNEP], "days": [] }),
        );
    });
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
    trial.until(|trial| part(trial).get_upcoming().row_count() == 2);
    assert!(part(&trial).get_manage_shared() && part(&trial).get_turns());
    assert_eq!(
        part(&trial).get_mode_applies(),
        "Seçim bugünden geçerli olur; geçmiş günler kendi ayarıyla sayılır."
    );
    // From today on, in order.
    assert_eq!(
        part(&trial).get_upcoming().row_data(0).unwrap().text,
        "Bugün · Sen"
    );
    assert_eq!(texts(part(&trial).get_order()), ["Sen", "zeynep"]);
    let chosen: Vec<bool> = part(&trial)
        .get_modes()
        .iter()
        .map(|mode| mode.chosen)
        .collect();
    assert_eq!(chosen, [false, false, true]);
    // zeynep goes first.
    part(&trial).invoke_moved_up(1);
    trial.until(|trial| {
        trial.backend.asked(&format!("PATCH /routines/{WATER}")) == 1
            && !part(trial).get_shared_busy()
    });
    assert_eq!(
        trial.backend.body(&format!("PATCH /routines/{WATER}")),
        json!({ "rotation_order": [ZEYNEP, ADA] })
    );
    // `R5`: everyone on their own ends the turns.
    part(&trial).invoke_mode_chosen(1);
    trial.until(|trial| {
        trial.backend.asked(&format!("PATCH /routines/{WATER}")) == 2
            && !part(trial).get_shared_busy()
    });
    assert_eq!(
        trial.backend.body(&format!("PATCH /routines/{WATER}")),
        json!({ "completion_mode": "individual", "rotation": null })
    );
    // A swap of someone else's turn is refused.
    part(&trial).invoke_turn_toggled(0);
    assert_eq!(part(&trial).get_picked_turns(), 1);
    part(&trial).invoke_turn_toggled(1);
    assert_eq!(part(&trial).get_picked_turns(), 2);
    trial.backend.refuse(
        &format!("POST /routines/{WATER}/rotation/swaps"),
        403,
        "forbidden",
    );
    part(&trial).invoke_swap();
    trial.until(|trial| {
        part(trial).get_shared_problem() == "Yalnız kendi nöbetini takas edebilirsin."
    });
    assert_eq!(
        trial
            .backend
            .body(&format!("POST /routines/{WATER}/rotation/swaps")),
        json!({ "first": TODAY, "second": "2026-12-18" })
    );
}
