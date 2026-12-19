//! The archive, the trash and saved views (T8.7.8, PRD `N4`, `F1`–`F3`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start, start_signed_in};
use client_core::route::Screen;
use client_ui::collections::{ShelfPage, ViewsPage};
use client_ui::shell::Navigation;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const BOX: &str = "0198f0a0-0000-7000-8000-0000000000c1";
const OLD: &str = "0198f0a0-0000-7000-8000-0000000000c2";
const VIEW: &str = "0198f0a0-0000-7000-8000-0000000000c9";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn collections() {
    if !crate::support::own_process() {
        return;
    }
    n4_an_archived_item_comes_back();
    n4_the_trash_counts_down_and_restores();
    n4_deleting_for_good_needs_the_word_typed();
    f1_f2_a_filter_is_saved_and_opens_with_the_same_filters();
    f2_a_view_is_pinned_changed_and_deleted();
}

fn shelf(trial: &Trial) -> ShelfPage<'_> {
    trial.window.global::<ShelfPage<'_>>()
}

fn views(trial: &Trial) -> ViewsPage<'_> {
    trial.window.global::<ViewsPage<'_>>()
}

fn item(id: &str, title: &str, archived: Option<&str>, deleted: Option<&str>) -> Value {
    json!({
        "id": id, "kind": "task", "title": title, "description": null,
        "owner": { "type": "user", "user_id": ADA }, "team_visibility": null,
        "created_by": ADA, "created_at": "2026-12-01T08:00:00Z",
        "updated_at": "2026-12-01T08:00:00Z", "last_touched_at": "2026-12-01T08:00:00Z",
        "archived_at": archived, "deleted_at": deleted
    })
}

fn n4_an_archived_item_comes_back() {
    let trial = start_signed_in();
    trial.backend.set(
        "GET /items?state=archived",
        json!([item(BOX, "Eski kutu", Some("2026-12-10T08:00:00Z"), None)]),
    );
    trial.navigator.open(Screen::Archive);
    trial.until(|trial| shelf(trial).get_archived().row_count() == 1);
    let line = shelf(&trial).get_archived().row_data(0).unwrap();
    assert_eq!(
        (line.kind.as_str(), line.title.as_str()),
        ("Görev", "Eski kutu")
    );

    let unarchive = format!("POST /items/{BOX}/unarchive");
    trial
        .backend
        .set(&unarchive, item(BOX, "Eski kutu", None, None));
    trial.backend.set("GET /items?state=archived", json!([]));
    trial.press("Arşivden çıkar: Eski kutu");
    trial.until(move |trial| trial.backend.asked(&unarchive) == 1);
    trial.until(|trial| shelf(trial).get_archived().row_count() == 0);
    assert!(trial.says("Arşiv boş"));
}

fn on_trash() -> Rc<Trial> {
    let trial = start_signed_in();
    trial.backend.set(
        "GET /items?state=trash",
        json!([
            item(OLD, "Eski not", None, Some("2026-12-05T06:00:00Z")),
            item(BOX, "Kutu", None, Some("2026-11-17T07:00:00Z"))
        ]),
    );
    trial.navigator.open(Screen::Trash);
    trial.until(|trial| shelf(trial).get_trashed().row_count() == 2);
    trial
}

fn n4_the_trash_counts_down_and_restores() {
    let trial = on_trash();
    let notes: Vec<String> = shelf(&trial)
        .get_trashed()
        .iter()
        .map(|line| line.note.to_string())
        .collect();
    assert_eq!(notes, ["18 gün kaldı", "1 gün kaldı"]);
    assert!(trial.says("Silinen nesneler 30 gün sonra kalıcı olarak silinir."));

    let restore = format!("POST /items/{OLD}/restore");
    trial.backend.refuse(&restore, 403, "forbidden");
    trial.press("Geri yükle: Eski not");
    trial.until(|trial| trial.says("Bunu yapma yetkin yok."));
    trial
        .backend
        .set(&restore, item(OLD, "Eski not", None, None));
    trial.press("Geri yükle: Eski not");
    trial.until(move |trial| trial.backend.asked(&restore) == 2);
}

