//! Every component in every state, in both looks and at every text size (T8.3.8). Only in debug
//! builds: `cargo run -p client-app -- --gallery`. The examples are made up here; the calculations are
//! the application's.

use std::rc::Rc;
use std::sync::Arc;

use chrono::{Datelike, Local, NaiveDate, Weekday};
use client_core::charts::{self, Grid, HeatLevel as Level, StripState as State};
use client_core::clock::SystemClock;
use client_core::i18n::Locale;
use client_ui::gallery::{
    Bar, ChartMark, Gallery, HeatCell, HeatLevel, StripDay, StripState, ToastTone, Touch,
};
use client_ui::shell::values::Choice;
use client_ui::shell::{Appearance, Look};
use client_ui::toasts::{Toast, Toasts};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{texts, values};

/// The sizes the gallery offers, against the usual one.
pub const SCALES: [f32; 4] = [0.85, 1.0, 1.5, 2.0];

const MONTHS: [&str; 12] = [
    "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
];

const PEOPLE: [(&str, &str); 4] = [
    ("Ada Yılmaz", "ada@example.com"),
    ("Işık Demir", "isik@example.com"),
    ("İlker Şahin", "ilker@example.com"),
    ("Zeynep Çelik", "zeynep@example.com"),
];

/// Opens the gallery and runs until it is closed.
pub fn run() -> Result<(), slint::PlatformError> {
    window(Local::now().date_naive())?.run()
}

/// The gallery with its examples, not shown yet; `today` is the last day of the charts.
pub fn window(today: NaiveDate) -> Result<Gallery, slint::PlatformError> {
    let window = Gallery::new()?;
    texts::connect(&window, Locale::default());
    values::connect(&window, Arc::new(SystemClock));
    switches(&window);
    pickers(&window);
    charts(&window, today);
    Ok(window)
}

fn switches(window: &Gallery) {
    let weak = window.as_weak();
    window.on_look_chosen(move |index| {
        if let Some(window) = weak.upgrade() {
            let look = match index {
                1 => Look::Day,
                2 => Look::Evening,
                _ => Look::System,
            };
            window.global::<Appearance<'_>>().set_look(look);
            crate::system_bars::update(&window);
            crate::system_bars::update(&window);
        }
    });
    let weak = window.as_weak();
    window.on_scale_chosen(move |index| {
        if let (Some(window), Some(scale)) = (weak.upgrade(), scale_at(index)) {
            window.global::<Appearance<'_>>().set_text_scale(scale);
        }
    });
    let weak = window.as_weak();
    window.on_finger_changed(move |on| {
        if let Some(window) = weak.upgrade() {
            window.global::<Touch<'_>>().set_finger(on);
        }
    });
    let toasts = Toasts::new(window);
    window.on_toast(move |tone| {
        let toast = match tone {
            ToastTone::Info => Toast::info("Görev Gelen kutusuna taşındı"),
            ToastTone::Done => Toast::done("Görev tamamlandı").action("Geri al", || {}),
            ToastTone::Failed => Toast::failed("Kaydedilemedi; bağlantıyı kontrol et"),
        };
        toasts.show(toast);
    });
}

/// The text size of the switch at `index`.
pub fn scale_at(index: i32) -> Option<f32> {
    usize::try_from(index)
        .ok()
        .and_then(|index| SCALES.get(index).copied())
}

fn choice(text: &str) -> Choice {
    Choice {
        text: text.into(),
        ..Choice::default()
    }
}

fn pickers(window: &Gallery) {
    let zones: Vec<_> = [
        "Europe/Istanbul",
        "Europe/London",
        "America/New_York",
        "Asia/Tokyo",
    ]
    .map(choice)
    .to_vec();
    window.set_zones(ModelRc::from(zones.as_slice()));
    window.set_priorities(ModelRc::from(
        ["Düşük", "Orta", "Yüksek"].map(choice).as_slice(),
    ));
    let people = PEOPLE.map(|(name, address)| Choice {
        detail: address.into(),
        ..choice(name)
    });
    let people = Rc::new(VecModel::from(people.to_vec()));
    window.set_people(ModelRc::from(Rc::clone(&people)));
    window.on_person_toggled(move |index, on| {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        if let Some(mut person) = people.row_data(index) {
            person.chosen = on;
            people.set_row_data(index, person);
        }
    });
}

