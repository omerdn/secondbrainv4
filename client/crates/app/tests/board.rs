//! The personal task board (T8.5.1, PRD `G3a`, `G6`, `G6a`, `G7`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use crate::support::{Trial, sign_in, start};
use client_core::route::Screen;
use client_core::tags::Filter;
use client_ui::tasks::Board;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const INBOX: &str = "0198f0a0-0000-7000-8000-0000000000c0";
const DOING: &str = "0198f0a0-0000-7000-8000-0000000000c1";
const LATER: &str = "0198f0a0-0000-7000-8000-0000000000c2";
const REPORT: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const BILL: &str = "0198f0a0-0000-7000-8000-0000000000a2";
const RUN: &str = "0198f0a0-0000-7000-8000-0000000000a3";
const STEP_DONE: &str = "0198f0a0-0000-7000-8000-0000000000d1";
const STEP_OPEN: &str = "0198f0a0-0000-7000-8000-0000000000d2";
const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn board() {
    if !crate::support::own_process() {
        return;
    }
    g6_the_board_shows_its_columns_cards_and_late_ones();
    e6_the_tag_filter_and_the_quick_filters_hide_cards();
    g7_a_card_moves_by_dragging_and_by_the_menu();
    a_refused_move_puts_the_servers_order_back();
    g6a_columns_are_added_renamed_colored_moved_and_deleted();
    g3a_the_ring_completes_every_step_and_undo_takes_back_only_those();
    a_change_elsewhere_shows_live();
}

fn board_of(trial: &Trial) -> Board<'_> {
    trial.window.global::<Board<'_>>()
}

fn card(id: &str, title: &str, due: Option<&str>, done: i32, total: i32) -> Value {
    json!({
        "task_id": id, "title": title, "start_date": null, "due_date": due,
        "subtasks_done": done, "subtasks_total": total
    })
}

fn report(title: &str) -> Value {
    card(REPORT, title, Some("2020-01-01"), 1, 2)
}

fn bill() -> Value {
    card(BILL, "Fatura", None, 0, 1)
}

fn run() -> Value {
    card(RUN, "Koşu", Some("2099-01-01"), 3, 3)
}

/// The board with these cards in its three columns.
fn laid_out(inbox: Vec<Value>, doing: Vec<Value>, later: Vec<Value>) -> Value {
    json!({ "columns": [
        { "id": INBOX, "name": "Inbox", "is_inbox": true, "color": null, "cards": inbox },
        { "id": DOING, "name": "Yapılıyor", "is_inbox": false, "color": "#3b82f6", "cards": doing },
        { "id": LATER, "name": "Sonra", "is_inbox": false, "color": null, "cards": later },
    ] })
}

fn served(report_title: &str) -> Value {
    laid_out(vec![report(report_title), bill()], vec![run()], vec![])
}

/// Signed in with the board on the screen.
fn on_the_board() -> Rc<Trial> {
    let trial = start();
    trial.backend.set("GET /board", served("Rapor"));
    sign_in(&trial);
    trial.navigator.open(Screen::Tasks);
    trial.until(|trial| board_of(trial).get_columns().row_count() == 3);
    trial
}

/// The titles in each column, as drawn.
fn titles(trial: &Trial) -> Vec<Vec<String>> {
    board_of(trial)
        .get_columns()
        .iter()
        .map(|column| {
            column
                .cards
                .iter()
                .map(|card| card.title.to_string())
                .collect()
        })
        .collect()
}

fn g6_the_board_shows_its_columns_cards_and_late_ones() {
    let trial = on_the_board();
    let columns: Vec<_> = board_of(&trial).get_columns().iter().collect();
    // The inbox has its own name, first; a column shows its color.
    assert_eq!(columns[0].name, "Gelen kutusu");
    assert!(columns[0].inbox && !columns[1].inbox);
    assert_eq!(columns[1].code, "#3b82f6");
    assert_eq!(
        titles(&trial),
        [vec!["Rapor", "Fatura"], vec!["Koşu"], vec![]]
    );
    // A card says its steps and its day; a past day with a step open is late.
    let report = columns[0].cards.row_data(0).unwrap();
    assert_eq!(report.progress, "1/2 alt adım");
    assert!(report.late && report.dated);
    let bill = columns[0].cards.row_data(1).unwrap();
    assert_eq!(bill.due, "Tarih yok");
    assert!(!bill.dated);
    let run = columns[1].cards.row_data(0).unwrap();
    assert!(run.done && !run.late);
    assert_eq!(run.progress, "3/3 · tamam");
    assert_eq!(
        board_of(&trial).get_summary(),
        "3 görev · 1 tanesi geride kaldı"
    );
    assert_eq!(board_of(&trial).get_late(), 1);
    assert!(trial.says("Görevi aç: Fatura, 0/1 alt adım, Tarih yok"));
}

