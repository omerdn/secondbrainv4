//! The notification center (T8.7.2, PRD `BL1`–`BL4`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::{Route, Screen};
use client_ui::notifications::NotificationCenter;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const MERT: &str = "0198f0a0-0000-7000-8000-000000000002";
const INVITED: &str = "0198f0a0-0000-7000-8000-0000000000f1";
const REACTED: &str = "0198f0a0-0000-7000-8000-0000000000f2";
const TEAM_ASKED: &str = "0198f0a0-0000-7000-8000-0000000000f3";
const OWNED: &str = "0198f0a0-0000-7000-8000-0000000000f4";
const OLD: &str = "0198f0a0-0000-7000-8000-0000000000f5";
const INVITATION: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const GOAL: &str = "0198f0a0-0000-7000-8000-0000000000a2";
const TASK: &str = "0198f0a0-0000-7000-8000-0000000000a3";
const TEAM: &str = "0198f0a0-0000-7000-8000-0000000000a4";
const HOUSE: &str = "0198f0a0-0000-7000-8000-0000000000a5";

const UNREAD: &str = "GET /notifications?read=false";
const READ: &str = "GET /notifications?read=true";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn notifications() {
    if !crate::support::own_process() {
        return;
    }
    bl1_unread_ones_are_listed_and_pressing_one_opens_it();
    bl1_a_new_one_shows_while_the_screen_is_open();
    bl4_an_invitation_is_answered_and_states_its_answer();
    bl4_an_answer_the_server_refuses_is_told();
    bl1_what_can_no_longer_be_seen_is_not_shown();
    bl4_read_ones_are_under_their_own_tab();
    bl3_every_type_has_its_channels();
}

fn center(trial: &Trial) -> NotificationCenter<'_> {
    trial.window.global::<NotificationCenter<'_>>()
}

fn notification(id: &str, payload: Value, read: bool, at: &str) -> Value {
    json!({
        "id": id,
        "payload": payload,
        "read_at": if read { json!("2026-12-19T10:00:00Z") } else { json!(null) },
        "created_at": at
    })
}

fn invitation() -> Value {
    notification(
        INVITED,
        json!({ "type": "invitation", "invitation_id": INVITATION, "item_id": GOAL,
                "item_kind": "goal", "item_title": "Maraton", "from_user": MERT,
                "from_name": "Mert", "role": "editor" }),
        false,
        "2026-12-19T09:00:00Z",
    )
}

fn reaction() -> Value {
    notification(
        REACTED,
        json!({ "type": "reaction", "activity_id": OLD, "item_id": TASK, "item_kind": "task",
                "item_title": "Koşu", "from_user": MERT, "from_name": "Mert", "emoji": "🔥" }),
        false,
        "2026-12-19T08:00:00Z",
    )
}

fn team() -> Value {
    notification(
        TEAM_ASKED,
        json!({ "type": "team_invitation", "team_id": TEAM, "team_name": "Ev",
                "role": "member", "from_user": MERT, "from_name": "Mert" }),
        false,
        "2026-12-19T07:00:00Z",
    )
}

fn on_center(unread: Vec<Value>) -> Rc<Trial> {
    let trial = start();
    let count = unread.len();
    trial
        .backend
        .set(UNREAD, json!({ "notifications": unread, "unread": count }));
    sign_in(&trial);
    trial.navigator.open(Screen::Notifications);
    trial.until(move |trial| center(trial).get_rows().row_count() == count);
    trial
}

