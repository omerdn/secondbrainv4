//! The Defterler screen (T8.6.9, PRD `Y3`, `Y6`–`Y9`, `V7`), against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::Screen;
use client_ui::notes::Notes;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const MERT: &str = "0198f0a0-0000-7000-8000-000000000002";
const MINE: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const SHARED: &str = "0198f0a0-0000-7000-8000-0000000000a2";
const MERTS: &str = "0198f0a0-0000-7000-8000-0000000000a3";
const PLAN: &str = "0198f0a0-0000-7000-8000-0000000000b1";
const IDEAS: &str = "0198f0a0-0000-7000-8000-0000000000b2";
const GUEST: &str = "0198f0a0-0000-7000-8000-0000000000b3";
const TASK: &str = "0198f0a0-0000-7000-8000-0000000000c1";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn notebooks() {
    if !crate::support::own_process() {
        return;
    }
    y6_y7_the_default_notebook_opens_and_the_last_page_is_remembered();
    y6_a_page_in_the_address_brings_its_notebook();
    y8_v7_moving_into_a_shared_notebook_says_who_gains_access_first();
    y8_a_placement_moves_without_asking();
    y3_an_older_version_is_read_and_restored();
    y9_the_bar_shows_links_and_people_and_a_link_opens_its_object();
}

fn notes(trial: &Trial) -> Notes<'_> {
    trial.window.global::<Notes<'_>>()
}

fn item(id: &str, kind: &str, title: &str, owner: &str) -> Value {
    json!({
        "id": id, "kind": kind, "title": title, "description": null,
        "owner": { "type": "user", "user_id": owner }, "team_visibility": null,
        "created_by": owner, "created_at": "2026-12-01T08:00:00Z",
        "updated_at": "2026-12-01T08:00:00Z", "last_touched_at": "2026-12-01T08:00:00Z",
        "archived_at": null, "deleted_at": null
    })
}

fn summary(id: &str, title: &str, owner: &str, default: bool, shared: bool) -> Value {
    json!({ "item": item(id, "notebook", title, owner), "is_default": default, "shared": shared })
}

fn page(id: &str, title: &str, notebook: &str, owner: &str, placed_in: Option<&str>) -> Value {
    json!({
        "item": item(id, "page", title, owner), "notebook_id": notebook,
        "process_of_item_id": null, "placed_in": placed_in
    })
}

fn explanation(permissions: &[&str]) -> Value {
    json!({ "permissions": permissions, "reasons": [] })
}

/// Ada with her default notebook, a shared one, and Mert's notebook she can see.
fn screen() -> Rc<Trial> {
    let trial = start();
    let backend = &trial.backend;
    backend.set(
        "GET /notebooks",
        json!([
            summary(MINE, "Defterim", ADA, true, false),
            summary(SHARED, "Ortak proje", ADA, false, true),
            summary(MERTS, "Mert'in defteri", MERT, false, true)
        ]),
    );
    backend.set(
        &format!("GET /notebooks/{MINE}"),
        json!({
            "item": item(MINE, "notebook", "Defterim", ADA), "is_default": true,
            "pages": [
                page(PLAN, "Haftalık plan", MINE, ADA, None),
                page(IDEAS, "Fikirler", MINE, ADA, None),
                page(GUEST, "Mert'in notu", MERTS, MERT, Some(MINE))
            ]
        }),
    );
    backend.set(
        &format!("GET /notebooks/{SHARED}"),
        json!({ "item": item(SHARED, "notebook", "Ortak proje", ADA), "is_default": false, "pages": [] }),
    );
    for (id, title, notebook, owner, placed) in [
        (PLAN, "Haftalık plan", MINE, ADA, None),
        (IDEAS, "Fikirler", MINE, ADA, None),
        (GUEST, "Mert'in notu", MERTS, MERT, Some(MINE)),
    ] {
        backend.set(
            &format!("GET /pages/{id}"),
            page(id, title, notebook, owner, placed),
        );
        let permissions: &[&str] = if owner == ADA {
            &["view", "edit", "share", "link", "delete"]
        } else {
            &["view", "edit"]
        };
        backend.set(
            &format!("GET /access/items/{id}/explanation"),
            explanation(permissions),
        );
        backend.set(&format!("GET /items/{id}/links"), json!([]));
        backend.set(
            &format!("GET /items/{id}/members"),
            json!({ "members": [], "pending": [], "can_manage": owner == ADA, "synced_with": [] }),
        );
    }
    sign_in(&trial);
    trial
}

fn titles(trial: &Trial) -> Vec<String> {
    notes(trial)
        .get_pages()
        .iter()
        .map(|row| row.title.to_string())
        .collect()
}

/// Opens the page at `index` of the list, as a press does, and waits until it is read.
fn open_page(trial: &Rc<Trial>, index: i32, title: &'static str) {
    notes(trial).invoke_choose_page(index);
    trial.until(move |trial| {
        notes(trial).get_page_title() == title && notes(trial).get_page_menu().row_count() > 0
    });
}

