//! Charts (T8.3.6, PRD `R8`, `R15`, `D4`, `K3`): states differ in shape and lightness, not only in
//! color; every value reaches the screen reader as text; a year's heat map is drawn quickly and is
//! used with the keyboard.
#![cfg(debug_assertions)] // `build.rs` writes the window only then.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::{Duration, Instant};

use chrono::{Datelike, NaiveDate};
use client_testing::core::charts::{self, Grid, HeatLevel as Level, StripState as State};
use client_testing::ui::{self, AccessibleRole, Look, Picture, Shape};
use slint::platform::Key;
use slint::{ComponentHandle, ModelRc, SharedString};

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
    include!(concat!(env!("OUT_DIR"), "/charts.rs"));
}
use window::{Bar, ChartMark, Charts, HeatCell, HeatLevel, StripDay, StripState, Texts};

const CRATE: &str = env!("CARGO_MANIFEST_DIR");
const MONTHS: [&str; 12] = [
    "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
];

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 17).unwrap()
}

fn level(level: Level) -> HeatLevel {
    match level {
        Level::Off => HeatLevel::Off,
        Level::None => HeatLevel::None,
        Level::Low => HeatLevel::Low,
        Level::Middle => HeatLevel::Middle,
        Level::High => HeatLevel::High,
        Level::Full => HeatLevel::Full,
    }
}

/// A routine done four times a day, not on Sundays, more often lately; the same every run.
fn day_of(index: u32, date: NaiveDate) -> (bool, u32) {
    let scheduled = date.weekday() != chrono::Weekday::Sun;
    let seed = index.wrapping_mul(2_654_435_761) >> 7;
    let done = if index > 200 { seed % 5 } else { seed % 7 / 2 };
    (scheduled, done.min(4))
}

/// The day's words, as the screen would write them.
fn words(date: NaiveDate, scheduled: bool, done: u32) -> String {
    if scheduled {
        format!("{date}: {done} / 4")
    } else {
        format!("{date}: tekrar yok")
    }
}

fn year() -> Vec<HeatCell> {
    let grid = Grid::year(today());
    (0..grid.days)
        .map(|index| {
            let date = grid.day(index).unwrap();
            let (scheduled, done) = day_of(index, date);
            HeatCell {
                level: level(charts::heat_level(scheduled, done, 4)),
                label: words(date, scheduled, done).into(),
            }
        })
        .collect()
}

fn week() -> Vec<StripDay> {
    let names = ["Cum", "Cmt", "Paz", "Pzt", "Sal", "Çar", "Bugün"];
    let spoken = [
        "Cuma 1 / 2",
        "Cumartesi tamamlandı",
        "Pazar tekrar yok",
        "Pazartesi yapılmadı",
        "Salı tamamlandı",
        "Çarşamba 1 / 4",
        "Bugün 0 / 2",
    ];
    let days = [
        (true, 1, 2),
        (true, 2, 2),
        (false, 0, 2),
        (true, 0, 2),
        (true, 2, 2),
        (true, 1, 4),
        (true, 0, 2),
    ];
    (0..7)
        .map(|index| {
            let (scheduled, done, target) = days[index];
            let state = match charts::strip_state(scheduled, done, target) {
                State::Full => StripState::Full,
                State::Partial => StripState::Partial,
                State::Missed => StripState::Missed,
                State::Off => StripState::Off,
            };
            StripDay {
                state,
                share: charts::share(done, target),
                name: names[index].into(),
                label: spoken[index].into(),
                today: index == 6,
            }
        })
        .collect()
}

fn bars(values: &[Option<f64>], name: impl Fn(usize) -> String) -> Vec<Bar> {
    let last = values.len() - 1;
    charts::bar_shares(values)
        .into_iter()
        .zip(values)
        .enumerate()
        .map(|(index, (share, value))| Bar {
            given: share.is_some(),
            share: share.unwrap_or_default(),
            name: name(index).into(),
            label: match value {
                Some(value) => format!("Gün {}: {value} dakika", index + 1),
                None => format!("Gün {}: kayıt yok", index + 1),
            }
            .into(),
            strong: index == last,
        })
        .collect()
}

