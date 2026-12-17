//! Choosing a day, a time, one of a list, people and a color (T8.3.5, PRD `UX9`, `G6a`): with the
//! keyboard, the mouse, a finger and a screen reader, also where there is little room.
#![cfg(debug_assertions)] // `build.rs` writes the window only then.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;
use std::time::Duration;

use client_testing::core::colors;
use client_testing::core::i18n::{self, Key as TextKey, Language, Locale};
use client_testing::ui::{self, AccessibleRole, ElementHandle};
use slint::platform::{Key, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, LogicalSize, Model, ModelRc, SharedString, VecModel,
};

// The compiler's output, not ours.
#[allow(
    dead_code,
    unsafe_code,
    unreachable_pub,
    rust_2018_idioms,
    clippy::all,
    clippy::todo,
    clippy::unwrap_used
)]
mod window {
    include!(concat!(env!("OUT_DIR"), "/pickers.rs"));
}
use window::{
    Appearance, Choice, Choices, Colors, Dates, Day, MaskedDay, Pickers, Swatch, Texts, TimeOfDay,
    Times, Touch, TypedHour,
};

const CRATE: &str = env!("CARGO_MANIFEST_DIR");
const SETTLED: Duration = Duration::from_millis(400);

fn settle() {
    ui::advance(SETTLED);
}

fn day(year: i32, month: i32, day: i32) -> Day {
    Day { year, month, day }
}

fn time(hour: i32, minute: i32) -> TimeOfDay {
    TimeOfDay {
        given: true,
        hour,
        minute,
    }
}

/// As `values.rs` of the application, which has its own types; today is always 14 December 2026.
fn calculate(window: &Pickers) {
    use chrono_day::{from, to};
    let written = |format: &str| Locale::default().with_date_format_tag(format);
    let dates = window.global::<Dates<'_>>();
    dates.set_format("dd.mm.yyyy".into());
    dates.on_pattern_of(move |_, format| written(&format).day_pattern().into());
    dates.on_write_as(move |format, day| written(&format).day(from(&day).unwrap()).into());
    dates.on_read_as(move |format, typed| to(written(&format).parse_day(&typed)));
    dates.on_mask_as(move |format, typed, cursor| {
        let cursor = usize::try_from(cursor).unwrap();
        let (text, cursor) = written(&format).mask_day_at(&typed, cursor);
        MaskedDay {
            text: text.into(),
            cursor: i32::try_from(cursor).unwrap(),
        }
    });
    dates.on_complete(|typed| i18n::is_complete_day(&typed));
    dates.on_heading_in(|_, day| {
        let heading = from(&day).map(|day| Language::Turkish.month_and_year(day));
        heading.unwrap_or_default().into()
    });
    dates.on_weekdays_in(|_| {
        let names = Language::Turkish.weekdays_from_monday();
        ModelRc::from(names.map(SharedString::from))
    });
    dates.on_words_in(|_, day| {
        let style = i18n::DayStyle {
            month: i18n::Width::Long,
            year: true,
            weekday: None,
        };
        let words = from(&day).map(|day| Language::Turkish.day_in_words(day, style));
        words.unwrap_or_default().into()
    });
    dates.on_weeks(|day| {
        let days = from(&day).map(|day| i18n::month_grid(day).map(to).to_vec());
        ModelRc::from(days.unwrap_or_default().as_slice())
    });
    dates
        .on_moved(|day, months, days| to(Some(i18n::shift_day(from(&day).unwrap(), months, days))));
    dates.on_weekday_of(|day| chrono_day::weekday(&day));
    dates.on_today(|| day(2026, 12, 14));

    let times = window.global::<Times<'_>>();
    times.on_hour(|typed| {
        let (hour, minute) = i18n::hour_digits(&typed);
        TypedHour {
            hour: hour.into(),
            minute: minute.unwrap_or_default().into(),
        }
    });
    times.on_minute(|typed| i18n::minute_digits(&typed).into());
    times.on_step(|typed, by, largest| {
        i18n::step_time(&typed, by, u32::try_from(largest).unwrap()).into()
    });
    times.on_read(|hour, minute| {
        let given = i18n::time_of(&hour, &minute).is_some();
        let part = |text: &str| if given { text.parse().unwrap_or(0) } else { 0 };
        TimeOfDay {
            given,
            hour: part(&hour),
            minute: part(&minute),
        }
    });
    times.on_two_digits(|number| format!("{number:02}").into());

    window
        .global::<Choices<'_>>()
        .on_matching(|choices, _, typed| {
            let found = (0..).zip(choices.iter()).filter(|(_, it)| {
                i18n::contains(&it.text, &typed) || i18n::contains(&it.detail, &typed)
            });
            found
                .map(|(place, _)| place)
                .collect::<Vec<i32>>()
                .as_slice()
                .into()
        });

    let shown = window.global::<Colors<'_>>();
    shown.set_for_tags(ModelRc::from(colors::TAG_COLORS.map(SharedString::from)));
    shown.on_swatches_in(|_, offered, chosen, none| {
        let nothing = none.then(|| Swatch {
            name: "Renksiz".into(),
            ..Swatch::default()
        });
        let offered = colors::with_chosen(offered.iter().map(String::from).collect(), &chosen);
        let swatches = offered.iter().map(|code| {
            let [red, green, blue] = colors::channels(code).unwrap();
            Swatch {
                code: code.into(),
                color: slint::Color::from_rgb_u8(red, green, blue),
                name: colors::name(code, Language::Turkish).into(),
            }
        });
        nothing
            .into_iter()
            .chain(swatches)
            .collect::<Vec<_>>()
            .as_slice()
            .into()
    });
}

