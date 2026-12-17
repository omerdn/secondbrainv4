//! Creating a task and its detail (T8.5.2, PRD `G1`–`G4`, `D12`, `V7`, `UX2`) against a fake
//! server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::rc::Rc;

use client_core::route::Screen;
use client_ui::tasks::{NewTask, TaskDetail};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use support::{Trial, start_signed_in};
use uuid::Uuid;

const TASK: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const GOAL: &str = "0198f0a0-0000-7000-8000-0000000000b1";
const FIRST: &str = "0198f0a0-0000-7000-8000-0000000000d1";
const SECOND: &str = "0198f0a0-0000-7000-8000-0000000000d2";
const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const ZEYNEP: &str = "0198f0a0-0000-7000-8000-000000000002";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn tasks() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    g2_a_task_is_not_created_without_a_title_or_a_step();
    d12_v7_a_goal_with_others_is_linked_only_after_the_warning();
    a_goal_nobody_new_would_see_is_linked_without_a_question();
    v7_a_turned_down_warning_keeps_the_task();
    g3_g4_steps_are_checked_renamed_added_deleted_and_given();
    g1_dates_change_and_cannot_end_before_they_start();
}

fn new_task(trial: &Trial) -> NewTask<'_> {
    trial.window.global::<NewTask<'_>>()
}

fn part(trial: &Trial) -> TaskDetail<'_> {
    trial.window.global::<TaskDetail<'_>>()
}

fn item(id: &str, kind: &str, title: &str) -> Value {
    json!({
        "id": id, "kind": kind, "title": title, "description": null,
        "owner": { "type": "user", "user_id": ADA }, "team_visibility": null,
        "created_by": ADA, "created_at": "2026-12-17T08:00:00Z",
        "updated_at": "2026-12-17T08:00:00Z", "last_touched_at": "2026-12-17T08:00:00Z",
        "archived_at": null, "deleted_at": null
    })
}

fn step(id: &str, title: &str, done: bool, assignees: &[&str]) -> Value {
    json!({
        "id": id, "task_id": TASK, "title": title, "position": 0,
        "done_at": if done { json!("2026-12-17T09:00:00Z") } else { Value::Null },
        "done_by": null, "assignee_ids": assignees
    })
}

fn task_view(steps: Vec<Value>, due: Option<&str>) -> Value {
    json!({
        "item": item(TASK, "task", "Raporu bitir"), "start_date": "2026-12-10", "due_date": due,
        "subtasks": steps, "tags": [], "pages": [], "member_ids": [ADA]
    })
}

/// The address `client_core::task::open_goals` asks.
fn goals_request() -> String {
    let filter = r#"{"kinds":["goal"],"statuses":["open"]}"#;
    let encoded: String = filter
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("GET /items/filter?filter={encoded}&limit=200")
}

/// The task's detail, as it opens after it is created.
fn serve_detail(trial: &Trial, steps: Vec<Value>) {
    trial.backend.set(
        &format!("GET /items/{TASK}"),
        item(TASK, "task", "Raporu bitir"),
    );
    trial.backend.set(
        &format!("GET /access/items/{TASK}/explanation"),
        json!({ "permissions": ["view", "edit"], "reasons": [{ "kind": "owner" }] }),
    );
    trial
        .backend
        .set(&format!("GET /tasks/{TASK}"), task_view(steps, None));
    trial.backend.set(
        &format!("GET /items/{TASK}/members"),
        json!({
            "members": [
                { "user_id": ZEYNEP, "display_name": "zeynep", "roles": ["assignee"], "via_goal": false },
                { "user_id": ADA, "display_name": "ada", "roles": ["owner"], "via_goal": false }
            ],
            "pending": [], "can_manage": true, "synced_with": []
        }),
    );
}

/// The window open on its first step, with the server ready to create the task.
fn creating(goals: Value) -> Rc<Trial> {
    let trial = start_signed_in();
    trial.backend.set(&goals_request(), goals);
    trial.backend.set(
        "POST /tasks",
        task_view(vec![step(FIRST, "Taslak", false, &[])], None),
    );
    serve_detail(&trial, vec![step(FIRST, "Taslak", false, &[])]);
    trial.navigator.open(Screen::Tasks);
    trial.until(|trial| trial.says("Yeni görev"));
    trial.press("Yeni görev");
    trial.until(|trial| trial.says("İleri"));
    trial
}