fn e6_the_tag_filter_and_the_quick_filters_hide_cards() {
    let trial = on_the_board();
    // `E6`: only the tagged task; the columns stay.
    let kept: HashSet<Uuid> = [Uuid::parse_str(RUN).unwrap()].into();
    trial.filter.set(Filter {
        selected: BTreeSet::from([Uuid::from_u128(7)]),
        kept: Some(Arc::new(kept)),
        truncated: false,
    });
    trial.until(|trial| titles(trial)[0].is_empty());
    assert_eq!(titles(&trial), [vec![], vec!["Koşu"], vec![]]);
    trial.filter.set(Filter::default());
    trial.until(|trial| titles(trial)[0].len() == 2);
    // "Dünden kalanlar": only the late one.
    board_of(&trial).invoke_choose_quick(3);
    assert_eq!(titles(&trial), [vec!["Rapor"], vec![], vec![]]);
    assert_eq!(board_of(&trial).get_quick(), 3);
    board_of(&trial).invoke_choose_quick(0);
    assert_eq!(titles(&trial)[0].len(), 2);
}

fn g7_a_card_moves_by_dragging_and_by_the_menu() {
    let trial = on_the_board();
    let after = laid_out(vec![report("Rapor")], vec![run()], vec![bill()]);
    trial
        .backend
        .set(&format!("PUT /board/tasks/{BILL}"), after.clone());
    trial.backend.set("GET /board", after);
    // Dragged: the pointer over the top of the third column, then let go.
    let place = 292.0 + 12.0;
    board_of(&trial).invoke_pointer(16.0 + place * 2.0 + 10.0, 68.0 + 4.0, 0.0, place);
    assert_eq!(board_of(&trial).get_drop_column(), 2);
    assert_eq!(board_of(&trial).get_drop_row(), 0);
    assert!(board_of(&trial).invoke_commit(0, 1));
    trial.until(|trial| titles(trial)[2] == ["Fatura"]);
    trial.until(|trial| trial.backend.asked(&format!("PUT /board/tasks/{BILL}")) == 1);

    // "Sütuna taşı" (M, or a screen reader's expand): to the top of another column.
    let trial = on_the_board();
    let after = laid_out(vec![bill()], vec![report("Rapor"), run()], vec![]);
    trial
        .backend
        .set(&format!("PUT /board/tasks/{REPORT}"), after.clone());
    trial.backend.set("GET /board", after);
    board_of(&trial).invoke_move_to(0, 0, 1);
    // The screen moves first; the request reaches the server a moment later.
    trial.until(|trial| {
        titles(trial)[1] == ["Rapor", "Koşu"]
            && trial.backend.asked(&format!("PUT /board/tasks/{REPORT}")) == 1
    });

    // Down one place in its column.
    let trial = on_the_board();
    let after = laid_out(vec![bill(), report("Rapor")], vec![run()], vec![]);
    trial
        .backend
        .set(&format!("PUT /board/tasks/{REPORT}"), after.clone());
    trial.backend.set("GET /board", after);
    board_of(&trial).invoke_step(0, 0, 1);
    // The screen moves first; the request reaches the server a moment later.
    trial.until(|trial| {
        titles(trial)[0] == ["Fatura", "Rapor"]
            && trial.backend.asked(&format!("PUT /board/tasks/{REPORT}")) == 1
    });
    // At the top, nothing more goes to the server.
    board_of(&trial).invoke_step(0, 0, -1);
    assert_eq!(trial.backend.asked(&format!("PUT /board/tasks/{BILL}")), 0);
}

