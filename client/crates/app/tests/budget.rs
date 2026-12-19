//! The budget module (T8.7.5, PRD `M1`, `M2`, `K2`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;

use crate::support::{Trial, sign_in, start};
use client_core::route::{Route, Screen};
use client_ui::budget::{BudgetPage, Day};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use uuid::Uuid;

const ADA: &str = "0198f0a0-0000-7000-8000-000000000001";
const MARKET: &str = "0198f0a0-0000-7000-8000-0000000000d1";
const FUN: &str = "0198f0a0-0000-7000-8000-0000000000d2";
const MUSIC: &str = "0198f0a0-0000-7000-8000-0000000000d3";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn budget() {
    if !crate::support::own_process() {
        return;
    }
    m1_an_off_module_is_neither_in_the_menu_nor_read();
    k2_the_month_is_shown_against_the_limits();
    m2_amounts_are_sent_as_typed_decimals();
    m2_subscriptions_show_their_renewal_and_are_added();
}

fn page(trial: &Trial) -> BudgetPage<'_> {
    trial.window.global::<BudgetPage<'_>>()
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

/// A category: a tracker in TL, monthly, under a limit.
fn category(
    id: &str,
    title: &str,
    limit: &str,
    spent: Option<&str>,
    remaining: &str,
    over: &str,
) -> Value {
    json!({
        "tracker": {
            "item": item(id, "module:budget", title), "unit": "TL", "target_value": limit,
            "period": { "type": "month" }, "aggregation": "sum", "direction": "limit",
            "owner_kind": "standalone",
            "created_at": "2026-12-01T08:00:00Z", "updated_at": "2026-12-01T08:00:00Z"
        },
        "month": {
            "today": "2026-12-17", "period_start": "2026-12-01", "period_end": "2026-12-31",
            "value": spent, "target_value": limit, "remaining": remaining, "exceeded_by": over,
            "over_limit": over != "0", "people": []
        }
    })
}

fn overview() -> Value {
    json!({
        "categories": [
            category(MARKET, "Market", "2000", Some("1250.5"), "749.5", "0"),
            category(FUN, "Eğlence", "500", Some("650"), "0", "150")
        ],
        "total_limit": "2500", "total_spent": "1900.5", "total_remaining": "599.5", "over_limit": 1
    })
}

fn modules(on: bool) -> Value {
    json!([{ "key": "budget", "enabled": on, "available": on }])
}

/// Signed in with the budget module `on` and the server set up by `prepare`, on Bütçe.
fn on_budget(on: bool, prepare: impl FnOnce(&Trial)) -> Rc<Trial> {
    let trial = start();
    trial.backend.set("GET /modules", modules(on));
    trial.backend.set("GET /budget", overview());
    trial.backend.set("GET /budget/subscriptions", json!([]));
    prepare(&trial);
    trial
        .window
        .window()
        .set_size(slint::LogicalSize::new(900.0, 4000.0));
    sign_in(&trial);
    trial.until(move |trial| trial.navigator.modules().is_empty() != on);
    trial.navigator.open(Screen::Budget);
    trial
}

fn m1_an_off_module_is_neither_in_the_menu_nor_read() {
    let trial = start();
    trial.backend.set("GET /modules", modules(false));
    sign_in(&trial);
    trial.until(|trial| trial.backend.asked("GET /modules") >= 1);
    assert!(trial.navigator.modules().is_empty());
    assert!(!trial.says("Bütçe"));
    // An address still leads there: the screen says how to turn it on and reads nothing.
    trial.navigator.follow("routune://budget");
    trial.until(|trial| page(trial).get_off());
    assert!(trial.says("Bu modül kapalı"));
    assert_eq!(trial.backend.asked("GET /budget"), 0);
    trial.press("Ayarlar'a git");
    trial.until(|trial| {
        trial
            .window
            .global::<client_ui::settings::Settings<'_>>()
            .get_open()
    });
    // Turned on in the settings: it comes into the menu.
    trial.backend.set("GET /modules", modules(true));
    trial.backend.set(
        "PUT /modules/budget",
        json!({ "key": "budget", "enabled": true, "available": true }),
    );
    trial.backend.set("GET /budget", overview());
    trial.backend.set("GET /budget/subscriptions", json!([]));
    trial
        .window
        .global::<client_ui::settings::Settings<'_>>()
        .invoke_module_switched("budget".into(), true);
    trial.until(|trial| trial.backend.asked("PUT /modules/budget") == 1);
    trial.until(|trial| trial.navigator.modules() == ["budget"]);
    trial.until(|trial| !page(trial).get_off() && page(trial).get_categories().row_count() == 2);
}

fn k2_the_month_is_shown_against_the_limits() {
    let trial = on_budget(true, |_| {});
    trial.until(|trial| page(trial).get_categories().row_count() == 2);
    assert_eq!(page(&trial).get_total_spent(), "1.900,5 TL / 2.500 TL");
    assert_eq!(page(&trial).get_total_left(), "Kalan: 599,5 TL");
    assert_eq!(page(&trial).get_over_count(), "1 kategori sınırı aştı");
    let market = page(&trial).get_categories().row_data(0).unwrap();
    assert_eq!(market.spent, "1.250,5 TL / 2.000 TL");
    assert_eq!(market.note, "Kalan: 749,5 TL");
    assert!(!market.over);
    assert!((market.share - 0.62525).abs() < 1e-5);
    let fun = page(&trial).get_categories().row_data(1).unwrap();
    assert!(fun.over);
    assert_eq!(fun.note, "Sınırı 150 TL aştın");
    assert!((fun.share - 1.0).abs() < 1e-6);
    // A category's history is its tracker's.
    trial.press("Market geçmişi");
    trial.until(|trial| {
        trial.navigator.current()
            == Route {
                screen: Screen::Trackers,
                detail: Some(Uuid::parse_str(MARKET).unwrap()),
            }
    });
}

