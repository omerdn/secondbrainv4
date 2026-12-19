//! The lifestyle modules (T8.7.6, PRD `M1`, `M3`, `AK5`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::{Route, Screen};
use client_ui::lifestyle::LifestylePage;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const MERT: &str = "0198f0a0-0000-7000-8000-000000000002";
const DARK: &str = "0198f0a0-0000-7000-8000-0000000000e1";
const DUNE: &str = "0198f0a0-0000-7000-8000-0000000000e2";
const NOVEL: &str = "0198f0a0-0000-7000-8000-0000000000e3";
const DAILY: &str = "0198f0a0-0000-7000-8000-0000000000e4";
const PASSPORT: &str = "0198f0a0-0000-7000-8000-0000000000e5";
const CHARGER: &str = "0198f0a0-0000-7000-8000-0000000000e6";
const PILLS: &str = "0198f0a0-0000-7000-8000-0000000000e7";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn lifestyle() {
    if !crate::support::own_process() {
        return;
    }
    m1_only_the_modules_that_are_on_are_offered();
    ak5_series_progress_is_recorded_and_shown_side_by_side();
    m3_books_and_courses_are_added_with_their_parts();
    m3_meals_are_added_against_the_daily_limit();
    m3_belongings_are_found_moved_and_added();
}

fn page(trial: &Trial) -> LifestylePage<'_> {
    trial.window.global::<LifestylePage<'_>>()
}

fn item(id: &str, kind: &str, title: &str, description: Option<&str>) -> Value {
    json!({
        "id": id, "kind": kind, "title": title, "description": description,
        "owner": { "type": "user", "user_id": ADA }, "team_visibility": null,
        "created_by": ADA, "created_at": "2026-12-01T08:00:00Z",
        "updated_at": "2026-12-01T08:00:00Z", "last_touched_at": "2026-12-01T08:00:00Z",
        "archived_at": null, "deleted_at": null
    })
}

fn tracker(id: &str, kind: &str, title: &str, target: &str, direction: &str) -> Value {
    json!({
        "item": item(id, kind, title, None), "unit": "", "target_value": target,
        "period": { "type": "total" }, "aggregation": "max", "direction": direction,
        "owner_kind": "standalone",
        "created_at": "2026-12-01T08:00:00Z", "updated_at": "2026-12-01T08:00:00Z"
    })
}

fn summary(target: &str, value: Option<&str>, people: Value) -> Value {
    json!({
        "today": "2026-12-19", "period_start": null, "period_end": null, "value": value,
        "target_value": target, "remaining": "0", "exceeded_by": "0", "over_limit": false,
        "people": people
    })
}

fn modules(on: &[&str]) -> Value {
    json!(
        ["budget", "calories", "series", "books", "belongings"]
            .iter()
            .map(|key| {
                let on = on.contains(key);
                json!({ "key": key, "enabled": on, "available": on })
            })
            .collect::<Vec<_>>()
    )
}

fn entry(tracker: &str, value: &str, note: Option<&str>) -> Value {
    json!({
        "id": Uuid::from_u128(77), "tracker_item_id": tracker, "user_id": ADA,
        "value": value, "occurred_at": "2026-12-19T08:00:00Z", "local_date": "2026-12-19",
        "note": note, "created_at": "2026-12-19T08:00:00Z"
    })
}

/// Signed in with the modules `on` and the server set up by `prepare`, on `screen`.
fn on_screen(on: &[&str], screen: Screen, prepare: impl FnOnce(&Trial)) -> Rc<Trial> {
    let trial = start();
    trial.backend.set("GET /modules", modules(on));
    prepare(&trial);
    trial
        .window
        .window()
        .set_size(slint::LogicalSize::new(900.0, 4000.0));
    sign_in(&trial);
    trial.until(|trial| !trial.navigator.modules().is_empty());
    trial.navigator.open(screen);
    trial
}

fn m1_only_the_modules_that_are_on_are_offered() {
    let trial = on_screen(&["series"], Screen::Series, |trial| {
        trial.backend.set("GET /series", json!([]));
    });
    assert_eq!(trial.navigator.modules(), ["series"]);
    assert!(trial.says("Dizi ve film"));
    assert!(!trial.says("Kalori"));
    trial.until(|trial| {
        !page(trial).get_progress_loading() && trial.says("Henüz dizi ya da film yok")
    });
    // An address to a module that is off: the screen says so and reads nothing.
    trial.navigator.follow("routune://calories");
    trial.until(|trial| page(trial).get_calories_off());
    assert!(trial.says("Bu modül kapalı"));
    assert_eq!(trial.backend.asked("GET /calories"), 0);
}

