//! Search, the command palette and the shortcuts (T8.4.9, PRD `AR1`, `AR2`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::rc::Rc;

use client_core::api::Platform;
use client_core::preferences::Theme;
use client_core::route::{Route, Screen};
use client_testing::ui;
use client_ui::search::{Search, SearchState};
use serde_json::json;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};
use support::{Trial, sign_in, start_signed_in, start_with};
use uuid::Uuid;

const BOOK: &str = "0198f0a0-0000-7000-8000-0000000000a1";
const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const READING: &str = "0198f0a0-0000-7000-8000-0000000000b1";
const SCHOOL: &str = "0198f0a0-0000-7000-8000-0000000000b2";
const SPORT: &str = "0198f0a0-0000-7000-8000-0000000000b3";
const TEAM: &str = "0198f0a0-0000-7000-8000-0000000000c1";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn search() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    command_k_opens_the_palette_with_the_keys_of_this_system();
    ar1_results_show_their_kind_and_open_with_the_keyboard();
    a_greater_than_sign_runs_commands_only();
    nothing_found_and_a_failure_are_told();
    e6_tags_are_suggested_and_join_the_filter();
    shortcuts_do_not_fire_while_typing();
    shift_t_changes_the_theme();
    windows_writes_ctrl();
}

fn search_of(trial: &Trial) -> Search<'_> {
    trial.window.global::<Search<'_>>()
}

/// `key` with ⌘ on a Mac, Ctrl elsewhere: Slint calls both `control`.
fn with_command(trial: &Trial, key: &str) {
    let control: SharedString = Key::Control.into();
    let window = trial.window.window();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: control.clone(),
    });
    ui::press(&trial.window, key);
    window.dispatch_event(WindowEvent::KeyReleased { text: control });
}

fn hit(field: &str, snippet: Option<&str>) -> serde_json::Value {
    json!([{
        "item": {
            "id": BOOK, "kind": "task", "title": "Kitap oku", "description": null,
            "owner": { "type": "user", "user_id": ADA }, "team_visibility": null,
            "created_by": ADA, "created_at": "2026-12-17T08:00:00Z",
            "updated_at": "2026-12-17T08:00:00Z", "last_touched_at": "2026-12-17T08:00:00Z",
            "archived_at": null, "deleted_at": null
        },
        "field": field, "snippet": snippet
    }])
}

fn command_k_opens_the_palette_with_the_keys_of_this_system() {
    let trial = start_signed_in();
    assert!(trial.says("Ara"));
    with_command(&trial, "k");
    trial.until(|trial| search_of(trial).get_open());
    // Before anything is typed, the suggested commands with their keys.
    trial.until(|trial| trial.says("Çalışma oturumu başlat"));
    assert!(trial.says("Akşam temasına geç"));
    let commands: Vec<_> = search_of(&trial).get_commands().iter().collect();
    assert_eq!(commands[0].keys, "O");
    assert_eq!(commands[1].keys, "⇧T");
    assert_eq!(search_of(&trial).get_keys(), "⌘K");
    // Esc closes it.
    ui::press(&trial.window, Key::Escape);
    trial.until(|trial| !search_of(trial).get_open());
    // The button of the top bar opens it too.
    trial.press("Ara");
    trial.until(|trial| search_of(trial).get_open());
}

fn ar1_results_show_their_kind_and_open_with_the_keyboard() {
    let trial = start_signed_in();
    trial
        .backend
        .set("GET /search?q=okuma", hit("tag", Some("okuma")));
    trial.backend.set(
        &format!("GET /items/{BOOK}"),
        hit("title", None)[0]["item"].clone(),
    );
    ui::press(&trial.window, "/");
    trial.until(|trial| search_of(trial).get_open());
    ui::type_text(&trial.window, "okuma");
    trial.until(|trial| search_of(trial).get_state() == SearchState::Done);
    assert_eq!(trial.backend.asked("GET /search?q=okuma"), 1);
    // The kind is on the row, and where it matched.
    assert!(trial.says("Kitap oku, Görev"));
    let found = search_of(&trial).get_found().row_data(0).unwrap();
    assert_eq!(found.detail, "Etiket: okuma");
    // The first row is chosen; Enter opens it over its screen.
    ui::press(&trial.window, Key::Return);
    trial.until(|trial| !search_of(trial).get_open());
    assert_eq!(
        trial.navigator.current(),
        Route {
            screen: Screen::Tasks,
            detail: Some(Uuid::parse_str(BOOK).unwrap()),
        }
    );
}