/// Between the window's days and the ones of `client-core`.
mod chrono_day {
    use super::Day;
    use client_testing::core::i18n::Locale;

    pub(super) fn from(day: &Day) -> Option<chrono::NaiveDate> {
        Locale::default().parse_day(&format!("{:02}.{:02}.{:04}", day.day, day.month, day.year))
    }

    pub(super) fn to(date: Option<chrono::NaiveDate>) -> Day {
        use chrono::Datelike;
        date.map_or_else(Day::default, |date| Day {
            year: date.year(),
            month: i32::try_from(date.month()).unwrap(),
            day: i32::try_from(date.day()).unwrap(),
        })
    }

    pub(super) fn weekday(day: &Day) -> i32 {
        use chrono::Datelike;
        i32::try_from(from(day).unwrap().weekday().num_days_from_monday()).unwrap()
    }
}

const PEOPLE: [(&str, &str); 6] = [
    ("Ada Yılmaz", "ada@example.com"),
    ("Işık Demir", "isik@example.com"),
    ("İlker Şahin", "ilker@example.com"),
    ("Mehmet Kaya", "mehmet@example.com"),
    ("Selin Arslan", "selin@example.com"),
    ("Zeynep Çelik", "zeynep@example.com"),
];

fn pickers() -> Pickers {
    ui::start();
    let window = Pickers::new().unwrap();
    calculate(&window);
    let texts = window.global::<Texts<'_>>();
    texts.on_lookup(|_, key, values| {
        let key = TextKey::find(&key).expect("the text exists");
        let values: Vec<_> = values.iter().collect();
        let values: Vec<_> = values
            .iter()
            .map(|it| (it.name.as_str(), it.value.as_str()))
            .collect();
        Language::Turkish.fill(key, &values).into()
    });
    texts.on_initials_of(|_, name| Language::Turkish.initials(&name).into());
    let choice = |text: &str| Choice {
        text: text.into(),
        ..Choice::default()
    };
    let zones: Vec<_> = (0..600).map(|at| choice(&format!("Bölge {at}"))).collect();
    window.set_zones(zones.as_slice().into());
    window.set_priorities(["Düşük", "Orta", "Yüksek"].map(choice).into());
    let people = PEOPLE.map(|(name, address)| Choice {
        detail: address.into(),
        ..choice(name)
    });
    let people = Rc::new(VecModel::from(people.to_vec()));
    window.set_people(people.clone().into());
    window.on_toggled(move |index, on| {
        let index = usize::try_from(index).unwrap();
        let mut person = people.row_data(index).unwrap();
        person.chosen = on;
        people.set_row_data(index, person);
    });
    window.show().unwrap();
    settle();
    window
}

