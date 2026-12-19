//! Goal templates (T8.7.7, PRD `ŞB1`–`ŞB3`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::{Route, Screen};
use client_ui::templates::{Day, TemplatesPage};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const MARATHON: &str = "0198f0a0-0000-7000-8000-0000000000f1";
const READING: &str = "0198f0a0-0000-7000-8000-0000000000f2";
const SPRING: &str = "0198f0a0-0000-7000-8000-0000000000f3";
const SYSTEM: &str = "0198f0a0-0000-7000-8000-0000000000f4";
const MERT: &str = "0198f0a0-0000-7000-8000-000000000002";
const DENIZ: &str = "0198f0a0-0000-7000-8000-000000000003";
const GOAL: &str = "0198f0a0-0000-7000-8000-0000000000f9";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn templates() {
    if !crate::support::own_process() {
        return;
    }
    sb3_the_gallery_keeps_shared_by_me_apart_from_shared_with_me();
    sb2_relative_dates_are_shown_before_creating();
    sb3_one_s_own_template_is_shared_with_chosen_friends();
    sb3_one_s_own_template_is_deleted_after_asking();
}

fn page(trial: &Trial) -> TemplatesPage<'_> {
    trial.window.global::<TemplatesPage<'_>>()
}

fn template(id: &str, title: &str, source: &str, visibility: &str, shared: &[&str]) -> Value {
    json!({
        "id": id, "kind": "goal", "title": title, "description": "Adım adım",
        "body": {
            "kind": "goal", "duration_days": 29,
            "tasks": [
                { "title": "Ayakkabı al", "subtasks": ["Dene"], "start_day": 0, "due_day": 3 }
            ],
            "routines": [{
                "title": "Koş", "rrule": "FREQ=DAILY", "daily_target": 1, "reminder_times": [],
                "completion_mode": "pool", "start_day": 2
            }],
            "trackers": [], "pages": []
        },
        "visibility": visibility, "source": source,
        "author": if source == "friend" { Some("Mert") } else { None },
        "shared_with": shared, "package": null
    })
}

fn gallery() -> Value {
    json!([
        template(SYSTEM, "Okuma alışkanlığı", "system", "public", &[]),
        template(MARATHON, "Maraton", "mine", "private", &[]),
        template(READING, "Kitap kulübü", "mine", "selected", &[MERT]),
        template(SPRING, "Bahar temizliği", "friend", "selected", &[])
    ])
}

fn on_templates() -> Rc<Trial> {
    let trial = start();
    trial.backend.set("GET /templates", gallery());
    trial
        .window
        .window()
        .set_size(slint::LogicalSize::new(900.0, 4000.0));
    sign_in(&trial);
    trial.navigator.open(Screen::Templates);
    trial.until(|trial| page(trial).get_groups().row_count() == 4);
    trial
}

