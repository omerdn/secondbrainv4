//! An object's people and sharing (T8.4.6, PRD `V1`–`V13`, `UX5`, `UX12`, `UX13`) against a fake
//! server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, start_signed_in};
use client_core::route::Screen;
use client_ui::detail::Detail;
use client_ui::sharing::{Sharing, SharingNote, Warning};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, SharedString};
use uuid::Uuid;

const TASK: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const GOAL: &str = "0198f0a0-0000-7000-8000-0000000000a2";
const OTHER_GOAL: &str = "0198f0a0-0000-7000-8000-0000000000a3";
const PAGE: &str = "0198f0a0-0000-7000-8000-0000000000a4";
const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const GRACE: &str = "0198f0a0-0000-7000-8000-0000000000b2";
const BOB: &str = "0198f0a0-0000-7000-8000-0000000000b3";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn sharing_window() {
    if !crate::support::own_process() {
        return;
    }
    v11_the_window_shows_members_links_activity_and_why();
    v7_inviting_warns_before_anyone_sees_more();
    v7_nothing_to_warn_about_runs_at_once();
    v9_a_link_the_caller_cannot_see_is_not_named();
    what_may_be_done_comes_from_the_server();
    adr_0029_the_owner_hands_the_object_to_a_member();
    d8_a_refused_goal_link_says_why();
    links_and_members_are_taken_away();
    who_leaves_sees_it_no_more();
    v12_who_in_the_team_sees_a_team_object_is_chosen();
}

fn sharing(trial: &Trial) -> Sharing<'_> {
    trial.window.global::<Sharing<'_>>()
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

fn everything() -> Value {
    json!(["view", "edit", "share", "link", "manage", "delete"])
}

/// A task of Ada's that Grace is responsible for, linked to a goal.
fn serve(trial: &Trial, permissions: Value, can_manage: bool) {
    let backend = &trial.backend;
    backend.set(
        &format!("GET /items/{TASK}"),
        item(TASK, "task", "Kitap oku"),
    );
    backend.set(
        &format!("GET /items/{TASK}/members"),
        json!({
            "members": [
                { "user_id": ADA, "display_name": "ada", "roles": ["owner"], "via_goal": false },
                { "user_id": GRACE, "display_name": "grace", "roles": ["assignee"], "via_goal": false }
            ],
            "pending": [
                { "invitation_id": "0198f0a0-0000-7000-8000-0000000000c1", "user_id": "0198f0a0-0000-7000-8000-0000000000b4",
                  "display_name": "linus", "role": "watcher" }
            ],
            "can_manage": can_manage,
            "synced_with": []
        }),
    );
    backend.set(
        &format!("GET /items/{TASK}/links"),
        json!([{ "id": "0198f0a0-0000-7000-8000-0000000000d1", "direction": "outgoing",
            "item": item(GOAL, "goal", "Maraton"), "created_at": "2026-12-17T08:00:00Z" }]),
    );
    backend.set(
        &format!("GET /items/{TASK}/activity"),
        json!({ "items": [{
            "id": "0198f0a0-0000-7000-8000-0000000000e1", "actor_id": ADA, "item_id": TASK,
            "item_kind": "task", "item_title": "Kitap oku", "kind": "created",
            "related_item_id": null, "member_user_id": null, "member_role": null,
            "created_at": "2026-12-17T08:00:00Z", "reactions": []
        }], "next_cursor": null }),
    );
    backend.set(
        &format!("GET /access/items/{TASK}/explanation"),
        json!({ "permissions": permissions, "reasons": [{ "kind": "owner" }] }),
    );
    backend.set(
        "GET /friends",
        json!([
            { "user_id": GRACE, "display_name": "grace", "since": "2026-12-01T08:00:00Z" },
            { "user_id": BOB, "display_name": "bob", "since": "2026-12-01T08:00:00Z" }
        ]),
    );
    backend.set(
        "GET /items?state=active",
        json!([
            item(TASK, "task", "Kitap oku"),
            item(GOAL, "goal", "Maraton"),
            item(OTHER_GOAL, "goal", "Yüzme"),
            item(PAGE, "page", "Notlar")
        ]),
    );
}

