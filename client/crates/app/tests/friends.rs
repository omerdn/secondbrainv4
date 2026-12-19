//! The Arkadaşlar screen (T8.7.1, PRD `AK1`–`AK4`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::Screen;
use client_ui::friends::{Friends, NudgeNote, SendNote};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};

const MERT: &str = "0198f0a0-0000-7000-8000-000000000002";
const KAAN: &str = "0198f0a0-0000-7000-8000-000000000003";
const SELIN_ASKED: &str = "0198f0a0-0000-7000-8000-0000000000d1";
const KAAN_ASKS: &str = "0198f0a0-0000-7000-8000-0000000000d2";
const RUN: &str = "0198f0a0-0000-7000-8000-0000000000e1";
const DONE: &str = "0198f0a0-0000-7000-8000-0000000000e2";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn friends() {
    if !crate::support::own_process() {
        return;
    }
    ak1_every_list_is_shown_and_requests_are_answered();
    ak2_what_stands_before_a_request_is_said_before_sending();
    ak2_the_servers_refusals_and_the_cooldown_are_told();
    ak2_a_block_shows_at_once_in_every_list();
    ak3_the_nudge_limit_is_told();
    ak4_friends_completions_get_reactions();
}

fn friends_of(trial: &Trial) -> Friends<'_> {
    trial.window.global::<Friends<'_>>()
}

fn mert() -> Value {
    json!({ "user_id": MERT, "display_name": "Mert", "since": "2026-12-01T09:00:00Z" })
}

fn serve(trial: &Trial) {
    trial.backend.set("GET /friends", json!([mert()]));
    trial.backend.set(
        "GET /friend-requests/incoming",
        json!([{ "id": KAAN_ASKS, "from_user": KAAN, "from_name": "Kaan",
                 "created_at": "2026-12-18T09:00:00Z" }]),
    );
    trial.backend.set(
        "GET /friend-requests/outgoing",
        json!([{ "id": SELIN_ASKED, "to": "selin", "created_at": "2026-12-18T09:00:00Z" }]),
    );
    trial.backend.set("GET /blocks", json!([]));
    trial.backend.set(
        "GET /activity?limit=50",
        json!({ "items": [{
            "id": RUN, "actor_id": MERT, "item_id": DONE, "item_kind": "task",
            "item_title": "Koşu", "kind": "completed", "related_item_id": null,
            "member_user_id": null, "member_role": null,
            "created_at": "2026-12-19T07:00:00Z",
            "reactions": [{ "emoji": "🔥", "count": 2, "mine": true }]
        }], "next_cursor": null }),
    );
}

fn on_friends() -> Rc<Trial> {
    let trial = start();
    serve(&trial);
    sign_in(&trial);
    trial.navigator.open(Screen::Friends);
    trial.until(|trial| {
        let model = friends_of(trial);
        model.get_friends().row_count() == 1
            && model.get_incoming().row_count() == 1
            && model.get_outgoing().row_count() == 1
            && model.get_activity().row_count() == 1
    });
    trial
}

fn ak1_every_list_is_shown_and_requests_are_answered() {
    let trial = on_friends();
    assert!(trial.says("Kaan seninle arkadaş olmak istiyor."));
    // The screen is built: the placeholder for later screens is gone.
    assert!(!trial.says("Bu bölüm sonraki sürümlerde gelecek."));
    assert!(trial.says("Mert profilini aç"));
    assert!(trial.says("01.12.2026 tarihinden beri arkadaş"));
    assert!(trial.says("selin"));
    assert!(trial.says("Bekliyor"));
    trial.backend.set(
        &format!("POST /friend-requests/{KAAN_ASKS}/accept"),
        json!({ "user_id": KAAN, "display_name": "Kaan", "since": "2026-12-19T09:00:00Z" }),
    );
    trial.backend.set(
        "GET /friends",
        json!([mert(), { "user_id": KAAN, "display_name": "Kaan", "since": "2026-12-19T09:00:00Z" }]),
    );
    trial
        .backend
        .set("GET /friend-requests/incoming", json!([]));
    trial.press("Kaan isteğini kabul et");
    trial.until(|trial| {
        friends_of(trial).get_friends().row_count() == 2
            && friends_of(trial).get_incoming().row_count() == 0
    });
    trial.backend.reply(
        &format!("DELETE /friend-requests/{SELIN_ASKED}"),
        204,
        json!(null),
    );
    trial
        .backend
        .set("GET /friend-requests/outgoing", json!([]));
    trial.press("selin isteğini geri çek");
    // Accepting Kaan's request may already have read the outgoing list anew: wait for the
    // withdrawal itself.
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("DELETE /friend-requests/{SELIN_ASKED}"))
            == 1
    });
    trial.until(|trial| friends_of(trial).get_outgoing().row_count() == 0);
}