fn sb3_the_gallery_keeps_shared_by_me_apart_from_shared_with_me() {
    let trial = on_templates();
    let groups: Vec<(String, Vec<String>)> = page(&trial)
        .get_groups()
        .iter()
        .map(|group| {
            (
                group.title.to_string(),
                group
                    .templates
                    .iter()
                    .map(|t| t.title.to_string())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        [
            (
                "Hazır şablonlar".into(),
                vec!["Okuma alışkanlığı".to_owned()]
            ),
            ("Şablonlarım".into(), vec!["Maraton".to_owned()]),
            ("Paylaştıklarım".into(), vec!["Kitap kulübü".to_owned()]),
            (
                "Benimle paylaşılanlar".into(),
                vec!["Bahar temizliği".to_owned()]
            )
        ]
    );
    let shared = page(&trial)
        .get_groups()
        .row_data(2)
        .unwrap()
        .templates
        .row_data(0)
        .unwrap();
    assert!(shared.mine);
    assert_eq!(shared.audience, "1 arkadaşınla paylaşılıyor");
    assert_eq!(shared.summary, "30 günlük hedef · 1 görev · 1 rutin");
    let friend = page(&trial)
        .get_groups()
        .row_data(3)
        .unwrap()
        .templates
        .row_data(0)
        .unwrap();
    assert!(!friend.mine);
    assert_eq!(friend.audience, "Mert paylaştı");
    // The search goes to the server.
    let found = "GET /templates?q=bahar";
    trial.backend.set(
        found,
        json!([template(
            SPRING,
            "Bahar temizliği",
            "friend",
            "selected",
            &[]
        )]),
    );
    page(&trial).invoke_searched(" bahar ".into());
    trial.until(move |trial| trial.backend.asked(found) == 1);
    trial.until(|trial| page(trial).get_groups().row_count() == 1);
}

fn sb2_relative_dates_are_shown_before_creating() {
    let trial = on_templates();
    page(&trial).invoke_use(MARATHON.into());
    assert_eq!(page(&trial).get_using(), MARATHON);
    assert_eq!(page(&trial).get_use_title(), "Maraton");
    assert!(page(&trial).get_use_dated());
    // It starts today unless another day is chosen; nothing is made yet.
    let planned = page(&trial).get_planned();
    assert_eq!(planned.row_count(), 3);
    assert_eq!(planned.row_data(0).unwrap().when, "17.12.2026 – 15.01.2027");
    page(&trial).set_use_start(Day {
        year: 2027,
        month: 1,
        day: 5,
    });
    page(&trial).set_use_title("Bahar maratonu".into());
    page(&trial).invoke_use_edited();
    let lines: Vec<(String, String, String)> = page(&trial)
        .get_planned()
        .iter()
        .map(|line| {
            (
                line.kind.to_string(),
                line.title.to_string(),
                line.when.to_string(),
            )
        })
        .collect();
    assert_eq!(
        lines,
        [
            (
                "Hedef".into(),
                "Bahar maratonu".into(),
                "05.01.2027 – 03.02.2027".into()
            ),
            (
                "Görev".into(),
                "Ayakkabı al".into(),
                "05.01.2027 – 08.01.2027".into()
            ),
            ("Rutin".into(), "Koş".into(), "07.01.2027 başlar".into())
        ]
    );
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /templates/{MARATHON}/use")),
        0
    );

    // A title is needed.
    page(&trial).set_use_title("  ".into());
    page(&trial).invoke_create();
    assert_eq!(page(&trial).get_use_title_error(), "Bir ad yaz.");
    page(&trial).set_use_title("Bahar maratonu".into());
    trial.backend.set(
        &format!("POST /templates/{MARATHON}/use"),
        json!({ "kind": "goal", "item_id": GOAL }),
    );
    page(&trial).invoke_create();
    let used = format!("POST /templates/{MARATHON}/use");
    trial.until(move |trial| trial.backend.asked(&used) == 1);
    assert_eq!(
        trial
            .backend
            .body(&format!("POST /templates/{MARATHON}/use")),
        json!({ "title": "Bahar maratonu", "timezone": "Europe/Istanbul", "start_date": "2027-01-05" })
    );
    // The new goal opens.
    trial.until(|trial| {
        trial.navigator.current()
            == Route {
                screen: Screen::Goals,
                detail: Some(Uuid::parse_str(GOAL).unwrap()),
            }
    });
}

fn sb3_one_s_own_template_is_shared_with_chosen_friends() {
    let trial = on_templates();
    trial.backend.set(
        "GET /friends",
        json!([
            { "user_id": MERT, "display_name": "Mert", "since": "2026-11-01T08:00:00Z" },
            { "user_id": DENIZ, "display_name": "Deniz", "since": "2026-11-02T08:00:00Z" }
        ]),
    );
    page(&trial).invoke_share(READING.into());
    assert_eq!(page(&trial).get_sharing(), READING);
    assert_eq!(page(&trial).get_audience(), 2);
    trial.until(|trial| page(trial).get_friends().row_count() == 2);
    let on: Vec<bool> = page(&trial).get_friends().iter().map(|f| f.on).collect();
    assert_eq!(on, [true, false]);
    // Chosen friends need one.
    page(&trial).invoke_friend_toggled(MERT.into());
    page(&trial).invoke_save_share();
    assert_eq!(page(&trial).get_share_error(), "En az bir arkadaş seç.");
    page(&trial).invoke_friend_toggled(DENIZ.into());
    assert_eq!(page(&trial).get_share_error(), "");
    let patch = format!("PATCH /templates/{READING}");
    trial.backend.set(
        &patch,
        template(READING, "Kitap kulübü", "mine", "selected", &[DENIZ]),
    );
    page(&trial).invoke_save_share();
    trial.until(move |trial| trial.backend.asked(&patch) == 1);
    assert_eq!(
        trial.backend.body(&format!("PATCH /templates/{READING}")),
        json!({ "visibility": "selected", "shared_with": [DENIZ] })
    );
    trial.until(|trial| page(trial).get_sharing().is_empty());
    trial.until(|trial| trial.backend.asked("GET /templates") >= 2);

    // All friends: nobody is listed.
    page(&trial).invoke_share(MARATHON.into());
    assert_eq!(page(&trial).get_audience(), 0);
    page(&trial).invoke_audience_chosen(1);
    let patch = format!("PATCH /templates/{MARATHON}");
    trial.backend.set(
        &patch,
        template(MARATHON, "Maraton", "mine", "friends", &[]),
    );
    page(&trial).invoke_save_share();
    trial.until(move |trial| trial.backend.asked(&patch) == 1);
    assert_eq!(
        trial.backend.body(&format!("PATCH /templates/{MARATHON}")),
        json!({ "visibility": "friends" })
    );
}

fn sb3_one_s_own_template_is_deleted_after_asking() {
    let trial = on_templates();
    let delete = format!("DELETE /templates/{MARATHON}");
    page(&trial).invoke_delete(MARATHON.into());
    let marathon = page(&trial)
        .get_groups()
        .row_data(1)
        .unwrap()
        .templates
        .row_data(0)
        .unwrap();
    assert!(marathon.confirming);
    assert_eq!(trial.backend.asked(&delete), 0);
    trial.backend.set(&delete, json!(null));
    trial.backend.set(
        "GET /templates",
        json!([template(
            SYSTEM,
            "Okuma alışkanlığı",
            "system",
            "public",
            &[]
        )]),
    );
    page(&trial).invoke_delete(MARATHON.into());
    trial.until(move |trial| trial.backend.asked(&delete) == 1);
    trial.until(|trial| page(trial).get_groups().row_count() == 1);
}
