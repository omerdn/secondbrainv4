//! Gives the calculations of `client-core` to the pickers (`slint/values.slint`).

use std::sync::Arc;

use chrono::{Datelike, Local, NaiveDate, Timelike};
use client_core::clock::Clock;
use client_core::i18n::{self, DayStyle, Locale, Width};
use client_core::{colors, key};
use client_ui::shell::values::{
    Choice, Choices, Colors, Dates, Day, MaskedDay, Swatch, TimeOfDay, Times, TypedHour,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString};

use crate::texts::language_of;

/// Connects `Dates`, `Times`, `Choices` and `Colors` of the window.
pub(crate) fn connect<W>(window: &W, clock: Arc<dyn Clock>)
where
    W: ComponentHandle,
    for<'a> Dates<'a>: slint::Global<'a, W>,
    for<'a> Times<'a>: slint::Global<'a, W>,
    for<'a> Choices<'a>: slint::Global<'a, W>,
    for<'a> Colors<'a>: slint::Global<'a, W>,
{
    dates(&window.global::<Dates<'_>>(), clock);
    times(&window.global::<Times<'_>>());
    let choices = window.global::<Choices<'_>>();
    choices.on_matching(|choices, _, typed| matching(&choices, &typed));
    let colors = window.global::<Colors<'_>>();
    colors.set_for_tags(strings(&colors::TAG_COLORS));
    colors.set_for_teams(strings(&colors::TEAM_COLORS));
    colors.on_swatches_in(|language, offered, chosen, none| {
        swatches(&language, &offered, &chosen, none)
    });
}

fn dates(dates: &Dates<'_>, clock: Arc<dyn Clock>) {
    dates.on_pattern_of(|language, format| {
        let locale = Locale {
            language: language_of(&language),
            ..written_as(&format)
        };
        locale.day_pattern().into()
    });
    dates.on_write_as(|format, day| {
        let day = date_of(&day).map(|day| written_as(&format).day(day));
        day.unwrap_or_default().into()
    });
    dates.on_read_as(|format, typed| day_of(written_as(&format).parse_day(&typed)));
    dates.on_mask_as(|format, typed, cursor| {
        let cursor = usize::try_from(cursor).unwrap_or(0);
        let (text, cursor) = written_as(&format).mask_day_at(&typed, cursor);
        MaskedDay {
            text: text.into(),
            cursor: i32::try_from(cursor).unwrap_or(0),
        }
    });
    dates.on_complete(|typed| i18n::is_complete_day(&typed));
    dates.on_heading_in(|language, day| {
        let heading = date_of(&day).map(|day| language_of(&language).month_and_year(day));
        heading.unwrap_or_default().into()
    });
    dates.on_weekdays_in(|language| strings(&language_of(&language).weekdays_from_monday()));
    dates.on_words_in(|language, day| {
        let style = DayStyle {
            month: Width::Long,
            year: true,
            weekday: Some(Width::Long),
        };
        let words = date_of(&day).map(|day| language_of(&language).day_in_words(day, style));
        words.unwrap_or_default().into()
    });
    dates.on_weeks(|day| {
        let days = date_of(&day).map(|day| i18n::month_grid(day).map(day_of).to_vec());
        ModelRc::from(days.unwrap_or_default().as_slice())
    });
    dates.on_moved(|day, months, days| {
        day_of(date_of(&day).map(|day| i18n::shift_day(day, months, days)))
    });
    dates.on_weekday_of(|day| {
        let days = date_of(&day).map(|day| day.weekday().num_days_from_monday());
        number(days.unwrap_or_default())
    });
    dates.on_today(move || day_of(Some(clock.now().with_timezone(&Local).date_naive())));
}

fn times(times: &Times<'_>) {
    times.on_hour(|typed| {
        let (hour, minute) = i18n::hour_digits(&typed);
        TypedHour {
            hour: hour.into(),
            minute: minute.unwrap_or_default().into(),
        }
    });
    times.on_minute(|typed| i18n::minute_digits(&typed).into());
    times.on_step(|typed, by, largest| {
        i18n::step_time(&typed, by, u32::try_from(largest).unwrap_or(0)).into()
    });
    times.on_read(|hour, minute| {
        let time = i18n::time_of(&hour, &minute);
        time.map_or_else(TimeOfDay::default, |time| TimeOfDay {
            given: true,
            hour: number(time.hour()),
            minute: number(time.minute()),
        })
    });
    times.on_two_digits(|number| format!("{number:02}").into());
}

fn matching(choices: &ModelRc<Choice>, typed: &str) -> ModelRc<i32> {
    let fits = |choice: &Choice| {
        i18n::contains(&choice.text, typed) || i18n::contains(&choice.detail, typed)
    };
    let places: Vec<i32> = if typed.trim().is_empty() {
        (0..).take(choices.row_count()).collect()
    } else {
        let found = (0..).zip(choices.iter()).filter(|(_, it)| fits(it));
        found.map(|(place, _)| place).collect()
    };
    ModelRc::from(places.as_slice())
}

fn swatches(
    language: &str,
    offered: &ModelRc<SharedString>,
    chosen: &str,
    none: bool,
) -> ModelRc<Swatch> {
    let language = language_of(language);
    let nothing = none.then(|| Swatch {
        name: language.text(key!("tags.noColor")).into(),
        ..Swatch::default()
    });
    let offered = offered.iter().map(String::from).collect();
    let colors = colors::with_chosen(offered, chosen);
    let colors = colors.iter().filter_map(|code| {
        let [red, green, blue] = colors::channels(code)?;
        Some(Swatch {
            code: code.into(),
            color: slint::Color::from_rgb_u8(red, green, blue),
            name: colors::name(code, language).into(),
        })
    });
    nothing
        .into_iter()
        .chain(colors)
        .collect::<Vec<_>>()
        .as_slice()
        .into()
}

/// Only numbers are written with it, so the language does not matter.
fn written_as(format: &str) -> Locale {
    Locale::default().with_date_format_tag(format)
}

fn date_of(day: &Day) -> Option<NaiveDate> {
    let part = |value| u32::try_from(value).ok();
    NaiveDate::from_ymd_opt(day.year, part(day.month)?, part(day.day)?).filter(|_| day.year > 0)
}

fn day_of(date: Option<NaiveDate>) -> Day {
    date.map_or_else(Day::default, |date| Day {
        year: date.year(),
        month: number(date.month()),
        day: number(date.day()),
    })
}

/// Parts of a day or a time are always small.
fn number(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(0)
}

fn strings(values: &[&str]) -> ModelRc<SharedString> {
    let values: Vec<SharedString> = values.iter().copied().map(SharedString::from).collect();
    ModelRc::from(values.as_slice())
}
