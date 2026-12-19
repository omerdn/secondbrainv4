//! The Hedefler screen, a goal's detail, creating goals and linking to them (T8.5.5, T8.5.6, PRD
//! `D1`–`D11`, `V7`, `V9`), against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::Screen;
use client_ui::goals::{Day, GoalDetail, GoalPace, Goals, NewGoal};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const RUN: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const READ: &str = "0198f0a0-0000-7000-8000-0000000000a2";
const OLD: &str = "0198f0a0-0000-7000-8000-0000000000a3";
const TASK: &str = "0198f0a0-0000-7000-8000-0000000000b1";
const ROUTINE: &str = "0198f0a0-0000-7000-8000-0000000000b2";
const PAGE: &str = "0198f0a0-0000-7000-8000-0000000000b3";
const OTHER: &str = "0198f0a0-0000-7000-8000-0000000000b4";
const HIDDEN: &str = "0198f0a0-0000-7000-8000-0000000000b5";
const NEW: &str = "0198f0a0-0000-7000-8000-0000000000a4";
const MERT: &str = "0198f0a0-0000-7000-8000-000000000002";
const DENIZ: &str = "0198f0a0-0000-7000-8000-000000000003";
const TODAY: &str = "2026-12-17";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn goals() {
    if !crate::support::own_process() {
        return;
    }
    d4_d11_cards_show_both_indicators_on_their_tabs();
    d6_every_linked_object_shows_its_own_part();
    d11_a_goal_is_completed_by_hand_and_opened_again();
    d11_only_its_owner_and_assignees_complete_it();
    sb2_a_goal_is_saved_as_a_template();
    d1_d7_moving_the_dates_measures_the_goal_again();
    ux11_d8_a_new_goal_is_created_with_its_own_objects();
    d8_a_refused_link_says_why_next_to_the_object();
    d9_v7_linking_warns_who_would_see_more_first();
    d10_v9_who_waits_is_told_only_on_visible_objects();
}

fn list(trial: &Trial) -> Goals<'_> {
    trial.window.global::<Goals<'_>>()
}

fn part(trial: &Trial) -> GoalDetail<'_> {
    trial.window.global::<GoalDetail<'_>>()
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

fn link(id: &str, kind: &str, title: &str) -> Value {
    json!({ "item": item(id, kind, title), "contributes": kind != "page" })
}

fn goal(id: &str, title: &str, start: &str, end: &str, completed: bool, links: Value) -> Value {
    json!({
        "item": item(id, "goal", title), "start_date": start, "end_date": end,
        "completed_at": if completed { json!("2026-12-16T08:00:00Z") } else { Value::Null },
        "links": links, "pending_access": []
    })
}

fn part_of(id: &str, kind: &str, title: &str, done: f64, total: f64, expected: f64) -> Value {
    json!({
        "item": item(id, kind, title), "done": done, "total": total,
        "expected_to_date": expected, "actual": done / total, "expected": expected / total,
        "share": 0.5, "contribution": 0.5 * done / total, "not_started": false
    })
}

fn progress(actual: f64, expected: f64, items: Value) -> Value {
    json!({
        "today": TODAY, "actual": actual, "expected": expected,
        "pace": actual / expected, "items": items
    })
}