/// From the task's detail, as the person icon does (`UX5`).
fn open(trial: &Rc<Trial>) {
    let id = Uuid::parse_str(TASK).unwrap();
    trial.navigator.open(Screen::Tasks);
    trial.navigator.show_detail(id);
    trial.until(|trial| trial.window.global::<Detail<'_>>().get_kind() == "task");
    trial.sharing.open(id);
    trial.until(|trial| sharing(trial).get_members().row_count() == 2);
    trial.until(|trial| !sharing(trial).get_loading());
}

fn texts(model: &slint::ModelRc<SharedString>) -> Vec<String> {
    model.iter().map(|text| text.to_string()).collect()
}

fn v11_the_window_shows_members_links_activity_and_why() {
    let trial = start_signed_in();
    serve(&trial, everything(), true);
    open(&trial);
    let model = sharing(&trial);
    assert_eq!(model.get_title(), "Kitap oku");
    assert!(trial.says("Kişiler ve paylaşım"));
    assert!(trial.says("ada (sen)"));
    assert!(trial.says("grace"));
    assert!(trial.says("Davet bekliyor · İzleyici"));
    assert!(trial.says("Maraton"));
    assert!(trial.says("Sen, Kitap oku nesnesini oluşturdu"));
    assert!(trial.says("Bu nesnenin sahibisin."));
    assert!(trial.says("Yönetme"));
    // Members and the invited are not offered again.
    let friends: Vec<String> = model
        .get_friends()
        .iter()
        .map(|f| f.text.to_string())
        .collect();
    assert_eq!(friends, ["bob"]);
    // A task links to goals only, and not to the one it has (`B1`, `D8`).
    let choices: Vec<String> = model
        .get_link_choices()
        .iter()
        .map(|choice| choice.text.to_string())
        .collect();
    assert_eq!(choices, ["Yüzme"]);
    assert_eq!(texts(&model.get_roles()), ["assignee", "watcher"]);
}

fn v7_inviting_warns_before_anyone_sees_more() {
    let trial = start_signed_in();
    serve(&trial, everything(), true);
    open(&trial);
    trial.backend.set(
        "POST /access/preview",
        json!({
            "items": [{ "item_id": PAGE, "kind": "page", "title": "Notlar", "new_viewers": [BOB] }],
            "people": [{ "id": BOB, "display_name": null }]
        }),
    );
    trial.backend.set(
        &format!("POST /items/{TASK}/invitations"),
        json!({ "id": "0198f0a0-0000-7000-8000-0000000000c2" }),
    );
    sharing(&trial).invoke_friend_toggled(0, true);
    assert!(sharing(&trial).get_friends().row_data(0).unwrap().chosen);
    sharing(&trial).invoke_invite(1);
    trial.until(|trial| sharing(trial).get_warning() == Warning::Shown);
    // The server does not name whom it is told about; the picker knew.
    assert_eq!(texts(&sharing(&trial).get_warned_people()), ["bob"]);
    assert!(trial.says("Sayfa · Notlar"));
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /items/{TASK}/invitations")),
        0
    );

    // Cancelled, nothing happens; asked again and confirmed, it does.
    sharing(&trial).invoke_warning_cancelled();
    assert_eq!(sharing(&trial).get_warning(), Warning::None);
    sharing(&trial).invoke_invite(1);
    trial.until(|trial| sharing(trial).get_warning() == Warning::Shown);
    sharing(&trial).invoke_warning_confirmed();
    trial.until(|trial| sharing(trial).get_warning() == Warning::None);
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /items/{TASK}/invitations")),
        1
    );
    assert_eq!(trial.backend.asked("POST /access/preview"), 2);
}

fn v7_nothing_to_warn_about_runs_at_once() {
    let trial = start_signed_in();
    serve(&trial, everything(), true);
    open(&trial);
    trial
        .backend
        .set("POST /access/preview", json!({ "items": [], "people": [] }));
    trial.backend.set(
        &format!("PUT /goals/{OTHER_GOAL}/links/{TASK}"),
        json!({ "id": OTHER_GOAL }),
    );
    sharing(&trial).invoke_link_to(0);
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("PUT /goals/{OTHER_GOAL}/links/{TASK}"))
            == 1
    });
    trial.until(|trial| sharing(trial).get_warning() == Warning::None);

    // When the server cannot say who would gain access, nothing happens until it can.
    trial
        .backend
        .refuse("POST /access/preview", 500, "internal");
    sharing(&trial).invoke_friend_toggled(0, true);
    sharing(&trial).invoke_invite(0);
    trial.until(|trial| sharing(trial).get_warning() == Warning::Failed);
    assert!(trial.says("Kimlerin erişeceği görülemedi."));
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /items/{TASK}/invitations")),
        0
    );
}

