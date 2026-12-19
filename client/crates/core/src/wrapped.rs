//! Wrapped (T8.7.9, PRD `OZ2`–`OZ6`): the finished week, month and year on Bugün, and the image
//! made from it on the device.
//!
//! The card in the app may name anything the user can see; the image names only what the user
//! owns personally (`OZ4`): [`card`] leaves the rest out, and [`svg`] draws only what the card
//! holds. Nothing here is sent anywhere (`OZ6`).

use chrono::{Datelike, NaiveDate};
use contracts::wrapped::{Wrapped, WrappedPeriod};
use uuid::Uuid;

use crate::i18n::{DayStyle, Language, Width};
use crate::key;
use crate::notifications::duration;
use crate::state::{Query, Topic};

/// The periods with a card, shortest first.
pub const PERIODS: [WrappedPeriod; 3] = [
    WrappedPeriod::Week,
    WrappedPeriod::Month,
    WrappedPeriod::Year,
];

/// The app's name, at the foot of the image.
pub const APP: &str = "Routune";

/// The finished `period` before today.
pub fn wrapped(period: WrappedPeriod) -> Query<Wrapped> {
    Query::new("/wrapped")
        .param("period", period_word(period))
        .about(Topic::Items)
}

/// `week`, `month` or `year`.
pub fn period_word(period: WrappedPeriod) -> &'static str {
    match period {
        WrappedPeriod::Week => "week",
        WrappedPeriod::Month => "month",
        WrappedPeriod::Year => "year",
    }
}

/// "Geçen haftan", "Kasım ayın", "2025 yılın"; on the image "Haftam", "Kasım ayım".
pub fn title(wrapped: &Wrapped, language: Language, image: bool) -> String {
    let month = language.month(wrapped.start.month(), Width::Long);
    let year = wrapped.start.year().to_string();
    match (wrapped.period, image) {
        (WrappedPeriod::Week, false) => language.text(key!("wrapped.title.week")).to_owned(),
        (WrappedPeriod::Week, true) => language.text(key!("wrapped.imageTitle.week")).to_owned(),
        (WrappedPeriod::Month, false) => {
            language.fill(key!("wrapped.title.month"), &[("month", month)])
        }
        (WrappedPeriod::Month, true) => {
            language.fill(key!("wrapped.imageTitle.month"), &[("month", month)])
        }
        (WrappedPeriod::Year, false) => {
            language.fill(key!("wrapped.title.year"), &[("year", &year)])
        }
        (WrappedPeriod::Year, true) => {
            language.fill(key!("wrapped.imageTitle.year"), &[("year", &year)])
        }
    }
}

/// "1 Ara – 7 Ara".
pub fn range(wrapped: &Wrapped, language: Language) -> String {
    let short = |day: NaiveDate| {
        language.day_in_words(
            day,
            DayStyle {
                weekday: None,
                month: Width::Short,
                year: false,
            },
        )
    };
    language.fill(
        key!("wrapped.range"),
        &[("from", &short(wrapped.start)), ("to", &short(wrapped.end))],
    )
}

/// A headline number and what it counts (`OZ3`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    pub value: String,
    pub label: String,
}

/// Completed tasks, routine days, the longest streak and Work Session time (`OZ3`). Totals only:
/// they name nothing.
pub fn stats(wrapped: &Wrapped, language: Language) -> Vec<Stat> {
    let stat = |value: String, label| Stat {
        value,
        label: language.text(label).to_owned(),
    };
    vec![
        stat(wrapped.tasks_completed.to_string(), key!("wrapped.tasks")),
        stat(
            language.fill(
                key!("wrapped.routineDaysOf"),
                &[
                    ("done", &wrapped.routine_days_done.to_string()),
                    ("due", &wrapped.routine_days_scheduled.to_string()),
                ],
            ),
            key!("wrapped.routineDays"),
        ),
        stat(
            language.fill(
                key!("wrapped.streakDays"),
                &[("n", &wrapped.longest_streak.to_string())],
            ),
            key!("wrapped.streak"),
        ),
        stat(
            duration(wrapped.summary.work_minutes, language),
            key!("wrapped.work"),
        ),
    ]
}

