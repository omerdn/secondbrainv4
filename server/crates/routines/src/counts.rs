//! How much of a routine's day is done (PRD R3–R5, R9, R10, T3.3.1): one pure rule that the
//! heatmap, the day state, the streak, goal progress and reminders all read.
//!
//! - **Shared pool** (`pool`, the default and what a personal routine is): whoever does it adds to
//!   one counter; with a target of 1 one person is enough.
//! - **Each person** (`individual`): every responsible person must reach the target. A day's
//!   target is the target times the number of them, and each adds at most the target, so one
//!   person doing more never covers another's shortfall.
//!
//! Since everyone reads the same counts, a shared routine's streak is shared without anything of
//! its own (R10).
//!
//! The mode is versioned like the plan (R5a, T7.7.7): each day is read under the mode in effect
//! on it, so changing it from today leaves past days as they were. What
//! people did today belongs to them and is read under the new mode.

use std::collections::HashMap;

use chrono::NaiveDate;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use tracking::TrackerEntry;
use ts_rs::TS;
use uuid::Uuid;

/// How a shared routine's day is completed (R5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "RoutineCompletionMode")]
pub enum CompletionMode {
    #[default]
    Pool,
    Individual,
}

impl CompletionMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pool => "pool",
            Self::Individual => "individual",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pool" => Some(Self::Pool),
            "individual" => Some(Self::Individual),
            _ => None,
        }
    }
}

/// A day's (done, target) under `mode`, from what each person did that day. `people` are the
/// responsible ones; in `individual` mode only they count, each up to `target`.
#[must_use]
pub fn effective(
    mode: CompletionMode,
    target: i32,
    people: &[Uuid],
    by_person: &HashMap<Uuid, i32>,
) -> (i32, i32) {
    match mode {
        CompletionMode::Pool => (
            by_person
                .values()
                .fold(0_i32, |sum, done| sum.saturating_add((*done).max(0))),
            target,
        ),
        CompletionMode::Individual => {
            let target = target.max(0);
            let done = people.iter().fold(0_i32, |sum, person| {
                let theirs = by_person.get(person).copied().unwrap_or(0).clamp(0, target);
                sum.saturating_add(theirs)
            });
            let count = i32::try_from(people.len()).unwrap_or(i32::MAX).max(1);
            (done, target.saturating_mul(count))
        }
    }
}

/// Who still has something to do on a day (R5, R13, T3.3.4): in a shared pool everyone in
/// `people` until the day is complete, in each-person mode those below `target`. `people` are
/// the responsible ones.
#[must_use]
pub fn still_to_do(
    mode: CompletionMode,
    target: i32,
    people: &[Uuid],
    by_person: &HashMap<Uuid, i32>,
) -> Vec<Uuid> {
    match mode {
        CompletionMode::Pool => {
            let (done, target) = effective(mode, target, people, by_person);
            if done >= target {
                Vec::new()
            } else {
                people.to_vec()
            }
        }
        CompletionMode::Individual => people
            .iter()
            .copied()
            .filter(|person| by_person.get(person).copied().unwrap_or(0) < target.max(0))
            .collect(),
    }
}

/// The completion mode from `from` on, until the next span starts (R5a, T7.7.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeSpan {
    pub from: NaiveDate,
    pub mode: CompletionMode,
}

/// The mode in effect on `date` (R5a): the latest span that started by then; before the first
/// one, the first one's; the shared pool without any. `spans` are oldest first.
#[must_use]
pub fn mode_on(spans: &[ModeSpan], date: NaiveDate) -> CompletionMode {
    spans
        .iter()
        .rev()
        .find(|s| s.from <= date)
        .or_else(|| spans.first())
        .map_or(CompletionMode::Pool, |s| s.mode)
}

/// What everyone did on each day, ready to be read under the mode of that day (R5a).
#[derive(Debug, Clone, Default)]
pub struct DayCounts {
    modes: Vec<ModeSpan>,
    people: Vec<Uuid>,
    by_day: HashMap<NaiveDate, HashMap<Uuid, i32>>,
}

impl DayCounts {
    /// `modes` are the routine's mode history, oldest first; `people` its responsible ones,
    /// needed only where a span is `individual`.
    #[must_use]
    pub fn new(modes: Vec<ModeSpan>, people: Vec<Uuid>, entries: &[TrackerEntry]) -> Self {
        let mut by_day: HashMap<NaiveDate, HashMap<Uuid, i32>> = HashMap::new();
        for entry in entries {
            let count = entry.value.trunc().to_i32().unwrap_or(i32::MAX);
            let done = by_day
                .entry(entry.local_date)
                .or_default()
                .entry(entry.user_id)
                .or_default();
            *done = done.saturating_add(count);
        }
        Self {
            modes,
            people,
            by_day,
        }
    }