fn n4_deleting_for_good_needs_the_word_typed() {
    let trial = on_trash();
    trial.press("Kalıcı olarak sil: Eski not");
    assert_eq!(shelf(&trial).get_purging(), OLD);
    assert!(
        trial.says("“Eski not” ve ona bağlı kayıtlar kalıcı olarak silinecek. Bu geri alınamaz.")
    );
    assert_eq!(shelf(&trial).get_purge_hint(), "Onaylamak için “sil” yaz");
    // Nothing goes without the word.
    assert!(!shelf(&trial).get_purge_allowed());
    shelf(&trial).invoke_confirm_purge();
    let purge = format!("POST /items/{OLD}/purge");
    assert_eq!(trial.backend.asked(&purge), 0);
    shelf(&trial).set_typed("si".into());
    shelf(&trial).invoke_typed_edited();
    assert!(!shelf(&trial).get_purge_allowed());
    shelf(&trial).set_typed(" SİL".into());
    shelf(&trial).invoke_typed_edited();
    assert!(shelf(&trial).get_purge_allowed());

    trial.backend.reply(&purge, 204, json!(null));
    trial.backend.set(
        "GET /items?state=trash",
        json!([item(BOX, "Kutu", None, Some("2026-11-17T07:00:00Z"))]),
    );
    shelf(&trial).invoke_confirm_purge();
    trial.until(move |trial| trial.backend.asked(&purge) == 1);
    trial.until(|trial| shelf(trial).get_trashed().row_count() == 1);
    assert_eq!(shelf(&trial).get_purging(), "");
}

/// The address of `/items/filter` with `filter`.
fn filter_request(filter: &str, limit: usize) -> String {
    let encoded: String = filter
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("GET /items/filter?filter={encoded}&limit={limit}")
}

fn page(items: Value, more: bool) -> Value {
    json!({ "items": items, "next_cursor": if more { Some("next") } else { None } })
}

fn view(filter: Value, pinned: bool) -> Value {
    json!({
        "id": VIEW, "name": "Açık görevler", "filter": filter, "pinned": pinned, "position": 0,
        "created_at": "2026-12-01T00:00:00Z", "updated_at": "2026-12-01T00:00:00Z"
    })
}

fn chip_on(trial: &Trial, row: &str, id: &str) -> bool {
    views(trial)
        .get_rows()
        .iter()
        .find(|it| it.key == row)
        .and_then(|it| it.choices.iter().find(|choice| choice.id == id))
        .is_some_and(|choice| choice.on)
}

fn f1_f2_a_filter_is_saved_and_opens_with_the_same_filters() {
    let trial = start_signed_in();
    trial.backend.set("GET /saved-views", json!([]));
    trial.backend.set(
        &filter_request("{}", 50),
        page(json!([item(BOX, "Kutu", None, None)]), true),
    );
    trial.navigator.open(Screen::Views);
    trial.until(|trial| views(trial).get_results().row_count() == 1);
    assert!(views(&trial).get_more());
    assert!(!views(&trial).get_can_save());
    // Reading more keeps what is shown.
    trial.backend.hold(&filter_request("{}", 100));
    views(&trial).invoke_load_more();
    assert_eq!(views(&trial).get_results().row_count(), 1);
    assert!(views(&trial).get_loading_more());

    let open_tasks = r#"{"kinds":["task"],"statuses":["open"]}"#;
    trial.backend.set(
        &filter_request(open_tasks, 50),
        page(json!([item(OLD, "Not", None, None)]), false),
    );
    views(&trial).invoke_toggled("kind".into(), "task".into());
    views(&trial).invoke_toggled("status".into(), "open".into());
    trial.until(|trial| views(trial).get_results().row_count() == 1 && !views(trial).get_more());
    assert!(chip_on(&trial, "kind", "task") && chip_on(&trial, "status", "open"));
    assert!(views(&trial).get_can_save());

    // F2: saved under a name, pinned to the sidebar.
    views(&trial).invoke_start_saving();
    views(&trial).invoke_save();
    assert_eq!(views(&trial).get_name_error(), "Bir ad yaz.");
    views(&trial).set_name("Açık görevler".into());
    let saved = view(json!({ "kinds": ["task"], "statuses": ["open"] }), true);
    trial.backend.set("POST /saved-views", saved.clone());
    trial.backend.set("GET /saved-views", json!([saved]));
    views(&trial).invoke_save();
    trial.until(|trial| trial.backend.asked("POST /saved-views") == 1);
    assert_eq!(
        trial.backend.body("POST /saved-views"),
        json!({ "name": "Açık görevler", "filter": { "kinds": ["task"], "statuses": ["open"] }, "pinned": true })
    );
    trial.until(|trial| views(trial).get_chosen() == VIEW);
    trial.until(|trial| {
        trial
            .window
            .global::<Navigation<'_>>()
            .get_pinned()
            .row_count()
            == 1
    });

    // Back to everything, then the view from the sidebar: the same filters again.
    views(&trial).invoke_choose(VIEW.into());
    trial.until(|trial| views(trial).get_chosen().is_empty() && !chip_on(trial, "kind", "task"));
    trial.navigator.open(Screen::Today);
    trial
        .window
        .global::<Navigation<'_>>()
        .invoke_open_pinned(VIEW.into());
    trial.until(|trial| trial.navigator.current().screen == Screen::Views);
    trial.until(|trial| views(trial).get_chosen() == VIEW);
    assert!(chip_on(&trial, "kind", "task") && chip_on(&trial, "status", "open"));
    assert_eq!(
        trial.window.global::<Navigation<'_>>().get_pinned_current(),
        VIEW
    );
    assert!(!views(&trial).get_dirty());
    trial.until(|trial| views(trial).get_results().row_count() == 1);
    assert_eq!(
        views(&trial).get_results().row_data(0).unwrap().title,
        "Not"
    );
}

