//! Trackers (T8.5.7, PRD `T1`, `K1`–`K5`): what the Takipler screen and a tracker's detail ask
//! the server and what they work out themselves. Pure functions.
//!
//! Every amount is a [`Decimal`]: what is typed, what is sent and what is drawn never passes
//! through a float, so `0.1 + 0.2` is `0.3`. Only the height of a bar becomes a float at the very
//! end, for drawing.
//!
//! The current period's value, what is left and how far a limit was passed are the server's
//! (`K2`); the 14-day chart (`K3`) is worked out here from the entries, on the days they count
//! for.

use chrono::{Days, NaiveDate};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use uuid::Uuid;

use crate::contracts::items::{Item, ItemFilter, ItemMembers};
use crate::contracts::page::Page;
use crate::contracts::tracking::{
    Aggregation, CreateTrackerRequest, Direction, EntryView, OwnerKind, Period, PersonValue,
    TrackerSummary, TrackerView,
};
use crate::state::{Query, Topic};

pub mod form;

/// Days the chart covers (`K3`).
pub const HISTORY_DAYS: u64 = 14;
/// Entries listed under the chart.
pub const RECENT_ENTRIES: usize = 10;

/// The user's trackers, newest first.
pub fn trackers() -> Query<Page<Item>> {
    let filter = ItemFilter {
        kinds: Some(vec!["tracker".to_owned()]),
        ..ItemFilter::default()
    };
    Query::new("/items/filter")
        .param("filter", serde_json::to_string(&filter).unwrap_or_default())
        .param("limit", "200")
        .about(Topic::kind("tracker"))
}

/// A tracker's definition.
pub fn tracker(id: Uuid) -> Query<TrackerView> {
    Query::new(format!("/trackers/{id}")).about(Topic::Item(id))
}

/// The period containing the user's today, as the server works it out (`K2`).
pub fn summary(id: Uuid) -> Query<TrackerSummary> {
    Query::new(format!("/trackers/{id}/summary")).about(Topic::Item(id))
}

/// The tracker's people, for the names beside their values (`AK5`).
pub fn members(id: Uuid) -> Query<ItemMembers> {
    Query::new(format!("/items/{id}/members")).about(Topic::Item(id))
}

/// Everyone's value in the period, side by side (`AK5`): the user first, then the largest, each
/// with its share of the largest. Empty while fewer than two have an entry.
pub fn side_by_side(people: &[PersonValue], me: Uuid) -> Vec<(&PersonValue, f32)> {
    if people.len() < 2 {
        return Vec::new();
    }
    let mut sorted: Vec<&PersonValue> = people.iter().collect();
    sorted.sort_by(|a, b| {
        (b.user_id == me)
            .cmp(&(a.user_id == me))
            .then(b.value.cmp(&a.value))
            .then(a.user_id.cmp(&b.user_id))
    });
    let largest = people
        .iter()
        .map(|person| person.value)
        .max()
        .unwrap_or_default();
    sorted
        .into_iter()
        .map(|person| {
            let share = if largest > Decimal::ZERO {
                (person.value / largest)
                    .to_f32()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            (person, share)
        })
        .collect()
}

/// The entries of the chart's days, newest first.
pub fn history(id: Uuid, today: NaiveDate) -> Query<Page<EntryView>> {
    Query::new(format!("/trackers/{id}/entries"))
        .param("from", first_day(today).to_string())
        .param("to", today.to_string())
        .param("limit", "200")
        .about(Topic::Item(id))
}

/// The first of the chart's days.
pub fn first_day(today: NaiveDate) -> NaiveDate {
    today
        .checked_sub_days(Days::new(HISTORY_DAYS - 1))
        .unwrap_or(today)
}

/// The ready-made shapes a tracker starts from (`K5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// "Biriktir": entries add up.
    Accumulate,
    /// "Sınırda kal": entries add up under a limit.
    Limit,
    /// "Kaç kez yaptım": each entry counts once.
    Count,
    /// "Son değeri izle": the latest value.
    Last,
    /// "En iyi değerim": the highest value.
    Best,
}

impl Preset {
    pub const ALL: [Self; 5] = [
        Self::Accumulate,
        Self::Limit,
        Self::Count,
        Self::Last,
        Self::Best,
    ];

    pub fn at(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|preset| *preset == self)
            .unwrap_or_default()
    }

    /// The direction and the aggregation it sets.
    pub fn settings(self) -> (Direction, Aggregation) {
        match self {
            Self::Accumulate => (Direction::Increase, Aggregation::Sum),
            Self::Limit => (Direction::Limit, Aggregation::Sum),
            Self::Count => (Direction::Increase, Aggregation::Count),
            Self::Last => (Direction::Increase, Aggregation::Last),
            Self::Best => (Direction::Increase, Aggregation::Max),
        }
    }

    /// The preset these settings are, if any: none after a change under "Gelişmiş".
    pub fn of(direction: Direction, aggregation: Aggregation) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|preset| preset.settings() == (direction, aggregation))
    }
}