fn v9_a_link_the_caller_cannot_see_is_not_named() {
    let trial = start_signed_in();
    serve(&trial, json!(["view"]), false);
    trial
        .backend
        .set(&format!("GET /items/{TASK}/links"), json!([]));
    trial.backend.set(
        &format!("GET /access/items/{TASK}/explanation"),
        json!({ "permissions": ["view"],
            "reasons": [{ "kind": "linked", "item_id": "0198f0a0-0000-7000-8000-0000000000f9" }] }),
    );
    open(&trial);
    assert!(trial.says("Bağlı nesne yok."));
    assert!(trial.says("Bağlı olduğu bir nesneyi görebiliyorsun."));
}

fn what_may_be_done_comes_from_the_server() {
    let trial = start_signed_in();
    serve(&trial, json!(["view"]), false);
    trial.backend.set(
        &format!("GET /items/{TASK}"),
        Value::Object(item_fields(TASK)),
    );
    // The work session screen reads the friends once at sign-in (`W6`); the panel adds nothing.
    trial.until(|trial| trial.backend.asked("GET /friends") == 1);
    open(&trial);
    let model = sharing(&trial);
    assert!(!model.get_can_invite());
    assert!(!model.get_can_link());
    let members: Vec<(bool, bool)> = model
        .get_members()
        .iter()
        .map(|member| (member.removable, member.heir))
        .collect();
    // Only leaving is left; nobody can be made the owner by who does not own it.
    assert_eq!(members, [(false, false), (false, false)]);
    assert!(model.get_links().iter().all(|link| !link.removable));
    assert_eq!(trial.backend.asked("GET /friends"), 1);
}

// `json!` has no spread; the task with Grace as its owner.
fn item_fields(id: &str) -> serde_json::Map<String, Value> {
    let Value::Object(mut fields) = item(id, "task", "Kitap oku") else {
        unreachable!()
    };
    fields.insert("owner".into(), json!({ "type": "user", "user_id": GRACE }));
    fields
}

fn adr_0029_the_owner_hands_the_object_to_a_member() {
    let trial = start_signed_in();
    serve(&trial, everything(), true);
    open(&trial);
    let heirs: Vec<bool> = sharing(&trial)
        .get_members()
        .iter()
        .map(|m| m.heir)
        .collect();
    assert_eq!(heirs, [false, true]);
    sharing(&trial).invoke_make_owner(1);
    assert!(sharing(&trial).get_asking_transfer());
    assert_eq!(sharing(&trial).get_heir_name(), "grace");
    trial
        .backend
        .reply(&format!("PUT /items/{TASK}/owner"), 204, json!(null));
    sharing(&trial).invoke_transfer_confirmed();
    trial.until(|trial| !sharing(trial).get_asking_transfer());
    assert_eq!(trial.backend.asked(&format!("PUT /items/{TASK}/owner")), 1);
}

fn d8_a_refused_goal_link_says_why() {
    let trial = start_signed_in();
    serve(&trial, everything(), true);
    open(&trial);
    trial.backend.reply(
        "POST /access/preview",
        422,
        json!({ "error": { "code": "validation_failed", "message": "m",
            "fields": [{ "field": "item_id", "code": "not_goal_manager", "message": "m" }] } }),
    );
    sharing(&trial).invoke_link_to(0);
    trial.until(|trial| sharing(trial).get_note() == SharingNote::NotGoalManager);
    assert_eq!(sharing(&trial).get_warning(), Warning::None);
    assert!(trial.says("Bu hedefe yalnız sahibi ve sorumluları nesne bağlayabilir."));
}

fn links_and_members_are_taken_away() {
    let trial = start_signed_in();
    serve(&trial, everything(), true);
    open(&trial);
    let unlink = format!("DELETE /goals/{GOAL}/links/{TASK}");
    trial.backend.reply(&unlink, 204, json!(null));
    sharing(&trial).invoke_unlink(0);
    trial.until(move |trial| trial.backend.asked(&unlink) == 1);

    let remove = format!("DELETE /items/{TASK}/members/{GRACE}");
    trial.backend.reply(&remove, 204, json!(null));
    sharing(&trial).invoke_remove(1);
    trial.until(move |trial| trial.backend.asked(&remove) == 1);
    trial.until(|trial| !sharing(trial).get_busy());
    assert!(sharing(&trial).get_open());
}