fn a_greater_than_sign_runs_commands_only() {
    let trial = start_signed_in();
    with_command(&trial, "k");
    trial.until(|trial| search_of(trial).get_open());
    ui::type_text(&trial.window, ">git");
    trial.until(|trial| trial.says("Git: Görevler"));
    assert_eq!(search_of(&trial).get_found().row_count(), 0);
    assert_eq!(trial.backend.asked("GET /search?q=git"), 0);
    // Down to the second, "Görevler", and Enter.
    ui::press(&trial.window, Key::DownArrow);
    ui::press(&trial.window, Key::Return);
    trial.until(|trial| trial.navigator.current().screen == Screen::Tasks);
    assert!(!search_of(&trial).get_open());
}

fn nothing_found_and_a_failure_are_told() {
    let trial = start_signed_in();
    trial.backend.set("GET /search?q=yok", json!([]));
    trial.backend.refuse("GET /search?q=bozuk", 500, "internal");
    with_command(&trial, "k");
    trial.until(|trial| search_of(trial).get_open());
    ui::type_text(&trial.window, "yok");
    trial.until(|trial| trial.says("\"yok\" için sonuç yok."));
    search_of(&trial).invoke_typed("bozuk".into());
    trial.until(|trial| search_of(trial).get_state() == SearchState::Failed);
    assert!(trial.says("Arama yapılamadı. Tekrar dene."));
}

fn shortcuts_do_not_fire_while_typing() {
    let trial = start_signed_in();
    trial.navigator.open(Screen::Tags);
    trial.until(|trial| trial.says("Etiket oluştur"));
    // A letter typed in a field is a letter.
    ui::click(&trial.field("Ad"));
    ui::type_text(&trial.window, "oo/");
    assert_eq!(trial.value("Ad"), "oo/");
    assert_eq!(trial.navigator.current().screen, Screen::Tags);
    assert!(!search_of(&trial).get_open());
    // On another screen the field is gone and the page hears the keys again.
    trial.navigator.open(Screen::Today);
    trial.until(|trial| !trial.says("Etiket oluştur"));
    ui::press(&trial.window, "o");
    trial.until(|trial| trial.navigator.current().screen == Screen::Session);
}

fn shift_t_changes_the_theme() {
    let trial = start_signed_in();
    let shift: SharedString = Key::Shift.into();
    trial
        .window
        .window()
        .dispatch_event(WindowEvent::KeyPressed {
            text: shift.clone(),
        });
    ui::press(&trial.window, "T");
    trial
        .window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: shift });
    let theme = trial.preferences.current().theme;
    assert!(
        matches!(theme, Theme::Evening | Theme::Day),
        "the theme is {theme:?}"
    );
}

fn windows_writes_ctrl() {
    let trial: Rc<Trial> = start_with(Platform::Windows, |_| {});
    sign_in(&trial);
    assert_eq!(search_of(&trial).get_keys(), "Ctrl+K");
    with_command(&trial, "k");
    trial.until(|trial| search_of(trial).get_open());
    trial.until(|trial| search_of(trial).get_commands().row_count() == 2);
    assert_eq!(
        search_of(&trial).get_commands().row_data(1).unwrap().keys,
        "Shift+T"
    );
}

fn tag(id: &str, name: &str, team: Option<&str>) -> serde_json::Value {
    json!({
        "id": id, "team_id": team, "name": name, "color": null,
        "created_at": "2026-12-17T08:00:00Z", "updated_at": "2026-12-17T08:00:00Z"
    })
}