fn y6_y7_the_default_notebook_opens_and_the_last_page_is_remembered() {
    let trial = screen();
    trial.navigator.open(Screen::Notebooks);
    trial.until(|trial| titles(trial).len() == 3);
    assert_eq!(notes(&trial).get_notebook_title(), "Defterim");
    // `Y7`: a page shared with Ada shows in her default notebook.
    assert_eq!(
        titles(&trial),
        ["Haftalık plan", "Fikirler", "Mert'in notu"]
    );
    assert!(!notes(&trial).get_page_open());
    open_page(&trial, 1, "Fikirler");
    // The address names the page (`Y6`), and the page is shown on a narrow screen.
    assert_eq!(
        trial.navigator.current().detail,
        Uuid::parse_str(IDEAS).ok()
    );
    assert!(notes(&trial).get_reading());
    let me = Uuid::parse_str(ADA).unwrap();
    let opened = trial.preferences.current().notebooks.get(&me).copied();
    assert_eq!(
        opened.and_then(|opened| opened.page),
        Uuid::parse_str(IDEAS).ok()
    );
    // The switch lists the notebooks, then what can be done.
    let switcher: Vec<String> = notes(&trial)
        .get_switcher()
        .iter()
        .map(|entry| entry.text.to_string())
        .collect();
    assert_eq!(
        switcher,
        [
            "Defterim",
            "Ortak proje",
            "Mert'in defteri",
            "",
            "Yeni defter",
            "Defterin adını değiştir",
            "Paylaş"
        ]
    );
    notes(&trial).invoke_switched(1);
    trial.until(|trial| notes(trial).get_notebook_title() == "Ortak proje");
    assert!(!notes(&trial).get_page_open());
    assert_eq!(
        trial.navigator.current().detail,
        Uuid::parse_str(SHARED).ok()
    );
}

fn y6_a_page_in_the_address_brings_its_notebook() {
    let trial = screen();
    assert!(
        trial
            .navigator
            .follow(&format!("routune://notebooks/{PLAN}"))
    );
    trial.until(|trial| {
        notes(trial).get_page_title() == "Haftalık plan"
            && notes(trial).get_notebook_title() == "Defterim"
    });
    assert!(notes(&trial).get_reading());
    // Someone else's page that Ada cannot see reads as gone, with nothing of it shown (`V1`).
    let hidden = "0198f0a0-0000-7000-8000-0000000000ff";
    trial
        .backend
        .refuse(&format!("GET /pages/{hidden}"), 404, "not_found");
    trial.backend.refuse(
        &format!("GET /access/items/{hidden}/explanation"),
        404,
        "not_found",
    );
    trial
        .navigator
        .follow(&format!("routune://notebooks/{hidden}"));
    trial.until(|trial| notes(trial).get_page_gone());
    assert_eq!(notes(&trial).get_page_title(), "Adsız sayfa");
}

fn y8_v7_moving_into_a_shared_notebook_says_who_gains_access_first() {
    let trial = screen();
    trial.navigator.open(Screen::Notebooks);
    trial.until(|trial| titles(trial).len() == 3);
    open_page(&trial, 0, "Haftalık plan");
    notes(&trial).invoke_page_action(1);
    trial.until(|trial| notes(trial).get_moving());
    // Her own other notebook only: not where it is, not Mert's.
    let targets: Vec<String> = notes(&trial)
        .get_move_targets()
        .iter()
        .map(|row| row.title.to_string())
        .collect();
    assert_eq!(targets, ["Ortak proje"]);
    trial.backend.set(
        "POST /access/preview",
        json!({
            "items": [{ "item_id": PLAN, "kind": "page", "title": "Haftalık plan", "new_viewers": [MERT] }],
            "people": [{ "id": MERT, "display_name": "Mert" }]
        }),
    );
    notes(&trial).invoke_move_to(0);
    trial.until(|trial| notes(trial).get_warning());
    assert_eq!(
        trial.backend.body("POST /access/preview"),
        json!({ "action": "move_page", "page_id": PLAN, "notebook_id": SHARED })
    );
    let gaining: Vec<String> = notes(&trial)
        .get_gaining()
        .iter()
        .map(|name| name.to_string())
        .collect();
    assert_eq!(gaining, ["Mert"]);
    // Nothing moved before the answer.
    assert_eq!(
        trial.backend.asked(&format!("PUT /pages/{PLAN}/notebook")),
        0
    );
    trial
        .backend
        .reply(&format!("PUT /pages/{PLAN}/notebook"), 204, Value::Null);
    // As the server has it after the move.
    trial.backend.set(
        &format!("GET /pages/{PLAN}"),
        page(PLAN, "Haftalık plan", SHARED, ADA, None),
    );
    notes(&trial).invoke_confirm_move();
    trial.until(|trial| {
        !notes(trial).get_warning() && notes(trial).get_notebook_title() == "Ortak proje"
    });
    assert_eq!(
        trial.backend.body(&format!("PUT /pages/{PLAN}/notebook")),
        json!({ "notebook_id": SHARED })
    );
    trial.until(|trial| trial.says("Sayfa Ortak proje defterine taşındı."));
}

