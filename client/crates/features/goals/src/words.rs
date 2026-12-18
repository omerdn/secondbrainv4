//! How a goal is said: its dates, the time left, the two indicators (`D4`) and every linked
//! object's part (`D6`).

use chrono::{Local, NaiveDate};
use client_core::contracts::goals::{Goal, GoalItemProgress, GoalLink, GoalProgress};
use client_core::goal::{self, Left, PaceTone};
use client_core::i18n::{Key, Language, Locale};
use client_core::key;
use client_ui::goals::{GoalPace, GoalShareRow};

/// "01.12.2026 – 31.12.2026".
pub(crate) fn dates(goal: &Goal, locale: Locale) -> String {
    locale.language.fill(
        key!("goals.dates"),
        &[
            ("start", &locale.day(goal.start_date)),
            ("end", &locale.day(goal.end_date)),
        ],
    )
}

/// "14 gün kaldı", "Bugün son gün", "Süresi doldu", "Tamamlandı".
pub(crate) fn left(goal: &Goal, today: NaiveDate, language: Language) -> String {
    match goal::left(goal, today) {
        Left::Completed => language.text(key!("goals.page.completed")).to_owned(),
        Left::Ended => language.text(key!("goals.page.ended")).to_owned(),
        Left::LastDay => language.text(key!("goals.page.lastDay")).to_owned(),
        Left::Days(days) => language.count(key!("goals.page.daysLeft"), days, &[]),
    }
}

/// "16.12.2026 tarihinde tamamlandı", in the device's day.
pub(crate) fn completed_on(goal: &Goal, locale: Locale) -> String {
    goal.completed_at
        .map(|at| {
            let day = at.with_timezone(&Local).date_naive();
            locale
                .language
                .fill(key!("goals.completion.on"), &[("date", &locale.day(day))])
        })
        .unwrap_or_default()
}

/// "%30".
pub(crate) fn share(value: f64) -> String {
    format!("%{}", goal::percent(value))
}

fn percent_of(value: f64) -> String {
    goal::percent(value).to_string()
}

/// "Gerçekleşen: %30".
pub(crate) fn actual(progress: &GoalProgress, language: Language) -> String {
    language.fill(
        key!("goals.actual"),
        &[("percent", &percent_of(progress.actual))],
    )
}

/// "Tempo: plana göre %95".
pub(crate) fn pace(progress: &GoalProgress, language: Language) -> String {
    language.fill(
        key!("goals.pace"),
        &[("percent", &percent_of(progress.pace))],
    )
}

pub(crate) fn pace_tone(progress: &GoalProgress) -> GoalPace {
    match goal::pace_tone(progress.pace) {
        PaceTone::Ahead => GoalPace::Ahead,
        PaceTone::OnTrack => GoalPace::OnTrack,
        PaceTone::Behind => GoalPace::Behind,
    }
}

/// "Plandasın · Bugüne kadar beklenen: %40".
pub(crate) fn pace_hint(progress: &GoalProgress, language: Language) -> String {
    let tone = language.text(match goal::pace_tone(progress.pace) {
        PaceTone::Ahead => key!("goals.paceTone.ahead"),
        PaceTone::OnTrack => key!("goals.paceTone.onTrack"),
        PaceTone::Behind => key!("goals.paceTone.behind"),
    });
    let expected = language.fill(
        key!("goals.expectedToDate"),
        &[("percent", &percent_of(progress.expected))],
    );
    format!("{tone} · {expected}")
}

/// "Görev", "Rutin"; a module's objects are "Modül".
pub(crate) fn kind(kind: &str, language: Language) -> String {
    let name = if kind.starts_with("module:") {
        "module"
    } else {
        kind
    };
    Key::find(&format!("items.kinds.{name}"))
        .map(|key| language.text(key).to_owned())
        .unwrap_or_default()
}

/// Every linked object's part, in the order they were linked: those that count as the server
/// gives them, and pages, which never count (`D2`, `D6`).
pub(crate) fn shares(
    goal: Option<&Goal>,
    progress: &GoalProgress,
    language: Language,
) -> Vec<GoalShareRow> {
    let mut rows: Vec<GoalShareRow> = progress
        .items
        .iter()
        .map(|part| counted(part, language))
        .collect();
    let pages = goal
        .map(|goal| goal.links.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|link| !link.contributes)
        .map(|link| page(link, language));
    rows.extend(pages);
    rows
}

fn counted(part: &GoalItemProgress, language: Language) -> GoalShareRow {
    let number = |value: f64| language.number(value);
    GoalShareRow {
        kind: kind(&part.item.kind, language).into(),
        title: part.item.title.as_str().into(),
        page: false,
        not_started: part.not_started,
        #[allow(clippy::cast_possible_truncation)]
        actual: part.actual as f32,
        #[allow(clippy::cast_possible_truncation)]
        expected: part.expected as f32,
        actual_line: language
            .fill(
                key!("goals.itemActual"),
                &[
                    ("actual", &percent_of(part.actual)),
                    ("expected", &percent_of(part.expected)),
                ],
            )
            .into(),
        figures: language
            .fill(
                key!("goals.itemFigures"),
                &[
                    ("done", &number(part.done)),
                    ("total", &number(part.total)),
                    ("expected", &number(part.expected_to_date)),
                ],
            )
            .into(),
        contribution: language
            .fill(
                key!("goals.itemContribution"),
                &[
                    ("contribution", &percent_of(part.contribution)),
                    ("share", &percent_of(part.share)),
                ],
            )
            .into(),
    }
}

fn page(link: &GoalLink, language: Language) -> GoalShareRow {
    GoalShareRow {
        kind: kind(&link.item.kind, language).into(),
        title: link.item.title.as_str().into(),
        page: true,
        ..GoalShareRow::default()
    }
}