fn field(window: &Pickers, label: &str) -> ElementHandle {
    ui::element(window, label)
}

fn text_of(window: &Pickers, label: &str) -> String {
    field(window, label).accessible_value().unwrap().to_string()
}

fn focus(window: &Pickers, label: &str) {
    ui::click(&field(window, label));
    settle();
}

fn log(window: &Pickers) -> String {
    let log = window.get_log();
    window.set_log("".into());
    log.trim().to_owned()
}

fn chosen_people(window: &Pickers) -> Vec<String> {
    let people = window.get_people();
    let chosen = people.iter().filter(|it| it.chosen);
    chosen.map(|it| it.text.to_string()).collect()
}

/// The rows there are now, of any list.
fn rows(window: &Pickers) -> Vec<String> {
    ElementHandle::find_by_element_type_name(window, "TouchArea")
        .filter(|it| it.accessible_role() == Some(AccessibleRole::ListItem))
        .map(|it| it.accessible_label().unwrap().to_string())
        .collect()
}

/// Those of the long list; the people are behind it.
fn zones(window: &Pickers) -> Vec<String> {
    let mut rows = rows(window);
    rows.retain(|it| it.starts_with("Bölge"));
    rows
}

#[test]
fn ux9_a_day_is_typed_without_separators() {
    let window = pickers();
    focus(&window, "Bitiş");
    ui::type_text(&window, "0612");
    assert_eq!(text_of(&window, "Bitiş"), "06.12");
    settle();
    assert!(window.get_unfinished());
    assert!(
        ui::elements(&window, "Tarihi tamamla.").is_empty(),
        "still typing"
    );
    ui::type_text(&window, "2026");
    assert_eq!(text_of(&window, "Bitiş"), "06.12.2026");
    assert_eq!(window.get_day(), day(2026, 12, 6));
    assert_eq!(log(&window), "gün 6.12.2026");

    // In the middle, the cursor stays where it was.
    for _ in 0..5 {
        ui::press(&window, Key::LeftArrow);
    }
    ui::press(&window, Key::Backspace);
    assert_eq!(text_of(&window, "Bitiş"), "06.12.026");
    assert_eq!(window.get_day(), Day::default(), "not a day any more");
    assert_eq!(log(&window), "gün 0.0.0");
    ui::type_text(&window, "1");
    assert_eq!(text_of(&window, "Bitiş"), "06.11.2026");
    assert_eq!(window.get_day(), day(2026, 11, 6));
}

#[test]
fn ux9_what_is_no_day_is_told() {
    let window = pickers();
    focus(&window, "Bitiş");
    ui::type_text(&window, "31022026");
    settle();
    assert!(!ui::elements(&window, "Böyle bir tarih yok.").is_empty());
    assert!(window.get_unfinished());
    assert_eq!(window.get_day(), Day::default());
    ui::press(&window, Key::Backspace);
    settle();
    assert!(ui::elements(&window, "Böyle bir tarih yok.").is_empty());
    ui::press(&window, Key::Tab);
    settle();
    assert!(!ui::elements(&window, "Tarihi tamamla.").is_empty());
}

#[test]
fn a_day_from_outside_and_another_format_are_shown() {
    let window = pickers();
    window.set_day(day(2026, 12, 14));
    settle();
    assert_eq!(text_of(&window, "Bitiş"), "14.12.2026");
    window.global::<Dates<'_>>().set_format("mm/dd/yyyy".into());
    settle();
    assert_eq!(text_of(&window, "Bitiş"), "12/14/2026");
    window.set_day(Day::default());
    settle();
    assert_eq!(text_of(&window, "Bitiş"), "");
    assert_eq!(log(&window), "", "only what the user does is told");
}

const CALENDAR: &str = "Takvimden seç: Bitiş";

