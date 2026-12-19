//! The Takipler screen, the new tracker form and a tracker's detail (T8.5.7, PRD `K1`–`K5`, `T1`),
//! against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::Screen;
use client_ui::trackers::{NewTracker, TrackerDetail, Trackers};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const MERT: &str = "0198f0a0-0000-7000-8000-000000000002";
const BUDGET: &str = "0198f0a0-0000-7000-8000-0000000000c1";
const PAGES: &str = "0198f0a0-0000-7000-8000-0000000000c2";
const NEW: &str = "0198f0a0-0000-7000-8000-0000000000c3";
const MINE: &str = "0198f0a0-0000-7000-8000-0000000000d1";
const THEIRS: &str = "0198f0a0-0000-7000-8000-0000000000d2";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn trackers() {
    if !crate::support::own_process() {
        return;
    }
    k5_with_none_yet_the_presets_invite_the_first();
    k1_k2_cards_show_the_period_and_what_is_left();
    k5_t1_a_tracker_is_created_like_a_sentence();
    k1_t1_an_entry_keeps_every_digit();
    k4_entries_and_the_tracker_are_deleted_by_whom_they_belong_to();
    ak5_friends_values_are_shown_side_by_side();
}

fn list(trial: &Trial) -> Trackers<'_> {
    trial.window.global::<Trackers<'_>>()
}

fn form(trial: &Trial) -> NewTracker<'_> {
    trial.window.global::<NewTracker<'_>>()
}

fn part(trial: &Trial) -> TrackerDetail<'_> {
    trial.window.global::<TrackerDetail<'_>>()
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

fn tracker(
    id: &str,
    title: &str,
    unit: &str,
    target: &str,
    direction: &str,
    period: &str,
) -> Value {
    json!({
        "item": item(id, "tracker", title), "unit": unit, "target_value": target,
        "period": { "type": period }, "aggregation": "sum", "direction": direction,
        "owner_kind": "standalone",
        "created_at": "2026-12-01T08:00:00Z", "updated_at": "2026-12-01T08:00:00Z"
    })
}

fn summary(value: &str, target: &str, remaining: &str, over: &str) -> Value {
    json!({
        "today": "2026-12-17", "period_start": "2026-12-01", "period_end": "2026-12-31",
        "value": value, "target_value": target, "remaining": remaining, "exceeded_by": over,
        "over_limit": over != "0", "people": []
    })
}

fn entry(id: &str, user: &str, day: &str, value: &str, note: Option<&str>) -> Value {
    json!({
        "id": id, "tracker_item_id": BUDGET, "user_id": user, "value": value,
        "occurred_at": format!("{day}T08:00:00Z"), "local_date": day, "note": note,
        "created_at": format!("{day}T08:00:00Z")
    })
}

/// The address of the trackers list.
fn list_request() -> String {
    let filter = r#"{"kinds":["tracker"]}"#;
    let encoded: String = filter
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("GET /items/filter?filter={encoded}&limit=200")
}

fn history_request(id: &str) -> String {
    format!("GET /trackers/{id}/entries?from=2026-12-04&to=2026-12-17&limit=200")
}

/// Signed in with a budget under a limit and a book read page by page.
fn screen(listed: bool) -> Rc<Trial> {
    let trial = start();
    let items = if listed {
        json!([
            item(BUDGET, "tracker", "Bütçe"),
            item(PAGES, "tracker", "Kitap")
        ])
    } else {
        json!([])
    };
    trial.backend.set(
        &list_request(),
        json!({ "items": items, "next_cursor": null }),
    );
    trial.backend.set(
        &format!("GET /trackers/{BUDGET}"),
        tracker(BUDGET, "Bütçe", "TL", "1000", "limit", "month"),
    );
    trial.backend.set(
        &format!("GET /trackers/{BUDGET}/summary"),
        summary("1050.25", "1000", "0", "50.25"),
    );
    trial.backend.set(
        &format!("GET /trackers/{PAGES}"),
        tracker(PAGES, "Kitap", "sayfa", "20", "increase", "week"),
    );
    trial.backend.set(
        &format!("GET /trackers/{PAGES}/summary"),
        summary("12.5", "20", "7.5", "0"),
    );
    sign_in(&trial);
    trial
}