    /// A shared pool from totals per day: what a personal routine is.
    #[must_use]
    pub fn pool(totals: &HashMap<NaiveDate, i32>) -> Self {
        let someone = Uuid::nil();
        Self {
            modes: Vec::new(),
            people: vec![someone],
            by_day: totals
                .iter()
                .map(|(day, done)| (*day, HashMap::from([(someone, *done)])))
                .collect(),
        }
    }

    /// The day's (done, target) for a plan target of `target`.
    #[must_use]
    pub fn day(&self, date: NaiveDate, target: i32) -> (i32, i32) {
        let empty = HashMap::new();
        let by_person = self.by_day.get(&date).unwrap_or(&empty);
        effective(mode_on(&self.modes, date), target, &self.people, by_person)
    }

    /// [`still_to_do`] for one day of these counts.
    #[must_use]
    pub fn still_to_do(&self, date: NaiveDate, target: i32, people: &[Uuid]) -> Vec<Uuid> {
        let empty = HashMap::new();
        let by_person = self.by_day.get(&date).unwrap_or(&empty);
        still_to_do(mode_on(&self.modes, date), target, people, by_person)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn people(n: usize) -> Vec<Uuid> {
        (0..n).map(|i| Uuid::from_u128(i as u128 + 1)).collect()
    }

    fn entry(local_date: NaiveDate, user_id: Uuid, count: i32) -> TrackerEntry {
        TrackerEntry {
            id: Uuid::now_v7(),
            tracker_item_id: Uuid::nil(),
            user_id,
            value: rust_decimal::Decimal::from(count),
            occurred_at: local_date.and_hms_opt(12, 0, 0).unwrap().and_utc(),
            local_date,
            note_block_id: None,
            note: None,
            created_at: local_date.and_hms_opt(12, 0, 0).unwrap().and_utc(),
            deleted_at: None,
        }
    }

    #[test]
    fn r5a_the_mode_of_a_day_is_the_latest_one_started_by_then() {
        let d = |n| NaiveDate::from_ymd_opt(2026, 11, n).unwrap();
        let spans = [
            ModeSpan {
                from: d(5),
                mode: CompletionMode::Pool,
            },
            ModeSpan {
                from: d(10),
                mode: CompletionMode::Individual,
            },
        ];
        assert_eq!(
            mode_on(&spans, d(1)),
            CompletionMode::Pool,
            "before the first: the first"
        );
        assert_eq!(mode_on(&spans, d(9)), CompletionMode::Pool);
        assert_eq!(mode_on(&spans, d(10)), CompletionMode::Individual);
        assert_eq!(mode_on(&spans, d(30)), CompletionMode::Individual);
        assert_eq!(mode_on(&[], d(1)), CompletionMode::Pool);
    }

    #[test]
    fn r5_a_pool_adds_up_whoever_does_it() {
        let [ali, ayse] = [Uuid::from_u128(1), Uuid::from_u128(2)];
        let did = HashMap::from([(ali, 1), (ayse, 2)]);
        assert_eq!(
            effective(CompletionMode::Pool, 3, &[ali, ayse], &did),
            (3, 3)
        );
        // Target 1: one person is enough.
        let one = HashMap::from([(ayse, 1)]);
        assert_eq!(
            effective(CompletionMode::Pool, 1, &[ali, ayse], &one),
            (1, 1)
        );
    }

    #[test]
    fn t3_3_4_reminders_go_to_whoever_still_has_to_do_it() {
        let [ali, ayse] = [Uuid::from_u128(1), Uuid::from_u128(2)];
        let both = [ali, ayse];
        let none = HashMap::new();
        assert_eq!(still_to_do(CompletionMode::Pool, 2, &both, &none), both);
        let half = HashMap::from([(ali, 1)]);
        assert_eq!(still_to_do(CompletionMode::Pool, 2, &both, &half), both);
        let full = HashMap::from([(ali, 1), (ayse, 1)]);
        assert!(still_to_do(CompletionMode::Pool, 2, &both, &full).is_empty());
        // Each person: only those below the target, however much the others did.
        let ali_done = HashMap::from([(ali, 5)]);
        assert_eq!(
            still_to_do(CompletionMode::Individual, 2, &both, &ali_done),
            [ayse]
        );
        assert!(
            still_to_do(
                CompletionMode::Individual,
                2,
                &both,
                &HashMap::from([(ali, 2), (ayse, 2)])
            )
            .is_empty()
        );
    }

    #[test]
    fn r5_each_person_must_reach_the_target() {
        let [ali, ayse, outsider] = [Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(9)];
        let both = [ali, ayse];
        // Ali did 5 of 2, Ayşe 1: his surplus does not cover her.
        let did = HashMap::from([(ali, 5), (ayse, 1), (outsider, 7)]);
        assert_eq!(
            effective(CompletionMode::Individual, 2, &both, &did),
            (3, 4)
        );
        let all = HashMap::from([(ali, 2), (ayse, 2)]);
        let (done, target) = effective(CompletionMode::Individual, 2, &both, &all);
        assert!(done >= target);
    }

    proptest! {
        /// The pool counts everything; each-person mode is complete exactly when everyone is.
        #[test]
        fn modes_agree_with_their_definition(
            target in 1i32..10,
            n in 1usize..5,
            did in prop::collection::vec(0i32..15, 5),
        ) {
            let people = people(n);
            let by_person: HashMap<Uuid, i32> =
                people.iter().zip(&did).map(|(p, d)| (*p, *d)).collect();
            let (done, total) = effective(CompletionMode::Pool, target, &people, &by_person);
            prop_assert_eq!(done, did.iter().take(n).sum::<i32>());
            prop_assert_eq!(total, target);
            let (done, total) = effective(CompletionMode::Individual, target, &people, &by_person);
            let everyone = did.iter().take(n).all(|d| *d >= target);
            prop_assert_eq!(done >= total, everyone);
            prop_assert!(done <= total);
            prop_assert_eq!(total, target * i32::try_from(n).unwrap());
        }

        /// R5a: changing the mode from a day on never changes an earlier day, and that day and
        /// later ones read under the new mode.
        #[test]
        fn r5a_a_mode_change_leaves_earlier_days(
            target in 1i32..5,
            n in 1usize..4,
            starts in prop::collection::vec((0u32..20, any::<bool>()), 1..4),
            marks in prop::collection::vec((0u32..30, 0usize..4, 1i32..4), 0..40),
            change in 0u32..30,
            individual in any::<bool>(),
        ) {
            let base = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
            let on = |d: u32| base + chrono::Days::new(u64::from(d));
            let as_mode = |each: bool| if each { CompletionMode::Individual } else { CompletionMode::Pool };
            let people = people(n);
            let mut spans: Vec<ModeSpan> = starts
                .iter()
                .map(|(d, each)| ModeSpan { from: on(*d), mode: as_mode(*each) })
                .collect();
            spans.sort_by_key(|s| s.from);
            spans.dedup_by_key(|s| s.from);
            // A change is never before the routine's first day, where its first span starts.
            let first = starts.iter().map(|(d, _)| *d).min().unwrap_or(0);
            let change = change.max(first);
            let entries: Vec<TrackerEntry> = marks
                .iter()
                .map(|(d, who, count)| entry(on(*d), people[who % n], *count))
                .collect();
            let before = DayCounts::new(spans.clone(), people.clone(), &entries);
            // What `set_mode_from` stores: later spans go, the change day's is replaced.
            let mut changed: Vec<ModeSpan> =
                spans.iter().copied().filter(|s| s.from < on(change)).collect();
            changed.push(ModeSpan { from: on(change), mode: as_mode(individual) });
            let after = DayCounts::new(changed, people.clone(), &entries);
            // The routine has no days before its first one.
            for d in first..30 {
                if d < change {
                    prop_assert_eq!(after.day(on(d), target), before.day(on(d), target));
                } else {
                    let empty = HashMap::new();
                    let by_person = after.by_day.get(&on(d)).unwrap_or(&empty);
                    prop_assert_eq!(
                        after.day(on(d), target),
                        effective(as_mode(individual), target, &people, by_person)
                    );
                }
            }
        }

        /// With one person the two modes complete the same days.
        #[test]
        fn one_person_sees_no_difference(target in 1i32..10, did in 0i32..20) {
            let one = people(1);
            let by_person = HashMap::from([(one[0], did)]);
            let pool = effective(CompletionMode::Pool, target, &one, &by_person);
            let each = effective(CompletionMode::Individual, target, &one, &by_person);
            prop_assert_eq!(pool.0 >= pool.1, each.0 >= each.1);
        }
    }
}