/// The kind of a period, without a range's dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodKind {
    Day,
    Week,
    Month,
    Total,
    Range,
}

impl PeriodKind {
    pub const ALL: [Self; 5] = [Self::Day, Self::Week, Self::Month, Self::Total, Self::Range];

    pub fn at(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|kind| *kind == self)
            .unwrap_or_default()
    }

    pub fn of(period: Period) -> Self {
        match period {
            Period::Day => Self::Day,
            Period::Week => Self::Week,
            Period::Month => Self::Month,
            Period::Total => Self::Total,
            Period::Range { .. } => Self::Range,
        }
    }
}

/// A decimal the user typed: a comma or a dot, up to 16 digits and 4 decimals.
pub fn parse_amount(typed: &str) -> Option<Decimal> {
    crate::i18n::parse_decimal(typed)?.parse().ok()
}

/// The amount as the server keeps it, without trailing zeros: `12.50` is `12.5`.
pub fn plain(value: Decimal) -> String {
    value.normalize().to_string()
}

/// The entries of one day combined as the tracker does (`T1`).
pub fn combine(aggregation: Aggregation, entries: &[&EntryView]) -> Option<Decimal> {
    if entries.is_empty() {
        return None;
    }
    Some(match aggregation {
        Aggregation::Sum => entries.iter().map(|entry| entry.value).sum(),
        Aggregation::Count => Decimal::from(entries.len()),
        Aggregation::Max => entries.iter().map(|entry| entry.value).max()?,
        Aggregation::Last => {
            entries
                .iter()
                .max_by_key(|entry| (entry.occurred_at, entry.created_at))?
                .value
        }
    })
}

/// One value per chart day, oldest first, ending on `today`; `None` on a day without entries.
pub fn daily(
    entries: &[EntryView],
    aggregation: Aggregation,
    today: NaiveDate,
) -> Vec<(NaiveDate, Option<Decimal>)> {
    let first = first_day(today);
    first
        .iter_days()
        .take_while(|day| *day <= today)
        .map(|day| {
            let on_day: Vec<&EntryView> = entries
                .iter()
                .filter(|entry| entry.local_date == day)
                .collect();
            (day, combine(aggregation, &on_day))
        })
        .collect()
}

/// A bar's height against the tallest, 0 to 1. The share is worked out exactly and only then
/// turned into a float for drawing; negative values and zero have no height.
pub fn bar_shares(values: &[Option<Decimal>]) -> Vec<Option<f32>> {
    let tallest = values
        .iter()
        .flatten()
        .copied()
        .fold(Decimal::ZERO, Decimal::max);
    values
        .iter()
        .map(|value| value.map(|value| ratio(value, tallest)))
        .collect()
}

/// How full the progress bar is, 0 to 1.
pub fn progress(value: Option<Decimal>, target: Decimal) -> f32 {
    ratio(value.unwrap_or_default(), target)
}

fn ratio(value: Decimal, whole: Decimal) -> f32 {
    if value <= Decimal::ZERO || whole <= Decimal::ZERO {
        return 0.0;
    }
    (value / whole)
        .min(Decimal::ONE)
        .to_f32()
        .unwrap_or_default()
}

/// Whether the user may delete an entry (`K4`): their own, or any as the tracker's owner. Not in
/// the trash, and only on a tracker of its own (a routine's entries are its marks).
pub fn may_delete_entry(
    tracker: &TrackerView,
    entry: &EntryView,
    me: Option<Uuid>,
    owner: bool,
) -> bool {
    tracker.item.deleted_at.is_none()
        && tracker.owner_kind == OwnerKind::Standalone
        && (owner || me == Some(entry.user_id))
}

/// Whether the user may move the tracker to the trash (`K4`, `N4`): its owner, on a tracker of
/// its own.
pub fn may_delete_tracker(tracker: &TrackerView, owner: bool) -> bool {
    owner && tracker.item.deleted_at.is_none() && tracker.owner_kind == OwnerKind::Standalone
}

/// The newest entries, at most [`RECENT_ENTRIES`].
pub fn recent(entries: &[EntryView]) -> Vec<&EntryView> {
    let mut sorted: Vec<&EntryView> = entries.iter().collect();
    sorted.sort_by(|a, b| {
        (b.local_date, b.occurred_at, b.created_at).cmp(&(
            a.local_date,
            a.occurred_at,
            a.created_at,
        ))
    });
    sorted.truncate(RECENT_ENTRIES);
    sorted
}

/// What `POST /trackers` sends for these settings.
#[allow(clippy::too_many_arguments)]
pub fn create_request(
    title: &str,
    description: &str,
    unit: &str,
    target: Decimal,
    period: Period,
    direction: Direction,
    aggregation: Aggregation,
) -> CreateTrackerRequest {
    let description = description.trim();
    CreateTrackerRequest {
        title: title.trim().to_owned(),
        description: (!description.is_empty()).then(|| description.to_owned()),
        unit: unit.trim().to_owned(),
        target_value: target,
        period,
        aggregation,
        direction,
        team: None,
    }
}

#[cfg(test)]
mod tests;
