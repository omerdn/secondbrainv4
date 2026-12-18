//! The tag strip, the app-wide filter and the Tags screen (T8.4.8, PRD `E1`–`E7`) against a fake
//! server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::Screen;
use client_ui::tags::{TagNote, TagProblem, Tags};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const READING: &str = "0198f0a0-0000-7000-8000-0000000000b1";
const SPORT: &str = "0198f0a0-0000-7000-8000-0000000000b2";
const HOME: &str = "0198f0a0-0000-7000-8000-0000000000b3";
const GONE: &str = "0198f0a0-0000-7000-8000-0000000000b9";
const TEAM: &str = "0198f0a0-0000-7000-8000-0000000000c1";
const BOOK: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const RUN: &str = "0198f0a0-0000-7000-8000-0000000000a2";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn tags() {
    if !crate::support::own_process() {
        return;
    }
    e3_personal_and_team_tags_are_told_apart();
    e6_e7_the_strip_filters_the_app_and_is_kept_on_the_device();
    e6_more_than_the_server_filters_by_is_refused();
    e6_a_partial_answer_is_told();
    e4_personal_tags_are_managed_on_the_screen();
    e5a_the_order_is_the_users_own();
    signing_out_turns_the_filter_off();
}

fn tags_of(trial: &Trial) -> Tags<'_> {
    trial.window.global::<Tags<'_>>()
}

fn tag(id: &str, name: &str, team: Option<&str>, color: Option<&str>) -> Value {
    json!({
        "id": id, "team_id": team, "name": name, "color": color,
        "created_at": "2026-12-17T08:00:00Z", "updated_at": "2026-12-17T08:00:00Z"
    })
}

fn three() -> Value {
    json!([
        tag(READING, "okuma", None, Some("#3b82f6")),
        tag(SPORT, "spor", None, None),
        tag(HOME, "ev", Some(TEAM), None),
    ])
}

fn serve(trial: &Trial) {
    trial.backend.set("GET /tags", three());
    trial.backend.set(
        "GET /teams",
        json!([{
            "id": TEAM, "name": "Ev halkı", "color": "#16a34a", "logo_url": null,
            "created_at": "2026-12-01T00:00:00Z", "role": "member"
        }]),
    );
}

/// The request for the objects of `ids`, as the server sees it.
fn tagged(ids: &[&str]) -> String {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    format!("GET /tags/item-ids?tag_ids={}", ids.join("%2C"))
}

fn id(text: &str) -> Uuid {
    Uuid::parse_str(text).unwrap()
}

fn signed_in_with_tags() -> Rc<Trial> {
    let trial = start();
    serve(&trial);
    sign_in(&trial);
    trial.until(|trial| tags_of(trial).get_rows().row_count() == 3);
    trial
}

fn e3_personal_and_team_tags_are_told_apart() {
    let trial = signed_in_with_tags();
    trial.until(|trial| tags_of(trial).get_rows().row_data(2).unwrap().team_name == "Ev halkı");
    let rows: Vec<_> = tags_of(&trial).get_rows().iter().collect();
    assert_eq!(rows[0].name, "okuma");
    assert!(!rows[0].team && rows[0].own);
    assert_eq!(rows[0].code, "#3b82f6");
    assert!(!rows[1].team && rows[1].code.is_empty());
    // A team's tag is filled with the team's color and managed in the team.
    assert!(rows[2].team && !rows[2].own);
    assert_eq!(rows[2].code, "#16a34a");
    // The strip shows every tag; nothing is filtered yet.
    assert!(trial.says("okuma etiketine göre süz"));
    assert!(!tags_of(&trial).get_filtering());
    assert!(!trial.filter.current().is_on());
}

fn e6_e7_the_strip_filters_the_app_and_is_kept_on_the_device() {
    let trial = start();
    serve(&trial);
    // Chosen on an earlier day; one of them has been deleted since.
    trial.preferences.update(|preferences| {
        preferences
            .selected_tags
            .insert(id(ADA), BTreeSet::from([id(READING), id(GONE)]));
    });
    trial.backend.set(
        &tagged(&[READING]),
        json!({ "item_ids": [BOOK], "truncated": false }),
    );
    sign_in(&trial);
    trial.until(|trial| trial.filter.current().kept.is_some());

    // `E7`: the deleted tag dropped out without a word.
    assert_eq!(
        trial.preferences.current().selected_tags.get(&id(ADA)),
        Some(&BTreeSet::from([id(READING)]))
    );
    assert!(tags_of(&trial).get_rows().row_data(0).unwrap().selected);
    assert!(tags_of(&trial).get_filtering());
    assert_eq!(tags_of(&trial).get_note(), TagNote::None);
    // `E6`: screens keep only the objects with a selected tag.
    let filter = trial.filter.current();
    assert!(filter.keeps(id(BOOK)));
    assert!(!filter.keeps(id(RUN)));

    // A second tag: objects with either of them (OR).
    trial.backend.set(
        &tagged(&[READING, SPORT]),
        json!({ "item_ids": [BOOK, RUN], "truncated": false }),
    );
    tags_of(&trial).invoke_toggle(SPORT.into());
    trial.until(|trial| trial.filter.current().keeps(id(RUN)));
    assert_eq!(
        trial.preferences.current().selected_tags.get(&id(ADA)),
        Some(&BTreeSet::from([id(READING), id(SPORT)]))
    );

    // One press clears it.
    trial.press("Temizle");
    trial.until(|trial| !trial.filter.current().is_on());
    assert!(!tags_of(&trial).get_filtering());
    assert_eq!(
        trial.preferences.current().selected_tags.get(&id(ADA)),
        None
    );
}