fn charts() -> Charts {
    ui::start();
    let window = Charts::new().unwrap();
    window.global::<Texts<'_>>().on_lookup(|_, key, _| {
        let text = match key.as_str() {
            "routines.less" => "Az",
            "routines.more" => "Çok",
            _ => "?",
        };
        text.into()
    });
    let grid = Grid::year(today());
    let months: Vec<ChartMark> = grid
        .months()
        .into_iter()
        .map(|(column, month)| ChartMark {
            at: i32::try_from(column).unwrap(),
            text: MONTHS[month as usize - 1].into(),
        })
        .collect();
    let weekdays = ["Pzt", "", "Çar", "", "Cum", "", ""].map(SharedString::from);
    window.set_year(ModelRc::from(year().as_slice()));
    window.set_months(ModelRc::from(months.as_slice()));
    window.set_weekdays(ModelRc::from(weekdays.as_slice()));
    window.set_week(ModelRc::from(week().as_slice()));
    let seven = [
        Some(40.0),
        Some(0.0),
        None,
        Some(25.0),
        Some(90.0),
        Some(10.0),
        Some(60.0),
    ];
    let days = ["Cum", "Cmt", "Paz", "Pzt", "Sal", "Çar", "Per"];
    window.set_days(ModelRc::from(
        bars(&seven, |index| days[index].to_owned()).as_slice(),
    ));
    let thirty: Vec<Option<f64>> = (0_u32..30)
        .map(|day| (day % 6 != 4).then(|| f64::from(day * 37 % 11) * 1.5))
        .collect();
    let edges = |index| match index {
        0 => "18 Kas".to_owned(),
        29 => "17 Ara".to_owned(),
        _ => String::new(),
    };
    window.set_month(ModelRc::from(bars(&thirty, edges).as_slice()));
    window.set_progress(0.3);
    window.set_done(1);
    window.set_target(2);
    window.show().unwrap();
    ui::advance(Duration::from_millis(400));
    window
}

/// Lightness of every pixel, as a screen without color shows it.
fn lightness(picture: &Picture) -> Vec<i32> {
    picture
        .as_slice()
        .iter()
        .map(|pixel| {
            let (r, g, b) = (i32::from(pixel.r), i32::from(pixel.g), i32::from(pixel.b));
            (r * 299 + g * 587 + b * 114) / 1000
        })
        .collect()
}

/// Two drawings of the same size differ without color if enough pixels differ clearly in lightness.
fn differ_without_color(one: &Picture, other: &Picture) -> bool {
    // Boxes of a strip may differ by a pixel in width: the common part is compared.
    let (width, height) = (
        one.width().min(other.width()),
        one.height().min(other.height()),
    );
    let (first, second) = (lightness(one), lightness(other));
    let at = |pixels: &[i32], picture: &Picture, x: u32, y: u32| {
        pixels[(y * picture.width() + x) as usize]
    };
    let mut clear = 0;
    for y in 0..height {
        for x in 0..width {
            if (at(&first, one, x, y) - at(&second, other, x, y)).abs() >= 16 {
                clear += 1;
            }
        }
    }
    clear >= 6
}

fn all_differ(window: &Charts, labels: &[String], what: &str) {
    let pictures: Vec<Picture> = labels
        .iter()
        .map(|label| ui::picture_of(window, &ui::element(window, label), 0))
        .collect();
    for (one, first) in pictures.iter().enumerate() {
        for (other, second) in pictures.iter().enumerate().skip(one + 1) {
            assert!(
                differ_without_color(first, second),
                "{what}: {} and {} look the same without color",
                labels[one],
                labels[other]
            );
        }
    }
}

#[test]
fn states_differ_without_color() {
    let window = charts();
    let grid = Grid::year(today());
    let cells = year();
    for look in [Look::Day, Look::Evening] {
        ui::set_look(look);
        ui::advance(Duration::from_secs(1));
        // One day of each level.
        let mut labels = Vec::new();
        for wanted in [
            HeatLevel::Off,
            HeatLevel::None,
            HeatLevel::Low,
            HeatLevel::Middle,
            HeatLevel::High,
            HeatLevel::Full,
        ] {
            let index = cells.iter().rposition(|cell| cell.level == wanted);
            let index = index.unwrap_or_else(|| panic!("a day at {wanted:?}"));
            assert!(u32::try_from(index).unwrap() < grid.days);
            labels.push(cells[index].label.to_string());
        }
        all_differ(&window, &labels, "heat map");

        let strip: Vec<String> = week().iter().map(|day| day.label.to_string()).collect();
        // Friday is partial, Saturday full, Sunday without an occurrence, Monday missed, today open.
        let shapes = [0, 1, 2, 3, 6].map(|index| strip[index].clone());
        all_differ(&window, &shapes, "week strip");
    }
    ui::set_look(Look::Day);
}