/// Writes a title and one step, and goes to the plans.
fn to_the_plans(trial: &Rc<Trial>) {
    trial.fill("Başlık", "Raporu bitir");
    trial.press("İleri");
    trial.until(|trial| trial.says("Alt adım ekle"));
    trial.fill("Alt adım 1", "Taslak");
    trial.press("İleri");
    trial.until(|trial| trial.says("Hızlı bitiş:"));
}

fn opened(trial: &Trial) -> Option<Uuid> {
    trial.navigator.current().detail
}

fn g2_a_task_is_not_created_without_a_title_or_a_step() {
    let trial = creating(json!({ "items": [], "next_cursor": null }));
    // `UX2`: the reason is next to the field, and the window stays where it is.
    trial.press("İleri");
    trial.until(|trial| trial.problem("Başlık") == "Bu alan gerekli.");
    assert!(!trial.says("Alt adım ekle"));
    trial.fill("Başlık", "  Raporu bitir ");
    trial.press("İleri");
    trial.until(|trial| trial.says("Alt adım ekle"));
    // `G2`: a blank row is no step.
    trial.fill("Alt adım 1", "   ");
    trial.press("İleri");
    trial.until(|trial| trial.says("Görevi oluşturmak için en az bir alt adım ekle."));
    assert!(!trial.says("Hızlı bitiş:"));
    // Steps are written in order and can change places.
    trial.fill("Alt adım 1", "Taslak");
    assert!(!trial.says("Görevi oluşturmak için en az bir alt adım ekle."));
    trial.press("Alt adım ekle");
    trial.until(|trial| trial.says("Alt adım 2"));
    trial.fill("Alt adım 2", "Gönder");
    trial.press("Alt adım ekle");
    trial.until(|trial| trial.says("Alt adım 3"));
    trial.press("Alt adım 2 yukarı");
    trial.until(|trial| trial.value("Alt adım 1") == "Gönder");
    trial.press("İleri");
    trial.until(|trial| trial.says("Hızlı bitiş:"));
    // Nothing to link it to: said, not a list.
    assert!(trial.says("Bağlanabilecek süren bir hedefin yok."));
    trial.press("İleri");
    trial.until(|trial| trial.says("Oluştur"));
    trial.press("Oluştur");
    trial.until(|trial| opened(trial) == Some(Uuid::parse_str(TASK).unwrap()));
    assert_eq!(
        trial.backend.body("POST /tasks"),
        json!({
            "title": "Raporu bitir",
            "subtasks": [{ "title": "Gönder" }, { "title": "Taslak" }]
        })
    );
    assert!(trial.says("\"Raporu bitir\" oluşturuldu."));
    // The new task opens with its steps.
    trial.until(|trial| part(trial).get_shown() && part(trial).get_steps().row_count() == 1);
    assert!(!new_task(&trial).get_open());
}

fn goals() -> Value {
    json!({ "items": [item(GOAL, "goal", "Terfi")], "next_cursor": null })
}

/// Creates the task for the goal.
fn create_for_the_goal(trial: &Rc<Trial>) {
    to_the_plans(trial);
    trial.until(|trial| new_task(trial).get_goals().row_count() == 2);
    assert_eq!(
        new_task(trial).get_goals().row_data(1).unwrap().text,
        "Terfi"
    );
    new_task(trial).invoke_goal_chosen(1);
    trial.press("İleri");
    trial.until(|trial| trial.says("Oluştur"));
    trial.press("Oluştur");
}

fn warned(trial: &Trial) {
    trial.backend.set(
        "POST /access/preview",
        json!({
            "items": [{ "item_id": TASK, "kind": "task", "title": "Raporu bitir", "new_viewers": [ZEYNEP] }],
            "people": [{ "id": ZEYNEP, "display_name": "zeynep" }]
        }),
    );
}

