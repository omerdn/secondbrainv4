//! How a tracker is said: its sentence (`K5`), its amounts with the language's decimal mark and
//! never rounded, and this period against the target (`K2`).

use client_core::contracts::tracking::{
    Aggregation, Direction, Period, TrackerSummary, TrackerView,
};
use client_core::i18n::{Key, Language, Locale};
use client_core::key;
use client_core::tracker::{self, PeriodKind, Preset};
use rust_decimal::Decimal;

/// "12,5 sayfa"; the amount exactly as it is.
pub(crate) fn amount(value: Decimal, unit: &str, language: Language) -> String {
    format!("{} {unit}", language.amount(&tracker::plain(value)))
        .trim()
        .to_owned()
}

/// "Her hafta", "01.12.2026 ile 31.12.2026 arasında".
pub(crate) fn period_phrase(kind: PeriodKind, period: Option<Period>, locale: Locale) -> String {
    let language = locale.language;
    if let Some(Period::Range { start, end }) = period {
        return language.fill(
            key!("trackers.rangePhrase"),
            &[("start", &locale.day(start)), ("end", &locale.day(end))],
        );
    }
    language.text(period_key(kind)).to_owned()
}

pub(crate) fn period_key(kind: PeriodKind) -> Key {
    match kind {
        PeriodKind::Day => key!("trackers.periodPhrase.day"),
        PeriodKind::Week => key!("trackers.periodPhrase.week"),
        PeriodKind::Month => key!("trackers.periodPhrase.month"),
        PeriodKind::Total => key!("trackers.periodPhrase.total"),
        PeriodKind::Range => key!("trackers.periodPhrase.range"),
    }
}

/// "en az", "en fazla".
pub(crate) fn compare(direction: Direction, language: Language) -> &'static str {
    match direction {
        Direction::Increase => language.text(key!("trackers.atLeast")),
        Direction::Limit => language.text(key!("trackers.atMost")),
    }
}

/// "Her hafta en az 3 kez" (`K5`); the target as typed, or "…" before it is.
pub(crate) fn sentence(
    period: &str,
    direction: Direction,
    aggregation: Aggregation,
    target: &str,
    unit: &str,
    language: Language,
) -> String {
    let key = match aggregation {
        Aggregation::Sum => key!("trackers.sentence.sum"),
        Aggregation::Count => key!("trackers.sentence.count"),
        Aggregation::Last => key!("trackers.sentence.last"),
        Aggregation::Max => key!("trackers.sentence.max"),
    };
    let target = if target.trim().is_empty() {
        "…"
    } else {
        target.trim()
    };
    language
        .fill(
            key,
            &[
                ("period", period),
                ("compare", compare(direction, language)),
                ("target", target),
                ("unit", unit.trim()),
            ],
        )
        .trim()
        .to_owned()
}

/// A tracker's sentence, as the form wrote it.
pub(crate) fn tracker_sentence(tracker: &TrackerView, locale: Locale) -> String {
    let language = locale.language;
    sentence(
        &period_phrase(PeriodKind::of(tracker.period), Some(tracker.period), locale),
        tracker.direction,
        tracker.aggregation,
        &language.amount(&tracker::plain(tracker.target_value)),
        &tracker.unit,
        language,
    )
}

/// "250 TL / 1000 TL kullanıldı" or "12 sayfa / 20 sayfa".
pub(crate) fn status(
    tracker: &TrackerView,
    summary: &TrackerSummary,
    language: Language,
) -> String {
    let key = match tracker.direction {
        Direction::Limit => key!("trackers.usedOf"),
        Direction::Increase => key!("trackers.doneOf"),
    };
    language.fill(
        key,
        &[
            (
                "value",
                &amount(summary.value.unwrap_or_default(), &tracker.unit, language),
            ),
            (
                "target",
                &amount(summary.target_value, &tracker.unit, language),
            ),
        ],
    )
}

/// What is left of a limit, or how far it went over (`K2`); nothing for a tracker that should
/// rise.
pub(crate) fn note(tracker: &TrackerView, summary: &TrackerSummary, language: Language) -> String {
    if tracker.direction != Direction::Limit {
        return String::new();
    }
    if summary.over_limit {
        language.fill(
            key!("trackers.overLimit"),
            &[(
                "value",
                &amount(summary.exceeded_by, &tracker.unit, language),
            )],
        )
    } else {
        language.fill(
            key!("trackers.remaining"),
            &[("value", &amount(summary.remaining, &tracker.unit, language))],
        )
    }
}

/// "01.12.2026 – 31.12.2026", or "Toplam".
pub(crate) fn summary_period(summary: &TrackerSummary, locale: Locale) -> String {
    match (summary.period_start, summary.period_end) {
        (Some(start), Some(end)) if start == end => locale.day(start),
        (Some(start), Some(end)) => format!("{} – {}", locale.day(start), locale.day(end)),
        _ => locale
            .language
            .text(key!("trackers.period.total"))
            .to_owned(),
    }
}

pub(crate) fn preset_name(preset: Preset) -> Key {
    match preset {
        Preset::Accumulate => key!("trackers.preset.accumulate"),
        Preset::Limit => key!("trackers.preset.limit"),
        Preset::Count => key!("trackers.preset.count"),
        Preset::Last => key!("trackers.preset.last"),
        Preset::Best => key!("trackers.preset.best"),
    }
}

pub(crate) fn preset_hint(preset: Preset) -> Key {
    match preset {
        Preset::Accumulate => key!("trackers.presetHint.accumulate"),
        Preset::Limit => key!("trackers.presetHint.limit"),
        Preset::Count => key!("trackers.presetHint.count"),
        Preset::Last => key!("trackers.presetHint.last"),
        Preset::Best => key!("trackers.presetHint.best"),
    }
}

pub(crate) fn direction_name(direction: Direction) -> Key {
    match direction {
        Direction::Increase => key!("trackers.direction.increase"),
        Direction::Limit => key!("trackers.direction.limit"),
    }
}

pub(crate) fn aggregation_name(aggregation: Aggregation) -> Key {
    match aggregation {
        Aggregation::Sum => key!("trackers.aggregation.sum"),
        Aggregation::Count => key!("trackers.aggregation.count"),
        Aggregation::Last => key!("trackers.aggregation.last"),
        Aggregation::Max => key!("trackers.aggregation.max"),
    }
}