#[test]
fn ux9_a_day_is_picked_from_the_calendar() {
    let window = pickers();
    let open = || {
        ui::click(&ui::element(&window, CALENDAR));
        settle();
        assert_eq!(window.get_open(), "takvim");
    };
    open();
    assert!(
        !ui::elements(&window, "Aralık 2026").is_empty(),
        "this month"
    );
    ui::click(&ui::element(&window, "Sonraki ay"));
    settle();
    assert_eq!(window.get_open(), "takvim");
    ui::click(&ui::element(&window, "31 Ocak 2027"));
    settle();
    assert_eq!(window.get_open(), "");
    assert_eq!(window.get_day(), day(2027, 1, 31));
    assert_eq!(text_of(&window, "Bitiş"), "31.01.2027");

    // It opens where the day is, and today is one press away.
    open();
    let chosen = ui::element(&window, "31 Ocak 2027");
    assert_eq!(chosen.accessible_item_selected(), Some(true));
    ui::click(&ui::element(&window, "Bugün"));
    settle();
    assert_eq!(window.get_day(), day(2026, 12, 14));
    assert_eq!(log(&window), "gün 31.1.2027 gün 14.12.2026");
}

#[test]
fn the_calendar_is_used_with_the_keyboard() {
    let window = pickers();
    window.set_day(day(2026, 12, 14));
    settle();
    ui::press(&window, Key::Tab);
    ui::press(&window, Key::Tab);
    let picked_after = |keys: &[Key]| {
        ui::press(&window, Key::Return);
        settle();
        for key in keys {
            ui::press(&window, *key);
        }
        ui::press(&window, Key::Return);
        settle();
        assert_eq!(window.get_open(), "");
        window.get_day()
    };
    use Key::{DownArrow, End, Home, LeftArrow, PageDown, PageUp, RightArrow, UpArrow};
    assert_eq!(picked_after(&[RightArrow, DownArrow]), day(2026, 12, 22));
    assert_eq!(picked_after(&[End]), day(2026, 12, 27));
    assert_eq!(picked_after(&[Home, LeftArrow]), day(2026, 12, 20));
    assert_eq!(picked_after(&[UpArrow, PageDown]), day(2027, 1, 13));
    assert_eq!(picked_after(&[PageUp, PageUp]), day(2026, 11, 13));
    ui::press(&window, Key::Return);
    settle();
    ui::press(&window, Key::DownArrow);
    ui::press(&window, Key::Escape);
    settle();
    assert_eq!(window.get_open(), "");
    assert_eq!(window.get_day(), day(2026, 11, 13));
    // The focus is back on the button.
    ui::press(&window, Key::Return);
    settle();
    assert_eq!(window.get_open(), "takvim");
}

#[test]
fn ux9_hour_and_minute_are_typed_one_after_the_other() {
    let window = pickers();
    focus(&window, "Saat");
    ui::type_text(&window, "07");
    settle();
    assert_eq!(window.get_time(), time(7, 0));
    ui::type_text(&window, "3");
    settle();
    ui::type_text(&window, "0");
    settle();
    assert_eq!(window.get_time(), time(7, 30));
    assert_eq!(text_of(&window, "Saat"), "07");
    assert_eq!(text_of(&window, "Dakika"), "30");

    // One digit is enough, and it gets its zero when the field is left.
    focus(&window, "Saat");
    ui::type_text(&window, "9");
    ui::press(&window, Key::Tab);
    focus(&window, "Bitiş");
    assert_eq!(text_of(&window, "Saat"), "09");
    assert_eq!(window.get_time(), time(9, 30));
}

#[test]
fn ux9_hour_and_minute_move_with_arrows_and_buttons() {
    let window = pickers();
    window.set_time(time(23, 59));
    settle();
    focus(&window, "Saat");
    ui::press(&window, Key::UpArrow);
    assert_eq!(window.get_time(), time(0, 59));
    ui::press(&window, Key::DownArrow);
    assert_eq!(window.get_time(), time(23, 59));
    ui::click(&ui::element(&window, "Dakikayı artır"));
    ui::click(&ui::element(&window, "Saati azalt"));
    assert_eq!(window.get_time(), time(22, 0));
    settle();
    assert_eq!(window.get_focused(), "Saat", "a step does not move on");

    let minute = field(&window, "Dakika");
    assert_eq!(minute.accessible_role(), Some(AccessibleRole::Spinbox));
    assert_eq!(minute.accessible_value_maximum(), Some(59.0));
    minute.invoke_accessible_decrement_action();
    assert_eq!(window.get_time(), time(22, 59));
    assert_eq!(
        log(&window),
        "saat 0:59 saat 23:59 saat 23:0 saat 22:0 saat 22:59"
    );
}

