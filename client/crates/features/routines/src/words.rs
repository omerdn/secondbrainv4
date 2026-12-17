//! What the cards and the detail say: the plan in one sentence, the streak, how a shared routine is
//! completed, and the strip's and heat map's days.

use chrono::{Datelike, NaiveDate, Weekday};
use client_core::charts::{self, Grid, HeatLevel as Level, StripState as State};
use client_core::contracts::routines::{RoutineDay, RoutineStreak, RoutineView};
use client_core::i18n::{Language, Locale, Width};
use client_core::key;
use client_core::routine::{self, Completion, Plan};
use client_ui::routines::{ChartMark, HeatCell, HeatLevel, StripDay, StripState};
use slint::SharedString;

/// The plan in force on `today`, with the daily target when it is more than one:
/// "Her hafta: Pzt, Per · günde 2 kez".
pub(crate) fn plan_line(view: &RoutineView, today: NaiveDate, language: Language) -> String {
    let Some(version) = routine::current_plan(&view.versions, today) else {
        return String::new();
    };
    let sentence = plan_sentence(&version.rrule, language);
    if version.daily_target > 1 {
        let per_day = language.count(
            key!("routines.card.perDay"),
            i64::from(version.daily_target),
            &[],
        );
        format!("{sentence} · {per_day}")
    } else {
        sentence
    }
}

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];

/// "2 haftada bir: Pzt, Per"; "Özel plan" for rules that do not fit one sentence (`R1`).
pub(crate) fn plan_sentence(rrule: &str, language: Language) -> String {
    let joined = |parts: Vec<String>| parts.join(", ");
    match routine::plan(rrule) {
        Plan::Daily(every) => language.count(key!("routines.summary.daily"), i64::from(every), &[]),
        Plan::Weekly(every, days) => {
            let days = joined(
                days.iter()
                    .filter_map(|day| WEEKDAYS.get(*day as usize))
                    .map(|day| language.weekday(*day, Width::Short).to_owned())
                    .collect(),
            );
            language.count(
                key!("routines.summary.weekly"),
                i64::from(every),
                &[("days", &days)],
            )
        }
        Plan::Monthly(every, days) => {
            let days = joined(days.iter().map(|day| month_day(*day, language)).collect());
            language.count(
                key!("routines.summary.monthly"),
                i64::from(every),
                &[("days", &days)],
            )
        }
        Plan::Yearly(every, days) => {
            let days = joined(
                days.iter()
                    .map(|(month, day)| year_day(*month, *day, language))
                    .collect(),
            );
            language.count(
                key!("routines.summary.yearly"),
                i64::from(every),
                &[("days", &days)],
            )
        }
        Plan::Custom => language.text(key!("routines.summary.custom")).to_owned(),
    }
}

fn month_day(day: i32, language: Language) -> String {
    if day < 0 {
        language.text(key!("routines.lastDay")).to_owned()
    } else {
        day.to_string()
    }
}

/// How a shared routine's day is completed (`R5`): "Toplam 3 kez (kim yaparsa)", "Herkes 2'şer kez".
pub(crate) fn mode_line(view: &RoutineView, language: Language) -> String {
    completion_text(
        routine::completion(view.completion_mode, view.rotation),
        view.daily_target,
        language,
    )
}

/// One way of completing a day, said for a daily target of `target` (`R5`).
pub(crate) fn completion_text(completion: Completion, target: i32, language: Language) -> String {
    let target = target.max(1);
    let count = i64::from(target);
    match completion {
        Completion::Turns => language
            .text(key!("routines.shared.choice.turns"))
            .to_owned(),
        Completion::Pool if target == 1 => language
            .text(key!("routines.shared.choice.poolOne"))
            .to_owned(),
        Completion::Pool => language.fill(
            key!("routines.shared.choice.poolMany"),
            &[("count", &count.to_string())],
        ),
        Completion::Individual if target == 1 => language
            .text(key!("routines.shared.choice.individualOne"))
            .to_owned(),
        Completion::Individual => {
            let each = match language {
                Language::Turkish => routine::distributive_tr(target.unsigned_abs()),
                _ => target.to_string(),
            };
            language.fill(
                key!("routines.shared.choice.individualMany"),
                &[("count", &count.to_string()), ("each", &each)],
            )
        }
    }
}

/// "8 Mart": a day of a yearly plan.
pub(crate) fn year_day(month: u32, day: i32, language: Language) -> String {
    format!(
        "{} {}",
        month_day(day, language),
        language.month(month, Width::Long)
    )
}

/// The next days a plan falls on: "Bugün", then "Pzt 21.12.2026".
pub(crate) fn next_days(days: &[NaiveDate], today: NaiveDate, locale: Locale) -> Vec<SharedString> {
    days.iter()
        .map(|day| {
            if *day == today {
                locale.language.text(key!("routines.today")).into()
            } else {
                locale.day_with_weekday(*day).into()
            }
        })
        .collect()
}