fn e6_more_than_the_server_filters_by_is_refused() {
    let trial = start();
    let many: Vec<Value> = (0..51)
        .map(|n| {
            tag(
                &Uuid::from_u128(0x0198_f0a0_0000_7000_8000_0000_0000_1000 + n).to_string(),
                &format!("e{n}"),
                None,
                None,
            )
        })
        .collect();
    trial.backend.set("GET /tags", json!(many));
    sign_in(&trial);
    trial.until(|trial| tags_of(trial).get_rows().row_count() == 51);
    let ids: Vec<String> = tags_of(&trial)
        .get_rows()
        .iter()
        .map(|row| row.id.to_string())
        .collect();
    for id in &ids[..50] {
        tags_of(&trial).invoke_toggle(id.as_str().into());
    }
    assert_eq!(tags_of(&trial).get_note(), TagNote::None);
    tags_of(&trial).invoke_toggle(ids[50].as_str().into());
    assert_eq!(tags_of(&trial).get_note(), TagNote::TooMany);
    assert!(trial.says("En çok 50 etiketle süzebilirsin. Önce birini bırak."));
    assert!(!tags_of(&trial).get_rows().row_data(50).unwrap().selected);
    assert_eq!(trial.filter.current().selected.len(), 50);
}

fn e6_a_partial_answer_is_told() {
    let trial = signed_in_with_tags();
    trial.backend.set(
        &tagged(&[SPORT]),
        json!({ "item_ids": [RUN], "truncated": true }),
    );
    tags_of(&trial).invoke_toggle(SPORT.into());
    trial.until(|trial| tags_of(trial).get_note() == TagNote::Truncated);
    assert!(trial.says("Çok fazla nesne var; yalnız ilk 5000 tanesi süzüldü."));

    // Without an answer the user is told, and nothing is hidden.
    trial
        .backend
        .refuse(&tagged(&[READING, SPORT]), 500, "internal");
    tags_of(&trial).invoke_toggle(READING.into());
    trial.until(|trial| tags_of(trial).get_note() == TagNote::Failed);
    assert!(trial.filter.current().keeps(id(BOOK)));
}

fn e4_personal_tags_are_managed_on_the_screen() {
    let trial = signed_in_with_tags();
    trial.navigator.open(Screen::Tags);
    // The team's name is read on its own and may come a moment later.
    trial.until(|trial| {
        trial.says("Etiket oluştur") && trial.says("Ev halkı · Takım ayarlarında yönetilir")
    });

    // A name that is taken is said on the field.
    trial.backend.refuse("POST /tags", 409, "conflict");
    tags_of(&trial).invoke_create("okuma".into(), "".into());
    trial.until(|trial| tags_of(trial).get_problem() == TagProblem::NameTaken);
    assert!(trial.says("Bu adda bir etiketin var."));

    // Created, the list is read again.
    trial
        .backend
        .set("POST /tags", tag(GONE, "yeni", None, Some("#ef4444")));
    let asked = trial.backend.asked("GET /tags");
    tags_of(&trial).invoke_create("yeni".into(), "#ef4444".into());
    trial.until(move |trial| {
        tags_of(trial).get_done() == 1 && trial.backend.asked("GET /tags") > asked
    });
    assert_eq!(tags_of(&trial).get_problem(), TagProblem::None);
    assert_eq!(trial.backend.asked("POST /tags"), 2);

    trial.backend.set(
        &format!("PATCH /tags/{SPORT}"),
        tag(SPORT, "koşu", None, None),
    );
    tags_of(&trial).invoke_update(SPORT.into(), " koşu ".into(), "".into());
    trial.until(|trial| tags_of(trial).get_done() == 2);

    trial
        .backend
        .reply(&format!("DELETE /tags/{SPORT}"), 204, Value::Null);
    tags_of(&trial).invoke_remove(SPORT.into());
    trial.until(|trial| tags_of(trial).get_done() == 3);
    assert_eq!(trial.backend.asked(&format!("DELETE /tags/{SPORT}")), 1);
}

fn e5a_the_order_is_the_users_own() {
    let trial = signed_in_with_tags();
    trial.backend.reply("PUT /tags/order", 204, Value::Null);
    let rows = tags_of(&trial).get_rows();
    assert!(rows.row_data(0).unwrap().first);
    assert!(rows.row_data(2).unwrap().last);
    // Up from the top does nothing; down moves it, and the server keeps the order.
    trial.backend.set(
        "GET /tags",
        json!([
            tag(SPORT, "spor", None, None),
            tag(READING, "okuma", None, Some("#3b82f6")),
            tag(HOME, "ev", Some(TEAM), None),
        ]),
    );
    tags_of(&trial).invoke_move(READING.into(), -1);
    tags_of(&trial).invoke_move(READING.into(), 1);
    trial.until(|trial| tags_of(trial).get_rows().row_data(0).unwrap().name == "spor");
    trial.until(|trial| trial.backend.asked("PUT /tags/order") == 1);
    trial.until(|trial| !tags_of(trial).get_busy());
}

fn signing_out_turns_the_filter_off() {
    let trial = signed_in_with_tags();
    trial.backend.set(
        &tagged(&[READING]),
        json!({ "item_ids": [BOOK], "truncated": false }),
    );
    tags_of(&trial).invoke_toggle(READING.into());
    trial.until(|trial| trial.filter.current().kept.is_some());
    trial.signing.session.sign_out();
    trial.until(|trial| {
        tags_of(trial).get_rows().row_count() == 0 && !trial.filter.current().is_on()
    });
    assert!(!tags_of(&trial).get_filtering());
    // The choice stays on the device for the next time.
    assert!(
        trial
            .preferences
            .current()
            .selected_tags
            .contains_key(&id(ADA))
    );
}