/// The address of the goals list.
fn list_request() -> String {
    filter_request(r#"{"kinds":["goal"]}"#)
}

/// The address of `/items/filter` with `filter`.
fn filter_request(filter: &str) -> String {
    let encoded: String = filter
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("GET /items/filter?filter={encoded}&limit=200")
}

fn progress_request(id: &str) -> String {
    format!("GET /goals/{id}/progress?today={TODAY}")
}

/// "Kitap okumak" runs through December with a task, a routine and a page.
fn serve_run(trial: &Trial) {
    trial.backend.set(
        &format!("GET /goals/{RUN}"),
        goal(
            RUN,
            "Kitap okumak",
            "2026-12-01",
            "2026-12-31",
            false,
            json!([
                link(TASK, "task", "Liste yap"),
                link(ROUTINE, "routine", "Her gün oku"),
                link(PAGE, "page", "Okuma notları")
            ]),
        ),
    );
    trial.backend.set(
        &progress_request(RUN),
        progress(
            0.3,
            0.5,
            json!([
                part_of(TASK, "task", "Liste yap", 1.0, 4.0, 2.0),
                {
                    "item": item(ROUTINE, "routine", "Her gün oku"), "done": 0.0, "total": 0.0,
                    "expected_to_date": 0.0, "actual": 0.0, "expected": 0.0, "share": 0.5,
                    "contribution": 0.0, "not_started": true
                }
            ]),
        ),
    );
}

/// Signed in with three goals: one running, one completed, one ended.
fn screen() -> Rc<Trial> {
    let trial = start();
    trial.backend.set(
        &list_request(),
        json!({
            "items": [
                item(RUN, "goal", "Kitap okumak"),
                item(READ, "goal", "Maraton"),
                item(OLD, "goal", "Kasım planı")
            ],
            "next_cursor": null
        }),
    );
    serve_run(&trial);
    trial.backend.set(
        &format!("GET /goals/{READ}"),
        goal(READ, "Maraton", "2026-12-01", "2027-01-31", true, json!([])),
    );
    trial
        .backend
        .set(&progress_request(READ), progress(1.0, 0.4, json!([])));
    trial.backend.set(
        &format!("GET /goals/{OLD}"),
        goal(
            OLD,
            "Kasım planı",
            "2026-11-01",
            "2026-11-30",
            false,
            json!([link(TASK, "task", "Liste yap")]),
        ),
    );
    trial
        .backend
        .set(&progress_request(OLD), progress(0.2, 1.0, json!([])));
    sign_in(&trial);
    trial
}

fn d4_d11_cards_show_both_indicators_on_their_tabs() {
    let trial = screen();
    trial.navigator.open(Screen::Goals);
    trial.until(|trial| {
        let tabs = list(trial).get_tabs();
        tabs.row_count() == 3
            && tabs.iter().map(|tab| tab.count).collect::<Vec<_>>() == [1, 1, 1]
            && list(trial)
                .get_rows()
                .row_data(0)
                .is_some_and(|row| row.measured)
    });
    let tabs: Vec<String> = list(&trial)
        .get_tabs()
        .iter()
        .map(|tab| tab.name.to_string())
        .collect();
    assert_eq!(tabs, ["Süren", "Tamamlanan", "Süresi dolan"]);
    let run = list(&trial).get_rows().row_data(0).unwrap();
    assert_eq!(list(&trial).get_rows().row_count(), 1);
    assert_eq!(run.title, "Kitap okumak");
    assert_eq!(run.dates, "01.12.2026 – 31.12.2026");
    assert_eq!(run.left, "14 gün kaldı");
    // `D4`: the actual progress and the pace together.
    assert_eq!(run.actual_text, "Gerçekleşen: %30");
    assert_eq!(run.pace_text, "Tempo: plana göre %60");
    assert_eq!(run.pace, GoalPace::Behind);
    assert_eq!(run.ring_text, "%30");
    assert_eq!((run.tasks, run.routines, run.other), (1, 1, 1));
    assert!(!run.unlinked);
    assert!(trial.says("Süren, 1 hedef"));
    // `D11`: a completed goal is on its own tab, whatever its dates.
    list(&trial).invoke_tab_chosen(1);
    trial.until(|trial| list(trial).get_tab() == 1);
    let done = list(&trial).get_rows().row_data(0).unwrap();
    assert_eq!(done.title, "Maraton");
    assert_eq!(done.left, "Tamamlandı");
    assert!(done.unlinked);
    assert_eq!(done.pace, GoalPace::Ahead);
    list(&trial).invoke_tab_chosen(2);
    trial.until(|trial| list(trial).get_tab() == 2);
    let old = list(&trial).get_rows().row_data(0).unwrap();
    assert_eq!(old.title, "Kasım planı");
    assert_eq!(old.left, "Süresi doldu");
    // The progress is asked for on the user's day.
    assert!(trial.backend.asked(&progress_request(OLD)) > 0);
    // Opening a card opens the goal.
    list(&trial).invoke_open(0);
    trial.until(|trial| trial.navigator.current().detail == Uuid::parse_str(OLD).ok());
}

/// Opens `id` in the detail panel; `permissions` are what the server allows.
fn open(trial: &Rc<Trial>, id: &str, title: &str, permissions: Value) {
    trial
        .backend
        .set(&format!("GET /items/{id}"), item(id, "goal", title));
    trial.backend.set(
        &format!("GET /access/items/{id}/explanation"),
        json!({ "permissions": permissions, "reasons": [{ "kind": "owner" }] }),
    );
    trial.navigator.open(Screen::Goals);
    trial.navigator.show_detail(Uuid::parse_str(id).unwrap());
    trial.until(|trial| part(trial).get_shown() && part(trial).get_measured());
}

fn d6_every_linked_object_shows_its_own_part() {
    let trial = screen();
    open(&trial, RUN, "Kitap okumak", json!(["view", "edit"]));
    assert_eq!(part(&trial).get_dates(), "01.12.2026 – 31.12.2026");
    assert_eq!(part(&trial).get_left(), "14 gün kaldı");
    assert_eq!(part(&trial).get_actual_text(), "Gerçekleşen: %30");
    assert_eq!(part(&trial).get_pace_text(), "Tempo: plana göre %60");
    assert_eq!(
        part(&trial).get_pace_hint(),
        "Plandan geridesin · Bugüne kadar beklenen: %50"
    );
    let shares: Vec<_> = part(&trial).get_shares().iter().collect();
    assert_eq!(shares.len(), 3);
    assert_eq!(
        (shares[0].kind.as_str(), shares[0].title.as_str()),
        ("Görev", "Liste yap")
    );
    assert_eq!(shares[0].actual_line, "Gerçekleşen %25 · beklenen %50");
    assert_eq!(shares[0].figures, "1 / 4 · beklenen 2");
    assert_eq!(shares[0].contribution, "Hedefe katkısı: %13 (payı %50)");
    assert!(shares[1].not_started && !shares[1].page);
    assert_eq!(shares[1].kind, "Rutin");
    // `D2`: a page is linked but never counts.
    assert!(shares[2].page);
    assert_eq!(shares[2].title, "Okuma notları");
    assert!(trial.says("Sayfalar ilerlemeye etki etmez."));
    assert!(trial.says("Henüz başlamadı; hesaba katılmıyor."));
}

fn d11_a_goal_is_completed_by_hand_and_opened_again() {
    let trial = screen();
    open(&trial, RUN, "Kitap okumak", json!(["view", "edit"]));
    assert!(part(&trial).get_editable() && !part(&trial).get_completed());
    let completed = goal(
        RUN,
        "Kitap okumak",
        "2026-12-01",
        "2026-12-31",
        true,
        json!([]),
    );
    trial
        .backend
        .set(&format!("PUT /goals/{RUN}/completion"), completed.clone());
    trial.backend.set(&format!("GET /goals/{RUN}"), completed);
    part(&trial).invoke_complete();
    trial.until(|trial| part(trial).get_completed() && !part(trial).get_busy());
    assert_eq!(
        trial.backend.asked(&format!("PUT /goals/{RUN}/completion")),
        1
    );
    // Until the server answers, the date is the moment it was pressed: wait for the server's.
    trial.until(|trial| part(trial).get_completed_on() == "16.12.2026 tarihinde tamamlandı");
    assert!(trial.says("Kitap okumak tamamlandı"));
    // Opening it again.
    serve_run(&trial);
    trial.backend.set(
        &format!("DELETE /goals/{RUN}/completion"),
        goal(
            RUN,
            "Kitap okumak",
            "2026-12-01",
            "2026-12-31",
            false,
            json!([]),
        ),
    );
    part(&trial).invoke_reopen();
    trial.until(|trial| !part(trial).get_completed() && !part(trial).get_busy());
    assert_eq!(
        trial
            .backend
            .asked(&format!("DELETE /goals/{RUN}/completion")),
        1
    );
    assert_eq!(part(&trial).get_problem(), "");
}

fn sb2_a_goal_is_saved_as_a_template() {
    let trial = screen();
    open(&trial, RUN, "Kitap okumak", json!(["view", "edit"]));
    assert!(trial.says("Bu hedefi şablon olarak kaydet"));
    trial.backend.set(
        "POST /templates",
        json!({
            "id": Uuid::from_u128(9), "kind": "goal", "title": "Kitap okumak",
            "description": null, "body": { "kind": "goal", "duration_days": 30 },
            "visibility": "private", "source": "mine", "author": null, "shared_with": [],
            "package": null
        }),
    );
    part(&trial).invoke_save_template();
    trial.until(|trial| part(trial).get_template_saved());
    assert_eq!(
        trial.backend.body("POST /templates"),
        json!({ "item_id": RUN })
    );
    assert!(trial.says("Şablon kaydedildi. Galeriden arkadaşlarınla paylaşabilirsin."));
    // Saved once: pressing again sends nothing, and the gallery is offered instead.
    part(&trial).invoke_save_template();
    assert_eq!(trial.backend.asked("POST /templates"), 1);
    assert!(!trial.says("Bu hedefi şablon olarak kaydet"));
    assert!(trial.says("Galeriyi aç"));
    trial.backend.set("GET /templates", json!([]));
    part(&trial).invoke_open_templates();
    trial.until(|trial| trial.navigator.current().screen == Screen::Templates);
}

fn d11_only_its_owner_and_assignees_complete_it() {
    let trial = screen();
    // Someone who only sees it: no buttons, no pencil.
    open(&trial, RUN, "Kitap okumak", json!(["view"]));
    assert!(!part(&trial).get_editable());
    // The server has the last word.
    let trial = screen();
    open(&trial, RUN, "Kitap okumak", json!(["view", "edit"]));
    trial
        .backend
        .refuse(&format!("PUT /goals/{RUN}/completion"), 403, "forbidden");
    part(&trial).invoke_complete();
    trial.until(|trial| {
        part(trial).get_problem() == "Bu hedefi yalnız sahibi ve sorumluları tamamlayabilir."
    });
    assert!(!part(&trial).get_completed());
}

fn day(year: i32, month: i32, day: i32) -> Day {
    Day { year, month, day }
}

fn d1_d7_moving_the_dates_measures_the_goal_again() {
    let trial = screen();
    open(&trial, RUN, "Kitap okumak", json!(["view", "edit"]));
    part(&trial).invoke_edit_dates();
    trial.until(|trial| part(trial).get_dates_open());
    assert_eq!(part(&trial).get_start(), day(2026, 12, 1));
    assert_eq!(part(&trial).get_end(), day(2026, 12, 31));
    // `D1`: the end is not before the start, and both are needed.
    part(&trial).invoke_dates_edited(day(2026, 12, 1), day(2026, 11, 20));
    part(&trial).invoke_save_dates();
    trial.until(|trial| part(trial).get_end_error() == "Bitiş, başlangıçtan önce olamaz.");
    part(&trial).invoke_dates_edited(day(0, 0, 0), day(2026, 11, 20));
    trial.until(|trial| part(trial).get_start_error() == "Bu alan gerekli.");
    // Only what changed is sent; the progress is asked for again on the new range.
    let measured = trial.backend.asked(&progress_request(RUN));
    trial.backend.set(
        &format!("PATCH /goals/{RUN}"),
        goal(
            RUN,
            "Kitap okumak",
            "2026-12-01",
            "2027-01-15",
            false,
            json!([]),
        ),
    );
    trial.backend.set(
        &format!("GET /goals/{RUN}"),
        goal(
            RUN,
            "Kitap okumak",
            "2026-12-01",
            "2027-01-15",
            false,
            json!([]),
        ),
    );
    trial
        .backend
        .set(&progress_request(RUN), progress(0.2, 0.4, json!([])));
    part(&trial).invoke_dates_edited(day(2026, 12, 1), day(2027, 1, 15));
    part(&trial).invoke_save_dates();
    trial.until(|trial| !part(trial).get_dates_open() && !part(trial).get_dates_busy());
    assert_eq!(
        trial.backend.body(&format!("PATCH /goals/{RUN}")),
        json!({ "end_date": "2027-01-15" })
    );
    assert_eq!(part(&trial).get_dates(), "01.12.2026 – 15.01.2027");
    trial.until(move |trial| {
        trial.backend.asked(&progress_request(RUN)) > measured
            && part(trial).get_actual_text() == "Gerçekleşen: %20"
    });
}

fn form(trial: &Trial) -> NewGoal<'_> {
    trial.window.global::<NewGoal<'_>>()
}

