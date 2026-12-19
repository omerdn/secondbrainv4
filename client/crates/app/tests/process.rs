//! An object's process page (T8.6.10, PRD `S1`–`S3`, `T3`) against a fake server: its last line
//! in the detail and on the cards, and the way to the page.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start, start_signed_in};
use client_core::route::Screen;
use client_ui::detail::Detail;
use client_ui::tasks::Board;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const TASK: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const OTHER: &str = "0198f0a0-0000-7000-8000-0000000000a2";
const PAGE: &str = "0198f0a0-0000-7000-8000-0000000000e1";
const NOTEBOOK: &str = "0198f0a0-0000-7000-8000-0000000000e2";
const INBOX: &str = "0198f0a0-0000-7000-8000-0000000000c0";
const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn process_page() {
    if !crate::support::own_process() {
        return;
    }
    s3_the_last_line_shows_in_the_detail_and_opens_the_page();
    s1_the_first_note_makes_the_page_and_opens_it();
    s1_a_page_that_could_not_be_made_says_so();
    s1_who_may_only_read_cannot_make_one();
    s3_a_card_shows_its_last_line();
}

fn detail(trial: &Trial) -> Detail<'_> {
    trial.window.global::<Detail<'_>>()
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

fn served_page(latest: Value) -> Value {
    json!({
        "page": {
            "item": item(PAGE, "page", "Kitap oku"), "notebook_id": NOTEBOOK,
            "process_of_item_id": TASK, "placed_in": null
        },
        "latest": latest
    })
}

fn serve(trial: &Trial, permissions: Value) {
    trial.backend.set(
        &format!("GET /items/{TASK}"),
        item(TASK, "task", "Kitap oku"),
    );
    trial.backend.set(
        &format!("GET /access/items/{TASK}/explanation"),
        json!({ "permissions": permissions, "reasons": [{ "kind": "owner" }] }),
    );
}

fn opened(trial: &Rc<Trial>) {
    trial.navigator.open(Screen::Tasks);
    trial.navigator.show_detail(Uuid::parse_str(TASK).unwrap());
    trial.until(|trial| detail(trial).get_kind() == "task" && detail(trial).get_process_known());
}

fn on_the_page(trial: &Rc<Trial>) {
    trial.until(|trial| {
        let route = trial.navigator.current();
        route.screen == Screen::Notebooks && route.detail == Uuid::parse_str(PAGE).ok()
    });
}

fn s3_the_last_line_shows_in_the_detail_and_opens_the_page() {
    let trial = start_signed_in();
    serve(&trial, json!(["view", "edit"]));
    trial.backend.set(
        &format!("GET /items/{TASK}/process-page"),
        // The trial's day is 17.12.2026.
        served_page(json!({ "text": "Barre'da kaldım", "date": "2026-12-14" })),
    );
    opened(&trial);
    assert!(detail(&trial).get_has_process() && detail(&trial).get_process_exists());
    assert_eq!(
        detail(&trial).get_process_line(),
        "Barre'da kaldım · 3 gün önce"
    );
    assert!(trial.says("Barre'da kaldım · 3 gün önce"));
    assert!(trial.says("Süreç sayfasını aç"));
    detail(&trial).invoke_process();
    on_the_page(&trial);
    // It was there already: nothing is made.
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /items/{TASK}/process-page")),
        0
    );
}

fn s1_the_first_note_makes_the_page_and_opens_it() {
    let trial = start_signed_in();
    serve(&trial, json!(["view", "edit"]));
    // No page yet: the server answers 404, and no line shows.
    opened(&trial);
    assert!(!detail(&trial).get_process_exists());
    assert_eq!(detail(&trial).get_process_line(), "");
    assert!(trial.says("Süreç notu yaz"));
    trial.backend.set(
        &format!("POST /items/{TASK}/process-page"),
        served_page(Value::Null),
    );
    detail(&trial).invoke_process();
    on_the_page(&trial);
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /items/{TASK}/process-page")),
        1
    );
}

fn s1_a_page_that_could_not_be_made_says_so() {
    let trial = start_signed_in();
    serve(&trial, json!(["view", "edit"]));
    opened(&trial);
    trial
        .backend
        .refuse(&format!("POST /items/{TASK}/process-page"), 500, "internal");
    detail(&trial).invoke_process();
    trial.until(|trial| detail(trial).get_process_failed());
    assert!(!detail(&trial).get_process_busy());
    assert!(trial.says("Süreç sayfası açılamadı. Tekrar dene."));
    assert_eq!(trial.navigator.current().screen, Screen::Tasks);
}

fn s1_who_may_only_read_cannot_make_one() {
    let trial = start_signed_in();
    serve(&trial, json!(["view"]));
    opened(&trial);
    assert!(!detail(&trial).get_process_exists());
    assert!(!trial.says("Süreç notu yaz"));
    assert!(!trial.says("Süreç sayfası"));
}

fn s3_a_card_shows_its_last_line() {
    let trial = start();
    let card = |id: &str, title: &str| {
        json!({
            "task_id": id, "title": title, "start_date": null, "due_date": null,
            "subtasks_done": 0, "subtasks_total": 1
        })
    };
    trial.backend.set(
        "GET /board",
        json!({ "columns": [
            { "id": INBOX, "name": "Inbox", "is_inbox": true, "color": null,
              "cards": [card(TASK, "Kitap oku"), card(OTHER, "Fatura")] }
        ] }),
    );
    // Asked for once for every card on the board, in order; only one has a page. The board counts
    // days by the device's clock.
    let yesterday = (chrono::Local::now().date_naive() - chrono::Days::new(1)).to_string();
    trial.backend.set(
        &format!("GET /process-lines?ids={TASK}%2C{OTHER}"),
        json!([{ "item_id": TASK, "line": { "text": "Taslak hazır", "date": yesterday } }]),
    );
    sign_in(&trial);
    trial.navigator.open(Screen::Tasks);
    let board = || trial.window.global::<Board<'_>>();
    trial.until(|trial| {
        trial
            .window
            .global::<Board<'_>>()
            .get_columns()
            .row_data(0)
            .is_some_and(|column| {
                column
                    .cards
                    .row_data(0)
                    .is_some_and(|card| !card.line.is_empty())
            })
    });
    let cards: Vec<_> = board()
        .get_columns()
        .row_data(0)
        .unwrap()
        .cards
        .iter()
        .collect();
    assert_eq!(cards[0].line, "Taslak hazır · dün");
    assert_eq!(cards[1].line, "");
    // Every card makes room for one line.
    assert!(board().get_lined());
}