fn y8_a_placement_moves_without_asking() {
    let trial = screen();
    trial.navigator.open(Screen::Notebooks);
    trial.until(|trial| titles(trial).len() == 3);
    open_page(&trial, 2, "Mert'in notu");
    // Not hers to delete or rename: only moving and the versions.
    let menu: Vec<String> = notes(&trial)
        .get_page_menu()
        .iter()
        .map(|entry| entry.text.to_string())
        .collect();
    assert_eq!(menu, ["Yeniden adlandır", "Taşı", "Sürüm geçmişi"]);
    notes(&trial).invoke_page_action(1);
    trial.until(|trial| notes(trial).get_moving());
    // Only her notebooks nobody else sees: the shared one would show it to others.
    assert_eq!(notes(&trial).get_move_targets().row_count(), 0);
    assert_eq!(
        notes(&trial).get_move_hint(),
        "Sayfa yalnız senin için yer değiştirir; kimseye açılmaz."
    );
}

fn y3_an_older_version_is_read_and_restored() {
    let trial = screen();
    trial.navigator.open(Screen::Notebooks);
    trial.until(|trial| titles(trial).len() == 3);
    open_page(&trial, 0, "Haftalık plan");
    trial.backend.set(
        &format!("GET /pages/{PLAN}/versions"),
        json!([
            { "version": 2, "created_at": "2026-12-18T09:40:00Z", "preview": "Pazartesi: spor" },
            { "version": 1, "created_at": "2026-12-17T09:40:00Z", "preview": "Pazartesi" }
        ]),
    );
    trial.backend.set(
        &format!("GET /pages/{PLAN}/versions/1"),
        json!({ "version": 1, "created_at": "2026-12-17T09:40:00Z", "plain_text": "Pazartesi\nSalı", "state": "" }),
    );
    notes(&trial).invoke_page_action(2);
    trial.until(|trial| notes(trial).get_versions().row_count() == 2);
    assert!(notes(&trial).get_may_restore());
    let first = notes(&trial).get_versions().row_data(0).unwrap();
    assert_eq!(first.preview, "Pazartesi: spor");
    notes(&trial).invoke_choose_version(1);
    trial.until(|trial| notes(trial).get_version_text() == "Pazartesi\nSalı");
    trial.backend.set(
        &format!("POST /pages/{PLAN}/versions/1/restore"),
        json!({ "version": 3, "created_at": "2026-12-19T09:40:00Z", "preview": "Pazartesi" }),
    );
    notes(&trial).invoke_restore();
    trial.until(|trial| !notes(trial).get_listing_versions());
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /pages/{PLAN}/versions/1/restore")),
        1
    );
    trial.until(|trial| trial.says("Sayfa seçilen sürüme döndü."));
}

fn y9_the_bar_shows_links_and_people_and_a_link_opens_its_object() {
    let trial = screen();
    trial.backend.set(
        &format!("GET /items/{PLAN}/links"),
        json!([{
            "id": "0198f0a0-0000-7000-8000-0000000000d1", "direction": "outgoing",
            "item": item(TASK, "task", "Rapor yaz", ADA), "created_at": "2026-12-01T08:00:00Z"
        }]),
    );
    trial.backend.set(
        &format!("GET /items/{PLAN}/members"),
        json!({
            "members": [
                { "user_id": ADA, "display_name": "ada", "roles": ["owner"], "via_goal": false },
                { "user_id": MERT, "display_name": "Mert", "roles": ["editor"], "via_goal": false }
            ],
            "pending": [], "can_manage": true, "synced_with": []
        }),
    );
    trial.navigator.open(Screen::Notebooks);
    trial.until(|trial| titles(trial).len() == 3);
    open_page(&trial, 0, "Haftalık plan");
    trial.until(|trial| {
        notes(trial).get_links().row_count() == 1 && notes(trial).get_people().row_count() == 1
    });
    let chip = notes(&trial).get_links().row_data(0).unwrap();
    assert_eq!(
        (chip.kind.as_str(), chip.title.as_str()),
        ("Görev", "Rapor yaz")
    );
    let mert = notes(&trial).get_people().row_data(0).unwrap();
    assert_eq!((mert.name.as_str(), mert.here), ("Mert", false));
    // Mert opens the page on two devices, and Deniz through the notebook: once each.
    trial.notes.panel.present(vec![
        (Some(MERT.to_owned()), "Mert".to_owned()),
        (Some(MERT.to_owned()), "Mert".to_owned()),
        (Some(ADA.to_owned()), "ada".to_owned()),
        (Some("someone".to_owned()), "Deniz".to_owned()),
    ]);
    assert!(notes(&trial).get_people().row_data(0).unwrap().here);
    let present: Vec<String> = notes(&trial)
        .get_present()
        .iter()
        .map(|person| person.name.to_string())
        .collect();
    assert_eq!(present, ["Deniz"]);
    notes(&trial).invoke_open_link(0);
    trial.until(|trial| trial.navigator.current().screen == Screen::Tasks);
    assert_eq!(trial.navigator.current().detail, Uuid::parse_str(TASK).ok());
}