fn d12_v7_a_goal_with_others_is_linked_only_after_the_warning() {
    let trial = creating(goals());
    warned(&trial);
    trial.backend.refuse(
        &format!("PUT /goals/{GOAL}/links/{TASK}"),
        422,
        "validation_failed",
    );
    create_for_the_goal(&trial);
    trial.until(|trial| trial.says("zeynep"));
    assert!(trial.says("Yeni erişim kazanacak kişiler:"));
    assert!(trial.says("Görev · Raporu bitir"));
    assert_eq!(
        trial.backend.body("POST /access/preview"),
        json!({ "action": "goal_link", "goal_id": GOAL, "item_id": TASK })
    );
    assert_eq!(
        trial
            .backend
            .asked(&format!("PUT /goals/{GOAL}/links/{TASK}")),
        0
    );
    // A link that fails leaves the task, and says so.
    trial.press("Bağla");
    trial.until(|trial| trial.says("Oluşturuldu, ama hedefe bağlanamadı."));
    assert_eq!(trial.backend.asked("POST /tasks"), 1);
    trial.until(|trial| opened(trial) == Some(Uuid::parse_str(TASK).unwrap()));
}

fn a_goal_nobody_new_would_see_is_linked_without_a_question() {
    let trial = creating(goals());
    trial
        .backend
        .set("POST /access/preview", json!({ "items": [], "people": [] }));
    trial
        .backend
        .reply(&format!("PUT /goals/{GOAL}/links/{TASK}"), 204, Value::Null);
    create_for_the_goal(&trial);
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("PUT /goals/{GOAL}/links/{TASK}"))
            == 1
    });
    trial.until(|trial| opened(trial) == Some(Uuid::parse_str(TASK).unwrap()));
    assert!(!trial.says("Yeni erişim kazanacak kişiler:"));
}

fn v7_a_turned_down_warning_keeps_the_task() {
    let trial = creating(goals());
    warned(&trial);
    create_for_the_goal(&trial);
    trial.until(|trial| trial.says("zeynep"));
    trial.press("Vazgeç");
    trial.until(|trial| trial.says("Oluşturuldu; hedefe bağlanmadı."));
    assert_eq!(
        trial
            .backend
            .asked(&format!("PUT /goals/{GOAL}/links/{TASK}")),
        0
    );
    trial.until(|trial| opened(trial) == Some(Uuid::parse_str(TASK).unwrap()));
}

/// The task's detail with its steps.
fn in_the_detail(steps: Vec<Value>) -> Rc<Trial> {
    let trial = start_signed_in();
    serve_detail(&trial, steps);
    trial.navigator.open(Screen::Tasks);
    trial.navigator.show_detail(Uuid::parse_str(TASK).unwrap());
    trial.until(|trial| part(trial).get_shown());
    trial
}

fn titles(trial: &Trial) -> Vec<String> {
    part(trial)
        .get_steps()
        .iter()
        .map(|row| row.title.to_string())
        .collect()
}