fn heat(level: Level) -> HeatLevel {
    match level {
        Level::Off => HeatLevel::Off,
        Level::None => HeatLevel::None,
        Level::Low => HeatLevel::Low,
        Level::Middle => HeatLevel::Middle,
        Level::High => HeatLevel::High,
        Level::Full => HeatLevel::Full,
    }
}

fn strip(state: State) -> StripState {
    match state {
        State::Full => StripState::Full,
        State::Partial => StripState::Partial,
        State::Missed => StripState::Missed,
        State::Off => StripState::Off,
    }
}

/// Done on a day of the year, out of 4; nothing on Sundays. Made up, but the same every time.
fn done_on(index: u32, date: NaiveDate) -> Option<u32> {
    let seed = index.wrapping_mul(2_654_435_761) >> 7;
    (date.weekday() != Weekday::Sun).then_some((seed % 5).min(4))
}

fn charts(window: &Gallery, today: NaiveDate) {
    let grid = Grid::year(today);
    let year: Vec<HeatCell> = (0..grid.days)
        .filter_map(|index| {
            let date = grid.day(index)?;
            let done = done_on(index, date);
            Some(HeatCell {
                level: heat(charts::heat_level(done.is_some(), done.unwrap_or(0), 4)),
                label: match done {
                    Some(done) => format!("{date}: {done} / 4"),
                    None => format!("{date}: tekrar yok"),
                }
                .into(),
            })
        })
        .collect();
    let months: Vec<ChartMark> = grid
        .months()
        .into_iter()
        .filter_map(|(column, month)| {
            Some(ChartMark {
                at: i32::try_from(column).ok()?,
                text: (*MONTHS.get(usize::try_from(month).ok()?.checked_sub(1)?)?).into(),
            })
        })
        .collect();
    window.set_year(ModelRc::from(year.as_slice()));
    window.set_months(ModelRc::from(months.as_slice()));
    let weekdays = ["Pzt", "", "Çar", "", "Cum", "", ""].map(SharedString::from);
    window.set_weekdays(ModelRc::from(weekdays.as_slice()));

    let week = [
        (true, 1, 2),
        (true, 2, 2),
        (false, 0, 2),
        (true, 0, 2),
        (true, 2, 2),
        (true, 1, 4),
        (true, 0, 2),
    ];
    let names = ["Cum", "Cmt", "Paz", "Pzt", "Sal", "Çar", "Bugün"];
    let week: Vec<StripDay> = week
        .iter()
        .zip(names)
        .enumerate()
        .map(|(index, (&(scheduled, done, target), name))| StripDay {
            state: strip(charts::strip_state(scheduled, done, target)),
            share: charts::share(done, target),
            name: name.into(),
            label: format!("{name}: {done} / {target}").into(),
            today: index == 6,
        })
        .collect();
    window.set_week(ModelRc::from(week.as_slice()));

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
    let seven = bars(&seven, |index| {
        days.get(index).copied().unwrap_or_default().to_owned()
    });
    window.set_days(ModelRc::from(seven.as_slice()));
    let thirty: Vec<Option<f64>> = (0_u32..30)
        .map(|day| (day % 6 != 4).then(|| f64::from(day * 37 % 11) * 1.5))
        .collect();
    let thirty = bars(&thirty, |index| match index {
        0 => "ilk".to_owned(),
        29 => "bugün".to_owned(),
        _ => String::new(),
    });
    window.set_month(ModelRc::from(thirty.as_slice()));
}

fn bars(values: &[Option<f64>], name: impl Fn(usize) -> String) -> Vec<Bar> {
    let last = values.len().saturating_sub(1);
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