/// Moves the wizard to `step`, as "İleri" does once the step is checked.
fn go(trial: &Trial, step: i32) {
    assert!(
        form(trial).invoke_check(step - 1),
        "step {} was refused",
        step - 1
    );
    form(trial).set_step(step);
    form(trial).invoke_moved(step);
}

fn ux11_d8_a_new_goal_is_created_with_its_own_objects() {
    let trial = screen();
    trial.backend.set(
        &filter_request(r#"{"kinds":["task"],"unshared":true}"#),
        json!({ "items": [item(TASK, "task", "Liste yap")], "next_cursor": null }),
    );
    trial.backend.set(
        &filter_request(r#"{"kinds":["routine"],"unshared":true}"#),
        json!({ "items": [], "next_cursor": null }),
    );
    trial.navigator.open(Screen::Goals);
    form(&trial).set_open(true);
    form(&trial).invoke_begin();
    // `UX2`: what is missing is said next to its field.
    assert!(!form(&trial).invoke_check(0));
    assert_eq!(form(&trial).get_title_error(), "Bu alan gerekli.");
    form(&trial).invoke_text_edited("  Kitap okumak ".into(), "".into());
    assert_eq!(form(&trial).get_title_error(), "");
    go(&trial, 1);
    // A goal starts today; its end is needed and is not before it (`D1`).
    assert_eq!(form(&trial).get_start(), day(2026, 12, 17));
    assert!(!form(&trial).invoke_check(1));
    assert_eq!(form(&trial).get_end_error(), "Bu alan gerekli.");
    form(&trial).invoke_dates_edited(day(2026, 12, 17), day(2026, 12, 1));
    assert!(!form(&trial).invoke_check(1));
    assert_eq!(
        form(&trial).get_end_error(),
        "Bitiş, başlangıçtan önce olamaz."
    );
    form(&trial).invoke_dates_edited(day(2026, 12, 17), day(2027, 1, 31));
    go(&trial, 2);
    // Only the user's own objects nobody else sees are offered (`D8`).
    trial.until(|trial| form(trial).get_picks().row_count() == 1);
    assert_eq!(form(&trial).get_search_label(), "Görev ara");
    form(&trial).invoke_pick_toggled(0, true);
    assert!(form(&trial).get_picks().row_data(0).unwrap().chosen);
    go(&trial, 3);
    trial.until(|trial| form(trial).get_picks_note() == "Bağlanabilecek rutin yok.");
    go(&trial, 4);
    go(&trial, 5);
    let picked: Vec<String> = form(&trial)
        .get_picked()
        .iter()
        .map(|row| format!("{}: {}", row.name, row.text))
        .collect();
    assert_eq!(picked[0], "Görevler: Liste yap");
    assert!(picked[1].ends_with(": Seçilmedi"));
    // Created, then linked; the new goal opens.
    trial.backend.set(
        "POST /goals",
        goal(
            NEW,
            "Kitap okumak",
            "2026-12-17",
            "2027-01-31",
            false,
            json!([]),
        ),
    );
    trial.backend.set(
        &format!("PUT /goals/{NEW}/links/{TASK}"),
        goal(
            NEW,
            "Kitap okumak",
            "2026-12-17",
            "2027-01-31",
            false,
            json!([link(TASK, "task", "Liste yap")]),
        ),
    );
    assert!(form(&trial).invoke_check(5));
    form(&trial).invoke_create();
    trial.until(|trial| trial.navigator.current().detail == Uuid::parse_str(NEW).ok());
    assert!(!form(&trial).get_open());
    assert_eq!(
        trial.backend.body("POST /goals"),
        json!({ "title": "Kitap okumak", "start_date": "2026-12-17", "end_date": "2027-01-31" })
    );
    assert_eq!(
        trial
            .backend
            .asked(&format!("PUT /goals/{NEW}/links/{TASK}")),
        1
    );
    // A link that fails leaves the goal and is said.
    let trial = screen();
    trial.backend.set(
        &filter_request(r#"{"kinds":["task"],"unshared":true}"#),
        json!({ "items": [item(TASK, "task", "Liste yap")], "next_cursor": null }),
    );
    trial.navigator.open(Screen::Goals);
    form(&trial).set_open(true);
    form(&trial).invoke_begin();
    form(&trial).invoke_text_edited("Kitap".into(), "".into());
    form(&trial).invoke_dates_edited(day(2026, 12, 17), day(2027, 1, 31));
    form(&trial).set_step(2);
    form(&trial).invoke_moved(2);
    trial.until(|trial| form(trial).get_picks().row_count() == 1);
    form(&trial).invoke_pick_toggled(0, true);
    trial.backend.set(
        "POST /goals",
        goal(NEW, "Kitap", "2026-12-17", "2027-01-31", false, json!([])),
    );
    trial.backend.refuse(
        &format!("PUT /goals/{NEW}/links/{TASK}"),
        422,
        "validation_failed",
    );
    form(&trial).invoke_create();
    trial.until(|trial| trial.navigator.current().detail == Uuid::parse_str(NEW).ok());
    trial.until(|trial| trial.says("Hedef oluşturuldu, ama bazı nesneler bağlanamadı."));
}

fn candidates_request() -> String {
    filter_request(r#"{"kinds":["task","routine","tracker","page"]}"#)
}

/// Opens "Kitap okumak" to link to it; `OTHER` is the one task not linked yet.
fn linking() -> Rc<Trial> {
    let trial = screen();
    trial.backend.set(
        &candidates_request(),
        json!({
            "items": [
                item(TASK, "task", "Liste yap"),
                item(OTHER, "task", "Kitap seç"),
                item(RUN, "goal", "Kitap okumak")
            ],
            "next_cursor": null
        }),
    );
    trial.backend.set(
        &format!("GET /items/{RUN}/members"),
        json!({ "members": [], "pending": [], "can_manage": true, "synced_with": [] }),
    );
    open(&trial, RUN, "Kitap okumak", json!(["view", "edit"]));
    part(&trial).invoke_link_asked();
    trial.until(|trial| {
        part(trial).get_picker_open() && part(trial).get_candidates().row_count() == 1
    });
    trial
}

fn d8_a_refused_link_says_why_next_to_the_object() {
    let trial = linking();
    assert_eq!(part(&trial).get_links().row_count(), 3);
    let row = part(&trial).get_candidates().row_data(0).unwrap();
    assert_eq!(
        (row.kind.as_str(), row.title.as_str()),
        ("Görev", "Kitap seç")
    );
    trial.backend.reply(
        "POST /access/preview",
        422,
        json!({ "error": {
            "code": "validation_failed", "message": "invalid",
            "fields": [{ "field": "item_id", "code": "members_differ", "message": "x" }]
        }}),
    );
    part(&trial).invoke_picked(0);
    trial.until(|trial| {
        part(trial).get_candidates().row_data(0).is_some_and(|row| {
            row.refusal
                .starts_with("Nesnenin üyeleri hedefin üyeleriyle")
        })
    });
    // The picker stays open and nothing is linked.
    assert!(part(&trial).get_picker_open());
    assert_eq!(
        trial
            .backend
            .asked(&format!("PUT /goals/{RUN}/links/{OTHER}")),
        0
    );
    assert_eq!(
        trial.backend.body("POST /access/preview"),
        json!({ "action": "goal_link", "goal_id": RUN, "item_id": OTHER })
    );
    // The other conditions are named too.
    trial.backend.reply(
        "POST /access/preview",
        422,
        json!({ "error": {
            "code": "validation_failed", "message": "invalid",
            "fields": [{ "field": "item_id", "code": "outside_goal", "message": "x" }]
        }}),
    );
    part(&trial).invoke_picked(0);
    trial.until(|trial| {
        part(trial).get_candidates().row_data(0).is_some_and(|row| {
            row.refusal == "Bu nesneyi hedefte olmayan biri görüyor, bağlanamaz."
        })
    });
}

fn linked_goal() -> Value {
    goal(
        RUN,
        "Kitap okumak",
        "2026-12-01",
        "2026-12-31",
        false,
        json!([
            link(TASK, "task", "Liste yap"),
            link(ROUTINE, "routine", "Her gün oku"),
            link(PAGE, "page", "Okuma notları"),
            link(OTHER, "task", "Kitap seç")
        ]),
    )
}

fn d9_v7_linking_warns_who_would_see_more_first() {
    let trial = linking();
    trial.backend.set(
        "POST /access/preview",
        json!({
            "items": [{
                "item_id": OTHER, "kind": "task", "title": "Kitap seç", "new_viewers": [MERT]
            }],
            "people": [{ "id": MERT, "display_name": "Mert" }]
        }),
    );
    trial
        .backend
        .set(&format!("PUT /goals/{RUN}/links/{OTHER}"), linked_goal());
    part(&trial).invoke_picked(0);
    trial.until(|trial| part(trial).get_warning());
    let people: Vec<String> = part(&trial)
        .get_warned_people()
        .iter()
        .map(|name| name.to_string())
        .collect();
    assert_eq!(people, ["Mert"]);
    assert_eq!(
        part(&trial).get_warned_objects().row_data(0).unwrap().title,
        "Kitap seç"
    );
    // Nothing is linked before it is confirmed; "Vazgeç" links nothing.
    assert_eq!(
        trial
            .backend
            .asked(&format!("PUT /goals/{RUN}/links/{OTHER}")),
        0
    );
    part(&trial).invoke_warning_cancelled();
    assert!(!part(&trial).get_warning());
    part(&trial).invoke_link_asked();
    trial.until(|trial| part(trial).get_picker_open());
    part(&trial).invoke_picked(0);
    trial.until(|trial| part(trial).get_warning());
    trial
        .backend
        .set(&format!("GET /goals/{RUN}"), linked_goal());
    part(&trial).invoke_warning_confirmed();
    trial.until(|trial| !part(trial).get_warning() && !part(trial).get_link_busy());
    assert_eq!(
        trial
            .backend
            .asked(&format!("PUT /goals/{RUN}/links/{OTHER}")),
        1
    );
    trial.until(|trial| part(trial).get_links().row_count() == 4);
    // Someone who only sees the goal links nothing and removes nothing.
    let trial = screen();
    open(&trial, RUN, "Kitap okumak", json!(["view"]));
    assert!(!part(&trial).get_editable());
}

fn d10_v9_who_waits_is_told_only_on_visible_objects() {
    let trial = screen();
    let mut waiting = goal(
        RUN,
        "Kitap okumak",
        "2026-12-01",
        "2026-12-31",
        false,
        json!([
            link(TASK, "task", "Liste yap"),
            link(ROUTINE, "routine", "Her gün oku")
        ]),
    );
    waiting["pending_access"] = json!([
        { "user_id": MERT, "item_id": TASK },
        { "user_id": DENIZ, "item_id": TASK },
        { "user_id": MERT, "item_id": HIDDEN }
    ]);
    trial.backend.set(&format!("GET /goals/{RUN}"), waiting);
    trial.backend.set(
        &format!("GET /items/{RUN}/members"),
        json!({
            "members": [{
                "user_id": MERT, "display_name": "Mert", "roles": ["member"], "via_goal": false
            }],
            "pending": [], "can_manage": false, "synced_with": []
        }),
    );
    open(&trial, RUN, "Kitap okumak", json!(["view", "edit"]));
    trial.until(|trial| {
        part(trial).get_links().row_data(0).is_some_and(|row| {
            row.waiting.row_count() == 2 && row.waiting.row_data(0).unwrap().initial == "M"
        })
    });
    let links: Vec<_> = part(&trial).get_links().iter().collect();
    // Only the two visible links are listed; the hidden one is not counted or named.
    assert_eq!(links.len(), 2);
    let waiters: Vec<String> = links[0]
        .waiting
        .iter()
        .map(|row| row.text.to_string())
        .collect();
    assert_eq!(
        waiters,
        [
            "Mert, \"Liste yap\" nesnesini göremiyor; sahibinin onayını bekliyor.",
            "Biri, \"Liste yap\" nesnesini göremiyor; sahibinin onayını bekliyor."
        ]
    );
    assert_eq!(links[1].waiting.row_count(), 0);
    assert_eq!(
        (links[0].share.as_str(), links[1].share.as_str()),
        ("Payı: %50", "Payı: %50")
    );
    // Removing a link takes it off at once.
    let unlinked = goal(
        RUN,
        "Kitap okumak",
        "2026-12-01",
        "2026-12-31",
        false,
        json!([link(TASK, "task", "Liste yap")]),
    );
    trial.backend.set(
        &format!("DELETE /goals/{RUN}/links/{ROUTINE}"),
        unlinked.clone(),
    );
    trial.backend.set(&format!("GET /goals/{RUN}"), unlinked);
    part(&trial).invoke_unlink(1);
    trial.until(|trial| part(trial).get_links().row_count() == 1 && !part(trial).get_link_busy());
    assert_eq!(
        trial
            .backend
            .asked(&format!("DELETE /goals/{RUN}/links/{ROUTINE}")),
        1
    );
}