#[test]
fn values_are_told_as_text() {
    let window = charts();

    let ring = ui::element(&window, "İlerleme");
    assert_eq!(
        ring.accessible_role(),
        Some(AccessibleRole::ProgressIndicator)
    );
    assert_eq!(ring.accessible_value().as_deref(), Some("%30"));
    let done = ui::element(&window, "Tamamlanan");
    assert_eq!(done.accessible_value().as_deref(), Some("%100"));
    let bar = ui::element(&window, "Plana göre");
    assert_eq!(
        bar.accessible_role(),
        Some(AccessibleRole::ProgressIndicator)
    );
    assert_eq!(bar.accessible_value().as_deref(), Some("%30"));
    let pips = ui::element(&window, "Bugün");
    assert_eq!(pips.accessible_value().as_deref(), Some("1 / 2"));
    assert_eq!(pips.accessible_value_maximum(), Some(2.0));
    // A long target is a bar, and still says its value.
    assert_eq!(
        ui::element(&window, "Bu ay").accessible_value().as_deref(),
        Some("7 / 20")
    );

    for day in week() {
        let element = ui::element(&window, &day.label);
        assert_eq!(element.accessible_role(), Some(AccessibleRole::Image));
    }

    let chart = ui::element(&window, "Son 7 gün");
    assert_eq!(chart.accessible_role(), Some(AccessibleRole::List));
    let missing = ui::element(&window, "Gün 3: kayıt yok");
    assert_eq!(missing.accessible_role(), Some(AccessibleRole::ListItem));
    assert_eq!(missing.accessible_item_index(), Some(2));
    assert_eq!(missing.accessible_item_count(), Some(7));
    assert_eq!(ui::elements(&window, "Gün 5: 90 dakika").len(), 1);

    let map = ui::element(&window, "Son bir yıl");
    assert_eq!(map.accessible_role(), Some(AccessibleRole::List));
    let grid = Grid::year(today());
    let last = grid.day(grid.days - 1).unwrap();
    let (scheduled, done) = day_of(grid.days - 1, last);
    let cell = ui::element(&window, &words(last, scheduled, done));
    assert_eq!(cell.accessible_role(), Some(AccessibleRole::ListItem));
    assert_eq!(cell.accessible_item_count(), Some(grid.days as usize));
    assert_eq!(cell.accessible_item_index(), Some(grid.days as usize - 1));
}

fn cell_label(index: u32) -> String {
    let grid = Grid::year(today());
    let date = grid.day(index).unwrap();
    let (scheduled, done) = day_of(index, date);
    words(date, scheduled, done)
}

#[test]
fn a_day_is_picked_with_the_keyboard_and_the_pointer() {
    let window = charts();
    let last = Grid::year(today()).days - 1;

    ui::click(&ui::element(&window, &cell_label(last - 1)));
    assert_eq!(window.get_selected(), i32::try_from(last - 1).unwrap());
    assert!(window.get_map_focused());

    ui::press(&window, Key::LeftArrow);
    ui::press(&window, Key::UpArrow);
    ui::press(&window, Key::Return);
    let picked = last - 1 - 7 - 1;
    assert_eq!(window.get_selected(), i32::try_from(picked).unwrap());
    let cell = ui::element(&window, &cell_label(picked));
    assert_eq!(cell.accessible_item_selected(), Some(true));

    ui::press(&window, Key::End);
    ui::press(&window, Key::Space);
    ui::press(&window, Key::Home);
    ui::press(&window, Key::Return);
    assert_eq!(
        window.get_log(),
        format!("gün {} gün {picked} gün {last} gün 0 ", last - 1)
    );
    // The first column was brought into view.
    assert!(ui::element(&window, &cell_label(0)).absolute_position().x >= 0.0);

    // The screen reader picks too.
    ui::element(&window, &cell_label(10)).invoke_accessible_default_action();
    assert_eq!(window.get_selected(), 10);
}

#[test]
fn a_phone_starts_at_today() {
    let window = charts();
    ui::set_shape(&window, Shape::Narrow);
    ui::advance(Duration::from_millis(100));
    let last = Grid::year(today()).days - 1;
    let now = ui::element(&window, &cell_label(last));
    let right = now.absolute_position().x + now.size().width;
    assert!(right <= 390.0, "today ends at {right}");
    assert!(now.absolute_position().x > 0.0);
    // The beginning of the year is out of view, to the left.
    assert!(ui::element(&window, "Son bir yıl").absolute_position().x < 0.0);
    assert!(ui::elements(&window, &cell_label(0)).is_empty());
}

#[test]
fn a_year_is_drawn_quickly() {
    let window = charts();
    let year = year();
    let week = &year[year.len() - 7..];
    let draw = |cells: &[HeatCell]| {
        window.set_year(ModelRc::from(cells));
        let start = Instant::now();
        window.window().take_snapshot().unwrap();
        start.elapsed()
    };
    // Warm.
    draw(week);
    draw(&year);
    let (mut a_week, mut a_year) = (Duration::ZERO, Duration::ZERO);
    for _ in 0..5 {
        a_week += draw(week);
        a_year += draw(&year);
    }
    // The whole window is drawn each time; a year of squares may add little to it.
    assert!(
        a_year < a_week * 3 + Duration::from_millis(250),
        "a year {a_year:?}, a week {a_week:?}"
    );
}

#[test]
fn charts_look_as_agreed() {
    let window = charts();
    window.set_selected(i32::try_from(Grid::year(today()).days - 3).unwrap());
    ui::assert_screenshots(&window, CRATE, "charts");
}

/// Every control is reached with Tab alone, in the order the page is read, and Shift+Tab goes the
/// same way back (T8.3.7, PRD `UX1`).
#[test]
fn the_keyboard_reaches_everything_in_reading_order() {
    let window = charts();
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