fn bl1_unread_ones_are_listed_and_pressing_one_opens_it() {
    let trial = on_center(vec![invitation(), reaction()]);
    assert!(trial.says("Okunmadı: Mert seni bir hedef için davet etti: \"Maraton\""));
    assert!(trial.says("Yeni · 2"));
    // The screen is built: the placeholder for later screens is gone.
    assert!(!trial.says("Bu bölüm sonraki sürümlerde gelecek."));
    // The server is slow to answer: the notification leaves the unread list before it does.
    trial
        .backend
        .hold(&format!("POST /notifications/{REACTED}/read"));
    trial.press("Okunmadı: Mert, \"Koşu\" tamamlamana 🔥 bıraktı");
    trial.until(|trial| {
        trial.navigator.current()
            == Route {
                screen: Screen::Tasks,
                detail: Some(Uuid::parse_str(TASK).unwrap()),
            }
    });
    trial.until(|trial| {
        center(trial).get_rows().row_count() == 1 && center(trial).get_unread() == 1
    });
    trial
        .backend
        .release(&format!("POST /notifications/{REACTED}/read"));
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("POST /notifications/{REACTED}/read"))
            == 1
    });
}

fn bl1_a_new_one_shows_while_the_screen_is_open() {
    let trial = on_center(vec![reaction()]);
    trial.backend.set(
        UNREAD,
        json!({ "notifications": [invitation(), reaction()], "unread": 2 }),
    );
    trial
        .backend
        .event("notification.new", json!({ "id": INVITED }));
    trial.until(|trial| center(trial).get_unread() == 2);
    assert!(trial.says("Yeni · 2"));
    assert!(trial.says("Okunmadı: Mert seni bir hedef için davet etti: \"Maraton\""));
}

fn bl4_an_invitation_is_answered_and_states_its_answer() {
    let trial = on_center(vec![invitation(), team()]);
    assert!(trial.says("Okunmadı: Mert seni \"Ev\" takımına üye olarak davet etti"));
    trial
        .backend
        .reply(&format!("POST /teams/{TEAM}/decline"), 204, json!(null));
    trial.backend.reply(
        &format!("POST /notifications/{TEAM_ASKED}/read"),
        200,
        team(),
    );
    trial.backend.set(
        UNREAD,
        json!({ "notifications": [invitation()], "unread": 1 }),
    );
    trial.press("Reddet: Mert seni \"Ev\" takımına üye olarak davet etti");
    trial.until(|trial| trial.says("Daveti reddettin."));
    // Answered here, it stays in sight although it is read now.
    assert!(trial.says("Mert seni \"Ev\" takımına üye olarak davet etti"));
    assert!(!trial.says("Reddet: Mert seni \"Ev\" takımına üye olarak davet etti"));
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("POST /notifications/{TEAM_ASKED}/read"))
            == 1
    });
    // Accepting a shared object opens it.
    trial.backend.reply(
        &format!("POST /invitations/{INVITATION}/accept"),
        200,
        json!({}),
    );
    trial.press("Kabul et: Mert seni bir hedef için davet etti: \"Maraton\"");
    trial.until(|trial| {
        trial.navigator.current()
            == Route {
                screen: Screen::Goals,
                detail: Some(Uuid::parse_str(GOAL).unwrap()),
            }
    });
    trial.navigator.open(Screen::Notifications);
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /invitations/{INVITATION}/accept")),
        1
    );
}

fn bl4_an_answer_the_server_refuses_is_told() {
    let trial = on_center(vec![invitation()]);
    trial.backend.refuse(
        &format!("POST /invitations/{INVITATION}/accept"),
        409,
        "conflict",
    );
    trial.press("Kabul et: Mert seni bir hedef için davet etti: \"Maraton\"");
    trial.until(|trial| trial.says("Yanıtlanamadı. Davet artık geçerli olmayabilir."));
    // The buttons stay, so it can be tried again.
    assert!(trial.says("Kabul et: Mert seni bir hedef için davet etti: \"Maraton\""));
    assert_eq!(
        trial.navigator.current(),
        Route::screen(Screen::Notifications)
    );
}