fn f2_a_view_is_pinned_changed_and_deleted() {
    // The views are read as soon as the user is in, for the sidebar.
    let trial = start();
    let filter = json!({ "kinds": ["task"], "statuses": ["open"] });
    trial
        .backend
        .set("GET /saved-views", json!([view(filter.clone(), true)]));
    sign_in(&trial);
    trial.until(|trial| {
        trial
            .window
            .global::<Navigation<'_>>()
            .get_pinned()
            .row_count()
            == 1
    });
    trial.backend.set(
        &filter_request(r#"{"kinds":["task"],"statuses":["open"]}"#, 50),
        page(json!([]), false),
    );
    trial.navigator.open(Screen::Views);
    views(&trial).invoke_choose(VIEW.into());
    trial.until(|trial| views(trial).get_chosen() == VIEW && views(trial).get_chosen_pinned());

    let patch = format!("PATCH /saved-views/{VIEW}");
    trial.backend.set(&patch, view(filter.clone(), false));
    trial
        .backend
        .set("GET /saved-views", json!([view(filter.clone(), false)]));
    views(&trial).invoke_toggle_pin();
    trial.until(|trial| !views(trial).get_chosen_pinned());
    assert_eq!(trial.backend.body(&patch), json!({ "pinned": false }));
    assert_eq!(
        trial
            .window
            .global::<Navigation<'_>>()
            .get_pinned()
            .row_count(),
        0
    );

    // Changing the open view's filter offers to keep it.
    trial.backend.set(
        &filter_request(r#"{"kinds":["task"]}"#, 50),
        page(json!([]), false),
    );
    views(&trial).invoke_toggled("status".into(), "open".into());
    trial.until(|trial| views(trial).get_dirty());
    let changed = view(json!({ "kinds": ["task"] }), false);
    trial.backend.set(&patch, changed.clone());
    trial.backend.set("GET /saved-views", json!([changed]));
    views(&trial).invoke_save_changes();
    trial.until(move |trial| trial.backend.asked(&format!("PATCH /saved-views/{VIEW}")) == 2);
    assert_eq!(
        trial.backend.body(&format!("PATCH /saved-views/{VIEW}")),
        json!({ "filter": { "kinds": ["task"] } })
    );
    trial.until(|trial| !views(trial).get_dirty());

    // Deleting asks first.
    let delete = format!("DELETE /saved-views/{VIEW}");
    views(&trial).invoke_delete();
    assert!(views(&trial).get_confirming());
    assert_eq!(trial.backend.asked(&delete), 0);
    trial.backend.reply(&delete, 204, json!(null));
    trial.backend.set("GET /saved-views", json!([]));
    views(&trial).invoke_delete();
    trial.until(move |trial| trial.backend.asked(&delete) == 1);
    trial.until(|trial| views(trial).get_chosen().is_empty());
}