fn names(tags: &slint::ModelRc<client_ui::search::TagChoice>) -> Vec<String> {
    tags.iter().map(|tag| tag.name.to_string()).collect()
}

fn strip(trial: &Trial) -> client_ui::tags::Tags<'_> {
    trial.window.global::<client_ui::tags::Tags<'_>>()
}

fn e6_tags_are_suggested_and_join_the_filter() {
    let trial = start_with(Platform::MacOs, |backend| {
        backend.set(
            "GET /tags",
            json!([
                tag(READING, "okuma", None),
                tag(SCHOOL, "okul", Some(TEAM)),
                tag(SPORT, "spor", None),
            ]),
        );
        backend.set(
            "GET /teams",
            json!([{
                "id": TEAM, "name": "Ev halkı", "color": "#16a34a", "logo_url": null,
                "created_at": "2026-12-01T00:00:00Z", "role": "member"
            }]),
        );
        backend.set("GET /search?q=oku", hit("title", None));
        backend.set(
            &format!("GET /tags/item-ids?tag_ids={READING}"),
            json!({ "item_ids": [BOOK], "truncated": false }),
        );
    });
    sign_in(&trial);
    // The tags and their team are known before anything is typed: suggestions are worked out
    // as the text changes.
    trial.until(|trial| {
        let rows = strip(trial).get_rows();
        rows.row_count() == 3 && rows.iter().any(|row| row.team_name == "Ev halkı")
    });

    // Matching tags come above the results, with their team.
    with_command(&trial, "k");
    trial.until(|trial| search_of(trial).get_open());
    ui::type_text(&trial.window, "oku");
    trial.until(|trial| search_of(trial).get_state() == SearchState::Done);
    assert_eq!(names(&search_of(&trial).get_tags()), ["okuma", "okul"]);
    // The team's name may come after the results.
    trial.until(|trial| {
        search_of(trial)
            .get_tags()
            .row_data(1)
            .is_some_and(|tag| tag.team_name == "Ev halkı")
    });
    assert!(trial.says("Etiketle süz"));

    // The first row is the first tag; Enter adds it to the strip's filter and the box stays open.
    ui::press(&trial.window, Key::Return);
    trial.until(|trial| trial.filter.current().kept.is_some());
    assert!(search_of(&trial).get_open());
    assert_eq!(
        trial.filter.current().selected,
        std::collections::BTreeSet::from([Uuid::parse_str(READING).unwrap()])
    );
    assert!(strip(&trial).get_filtering());
    assert_eq!(names(&search_of(&trial).get_chosen_tags()), ["okuma"]);
    assert_eq!(names(&search_of(&trial).get_tags()), ["okul"]);
    // `AR1`: what was found stays as it was, and nobody was asked again.
    assert_eq!(search_of(&trial).get_found().row_count(), 1);
    assert_eq!(trial.backend.asked("GET /search?q=oku"), 1);

    // `#` offers only tags, those not chosen yet; no commands, no search.
    search_of(&trial).invoke_typed("#".into());
    assert_eq!(names(&search_of(&trial).get_tags()), ["okul", "spor"]);
    assert_eq!(search_of(&trial).get_commands().row_count(), 0);
    assert_eq!(search_of(&trial).get_found().row_count(), 0);
    // "okuma" is in the filter already: nothing to suggest, but it is not missing either.
    search_of(&trial).invoke_typed("#okuma".into());
    assert_eq!(search_of(&trial).get_tags().row_count(), 0);
    assert!(!search_of(&trial).get_no_such_tag());
    search_of(&trial).invoke_typed("#zzz".into());
    trial.until(|trial| trial.says("Bu adla bir etiketin yok."));

    // The chip in the box takes it off the filter again.
    trial.press("okuma etiketini filtreden çıkar");
    trial.until(|trial| !trial.filter.current().is_on());
    assert_eq!(search_of(&trial).get_chosen_tags().row_count(), 0);
    assert!(!strip(&trial).get_filtering());
}
