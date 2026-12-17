//! The detail of an object (T8.4.7, PRD `UX3`–`UX5`, `V10`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::rc::Rc;

use client_core::route::Screen;
use client_testing::ui;
use client_ui::detail::{Detail, DetailNote};
use client_ui::sharing::Sharing;
use serde_json::{Value, json};
use slint::ComponentHandle;
use slint::platform::Key;
use support::{Trial, start_signed_in};
use uuid::Uuid;

const TASK: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn detail_panel() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    ux3_an_address_opens_the_panel_over_its_screen();
    ux3_unsaved_changes_are_asked_about_and_saved();
    who_may_not_edit_only_reads();
    v10_losing_access_closes_the_panel_and_forgets_it();
    ux5_the_person_icon_opens_the_people();
}

fn detail(trial: &Trial) -> Detail<'_> {
    trial.window.global::<Detail<'_>>()
}

fn task(title: &str, description: Option<&str>) -> Value {
    json!({
        "id": TASK, "kind": "task", "title": title, "description": description,
        "owner": { "type": "user", "user_id": ADA }, "team_visibility": null,
        "created_by": ADA, "created_at": "2026-12-17T08:00:00Z",
        "updated_at": "2026-12-17T08:00:00Z", "last_touched_at": "2026-12-17T08:00:00Z",
        "archived_at": null, "deleted_at": null
    })
}

fn serve(trial: &Trial, permissions: Value) {
    trial
        .backend
        .set(&format!("GET /items/{TASK}"), task("Kitap oku", None));
    trial.backend.set(
        &format!("GET /access/items/{TASK}/explanation"),
        json!({ "permissions": permissions, "reasons": [{ "kind": "owner" }] }),
    );
}

fn opened(trial: &Rc<Trial>) {
    trial.navigator.open(Screen::Tasks);
    trial.navigator.show_detail(Uuid::parse_str(TASK).unwrap());
    trial.until(|trial| detail(trial).get_kind() == "task");
}

fn ux3_an_address_opens_the_panel_over_its_screen() {
    let trial = start_signed_in();
    serve(&trial, json!(["view", "edit"]));
    assert!(trial.navigator.follow(&format!("routune://tasks/{TASK}")));
    trial.until(|trial| detail(trial).get_heading() == "Kitap oku");
    // The module's screen stays behind it.
    assert_eq!(trial.navigator.current().screen, Screen::Tasks);
    assert!(trial.says("Kitap oku"));
    assert!(trial.says("Kişiler ve paylaşım"));
    // The detail's own channel is followed while it is open.
    assert!(trial.backend.asked(&format!("GET /items/{TASK}")) >= 1);
}

fn ux3_unsaved_changes_are_asked_about_and_saved() {
    let trial = start_signed_in();
    serve(&trial, json!(["view", "edit"]));
    opened(&trial);
    detail(&trial).set_title("Kitap oku: Suç ve Ceza".into());
    detail(&trial).invoke_edited("Kitap oku: Suç ve Ceza".into(), "".into());
    assert!(detail(&trial).get_dirty());

    // Closing asks; "Düzenlemeye dön" keeps everything.
    ui::press(&trial.window, Key::Escape);
    trial.until(|trial| trial.says("Kaydetmeden kapat"));
    trial.press("Düzenlemeye dön");
    trial.until(|trial| !trial.says("Kaydetmeden kapat"));
    assert!(trial.navigator.current().detail.is_some());
    assert_eq!(detail(&trial).get_title(), "Kitap oku: Suç ve Ceza");

    trial.backend.set(
        &format!("PATCH /items/{TASK}"),
        task("Kitap oku: Suç ve Ceza", None),
    );
    detail(&trial).invoke_save();
    trial.until(|trial| detail(trial).get_note() == DetailNote::Saved);
    assert!(!detail(&trial).get_dirty());
    assert_eq!(detail(&trial).get_heading(), "Kitap oku: Suç ve Ceza");

    // Saved, it closes without asking.
    ui::press(&trial.window, Key::Escape);
    trial.until(|trial| trial.navigator.current().detail.is_none());

    // Changed again and closed without saving: what is typed goes.
    opened(&trial);
    detail(&trial).set_title("Başka".into());
    detail(&trial).invoke_edited("Başka".into(), "".into());
    ui::press(&trial.window, Key::Escape);
    trial.until(|trial| trial.says("Kaydetmeden kapat"));
    trial.press("Kaydetmeden kapat");
    trial.until(|trial| trial.navigator.current().detail.is_none());
    assert!(!detail(&trial).get_dirty());
    assert_eq!(trial.backend.asked(&format!("PATCH /items/{TASK}")), 1);
}

fn who_may_not_edit_only_reads() {
    let trial = start_signed_in();
    serve(&trial, json!(["view"]));
    opened(&trial);
    assert!(!detail(&trial).get_editable());
    assert!(!trial.says("Kaydet"));
}

fn v10_losing_access_closes_the_panel_and_forgets_it() {
    let trial = start_signed_in();
    serve(&trial, json!(["view", "edit"]));
    opened(&trial);
    detail(&trial).set_title("Yarım kalan".into());
    detail(&trial).invoke_edited("Yarım kalan".into(), "".into());
    trial.backend.frame(json!({
        "type": "unsubscribed", "channel": format!("item:{TASK}"), "reason": "access_revoked"
    }));
    trial.until(|trial| trial.navigator.current().detail.is_none());
    // Nothing of it is left, and nothing was asked.
    assert_eq!(detail(&trial).get_title(), "");
    assert_eq!(detail(&trial).get_heading(), "");
    assert_eq!(detail(&trial).get_kind(), "");
    assert!(!detail(&trial).get_dirty());
    assert!(!trial.says("Kaydetmeden kapat"));
    assert!(!trial.says("Yarım kalan"));
}

fn ux5_the_person_icon_opens_the_people() {
    let trial = start_signed_in();
    serve(&trial, json!(["view", "edit"]));
    opened(&trial);
    trial.press("Kişiler ve paylaşım");
    trial.until(|trial| trial.window.global::<Sharing<'_>>().get_open());
    // Closing the detail closes its people, too.
    trial.navigator.close_detail();
    trial.until(|trial| !trial.window.global::<Sharing<'_>>().get_open());
}