fn k5_with_none_yet_the_presets_invite_the_first() {
    let trial = screen(false);
    trial.navigator.open(Screen::Trackers);
    trial.until(|trial| !list(trial).get_loading() && list(trial).get_presets().row_count() == 5);
    assert!(!list(&trial).get_any());
    let names: Vec<String> = list(&trial)
        .get_presets()
        .iter()
        .map(|preset| preset.name.to_string())
        .collect();
    assert_eq!(
        names,
        [
            "Biriktir",
            "Sınırda kal",
            "Kaç kez yaptım",
            "Son değeri izle",
            "En iyi değerim"
        ]
    );
    assert!(trial.says("Ne takip etmek istersin?"));
}

fn k1_k2_cards_show_the_period_and_what_is_left() {
    let trial = screen(true);
    trial.navigator.open(Screen::Trackers);
    trial.until(|trial| {
        let rows = list(trial).get_rows();
        rows.row_count() == 2
            && rows
                .iter()
                .all(|row| row.measured && !row.sentence.is_empty())
    });
    let rows: Vec<_> = list(&trial).get_rows().iter().collect();
    assert_eq!(rows[0].title, "Bütçe");
    assert_eq!(rows[0].sentence, "Her ay en fazla 1000 TL");
    assert_eq!(rows[0].status, "1050,25 TL / 1000 TL kullanıldı");
    // `K2`: a limit says how far it went over.
    assert!(rows[0].over);
    assert_eq!(rows[0].note, "Sınır 50,25 TL aşıldı");
    assert_eq!(rows[0].preset, 1);
    assert!((rows[0].share - 1.0).abs() < f32::EPSILON);
    // A tracker that should rise says no "left"; decimals stay as they are.
    assert_eq!(rows[1].sentence, "Her hafta en az 20 sayfa");
    assert_eq!(rows[1].status, "12,5 sayfa / 20 sayfa");
    assert_eq!(rows[1].note, "");
    assert!((rows[1].share - 0.625).abs() < 1e-6);
    list(&trial).invoke_open(1);
    trial.until(|trial| trial.navigator.current().detail == Uuid::parse_str(PAGES).ok());
}

fn k5_t1_a_tracker_is_created_like_a_sentence() {
    let trial = screen(true);
    trial.navigator.open(Screen::Trackers);
    // "Kaç kez yaptım" counts, in "kez".
    form(&trial).set_preset(2);
    opened(&trial);
    assert_eq!(form(&trial).get_unit(), "kez");
    assert_eq!(form(&trial).get_preset(), 2);
    assert_eq!(form(&trial).get_compare(), "en az");
    assert_eq!(form(&trial).get_sentence(), "Her ay en az … kez");
    // Problems are said next to their field when "Oluştur" is pressed.
    form(&trial).invoke_create();
    assert_eq!(form(&trial).get_title_error(), "Bu alan gerekli.");
    assert_eq!(form(&trial).get_target_error(), "Bu alan gerekli.");
    form(&trial).invoke_edited("Spor".into(), "".into(), "kez".into(), "0".into());
    assert_eq!(form(&trial).get_title_error(), "");
    assert_eq!(form(&trial).get_target_error(), "Sıfırdan büyük olmalı.");
    form(&trial).invoke_edited("Spor".into(), "".into(), "kez".into(), "3,5".into());
    form(&trial).invoke_period_chosen(1);
    assert_eq!(form(&trial).get_sentence(), "Her hafta en az 3,5 kez");
    // "Gelişmiş" changes the direction; no preset is that any more.
    form(&trial).invoke_direction_chosen(1);
    assert_eq!(form(&trial).get_preset(), -1);
    assert_eq!(form(&trial).get_compare(), "en fazla");
    form(&trial).invoke_preset_chosen(2);
    trial.backend.reply(
        "POST /trackers",
        201,
        tracker(NEW, "Spor", "kez", "3.5", "increase", "week"),
    );
    form(&trial).invoke_create();
    trial.until(|trial| trial.navigator.current().detail == Uuid::parse_str(NEW).ok());
    assert!(!form(&trial).get_open());
    assert_eq!(
        trial.backend.body("POST /trackers"),
        json!({
            "title": "Spor", "unit": "kez", "target_value": "3.5",
            "period": { "type": "week" }, "aggregation": "count", "direction": "increase"
        })
    );
    // What was typed stays if saving fails.
    let trial = screen(true);
    trial.navigator.open(Screen::Trackers);
    form(&trial).set_preset(-1);
    opened(&trial);
    form(&trial).invoke_edited("Su".into(), "".into(), "bardak".into(), "8".into());
    trial.backend.refuse("POST /trackers", 500, "internal");
    form(&trial).invoke_create();
    trial.until(|trial| form(trial).get_failed() && !form(trial).get_busy());
    trial.until(|trial| trial.says("Kaydedilemedi. Tekrar dene."));
}