#[test]
fn ux9_a_step_from_nothing_starts_at_the_time_that_is_hinted() {
    let window = pickers();
    ui::click(&ui::element(&window, "Dakikayı artır"));
    assert_eq!(window.get_time(), time(8, 1));
    window.set_time(TimeOfDay::default());
    settle();
    ui::click(&ui::element(&window, "Saati artır"));
    assert_eq!(window.get_time(), time(9, 0));
}

#[test]
fn ux9_what_is_no_time_is_told_after_the_field() {
    let window = pickers();
    focus(&window, "Saat");
    ui::type_text(&window, "27");
    settle();
    assert!(window.get_unfinished());
    assert!(ui::elements(&window, "Böyle bir saat yok.").is_empty());
    focus(&window, "Bitiş");
    assert!(!ui::elements(&window, "Böyle bir saat yok.").is_empty());
    assert!(!window.get_time().given);
}

#[test]
fn a_long_list_has_only_the_rows_in_sight() {
    let window = pickers();
    window.set_zone(300);
    ui::click(&field(&window, "Saat dilimi"));
    settle();
    assert_eq!(window.get_open(), "dilim");
    let there = zones(&window);
    assert!(there.contains(&"Bölge 300".to_owned()), "{there:?}");
    assert!(there.len() < 12, "{} rows", there.len());
    let chosen = ui::element(&window, "Bölge 300");
    assert_eq!(chosen.accessible_item_index(), Some(300));
    assert_eq!(chosen.accessible_item_selected(), Some(true));

    // The wheel brings others.
    let position = chosen.absolute_position();
    window
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(position.x + 9.0, position.y + 9.0),
            delta_x: 0.0,
            delta_y: -3600.0,
        });
    settle();
    let there = zones(&window);
    assert!(there.contains(&"Bölge 400".to_owned()), "{there:?}");
    assert!(there.len() < 12);
    ui::click(&ui::element(&window, "Bölge 400"));
    settle();
    assert_eq!(window.get_open(), "");
    assert_eq!(window.get_zone(), 400);
    assert_eq!(text_of(&window, "Saat dilimi"), "Bölge 400");
}

#[test]
fn a_long_list_is_searched_with_the_keyboard() {
    let window = pickers();
    for _ in 0..10 {
        ui::press(&window, Key::Tab);
        if window.get_focused() == "Saat dilimi" {
            break;
        }
    }
    assert_eq!(window.get_focused(), "Saat dilimi");
    ui::press(&window, Key::DownArrow);
    settle();
    ui::type_text(&window, "BÖLGE 59");
    settle();
    assert_eq!(zones(&window).first().unwrap(), "Bölge 59");
    ui::press(&window, Key::DownArrow);
    ui::press(&window, Key::DownArrow);
    ui::press(&window, Key::Return);
    settle();
    assert_eq!(window.get_zone(), 591);
    assert_eq!(window.get_focused(), "Saat dilimi");

    ui::press(&window, Key::Return);
    settle();
    ui::type_text(&window, "yok böyle");
    settle();
    assert!(zones(&window).is_empty());
    assert!(!ui::elements(&window, "Aramaya uyan seçenek yok.").is_empty());
    ui::press(&window, Key::Return);
    ui::press(&window, Key::Escape);
    settle();
    assert_eq!(window.get_open(), "");
    assert_eq!(window.get_zone(), 591);
}