fn ak5_series_progress_is_recorded_and_shown_side_by_side() {
    let trial = on_screen(&["series"], Screen::Series, |trial| {
        trial.backend.set(
            "GET /series",
            json!([
                {
                    "kind": "series",
                    "tracker": tracker(DARK, "module:series", "Dark", "8", "increase"),
                    "progress": summary("8", Some("7"), json!([
                        { "user_id": ADA, "value": "4" },
                        { "user_id": MERT, "value": "7" }
                    ]))
                },
                {
                    "kind": "film",
                    "tracker": tracker(DUNE, "module:series-film", "Dune", "1", "increase"),
                    "progress": summary("1", None, json!([]))
                }
            ]),
        );
        trial.backend.set(
            &format!("GET /items/{DARK}/members"),
            json!({
                "members": [
                    { "user_id": ADA, "display_name": "Ada", "roles": ["owner"], "via_goal": false },
                    { "user_id": MERT, "display_name": "Mert", "roles": ["editor"], "via_goal": false }
                ],
                "pending": [], "can_manage": true, "synced_with": []
            }),
        );
    });
    trial.until(|trial| page(trial).get_progress_items().row_count() == 2);
    trial.until(|trial| {
        let dark = page(trial).get_progress_items().row_data(0).unwrap();
        dark.people.row_count() == 2 && dark.people.row_data(1).unwrap().name == "Mert"
    });
    let dark = page(&trial).get_progress_items().row_data(0).unwrap();
    assert_eq!(dark.kind, "Dizi");
    assert_eq!(dark.status, "4/8. bölümdesin");
    assert_eq!(dark.next, 5);
    assert_eq!(dark.next_text, "5. bölümü izledim");
    assert!((dark.share - 0.5).abs() < 1e-6);
    // The user first, then the others, each with their own part.
    let you = dark.people.row_data(0).unwrap();
    assert_eq!((you.name.as_str(), you.at.as_str()), ("Sen", "4/8. bölüm"));
    let mert = dark.people.row_data(1).unwrap();
    assert_eq!(mert.at, "7/8. bölüm");
    let dune = page(&trial).get_progress_items().row_data(1).unwrap();
    assert!(dune.single && !dune.done);
    assert_eq!(dune.status, "Henüz izlenmedi");
    assert_eq!(dune.people.row_count(), 0);

    // A part past the last one is not sent.
    page(&trial).invoke_record(DARK.into(), "9".into());
    assert_eq!(
        page(&trial).get_progress_items().row_data(0).unwrap().wrong,
        "1 ile 8 arasında bir bölüm yaz."
    );
    let record = format!("POST /trackers/{DARK}/entries");
    trial.backend.set(&record, entry(DARK, "5", None));
    trial.press("Dark: 5. bölümü izledim");
    trial.until(move |trial| trial.backend.asked(&record) == 1);
    let record = format!("POST /trackers/{DARK}/entries");
    assert_eq!(trial.backend.body(&record), json!({ "value": "5" }));
    trial.until(|trial| trial.backend.asked("GET /series") >= 2);
    trial.until(|trial| {
        let dark = page(trial).get_progress_items().row_data(0).unwrap();
        dark.cleared == 1 && dark.wrong.is_empty()
    });

    // Its details are the tracker's.
    trial.press("Dark ayrıntıları");
    trial.until(|trial| {
        trial.navigator.current()
            == Route {
                screen: Screen::Trackers,
                detail: Some(Uuid::parse_str(DARK).unwrap()),
            }
    });

    // A film has no episodes.
    trial.navigator.open(Screen::Series);
    trial.until(|trial| page(trial).get_progress_items().row_count() == 2);
    assert_eq!(page(&trial).get_progress_single_kind(), 1);
    page(&trial).invoke_create_progress("Arrival".into(), "0".into());
    assert_eq!(
        page(&trial).get_progress_total_error(),
        "1 ile 10.000 arasında bir bölüm sayısı yaz."
    );
    page(&trial).set_progress_kind(1);
    trial.backend.set(
        "POST /series",
        json!({
            "kind": "film",
            "tracker": tracker(DUNE, "module:series-film", "Arrival", "1", "increase"),
            "progress": summary("1", None, json!([]))
        }),
    );
    page(&trial).invoke_create_progress(" Arrival ".into(), "".into());
    trial.until(|trial| page(trial).get_progress_created() == 1);
    assert_eq!(
        trial.backend.body("POST /series"),
        json!({ "name": "Arrival", "kind": "film" })
    );
}