fn m2_amounts_are_sent_as_typed_decimals() {
    let trial = on_budget(true, |_| {});
    trial.until(|trial| page(trial).get_categories().row_count() == 2);
    // Something that is no amount is not sent.
    page(&trial).invoke_spend(MARKET.into(), "on lira".into());
    assert!(page(&trial).get_categories().row_data(0).unwrap().wrong);
    let spend = format!("POST /trackers/{MARKET}/entries");
    trial.backend.set(
        &spend,
        json!({
            "id": Uuid::from_u128(77), "tracker_item_id": MARKET, "user_id": ADA,
            "value": "1250.5", "occurred_at": "2026-12-17T08:00:00Z", "local_date": "2026-12-17",
            "note": null, "created_at": "2026-12-17T08:00:00Z"
        }),
    );
    page(&trial).invoke_spend(MARKET.into(), "1.250,50".into());
    trial.until(move |trial| trial.backend.asked(&spend) == 1);
    let spend = format!("POST /trackers/{MARKET}/entries");
    // The exact decimal, as a string: never a float.
    assert_eq!(trial.backend.body(&spend), json!({ "value": "1250.50" }));
    trial.until(|trial| {
        let line = page(trial).get_categories().row_data(0).unwrap();
        line.cleared == 1 && !line.busy && !line.wrong
    });
    // The budget is read anew.
    trial.until(|trial| trial.backend.asked("GET /budget") >= 2);

    // A new category, its limit checked first.
    page(&trial).invoke_create_category("Kira".into(), "0".into());
    assert_eq!(
        page(&trial).get_category_limit_error(),
        "Sınır sıfırdan büyük olmalı."
    );
    trial.backend.set(
        "POST /budget/categories",
        category(MARKET, "Kira", "15000", None, "15000", "0"),
    );
    page(&trial).invoke_create_category(" Kira ".into(), "15.000".into());
    trial.until(|trial| page(trial).get_category_created() == 1);
    assert_eq!(
        trial.backend.body("POST /budget/categories"),
        json!({ "name": "Kira", "monthly_limit": "15000" })
    );
    assert_eq!(page(&trial).get_category_limit_error(), "");
}

fn subscription(
    id: &str,
    title: &str,
    amount: &str,
    every: &str,
    next: Option<&str>,
    category: &str,
    remind: Option<u8>,
) -> Value {
    json!({
        "item": item(id, "module:budget-subscription", title), "amount": amount, "every": every,
        "first_renewal": "2026-12-05", "next_renewal": next, "category_id": category,
        "remind_days": remind
    })
}

fn m2_subscriptions_show_their_renewal_and_are_added() {
    let trial = on_budget(true, |trial| {
        trial.backend.set(
            "GET /budget/subscriptions",
            json!([
                subscription(
                    MUSIC,
                    "Müzik",
                    "59.99",
                    "month",
                    Some("2027-01-05"),
                    FUN,
                    Some(3)
                ),
                subscription(
                    &Uuid::from_u128(5).to_string(),
                    "Bulut",
                    "999",
                    "year",
                    None,
                    &Uuid::from_u128(6).to_string(),
                    None
                )
            ]),
        );
    });
    trial.until(|trial| page(trial).get_subscriptions().row_count() == 2);
    let music = page(&trial).get_subscriptions().row_data(0).unwrap();
    assert_eq!(music.fee, "59,99 TL / ay");
    assert!(music.next.starts_with("Sonraki yenileme: "));
    assert_eq!(
        music.note,
        "Eğlence kategorisine yazılır · 3 gün önce hatırlatılır"
    );
    let cloud = page(&trial).get_subscriptions().row_data(1).unwrap();
    assert_eq!(cloud.fee, "999 TL / yıl");
    assert_eq!(cloud.next, "Başka yenileme yok");
    assert_eq!(cloud.note, "Kategorisi silinmiş, ücret yazılmaz");

    // Two categories: one must be chosen.
    let day = Day {
        year: 2027,
        month: 1,
        day: 10,
    };
    page(&trial).invoke_create_subscription(
        "Film".into(),
        "149,90".into(),
        day.clone(),
        false,
        "".into(),
    );
    assert_eq!(
        page(&trial).get_subscription_category_error(),
        "Bir kategori seç."
    );
    page(&trial).invoke_create_subscription(
        "Film".into(),
        "149,90".into(),
        day.clone(),
        false,
        "45".into(),
    );
    assert_eq!(
        page(&trial).get_subscription_remind_error(),
        "0 ile 30 arasında bir gün sayısı yaz ya da boş bırak."
    );
    page(&trial).invoke_choose_category(FUN.into());
    page(&trial).set_every(1);
    trial.backend.set(
        "POST /budget/subscriptions",
        subscription(
            MUSIC,
            "Film",
            "149.90",
            "year",
            Some("2027-01-10"),
            FUN,
            None,
        ),
    );
    page(&trial).invoke_create_subscription("Film".into(), "149,90".into(), day, false, "".into());
    trial.until(|trial| page(trial).get_subscription_created() == 1);
    assert_eq!(
        trial.backend.body("POST /budget/subscriptions"),
        json!({
            "name": "Film", "amount": "149.90", "every": "year", "first_renewal": "2027-01-10",
            "category_id": FUN
        })
    );
}