#[test]
fn the_arrow_keys_bring_rows_into_sight() {
    let window = pickers();
    window.set_zone(0);
    ui::click(&field(&window, "Saat dilimi"));
    settle();
    ui::press(&window, Key::UpArrow);
    settle();
    assert!(rows(&window).contains(&"Bölge 599".to_owned()));
    ui::press(&window, Key::DownArrow);
    ui::press(&window, Key::PageDown);
    ui::press(&window, Key::PageDown);
    settle();
    ui::press(&window, Key::Return);
    settle();
    assert!(
        (8..16).contains(&window.get_zone()),
        "{}",
        window.get_zone()
    );
}

#[test]
fn a_short_list_has_no_search() {
    let window = pickers();
    let chip = field(&window, "Öncelik");
    assert_eq!(chip.accessible_role(), Some(AccessibleRole::Combobox));
    assert_eq!(chip.accessible_value().unwrap(), "Orta");
    ui::click(&chip);
    settle();
    assert!(ui::elements(&window, "Listede ara").is_empty());
    ui::press(&window, Key::End);
    ui::press(&window, ' ');
    settle();
    assert_eq!(window.get_priority(), 2);
    assert_eq!(window.get_open(), "");
}

#[test]
fn several_people_are_found_and_chosen() {
    let window = pickers();
    focus(&window, "Arkadaşlarında ara");
    ui::type_text(&window, "ılker");
    settle();
    assert_eq!(rows(&window), ["İlker Şahin, ilker@example.com"]);
    ui::press(&window, Key::Return);
    assert_eq!(chosen_people(&window), ["İlker Şahin"]);
    for _ in 0..5 {
        ui::press(&window, Key::Backspace);
    }
    // By the address, and the first one is still chosen.
    ui::type_text(&window, "selin@");
    settle();
    ui::click(&ui::element(&window, "Selin Arslan, selin@example.com"));
    assert_eq!(chosen_people(&window), ["İlker Şahin", "Selin Arslan"]);
    for _ in 0..6 {
        ui::press(&window, Key::Backspace);
    }
    settle();
    assert_eq!(rows(&window).len(), PEOPLE.len());
    let person = ui::element(&window, "İlker Şahin, ilker@example.com");
    assert_eq!(person.accessible_checked(), Some(true));
    person.invoke_accessible_default_action();
    assert_eq!(chosen_people(&window), ["Selin Arslan"]);
    ui::type_text(&window, "kimse");
    settle();
    assert!(!ui::elements(&window, "Aramaya uyan arkadaş yok.").is_empty());
}

#[test]
fn g6a_a_color_is_chosen_by_name() {
    let window = pickers();
    let checked = |name: &str| ui::elements(&window, name)[0].accessible_checked();
    assert_eq!(checked("Renksiz"), Some(true));
    let red = ui::element(&window, "Kırmızı");
    assert_eq!(red.accessible_role(), Some(AccessibleRole::RadioButton));
    ui::click(&red);
    settle();
    assert_eq!(window.get_tint(), "#ef4444");
    assert_eq!(checked("Kırmızı"), Some(true));
    assert_eq!(checked("Renksiz"), Some(false));
    ui::element(&window, "Mavi").invoke_accessible_default_action();
    assert_eq!(window.get_tint(), "#3b82f6");
    // One that is not offered can be there, too.
    window.set_tint("#123456".into());
    settle();
    assert_eq!(checked("Renk #123456"), Some(true));
}

#[test]
fn g6a_a_column_gets_its_color_from_a_menu() {
    let window = pickers();
    ui::click(&ui::element(&window, "Sütun rengi"));
    settle();
    assert_eq!(window.get_open(), "renk");
    ui::press(&window, Key::RightArrow);
    settle();
    assert_eq!(window.get_tint(), "#ef4444");
    ui::press(&window, Key::DownArrow);
    settle();
    assert_eq!(window.get_tint(), "#3b82f6", "the one below");
    ui::press(&window, Key::Home);
    settle();
    assert_eq!(window.get_tint(), "");
    ui::press(&window, Key::End);
    settle();
    assert_eq!(window.get_tint(), "#ec4899");
    ui::press(&window, Key::Return);
    settle();
    assert_eq!(window.get_open(), "");
}