/// Opens the form as "Yeni takip" does, and waits until it has started.
fn opened(trial: &Rc<Trial>) {
    // The window is part of the screen: it is there once the screen is.
    trial.until(|trial| trial.says("Yeni takip"));
    form(trial).set_open(true);
    trial.until(|trial| form(trial).get_presets().row_count() == 5 && trial.says("Oluştur"));
}

/// Opens the budget in the detail panel; `permissions` are what the server allows.
fn open(trial: &Rc<Trial>, permissions: Value) {
    trial.backend.set(
        &format!("GET /items/{BUDGET}"),
        item(BUDGET, "tracker", "Bütçe"),
    );
    trial.backend.set(
        &format!("GET /access/items/{BUDGET}/explanation"),
        json!({ "permissions": permissions, "reasons": [{ "kind": "owner" }] }),
    );
    trial.navigator.open(Screen::Trackers);
    trial
        .navigator
        .show_detail(Uuid::parse_str(BUDGET).unwrap());
    trial.until(|trial| {
        part(trial).get_shown() && part(trial).get_measured() && part(trial).get_charted()
    });
}

fn serve_history(trial: &Trial) {
    trial.backend.set(
        &history_request(BUDGET),
        json!({
            "items": [
                entry(MINE, ADA, "2026-12-17", "0.1", Some("Kahve")),
                entry(THEIRS, MERT, "2026-12-15", "1050.15", None)
            ],
            "next_cursor": null
        }),
    );
}

fn k1_t1_an_entry_keeps_every_digit() {
    let trial = screen(true);
    serve_history(&trial);
    open(&trial, json!(["view", "edit"]));
    assert_eq!(part(&trial).get_period(), "01.12.2026 – 31.12.2026");
    assert_eq!(part(&trial).get_status(), "1050,25 TL / 1000 TL kullanıldı");
    assert_eq!(part(&trial).get_value_label(), "Değer (TL)");
    // `K3`: fourteen days, ending today.
    let bars: Vec<_> = part(&trial).get_bars().iter().collect();
    assert_eq!(bars.len(), 14);
    assert!(bars[13].given && bars[13].strong);
    assert_eq!(bars[13].label, "17.12.2026: 0,1 TL");
    assert!((bars[11].share - 1.0).abs() < f32::EPSILON);
    assert!(!bars[12].given);
    assert_eq!(bars[12].label, "16.12.2026: kayıt yok");
    let entries: Vec<_> = part(&trial).get_entries().iter().collect();
    assert_eq!(entries[0].amount, "0,1 TL");
    assert_eq!(entries[0].note, "Kahve");
    assert_eq!(entries[1].amount, "1050,15 TL");
    // Not a number: said next to the field, nothing is sent.
    part(&trial).invoke_entry_edited("abc".into(), "".into());
    part(&trial).invoke_add();
    assert_eq!(
        part(&trial).get_value_error(),
        "Geçerli bir sayı yaz (en fazla 4 ondalık)."
    );
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /trackers/{BUDGET}/entries")),
        0
    );
    // `T1`: the value goes as it was typed, with a dot.
    trial.backend.reply(
        &format!("POST /trackers/{BUDGET}/entries"),
        201,
        entry(NEW, ADA, "2026-12-17", "12.3456", Some("Market")),
    );
    part(&trial).set_value("12,3456".into());
    part(&trial).set_entry_note(" Market ".into());
    part(&trial).invoke_entry_edited("12,3456".into(), " Market ".into());
    assert_eq!(part(&trial).get_value_error(), "");
    part(&trial).invoke_add();
    trial.until(|trial| !part(trial).get_adding() && part(trial).get_value() == "");
    assert_eq!(
        trial
            .backend
            .body(&format!("POST /trackers/{BUDGET}/entries")),
        json!({ "value": "12.3456", "note": "Market" })
    );
    assert!(!part(&trial).get_add_failed());
    // `T3`: the note stays with the entry; it does not make a process page.
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /items/{BUDGET}/process-page")),
        0
    );
}