fn a_refused_move_puts_the_servers_order_back() {
    let trial = on_the_board();
    trial
        .backend
        .refuse(&format!("PUT /board/tasks/{REPORT}"), 500, "internal");
    board_of(&trial).invoke_move_to(0, 0, 2);
    trial.until(|trial| board_of(trial).get_problem());
    trial.until(|trial| titles(trial)[2].is_empty());
    assert!(trial.says("Değişiklik kaydedilemedi. Tekrar dene."));
    assert_eq!(titles(&trial)[0], ["Rapor", "Fatura"]);
}

/// A board of these columns (id, name, color), the cards all in the inbox.
fn columns(list: &[(&str, &str, Option<&str>)]) -> Value {
    let columns: Vec<Value> = list
        .iter()
        .map(|(id, name, color)| {
            let inbox = *id == INBOX;
            json!({ "id": id, "name": name, "is_inbox": inbox, "color": color,
                    "cards": if inbox { vec![report("Rapor"), bill(), run()] } else { vec![] } })
        })
        .collect();
    json!({ "columns": columns })
}

fn names(trial: &Trial) -> Vec<String> {
    board_of(trial)
        .get_columns()
        .iter()
        .map(|column| column.name.to_string())
        .collect()
}

fn g6a_columns_are_added_renamed_colored_moved_and_deleted() {
    let trial = on_the_board();
    let new = "0198f0a0-0000-7000-8000-0000000000c3";
    let mut list = vec![
        (INBOX, "Inbox", None),
        (DOING, "Yapılıyor", Some("#3b82f6")),
        (LATER, "Sonra", None),
        (new, "Bitti", None),
    ];
    trial.backend.set("POST /board/columns", columns(&list));
    trial.backend.set("GET /board", columns(&list));
    board_of(&trial).invoke_add_column("  Bitti ".into());
    trial.until(|trial| names(trial).len() == 4);
    assert_eq!(names(&trial)[3], "Bitti");
    // Blank names are not sent.
    board_of(&trial).invoke_add_column("   ".into());
    assert_eq!(trial.backend.asked("POST /board/columns"), 1);

    list[1].1 = "Sürüyor";
    trial
        .backend
        .set(&format!("PATCH /board/columns/{DOING}"), json!({}));
    trial.backend.set("GET /board", columns(&list));
    board_of(&trial).invoke_rename(1, "Sürüyor".into());
    trial.until(|trial| {
        names(trial)[1] == "Sürüyor"
            && trial
                .backend
                .asked(&format!("PATCH /board/columns/{DOING}"))
                == 1
    });
    // The same name again sends nothing.
    board_of(&trial).invoke_rename(1, "Sürüyor ".into());
    assert_eq!(
        trial
            .backend
            .asked(&format!("PATCH /board/columns/{DOING}")),
        1
    );

    list[2].2 = Some("#ef4444");
    trial
        .backend
        .set(&format!("PATCH /board/columns/{LATER}"), json!({}));
    trial.backend.set("GET /board", columns(&list));
    board_of(&trial).invoke_paint(2, "#ef4444".into());
    trial.until(|trial| board_of(trial).get_columns().row_data(2).unwrap().code == "#ef4444");

    // One place left; the inbox stays first and cannot move.
    list.swap(1, 2);
    trial.backend.set("GET /board", columns(&list));
    board_of(&trial).invoke_shift(2, -1);
    trial.until(|trial| {
        names(trial)[1] == "Sonra"
            && trial
                .backend
                .asked(&format!("PATCH /board/columns/{LATER}"))
                == 2
    });
    assert_eq!(names(&trial)[0], "Gelen kutusu");
    board_of(&trial).invoke_shift(0, 1);
    board_of(&trial).invoke_shift(1, -1);
    assert_eq!(
        trial
            .backend
            .asked(&format!("PATCH /board/columns/{INBOX}")),
        0
    );
    assert_eq!(
        trial
            .backend
            .asked(&format!("PATCH /board/columns/{LATER}")),
        2
    );

    // Deleting asks first; the cards go to the inbox.
    let trial = on_the_board();
    trial
        .backend
        .reply(&format!("DELETE /board/columns/{DOING}"), 204, Value::Null);
    trial.press("Sütunu sil: Yapılıyor");
    trial.until(|trial| {
        trial.says("Yapılıyor sütunu silinsin mi? Kartları gelen kutusuna taşınır.")
    });
    assert_eq!(
        trial
            .backend
            .asked(&format!("DELETE /board/columns/{DOING}")),
        0
    );
    trial.backend.set(
        "GET /board",
        columns(&[(INBOX, "Inbox", None), (LATER, "Sonra", None)]),
    );
    trial.press("Sütunu sil");
    // The board as the server has it may come before the answer to the delete.
    trial.until(|trial| {
        names(trial).len() == 2
            && trial
                .backend
                .asked(&format!("DELETE /board/columns/{DOING}"))
                == 1
    });
    assert_eq!(
        trial
            .backend
            .asked(&format!("DELETE /board/columns/{DOING}")),
        1
    );
    // The question closes with the answer.
    assert!(trial.window.global::<Board<'_>>().get_columns().row_count() == 2);
    assert!(!trial.says("Sütunu sil"));
    assert!(titles(&trial)[0].contains(&"Koşu".to_owned()));
}

fn task(done_at: Option<&str>) -> Value {
    json!({
        "item": {
            "id": REPORT, "kind": "task", "title": "Rapor", "description": null,
            "owner": { "type": "user", "user_id": ADA }, "team_visibility": null,
            "created_by": ADA, "created_at": "2026-12-01T00:00:00Z",
            "updated_at": "2026-12-01T00:00:00Z", "last_touched_at": "2026-12-01T00:00:00Z",
            "archived_at": null, "deleted_at": null
        },
        "start_date": null, "due_date": null,
        "subtasks": [
            { "id": STEP_DONE, "task_id": REPORT, "title": "Taslak", "position": 0,
              "done_at": "2026-12-10T08:00:00Z", "done_by": ADA, "assignee_ids": [] },
            { "id": STEP_OPEN, "task_id": REPORT, "title": "Gönder", "position": 1,
              "done_at": done_at, "done_by": null, "assignee_ids": [] }
        ],
        "tags": [], "pages": [], "member_ids": [ADA]
    })
}

fn step_reply(done: bool) -> Value {
    json!({ "id": STEP_OPEN, "task_id": REPORT, "title": "Gönder", "position": 1,
            "done_at": if done { json!("2026-12-17T08:00:00Z") } else { Value::Null },
            "done_by": null, "assignee_ids": [] })
}

fn g3a_the_ring_completes_every_step_and_undo_takes_back_only_those() {
    let trial = on_the_board();
    let complete = |step: &str| format!("POST /tasks/{REPORT}/subtasks/{step}/complete");
    let reopen = |step: &str| format!("POST /tasks/{REPORT}/subtasks/{step}/reopen");
    trial
        .backend
        .set(&format!("GET /tasks/{REPORT}"), task(None));
    trial.backend.set(&complete(STEP_OPEN), step_reply(true));
    trial.backend.set(&reopen(STEP_OPEN), step_reply(false));
    trial.press("\"Rapor\" görevini tamamla");
    trial.until(|trial| trial.says("\"Rapor\" tamamlandı."));
    // Only the open step; the one done before is left alone.
    assert_eq!(trial.backend.asked(&complete(STEP_OPEN)), 1);
    assert_eq!(trial.backend.asked(&complete(STEP_DONE)), 0);
    trial.press("Geri al");
    let reopened = reopen(STEP_OPEN);
    trial.until(move |trial| trial.backend.asked(&reopened) == 1);
    assert_eq!(trial.backend.asked(&reopen(STEP_DONE)), 0);

    // Nothing left to complete is told, and nothing is sent.
    let trial = on_the_board();
    trial.backend.set(
        &format!("GET /tasks/{REPORT}"),
        task(Some("2026-12-11T08:00:00Z")),
    );
    board_of(&trial).invoke_complete(0, 0);
    trial.until(|trial| trial.says("\"Rapor\" zaten tamamlanmış."));
    assert_eq!(trial.backend.asked(&complete(STEP_OPEN)), 0);
}

fn a_change_elsewhere_shows_live() {
    let trial = on_the_board();
    trial.backend.set("GET /board", served("Rapor (son)"));
    trial
        .backend
        .event("item.changed", json!({ "id": REPORT, "kind": "task" }));
    trial.until(|trial| titles(trial)[0][0] == "Rapor (son)");
    // A card moved or a column added on another device.
    trial.backend.set(
        "GET /board",
        laid_out(vec![bill()], vec![report("Rapor (son)"), run()], vec![]),
    );
    trial.backend.event("board.changed", json!({}));
    trial.until(|trial| titles(trial)[1].len() == 2);
}