fn m3_books_and_courses_are_added_with_their_parts() {
    let trial = on_screen(&["books"], Screen::Books, |trial| {
        trial.backend.set(
            "GET /books",
            json!([{
                "kind": "book",
                "tracker": tracker(NOVEL, "module:books", "Tutunamayanlar", "724", "increase"),
                "progress": summary("724", Some("724"), json!([{ "user_id": ADA, "value": "724" }]))
            }]),
        );
    });
    trial.until(|trial| page(trial).get_progress_items().row_count() == 1);
    let novel = page(&trial).get_progress_items().row_data(0).unwrap();
    assert!(novel.done);
    assert_eq!(novel.status, "Bitirdin (toplam 724)");
    assert_eq!(page(&trial).get_progress_single_kind(), -1);
    let labels = page(&trial).get_progress_total_labels();
    assert_eq!(labels.row_data(1).unwrap(), "Ders sayısı");
    page(&trial).set_progress_kind(1);
    trial.backend.set(
        "POST /books",
        json!({
            "kind": "course",
            "tracker": tracker(NOVEL, "module:books-course", "Rust", "40", "increase"),
            "progress": summary("40", None, json!([]))
        }),
    );
    page(&trial).invoke_create_progress("Rust".into(), "40".into());
    trial.until(|trial| page(trial).get_progress_created() == 1);
    assert_eq!(
        trial.backend.body("POST /books"),
        json!({ "name": "Rust", "kind": "course", "total": 40 })
    );
}

fn m3_meals_are_added_against_the_daily_limit() {
    let meals = format!("GET /trackers/{DAILY}/entries?from=2026-12-19&to=2026-12-19&limit=200");
    let trial = on_screen(&["calories"], Screen::Calories, |trial| {
        trial.backend.set(
            "GET /calories",
            json!([{
                "tracker": tracker(DAILY, "module:calories", "Kalori", "2000", "limit"),
                "today": {
                    "today": "2026-12-19", "period_start": "2026-12-19",
                    "period_end": "2026-12-19", "value": "2150", "target_value": "2000",
                    "remaining": "0", "exceeded_by": "150", "over_limit": true, "people": []
                }
            }]),
        );
        trial.backend.set(
            &meals,
            json!({ "items": [entry(DAILY, "650", Some("Mercimek")), entry(DAILY, "1500", None)], "next_cursor": null }),
        );
    });
    trial.until(|trial| {
        page(trial).get_calories().row_count() == 1
            && page(trial)
                .get_calories()
                .row_data(0)
                .unwrap()
                .meals
                .row_count()
                == 2
    });
    let day = page(&trial).get_calories().row_data(0).unwrap();
    assert_eq!(day.today, "Bugün 2150 / 2000 kcal");
    assert!(day.over);
    assert_eq!(day.note, "Sınırı 150 kcal aştın");
    let first = day.meals.row_data(0).unwrap();
    assert_eq!(
        (first.name.as_str(), first.kcal.as_str()),
        ("Mercimek", "650 kcal")
    );
    assert_eq!(day.meals.row_data(1).unwrap().name, "Öğün");
    // With a limit there is no form for another.
    assert!(!trial.says("Sınırı kaydet"));

    page(&trial).invoke_add_meal(DAILY.into(), "Elma".into(), "0".into());
    assert!(page(&trial).get_calories().row_data(0).unwrap().wrong);
    let add = format!("POST /trackers/{DAILY}/entries");
    trial.backend.set(&add, entry(DAILY, "95", Some("Elma")));
    page(&trial).invoke_add_meal(DAILY.into(), " Elma ".into(), "95".into());
    trial.until(move |trial| trial.backend.asked(&add) == 1);
    let add = format!("POST /trackers/{DAILY}/entries");
    assert_eq!(
        trial.backend.body(&add),
        json!({ "value": "95", "note": "Elma" })
    );
    trial.until(move |trial| trial.backend.asked(&meals) >= 2);

    // Without a limit, one is set.
    let trial = on_screen(&["calories"], Screen::Calories, |trial| {
        trial.backend.set("GET /calories", json!([]));
    });
    trial.until(|trial| trial.says("Sınırı kaydet"));
    page(&trial).invoke_create_limit("Kalori".into(), "abc".into());
    assert_eq!(
        page(&trial).get_calorie_limit_error(),
        "1 ile 20.000 arasında bir sayı yaz."
    );
    trial.backend.set(
        "POST /calories",
        json!({
            "tracker": tracker(DAILY, "module:calories", "Kalori", "2000", "limit"),
            "today": summary("2000", None, json!([]))
        }),
    );
    page(&trial).invoke_create_limit("Kalori".into(), "2000".into());
    trial.until(|trial| trial.backend.asked("POST /calories") == 1);
    assert_eq!(
        trial.backend.body("POST /calories"),
        json!({ "name": "Kalori", "daily_limit": 2000 })
    );
}