fn bl1_what_can_no_longer_be_seen_is_not_shown() {
    let owned = notification(
        OWNED,
        json!({ "type": "sharing_change", "change": "became_owner", "item_id": HOUSE,
                "item_title": "Ev işleri", "from_user": MERT, "from_name": "Mert" }),
        true,
        "2026-12-18T09:00:00Z",
    );
    let trial = on_center(vec![]);
    trial
        .backend
        .set(READ, json!({ "notifications": [owned], "unread": 0 }));
    trial.press("Okundu");
    trial.until(|trial| center(trial).get_rows().row_count() == 1);
    // The object is gone, or the user's access to it: the server says no more than 404.
    trial
        .backend
        .refuse(&format!("GET /items/{HOUSE}"), 404, "not_found");
    trial.press("Artık \"Ev işleri\" senin");
    trial.until(|trial| center(trial).get_gone());
    assert!(trial.says(
        "Bu bildirimin gösterdiği şey artık açılamıyor. Silinmiş olabilir ya da görme yetkin kalkmış olabilir."
    ));
    assert_eq!(
        trial.navigator.current(),
        Route::screen(Screen::Notifications)
    );
    // A read one is not read again.
    assert_eq!(
        trial
            .backend
            .asked(&format!("POST /notifications/{OWNED}/read")),
        0
    );
}

fn bl4_read_ones_are_under_their_own_tab() {
    let trial = on_center(vec![reaction()]);
    trial.backend.set(
        READ,
        json!({ "notifications": [notification(OLD, json!({ "type": "nudge", "from_user": MERT, "from_name": "Mert" }), true, "2026-12-17T09:00:00Z")], "unread": 1 }),
    );
    assert_eq!(trial.backend.asked(READ), 0);
    trial.press("Okundu");
    trial.until(|trial| trial.says("Mert seni dürttü 👋"));
    trial.press("Yeni · 1");
    trial.until(|trial| trial.says("Okunmadı: Mert, \"Koşu\" tamamlamana 🔥 bıraktı"));
    trial
        .backend
        .reply("POST /notifications/read-all", 204, json!(null));
    trial
        .backend
        .set(UNREAD, json!({ "notifications": [], "unread": 0 }));
    trial.press("Tümünü okundu işaretle");
    trial.until(|trial| trial.says("Bildirim yok"));
    assert_eq!(center(&trial).get_unread(), 0);
}

fn bl3_every_type_has_its_channels() {
    let trial = on_center(vec![]);
    trial.backend.set(
        "GET /notifications/preferences",
        json!([
            { "kind": "invitation", "channels": ["in_app", "email"], "default": true },
            { "kind": "nudge", "channels": ["in_app"], "default": true },
            { "kind": "something_new", "channels": ["in_app"], "default": true }
        ]),
    );
    trial.press("Tercihler");
    // A type this client does not know is left out.
    trial.until(|trial| center(trial).get_preferences().row_count() == 2);
    assert!(trial.says("Davetler: Anlık bildirim"));
    trial.backend.set(
        "PUT /notifications/preferences/nudge",
        json!({ "kind": "nudge", "channels": ["in_app", "push"], "default": false }),
    );
    trial.backend.set(
        "GET /notifications/preferences",
        json!([
            { "kind": "invitation", "channels": ["in_app", "email"], "default": true },
            { "kind": "nudge", "channels": ["in_app", "push"], "default": false }
        ]),
    );
    trial.press("Dürtmeler: Anlık bildirim");
    trial.until(|trial| {
        let preferences = center(trial).get_preferences();
        let nudge = preferences.row_data(1).unwrap();
        nudge.channels.row_data(1).unwrap().on
    });
    trial.until(|trial| trial.backend.asked("PUT /notifications/preferences/nudge") == 1);
    assert_eq!(
        trial.backend.body("PUT /notifications/preferences/nudge"),
        json!({ "channels": ["in_app", "push"] })
    );
    trial
        .backend
        .refuse("PUT /notifications/preferences/invitation", 500, "internal");
    trial.press("Davetler: E-posta");
    trial.until(|trial| center(trial).get_save_failed());
    assert!(trial.says("Kaydedilemedi. Tekrar dene."));
}