fn who_leaves_sees_it_no_more() {
    let trial = start_signed_in();
    serve(&trial, json!(["view"]), false);
    open(&trial);
    let me: Vec<bool> = sharing(&trial)
        .get_members()
        .iter()
        .map(|m| m.you)
        .collect();
    assert_eq!(me, [true, false]);
    // Ada does not own it here: Grace does, so Ada may leave.
    trial.backend.set(
        &format!("GET /items/{TASK}/members"),
        json!({
            "members": [
                { "user_id": GRACE, "display_name": "grace", "roles": ["owner"], "via_goal": false },
                { "user_id": ADA, "display_name": "ada", "roles": ["watcher"], "via_goal": false }
            ],
            "pending": [], "can_manage": false, "synced_with": []
        }),
    );
    sharing(&trial).invoke_retry();
    trial.until(|trial| {
        sharing(trial)
            .get_members()
            .row_data(1)
            .is_some_and(|m| m.you)
    });
    assert!(sharing(&trial).get_members().row_data(1).unwrap().removable);
    assert!(trial.says("Ayrıl"));
    let leave = format!("DELETE /items/{TASK}/members/{ADA}");
    trial.backend.reply(&leave, 204, json!(null));
    sharing(&trial).invoke_remove(1);
    trial.until(|trial| !sharing(trial).get_open());
}

fn v12_who_in_the_team_sees_a_team_object_is_chosen() {
    const TEAM: &str = "0198f0a0-0000-7000-8000-0000000000f9";
    let trial = start_signed_in();
    serve(&trial, everything(), true);
    let mut task = item(TASK, "task", "Kitap oku");
    task["owner"] = json!({ "type": "team", "team_id": TEAM });
    task["team_visibility"] = json!("all");
    trial
        .backend
        .set(&format!("GET /items/{TASK}"), task.clone());
    open(&trial);
    trial.until(|trial| sharing(trial).get_visibility() == 0);
    assert!(sharing(&trial).get_can_set_visibility());
    assert!(trial.says("Takımda kim görür"));
    let put = format!("PUT /items/{TASK}/visibility");
    trial.backend.reply(&put, 204, json!(null));

    // Narrowing is done at once: nobody gains access.
    task["team_visibility"] = json!("assignees");
    trial
        .backend
        .set(&format!("GET /items/{TASK}"), task.clone());
    trial.press("Seçili kişiler");
    trial.until(move |trial| {
        trial
            .backend
            .asked(&format!("PUT /items/{TASK}/visibility"))
            == 1
    });
    assert_eq!(
        trial.backend.body(&put),
        json!({ "visibility": "assignees" })
    );
    assert_eq!(trial.backend.asked("POST /access/preview"), 0);
    trial.until(|trial| sharing(trial).get_visibility() == 1);

    // Widening says first who would see it (`V7`).
    trial.backend.set(
        "POST /access/preview",
        json!({
            "items": [{ "item_id": TASK, "kind": "task", "title": "Kitap oku", "new_viewers": [BOB] }],
            "people": [{ "id": BOB, "display_name": "bob" }]
        }),
    );
    trial.press("Tüm takım");
    trial.until(|trial| sharing(trial).get_warning() == Warning::Shown);
    assert_eq!(
        trial.backend.body("POST /access/preview"),
        json!({ "action": "set_visibility", "item_id": TASK, "visibility": "all" })
    );
    assert_eq!(texts(&sharing(&trial).get_warned_people()), ["bob"]);
    assert_eq!(trial.backend.asked(&put), 1);
    task["team_visibility"] = json!("all");
    trial.backend.set(&format!("GET /items/{TASK}"), task);
    trial.backend.reply(&put, 204, json!(null));
    sharing(&trial).invoke_warning_confirmed();
    trial.until(move |trial| {
        trial
            .backend
            .asked(&format!("PUT /items/{TASK}/visibility"))
            == 2
    });
    assert_eq!(trial.backend.body(&put), json!({ "visibility": "all" }));
    trial.until(|trial| sharing(trial).get_visibility() == 0);

    // A personal object has no team to choose in.
    let personal = start_signed_in();
    serve(&personal, everything(), true);
    open(&personal);
    assert_eq!(sharing(&personal).get_visibility(), -1);
    assert!(!personal.says("Takımda kim görür"));
}