#[test]
fn what_is_disabled_does_nothing() {
    let window = pickers();
    window.set_disabled(true);
    settle();
    for name in [
        "Bitiş",
        "Saat",
        "Dakikayı artır",
        CALENDAR,
        "Saat dilimi",
        "Öncelik",
        "Kırmızı",
    ] {
        let element = field(&window, name);
        ui::click(&element);
        element.invoke_accessible_default_action();
        element.invoke_accessible_increment_action();
        element.invoke_accessible_expand_action();
        settle();
        assert_eq!(element.accessible_enabled(), Some(false), "{name}");
    }
    assert_eq!(window.get_open(), "");
    assert_eq!(window.get_tint(), "");
    assert_eq!(log(&window), "");
}

/// Opened at the bottom of a small phone with the keyboard there, in a large window, and in one that is
/// lower than a calendar: there the days are in sight, the rest is scrolled to.
#[test]
fn what_opens_stays_inside_the_window() {
    let window = pickers();
    for (width, height, keyboard) in [
        (320.0, 568.0, 0.0),
        (320.0, 568.0, 216.0),
        (1100.0, 720.0, 0.0),
        (900.0, 300.0, 0.0),
    ] {
        window.window().set_size(LogicalSize::new(width, height));
        window.set_keyboard(keyboard);
        for finger in [false, true] {
            window.global::<Touch<'_>>().set_finger(finger);
            settle();
            for (opener, inside) in [(CALENDAR, "14 Aralık 2026"), ("Saat dilimi", "Bölge 0")] {
                let element = field(&window, opener);
                if element.absolute_position().y + element.size().height > height {
                    continue;
                }
                ui::click(&element);
                settle();
                assert_ne!(window.get_open(), "", "{opener}");
                let shown = ui::element(&window, inside);
                let (corner, size) = (shown.absolute_position(), shown.size());
                let free = height - keyboard;
                assert!(
                    corner.x >= 8.0 && corner.x + size.width <= width - 8.0,
                    "{opener} at {width}"
                );
                assert!(
                    corner.y >= 8.0 && corner.y + size.height <= free - 8.0,
                    "{opener} at {height}: {corner:?} {size:?}"
                );
                ui::press(&window, Key::Escape);
                settle();
            }
        }
    }
}

#[test]
fn the_pickers_look_as_agreed() {
    let window = pickers();
    window.set_day(day(2026, 12, 24));
    window.set_time(time(7, 30));
    window.set_zone(300);
    window.set_tint("#22c55e".into());
    window.invoke_toggled(1, true);
    settle();
    ui::assert_screenshots(&window, CRATE, "pickers");
    ui::click(&ui::element(&window, CALENDAR));
    settle();
    ui::assert_screenshots(&window, CRATE, "pickers-calendar");
    ui::press(&window, Key::Escape);
    settle();
    ui::click(&field(&window, "Saat dilimi"));
    settle();
    ui::assert_screenshots(&window, CRATE, "pickers-list");
}

/// Every control is reached with Tab alone, in the order the page is read, and Shift+Tab goes the
/// same way back (T8.3.7, PRD `UX1`).
#[test]
fn the_keyboard_reaches_everything_in_reading_order() {
    let window = pickers();
    let order = ui::tab_order(&window);
    assert!(!order.is_empty());
    assert_eq!(
        ui::out_of_keyboard_reach(&window, &order),
        Vec::<String>::new()
    );
    assert_eq!(
        ui::against_reading_order(&window, &order),
        Vec::<String>::new(),
        "{order:?}"
    );
    let mut back = ui::back_tab_order(&window);
    back.reverse();
    back.rotate_right(1);
    let mut forth = order.clone();
    forth.rotate_left(order.iter().position(|it| *it == back[0]).unwrap());
    assert_eq!(back, forth);
}

/// Twice the usual text (T8.3.7): fields grow with their text, also on a phone.
#[test]
fn large_text_still_fits() {
    let window = pickers();
    window.global::<Appearance<'_>>().set_text_scale(2.0);
    ui::set_shape(&window, ui::Shape::Narrow);
    settle();
    let picture = window.window().take_snapshot().unwrap();
    ui::assert_pictures(CRATE, &[("large-text-pickers".to_owned(), picture)]);
}