/// From when a change made today counts (`R5a`, `R11`).
pub(crate) fn applies(
    from: NaiveDate,
    today: NaiveDate,
    locale: Locale,
    today_key: client_core::i18n::Key,
    from_key: client_core::i18n::Key,
) -> String {
    if from <= today {
        locale.language.text(today_key).to_owned()
    } else {
        locale
            .language
            .fill(from_key, &[("day", &locale.day_with_weekday(from))])
    }
}

/// "Seri: 4 tekrar", or "Seri" until the server has said (`R9`).
pub(crate) fn streak_line(streak: Option<&RoutineStreak>, language: Language) -> String {
    match streak {
        Some(streak) => language.count(key!("routines.streak"), i64::from(streak.current), &[]),
        None => language.text(key!("routines.streakLabel")).to_owned(),
    }
}

fn whole(number: i32) -> u32 {
    number.max(0).unsigned_abs()
}

/// The last seven days as the strip draws them (`R15`).
pub(crate) fn strip(days: &[RoutineDay], locale: Locale) -> Vec<StripDay> {
    let language = locale.language;
    let today = routine::today_of(days).map(|day| day.date);
    routine::strip(days)
        .iter()
        .map(|day| {
            let (done, target) = (whole(day.done), whole(day.target));
            let state = charts::strip_state(day.scheduled, done, target);
            let name = if Some(day.date) == today {
                language.text(key!("routines.card.week.today")).to_owned()
            } else {
                language
                    .weekday(day.date.weekday(), Width::Short)
                    .to_owned()
            };
            let named = locale.day_with_weekday(day.date);
            let label = match state {
                State::Full => language.fill(key!("routines.card.week.full"), &[("day", &named)]),
                State::Partial => language.fill(
                    key!("routines.card.week.partial"),
                    &[
                        ("day", &named),
                        ("done", &done.to_string()),
                        ("target", &target.to_string()),
                    ],
                ),
                State::Missed => {
                    language.fill(key!("routines.card.week.missed"), &[("day", &named)])
                }
                State::Off => language.fill(key!("routines.card.week.off"), &[("day", &named)]),
            };
            StripDay {
                state: match state {
                    State::Full => StripState::Full,
                    State::Partial => StripState::Partial,
                    State::Missed => StripState::Missed,
                    State::Off => StripState::Off,
                },
                share: charts::share(done, target),
                name: name.into(),
                label: label.into(),
                today: Some(day.date) == today,
            }
        })
        .collect()
}

/// The heat map's squares, one per day of `grid`; a day the server did not give is drawn off.
pub(crate) fn heat(grid: Grid, days: &[RoutineDay], locale: Locale) -> Vec<HeatCell> {
    let language = locale.language;
    (0..grid.days)
        .filter_map(|index| grid.day(index))
        .map(|date| {
            let day = days.iter().find(|day| day.date == date);
            let named = locale.day_with_weekday(date);
            let (scheduled, done, target) = day.map_or((false, 0, 0), |day| {
                (day.scheduled, whole(day.done), whole(day.target))
            });
            let label = if scheduled {
                language.fill(
                    key!("routines.cell"),
                    &[
                        ("day", &named),
                        ("done", &done.to_string()),
                        ("target", &target.to_string()),
                    ],
                )
            } else {
                language.fill(key!("routines.cellOff"), &[("day", &named)])
            };
            HeatCell {
                level: match charts::heat_level(scheduled, done, target) {
                    Level::Off => HeatLevel::Off,
                    Level::None => HeatLevel::None,
                    Level::Low => HeatLevel::Low,
                    Level::Middle => HeatLevel::Middle,
                    Level::High => HeatLevel::High,
                    Level::Full => HeatLevel::Full,
                },
                label: label.into(),
            }
        })
        .collect()
}

/// The month names above the heat map's columns.
pub(crate) fn months(grid: Grid, language: Language) -> Vec<ChartMark> {
    grid.months()
        .into_iter()
        .map(|(column, month)| ChartMark {
            at: i32::try_from(column).unwrap_or_default(),
            text: language.month(month, Width::Short).into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_are_said_in_turkish() {
        let tr = Language::Turkish;
        assert_eq!(plan_sentence("FREQ=DAILY", tr), "Her gün");
        assert_eq!(plan_sentence("FREQ=DAILY;INTERVAL=3", tr), "3 günde bir");
        assert_eq!(
            plan_sentence("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH", tr),
            "2 haftada bir: Pzt, Per"
        );
        assert_eq!(
            plan_sentence("FREQ=MONTHLY;BYMONTHDAY=1,-1", tr),
            "Her ay: 1, Son gün"
        );
        assert_eq!(plan_sentence("FREQ=SECONDLY", tr), "Özel plan");
    }
}
