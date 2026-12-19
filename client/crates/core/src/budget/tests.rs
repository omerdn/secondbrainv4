use chrono::NaiveDate;
use rust_decimal::Decimal;
use uuid::Uuid;

use super::*;
use crate::contracts::items::Item;

fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

#[test]
fn m2_money_stays_a_decimal() {
    let tr = Language::Turkish;
    assert_eq!(money("1.250,50", tr), Ok(dec("1250.50")));
    assert_eq!(money("2.500", tr), Ok(dec("2500")));
    assert_eq!(money("99,90", tr), Ok(dec("99.90")));
    assert_eq!(money("0,1", tr), Ok(dec("0.1")));
    assert_eq!(money("12.5", Language::English), Ok(dec("12.5")));
    assert_eq!(money("0", tr), Err(Wrong::Positive));
    assert_eq!(money("-5", tr), Err(Wrong::Positive));
    assert_eq!(money("on lira", tr), Err(Wrong::InvalidNumber));
    // A tenth and two tenths make three, exactly.
    assert_eq!(
        money("0,1", tr).unwrap() + money("0,2", tr).unwrap(),
        dec("0.3")
    );
}

#[test]
fn m2_amounts_are_written_in_the_language() {
    assert_eq!(amount_text(dec("1250.50"), Language::Turkish), "1.250,5 TL");
    assert_eq!(amount_text(dec("1250.50"), Language::English), "1,250.5 TL");
    assert_eq!(amount_text(dec("999"), Language::Turkish), "999 TL");
    assert_eq!(
        amount_text(dec("1234567.891"), Language::Turkish),
        "1.234.567,891 TL"
    );
    assert_eq!(amount_text(dec("-1500"), Language::Turkish), "-1.500 TL");
    assert_eq!(amount_text(Decimal::ZERO, Language::Turkish), "0 TL");
}

#[test]
fn m2_a_category_needs_a_name_and_a_limit() {
    let tr = Language::Turkish;
    assert_eq!(
        category("  Market ", "2.500", tr),
        Ok(Category {
            name: "Market".into(),
            limit: dec("2500")
        })
    );
    assert_eq!(category(" ", "10", tr), Err((Field::Name, Wrong::Required)));
    assert_eq!(
        category("Kira", "", tr),
        Err((Field::Amount, Wrong::InvalidNumber))
    );
    assert_eq!(
        category("Kira", "0", tr),
        Err((Field::Amount, Wrong::Positive))
    );
}

#[test]
fn m2_a_subscription_is_checked_field_by_field() {
    let tr = Language::Turkish;
    let day = NaiveDate::from_ymd_opt(2027, 1, 5);
    let market = Uuid::from_u128(1);
    let typed = Typed {
        name: "Müzik",
        amount: "59,99",
        first_renewal: day,
        unfinished_day: false,
        remind_days: "3",
        category: Some(market),
    };
    assert_eq!(
        subscription(&typed, tr),
        Ok(NewSubscription {
            name: "Müzik".into(),
            amount: dec("59.99"),
            first_renewal: day.unwrap(),
            remind_days: Some(3),
            category: market,
        })
    );
    let no_reminder = Typed {
        remind_days: " ",
        ..typed.clone()
    };
    assert_eq!(subscription(&no_reminder, tr).unwrap().remind_days, None);
    let wrong = |typed: Typed<'_>| subscription(&typed, tr).unwrap_err();
    assert_eq!(
        wrong(Typed {
            name: "",
            ..typed.clone()
        }),
        (Field::Name, Wrong::Required)
    );
    assert_eq!(
        wrong(Typed {
            amount: "x",
            ..typed.clone()
        }),
        (Field::Amount, Wrong::InvalidNumber)
    );
    assert_eq!(
        wrong(Typed {
            first_renewal: None,
            ..typed.clone()
        }),
        (Field::FirstRenewal, Wrong::InvalidDay)
    );
    assert_eq!(
        wrong(Typed {
            unfinished_day: true,
            ..typed.clone()
        }),
        (Field::FirstRenewal, Wrong::InvalidDay)
    );
    for days in ["31", "-1", "2,5", "300"] {
        assert_eq!(
            wrong(Typed {
                remind_days: days,
                ..typed.clone()
            }),
            (Field::RemindDays, Wrong::Remind)
        );
    }
    assert_eq!(
        wrong(Typed {
            category: None,
            ..typed
        }),
        (Field::Category, Wrong::Category)
    );
}

#[test]
fn the_only_category_is_chosen_by_itself() {
    let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
    assert_eq!(chosen_category(None, &[a]), Some(a));
    assert_eq!(chosen_category(None, &[a, b]), None);
    assert_eq!(chosen_category(Some(b), &[a, b]), Some(b));
    // A category no longer there is not chosen.
    assert_eq!(chosen_category(Some(b), &[a]), Some(a));
}

#[test]
fn k2_the_bar_is_full_at_the_limit() {
    assert_eq!(share(Some(dec("50")), dec("200")), 0.25);
    assert_eq!(share(None, dec("200")), 0.0);
    assert_eq!(share(Some(dec("300")), dec("200")), 1.0);
    assert_eq!(share(Some(dec("10")), Decimal::ZERO), 0.0);
}

fn module(key: &str, available: bool) -> ModuleState {
    ModuleState {
        key: key.into(),
        enabled: available,
        available,
    }
}

#[test]
fn m1_only_available_modules_count() {
    let on = available(&[module("budget", true), module("calories", false)]);
    assert_eq!(on, ["budget"]);
    use crate::route::Screen;
    assert!(Screen::Budget.shown_with(&on));
    assert!(!Screen::Budget.shown_with(&[]));
    assert!(Screen::Tasks.shown_with(&[]));
}

fn subscription_of(every: Every, remind_days: Option<u8>) -> Subscription {
    let item: Item = serde_json::from_value(serde_json::json!({
        "id": Uuid::from_u128(9), "kind": SUBSCRIPTION_KIND, "title": "Müzik",
        "description": null, "owner": { "type": "user", "user_id": Uuid::from_u128(1) },
        "team_visibility": null, "created_by": Uuid::from_u128(1),
        "created_at": "2026-12-01T08:00:00Z", "updated_at": "2026-12-01T08:00:00Z",
        "last_touched_at": "2026-12-01T08:00:00Z", "archived_at": null, "deleted_at": null
    }))
    .unwrap();
    Subscription {
        item,
        amount: dec("59.99"),
        every,
        first_renewal: NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
        next_renewal: NaiveDate::from_ymd_opt(2027, 1, 5),
        category_id: Uuid::from_u128(2),
        remind_days,
    }
}

#[test]
fn m2_a_renewal_is_said_with_its_fee_and_reminder() {
    let tr = Language::Turkish;
    let monthly = subscription_of(Every::Month, Some(3));
    assert_eq!(fee_text(&monthly, tr), "59,99 TL / ay");
    assert_eq!(
        fee_text(&subscription_of(Every::Year, None), tr),
        "59,99 TL / yıl"
    );
    assert_eq!(
        subscription_note(&monthly, Some("Eğlence"), tr),
        "Eğlence kategorisine yazılır · 3 gün önce hatırlatılır"
    );
    assert_eq!(
        subscription_note(&subscription_of(Every::Month, Some(0)), None, tr),
        "Kategorisi silinmiş, ücret yazılmaz · Yenileme günü hatırlatılır"
    );
    assert_eq!(
        subscription_note(&subscription_of(Every::Month, None), Some("Ev"), tr),
        "Ev kategorisine yazılır"
    );
}