/// The lines under the numbers: the routine kept most, the item worked on most and goals that
/// moved. With `own_only`, a title appears only if the user owns the item personally (`OZ4`).
pub fn lines(wrapped: &Wrapped, language: Language, own_only: bool) -> Vec<String> {
    let may = |id: Option<Uuid>| !own_only || id.is_none_or(|id| wrapped.own.contains(&id));
    let mut lines = Vec::new();
    let routine = wrapped
        .summary
        .routines
        .iter()
        .filter(|routine| routine.done_days > 0 && may(Some(routine.routine_id)))
        .max_by_key(|routine| routine.done_days);
    if let Some(routine) = routine {
        lines.push(format!(
            "{}: {}",
            language.text(key!("wrapped.topRoutine")),
            routine.title
        ));
    }
    // Time not tied to an item has no title of its own.
    let session = wrapped
        .summary
        .sessions
        .iter()
        .find(|session| session.item_id.is_some() && may(session.item_id));
    if let Some(session) = session {
        lines.push(format!(
            "{}: {} · {}",
            language.text(key!("wrapped.topWork")),
            session.title,
            duration(session.minutes, language)
        ));
    }
    let goals = wrapped
        .summary
        .goals
        .iter()
        .filter(|goal| goal.actual_percent > 0 && may(Some(goal.goal_id)))
        .take(2);
    for goal in goals {
        lines.push(language.fill(
            key!("wrapped.goal"),
            &[
                ("title", &goal.title),
                ("actual", &goal.actual_percent.to_string()),
            ],
        ));
    }
    lines
}

/// What goes on the image (`OZ4`, `OZ6`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareCard {
    pub title: String,
    pub subtitle: String,
    pub stats: Vec<Stat>,
    pub lines: Vec<String>,
    /// The file's name, without its extension.
    pub name: String,
}

/// The image's content: totals and only the user's own titles.
pub fn card(wrapped: &Wrapped, language: Language) -> ShareCard {
    ShareCard {
        title: title(wrapped, language, true),
        subtitle: range(wrapped, language),
        stats: stats(wrapped, language),
        lines: lines(wrapped, language, true),
        name: format!(
            "{}-{}-{}",
            APP.to_lowercase(),
            period_word(wrapped.period),
            wrapped.start
        ),
    }
}

/// The image's size in pixels.
pub const WIDTH: u32 = 1080;
pub const HEIGHT: u32 = 1350;

/// The image as SVG, drawn from the card alone; the platform turns it into pixels with the app's
/// own fonts.
pub fn svg(card: &ShareCard) -> String {
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}">
<rect width="100%" height="100%" fill="#14120F"/>
<rect x="60" y="60" width="{w}" height="{h}" rx="48" fill="#1E1B17"/>
<text x="120" y="210" font-family="Bricolage Grotesque" font-weight="700" font-size="84" fill="#F4EFE6">{title}</text>
<text x="120" y="280" font-family="Figtree" font-size="40" fill="#A79F92">{subtitle}</text>
"##,
        w = WIDTH - 120,
        h = HEIGHT - 120,
        title = escape(&card.title),
        subtitle = escape(&card.subtitle),
    );
    for (index, stat) in card.stats.iter().enumerate() {
        let (column, row) = (index % 2, index / 2);
        let x = 120 + column * 440;
        let y = 430 + row * 220;
        out.push_str(&format!(
            r##"<text x="{x}" y="{y}" font-family="Bricolage Grotesque" font-weight="700" font-size="96" fill="#6FC3A0">{value}</text>
<text x="{x}" y="{label_y}" font-family="Figtree" font-size="36" fill="#A79F92">{label}</text>
"##,
            value = escape(&stat.value),
            label_y = y + 56,
            label = escape(&stat.label),
        ));
    }
    for (index, line) in card.lines.iter().enumerate() {
        out.push_str(&format!(
            r##"<text x="120" y="{y}" font-family="Figtree" font-size="38" fill="#F4EFE6">{line}</text>
"##,
            y = 920 + index * 64,
            line = escape(&shorten(line, 44)),
        ));
    }
    out.push_str(&format!(
        r##"<text x="120" y="{y}" font-family="Bricolage Grotesque" font-weight="600" font-size="40" fill="#6FC3A0">{APP}</text>
</svg>"##,
        y = HEIGHT - 120
    ));
    out
}

/// At most `most` characters, with an ellipsis when cut.
fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(most - 1).collect();
    cut.push('…');
    cut
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests;