fn belonging(id: &str, name: &str, place: &str) -> Value {
    json!({ "item": item(id, "module:belongings", name, Some(place)), "place": place })
}

fn m3_belongings_are_found_moved_and_added() {
    let trial = on_screen(&["belongings"], Screen::Belongings, |trial| {
        trial.backend.set(
            "GET /belongings",
            json!([
                belonging(PASSPORT, "Pasaport", "Çekmece"),
                belonging(CHARGER, "Şarj aleti", "çekmece"),
                belonging(PILLS, "İlaç", "Dolap")
            ]),
        );
    });
    trial.until(|trial| page(trial).get_places().row_count() == 2);
    let drawer = page(&trial).get_places().row_data(0).unwrap();
    assert_eq!(drawer.place, "Çekmece");
    assert_eq!(drawer.things.row_count(), 2);
    assert_eq!(page(&trial).get_known_places().row_count(), 2);

    // Found by name or place, whatever the case.
    page(&trial).invoke_find("ilaç".into());
    assert_eq!(page(&trial).get_places().row_count(), 1);
    assert_eq!(
        page(&trial).get_places().row_data(0).unwrap().place,
        "Dolap"
    );
    page(&trial).invoke_find("yok".into());
    assert_eq!(page(&trial).get_places().row_count(), 0);
    trial.until(|trial| trial.says("Aramana uyan eşya yok."));
    page(&trial).invoke_find("".into());

    // Moved to a place already in use with one press.
    page(&trial).invoke_toggle_move(PILLS.into());
    let pills = page(&trial)
        .get_places()
        .row_data(1)
        .unwrap()
        .things
        .row_data(0)
        .unwrap();
    assert!(pills.moving);
    assert_eq!(pills.places.row_count(), 1);
    page(&trial).invoke_move(PILLS.into(), " ".into());
    let pills = page(&trial)
        .get_places()
        .row_data(1)
        .unwrap()
        .things
        .row_data(0)
        .unwrap();
    assert_eq!(pills.error, "Nerede olduğunu yaz.");
    let patch = format!("PATCH /items/{PILLS}");
    trial.backend.set(
        &patch,
        item(PILLS, "module:belongings", "İlaç", Some("Çekmece")),
    );
    trial.press("Yer: Çekmece");
    trial.until(move |trial| trial.backend.asked(&patch) == 1);
    let patch = format!("PATCH /items/{PILLS}");
    assert_eq!(
        trial.backend.body(&patch),
        json!({ "description": "Çekmece" })
    );
    trial.until(|trial| trial.backend.asked("GET /belongings") >= 2);

    // A new one needs a name and a place.
    page(&trial).invoke_create_thing("Anahtar".into(), "".into());
    assert_eq!(page(&trial).get_thing_place_error(), "Nerede olduğunu yaz.");
    trial
        .backend
        .set("POST /belongings", belonging(PASSPORT, "Anahtar", "Kapı"));
    page(&trial).invoke_create_thing(" Anahtar ".into(), " Kapı ".into());
    trial.until(|trial| page(trial).get_thing_created() == 1);
    assert_eq!(
        trial.backend.body("POST /belongings"),
        json!({ "name": "Anahtar", "place": "Kapı" })
    );
}