fn g3_g4_steps_are_checked_renamed_added_deleted_and_given() {
    let trial = in_the_detail(vec![step(FIRST, "Taslak", false, &[])]);
    assert_eq!(titles(&trial), ["Taslak"]);
    assert_eq!(part(&trial).get_progress(), "0/1 alt adım");

    // `G2`: the last step stays, and why is said next to it.
    trial.press("\"Taslak\" adımını sil");
    trial.until(|trial| trial.says("Görevde en az bir alt adım kalmalı."));
    assert_eq!(part(&trial).get_last_step(), 0);
    assert_eq!(
        trial
            .backend
            .asked(&format!("DELETE /tasks/{TASK}/subtasks/{FIRST}")),
        0
    );

    let two = vec![
        step(FIRST, "Taslak", false, &[]),
        step(SECOND, "Gönder", false, &[]),
    ];
    trial
        .backend
        .set(&format!("POST /tasks/{TASK}/subtasks"), two[1].clone());
    trial
        .backend
        .set(&format!("GET /tasks/{TASK}"), task_view(two, None));
    part(&trial).invoke_added(" Gönder ".into());
    trial.until(|trial| titles(trial) == ["Taslak", "Gönder"]);
    assert_eq!(
        trial.backend.body(&format!("POST /tasks/{TASK}/subtasks")),
        json!({ "title": "Gönder" })
    );
    assert_eq!(part(&trial).get_last_step(), -1);

    // Checking shows at once.
    trial
        .backend
        .hold(&format!("POST /tasks/{TASK}/subtasks/{FIRST}/complete"));
    trial.backend.set(
        &format!("POST /tasks/{TASK}/subtasks/{FIRST}/complete"),
        json!({}),
    );
    trial.press("Taslak");
    trial.until(|trial| part(trial).get_steps().row_data(0).unwrap().done);
    assert_eq!(part(&trial).get_progress(), "1/2 alt adım");
    trial.backend.set(
        &format!("GET /tasks/{TASK}"),
        task_view(
            vec![
                step(FIRST, "Taslak", true, &[]),
                step(SECOND, "Gönder", false, &[]),
            ],
            None,
        ),
    );
    trial
        .backend
        .release(&format!("POST /tasks/{TASK}/subtasks/{FIRST}/complete"));
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("POST /tasks/{TASK}/subtasks/{FIRST}/complete"))
            == 1
    });

    trial
        .backend
        .set(&format!("PATCH /tasks/{TASK}/subtasks/{SECOND}"), json!({}));
    trial
        .backend
        .hold(&format!("PATCH /tasks/{TASK}/subtasks/{SECOND}"));
    part(&trial).invoke_renamed(1, "Gönder ve bekle".into());
    trial.until(|trial| titles(trial)[1] == "Gönder ve bekle");
    // The same name again sends nothing more.
    part(&trial).invoke_renamed(1, "Gönder ve bekle".into());
    trial
        .backend
        .release(&format!("PATCH /tasks/{TASK}/subtasks/{SECOND}"));
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("PATCH /tasks/{TASK}/subtasks/{SECOND}"))
            == 1
    });
    assert_eq!(
        trial
            .backend
            .body(&format!("PATCH /tasks/{TASK}/subtasks/{SECOND}")),
        json!({ "title": "Gönder ve bekle" })
    );

    // `G4`: the task's members, the user first; the step says who it is given to.
    part(&trial).invoke_assign(1);
    let people: Vec<String> = part(&trial)
        .get_people()
        .iter()
        .map(|person| person.text.to_string())
        .collect();
    assert_eq!(people, ["ada", "zeynep"]);
    trial.backend.hold(&format!(
        "PUT /tasks/{TASK}/subtasks/{SECOND}/assignees/{ZEYNEP}"
    ));
    trial.backend.reply(
        &format!("PUT /tasks/{TASK}/subtasks/{SECOND}/assignees/{ZEYNEP}"),
        204,
        Value::Null,
    );
    part(&trial).invoke_assigned(1, true);
    trial.until(|trial| part(trial).get_steps().row_data(1).unwrap().assignees == "zeynep");
    assert!(part(&trial).get_people().row_data(1).unwrap().chosen);
    trial.backend.release(&format!(
        "PUT /tasks/{TASK}/subtasks/{SECOND}/assignees/{ZEYNEP}"
    ));
    trial.until(|trial| {
        trial.backend.asked(&format!(
            "PUT /tasks/{TASK}/subtasks/{SECOND}/assignees/{ZEYNEP}"
        )) == 1
    });

    // With two, one may go; a refusal puts it back and says so.
    trial.backend.refuse(
        &format!("DELETE /tasks/{TASK}/subtasks/{SECOND}"),
        403,
        "forbidden",
    );
    trial.press("\"Gönder\" adımını sil");
    trial.until(|trial| trial.says("Bunu yapma yetkin yok."));
    trial.until(|trial| titles(trial).len() == 2);
}

fn g1_dates_change_and_cannot_end_before_they_start() {
    let trial = in_the_detail(vec![step(FIRST, "Taslak", false, &[])]);
    let start = part(&trial).get_start();
    assert_eq!((start.year, start.month, start.day), (2026, 12, 10));
    let mut before = start.clone();
    before.day = 9;
    part(&trial).invoke_dates_edited(start.clone(), before);
    assert!(part(&trial).get_due_before_start());
    assert_eq!(trial.backend.asked(&format!("PATCH /tasks/{TASK}")), 0);

    let mut due = start.clone();
    due.day = 20;
    trial.backend.set(
        &format!("PATCH /tasks/{TASK}"),
        task_view(vec![], Some("2026-12-20")),
    );
    trial.backend.set(
        &format!("GET /tasks/{TASK}"),
        task_view(vec![step(FIRST, "Taslak", false, &[])], Some("2026-12-20")),
    );
    part(&trial).invoke_dates_edited(start, due);
    assert!(!part(&trial).get_due_before_start());
    trial.until(|trial| trial.backend.asked(&format!("PATCH /tasks/{TASK}")) == 1);
    // Only what changed is sent.
    assert_eq!(
        trial.backend.body(&format!("PATCH /tasks/{TASK}")),
        json!({ "due_date": "2026-12-20" })
    );
    trial.until(|trial| part(trial).get_due().day == 20);
}