fn k4_entries_and_the_tracker_are_deleted_by_whom_they_belong_to() {
    // Not the owner: only one's own entry, and not the tracker.
    let trial = screen(true);
    serve_history(&trial);
    open(&trial, json!(["view", "edit"]));
    let entries: Vec<_> = part(&trial).get_entries().iter().collect();
    assert!(entries[0].deletable && !entries[1].deletable);
    assert!(!part(&trial).get_deletable());
    trial.backend.set(
        &format!("DELETE /trackers/{BUDGET}/entries/{MINE}"),
        Value::Null,
    );
    trial.backend.set(
        &history_request(BUDGET),
        json!({
            "items": [entry(THEIRS, MERT, "2026-12-15", "1050.15", None)],
            "next_cursor": null
        }),
    );
    part(&trial).set_confirming(0);
    part(&trial).invoke_remove(0);
    trial.until(|trial| part(trial).get_entries().row_count() == 1 && !part(trial).get_removing());
    assert_eq!(
        trial
            .backend
            .asked(&format!("DELETE /trackers/{BUDGET}/entries/{MINE}")),
        1
    );
    assert_eq!(part(&trial).get_confirming(), -1);
    // The owner deletes anyone's entry; the server has the last word.
    let trial = screen(true);
    serve_history(&trial);
    open(&trial, json!(["view", "edit", "delete"]));
    assert!(
        part(&trial)
            .get_entries()
            .iter()
            .all(|entry| entry.deletable)
    );
    assert!(part(&trial).get_deletable());
    trial.backend.refuse(
        &format!("DELETE /trackers/{BUDGET}/entries/{THEIRS}"),
        403,
        "forbidden",
    );
    part(&trial).invoke_remove(1);
    trial.until(|trial| part(trial).get_remove_problem() == "Yalnız sahibi silebilir.");
    // To the trash, and the panel closes.
    trial.backend.set(
        &format!("DELETE /items/{BUDGET}"),
        item(BUDGET, "tracker", "Bütçe"),
    );
    part(&trial).set_trashing(true);
    part(&trial).invoke_trash();
    trial.until(|trial| trial.navigator.current().detail.is_none());
    assert_eq!(trial.backend.asked(&format!("DELETE /items/{BUDGET}")), 1);
}

fn ak5_friends_values_are_shown_side_by_side() {
    let trial = screen(true);
    serve_history(&trial);
    let mut shared = summary("1050.25", "1000", "0", "50.25");
    shared["people"] = json!([
        { "user_id": MERT, "value": "800" },
        { "user_id": ADA, "value": "250.25" },
        { "user_id": THEIRS, "value": "1000" }
    ]);
    trial
        .backend
        .set(&format!("GET /trackers/{BUDGET}/summary"), shared);
    trial.backend.set(
        &format!("GET /items/{BUDGET}/members"),
        json!({
            "members": [
                { "user_id": ADA, "display_name": "ada", "roles": ["owner"], "via_goal": false },
                { "user_id": MERT, "display_name": "Mert", "roles": ["watcher"], "via_goal": false }
            ],
            "pending": [], "can_manage": true, "synced_with": []
        }),
    );
    open(&trial, json!(["view", "edit"]));
    trial.until(|trial| part(trial).get_people().row_count() == 3);
    let people: Vec<_> = part(&trial).get_people().iter().collect();
    // The user first, then the largest; someone who left keeps their value under another name.
    assert_eq!(people[0].name, "Sen");
    assert_eq!(people[0].amount, "250,25 TL");
    assert_eq!(people[1].name, "Eski üye");
    assert!((people[1].share - 1.0).abs() < f32::EPSILON);
    assert_eq!(people[2].name, "Mert");
    assert!((people[2].share - 0.8).abs() < 0.001);
    assert!(trial.says("Kişi bazında"));
    assert!(trial.says("Mert: 800 TL"));
}