fn ak2_what_stands_before_a_request_is_said_before_sending() {
    let trial = on_friends();
    for (name, note, says) in [
        ("ADA", SendNote::Oneself, "Bu senin kullanıcı adın."),
        ("mert", SendNote::Friends, "Bu kişiyle zaten arkadaşsınız."),
        (
            "Selin",
            SendNote::Waiting,
            "Bu kişiye gönderdiğin istek yanıt bekliyor.",
        ),
    ] {
        trial.fill("Kullanıcı adı", name);
        trial.press("İstek gönder");
        trial.until(move |trial| friends_of(trial).get_send_note() == note);
        assert_eq!(trial.problem("Kullanıcı adı"), says);
    }
    assert_eq!(trial.backend.asked("POST /friend-requests"), 0);
}

fn ak2_the_servers_refusals_and_the_cooldown_are_told() {
    let trial = on_friends();
    trial
        .backend
        .refuse("POST /friend-requests", 409, "conflict");
    trial.fill("Kullanıcı adı", "zeynep");
    trial.press("İstek gönder");
    trial.until(|trial| friends_of(trial).get_send_note() == SendNote::Cooling);
    assert!(trial.problem("Kullanıcı adı").contains("30 gün"));
    // Typing again takes the old word away.
    trial.fill("Kullanıcı adı", "zeyne");
    trial.until(|trial| friends_of(trial).get_send_note() == SendNote::None);
    trial
        .backend
        .refuse("POST /friend-requests", 429, "rate_limited");
    trial.press("İstek gönder");
    trial.until(|trial| friends_of(trial).get_send_note() == SendNote::TooMany);
    assert!(trial.problem("Kullanıcı adı").contains("günde en çok 20"));
    trial.backend.set(
        "POST /friend-requests",
        json!({ "id": SELIN_ASKED, "to": "zeyne", "created_at": "2026-12-19T09:00:00Z" }),
    );
    trial.press("İstek gönder");
    trial.until(|trial| friends_of(trial).get_send_note() == SendNote::Sent);
    assert!(trial.says("İstek gönderildi."));
    assert_eq!(trial.value("Kullanıcı adı"), "");
    assert_eq!(
        trial.backend.body("POST /friend-requests"),
        json!({ "username": "zeyne" })
    );
}

fn ak2_a_block_shows_at_once_in_every_list() {
    let trial = on_friends();
    // The server is slow to answer: the lists change before it does.
    trial.backend.hold(&format!("PUT /blocks/{KAAN}"));
    trial.press("Kaan kişisini engelle");
    trial.until(|trial| {
        let model = friends_of(trial);
        model.get_incoming().row_count() == 0 && model.get_blocked().row_count() == 1
    });
    assert!(trial.says("Kaan engelini kaldır"));
    trial.backend.release(&format!("PUT /blocks/{KAAN}"));
}

fn ak3_the_nudge_limit_is_told() {
    let trial = on_friends();
    trial.press("Mert profilini aç");
    trial.until(|trial| trial.says("Bir arkadaşını günde bir kez dürtebilirsin."));
    trial
        .backend
        .refuse(&format!("POST /friends/{MERT}/nudges"), 429, "rate_limited");
    trial.press("Mert kişisini dürt");
    trial.until(|trial| friends_of(trial).get_nudge_note() == NudgeNote::Today);
    assert!(trial.says("Bugün zaten dürttün; yarın tekrar deneyebilirsin."));
}

fn ak4_friends_completions_get_reactions() {
    let trial = on_friends();
    assert!(trial.says("Mert, \"Koşu\" tamamladı"));
    let row = friends_of(&trial).get_activity().row_data(0).unwrap();
    let fire = row
        .reactions
        .iter()
        .find(|chip| chip.emoji == "🔥")
        .unwrap();
    assert!(fire.mine && fire.count == 2);
    // One's own reaction is taken back; another is given.
    trial
        .backend
        .set(&format!("DELETE /activity/{RUN}/reaction"), json!([]));
    trial.press("\"Koşu\" için 🔥 tepkisi");
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("DELETE /activity/{RUN}/reaction"))
            == 1
    });
    trial.backend.set(
        &format!("PUT /activity/{RUN}/reaction"),
        json!([{ "emoji": "🎉", "count": 1, "mine": true }]),
    );
    trial.press("\"Koşu\" için 🎉 tepkisi");
    trial.until(|trial| {
        trial
            .backend
            .asked(&format!("PUT /activity/{RUN}/reaction"))
            == 1
    });
    assert_eq!(
        trial.backend.body(&format!("PUT /activity/{RUN}/reaction")),
        json!({ "emoji": "🎉" })
    );
}
