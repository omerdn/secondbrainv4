//! What the pickers ask for while the user types (T8.3.5): `client-core` answers, in the account's
//! language and date format.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use chrono::{Datelike, Local};
use client_core::i18n::Locale;
use client_testing::ui;
use client_ui::shell::AppWindow;
use client_ui::shell::values::{Choice, Choices, Colors, Dates, Day, Times};
use slint::{ComponentHandle, Model, ModelRc, SharedString};

fn window() -> AppWindow {
    ui::start();
    client_app::window(Locale::default()).unwrap()
}

fn day(year: i32, month: i32, day: i32) -> Day {
    Day { year, month, day }
}

#[test]
fn ux9_days_are_written_as_the_account_wants() {
    let window = window();
    let dates = window.global::<Dates<'_>>();
    let sixth = day(2026, 12, 6);
    let shown = || (dates.invoke_pattern(), dates.invoke_write(sixth.clone()));
    assert_eq!(shown(), ("GG.AA.YYYY".into(), "06.12.2026".into()));
    let masked = dates.invoke_mask("0612".into(), 4);
    assert_eq!((masked.text.as_str(), masked.cursor), ("06.12", 5));
    assert_eq!(dates.invoke_read("06.12.2026".into()), sixth);
    assert_eq!(dates.invoke_read("31.02.2026".into()), Day::default());
    assert_eq!(dates.invoke_write(Day::default()), "");
    assert!(dates.invoke_complete("31.02.2026".into()));

    // The profile changes while the window is open; `texts.rs` tests that it arrives here.
    dates.set_format("mm/dd/yyyy".into());
    assert_eq!(shown(), ("AA/GG/YYYY".into(), "12/06/2026".into()));
}

#[test]
fn the_calendar_speaks_the_language() {
    let window = window();
    let dates = window.global::<Dates<'_>>();
    let sixth = day(2026, 12, 6);
    assert_eq!(dates.invoke_heading(sixth.clone()), "Aralık 2026");
    let heads: Vec<SharedString> = dates.invoke_weekdays().iter().collect();
    assert_eq!((heads[0].as_str(), heads[6].as_str()), ("Pzt", "Paz"));
    let words = dates.invoke_words(sixth.clone());
    assert!(
        words.contains("Aralık 2026") && words.contains("Pazar"),
        "{words}"
    );
    assert_eq!(dates.invoke_weekday_of(sixth.clone()), 6);
    let weeks = dates.invoke_weeks(sixth.clone());
    assert_eq!(weeks.row_data(0), Some(day(2026, 11, 30)));
    assert_eq!(weeks.row_count(), 42);
    assert_eq!(dates.invoke_moved(sixth, 1, 1), day(2027, 1, 7));
    // Nothing is asked about no day.
    assert_eq!(dates.invoke_heading(Day::default()), "");
    assert_eq!(dates.invoke_weeks(Day::default()).row_count(), 0);

    let date = |it: chrono::NaiveDate| (it.year(), it.month(), it.day());
    let before = date(Local::now().date_naive());
    let today = dates.invoke_today();
    let after = date(Local::now().date_naive());
    let part = |value: i32| u32::try_from(value).unwrap();
    let today = (today.year, part(today.month), part(today.day));
    assert!(today == before || today == after);
}

#[test]
fn ux9_times_are_read_from_two_fields() {
    let window = window();
    let times = window.global::<Times<'_>>();
    let typed = times.invoke_hour("0730".into());
    assert_eq!((typed.hour.as_str(), typed.minute.as_str()), ("07", "30"));
    assert_eq!(times.invoke_minute("5x".into()), "5");
    assert_eq!(times.invoke_step("23".into(), 1, 23), "00");
    assert_eq!(times.invoke_two_digits(7), "07");
    let time = times.invoke_read("7".into(), "05".into());
    assert_eq!((time.given, time.hour, time.minute), (true, 7, 5));
    assert!(!times.invoke_read("24".into(), "".into()).given);
}

#[test]
fn choices_are_found_by_text_and_detail() {
    let window = window();
    let choices = window.global::<Choices<'_>>();
    let people = [
        ("Işık", "ada@example.com"),
        ("Ada", "isik@example.com"),
        ("Ali", ""),
    ];
    let people = people.map(|(text, detail)| Choice {
        text: text.into(),
        detail: detail.into(),
        ..Choice::default()
    });
    let found = |typed: &str| -> Vec<i32> {
        let people = ModelRc::from(people.clone());
        choices
            .invoke_matching(people, 3, typed.into())
            .iter()
            .collect()
    };
    assert_eq!(found(" "), [0, 1, 2]);
    assert_eq!(found("ADA"), [0, 1]);
    assert_eq!(found("EXAMPLE"), [0, 1]);
    assert!(found("yok").is_empty());
}

#[test]
fn g6a_colors_have_names() {
    let window = window();
    let colors = window.global::<Colors<'_>>();
    assert_eq!(colors.get_for_teams().row_count(), 6);
    let swatches = colors.invoke_swatches(colors.get_for_tags(), "#123456".into(), true);
    let names: Vec<_> = swatches.iter().map(|it| it.name.to_string()).collect();
    assert_eq!(names.len(), 10);
    assert_eq!(
        (names[0].as_str(), names[1].as_str()),
        ("Renksiz", "Kırmızı")
    );
    let red = swatches.row_data(1).unwrap();
    assert_eq!(red.color, slint::Color::from_rgb_u8(0xef, 0x44, 0x44));
}
