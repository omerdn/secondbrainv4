#![allow(clippy::unwrap_used)]

use chrono::{Duration, Weekday};
use proptest::prelude::*;

use super::*;
use crate::weekly::RoutineWeek;

fn date(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn day(d: NaiveDate, scheduled: bool, complete: bool) -> routines::RoutineDay {
    routines::routine_day(d, scheduled, 1, i32::from(complete))
}

fn reading(routines: Vec<RoutineWeek>) -> PeriodReading {
    PeriodReading {
        range: (date("2026-11-01"), date("2026-11-30")),
        routines,
        goals: Vec::new(),
        sessions: vec![(None, "Genel".into(), 90 * 60_000)],
        forgotten: vec!["Unutulan".into()],
        own: Vec::new(),
    }
}

#[test]
fn oz2_previous_periods_in_the_users_zone() {
    let istanbul = timezone("Europe/Istanbul");
    // Thursday 3 December 2026, 01:00 in Istanbul (still 2 December in UTC).
    let now = Utc.with_ymd_and_hms(2026, 12, 2, 22, 0, 0).unwrap();
    assert_eq!(
        previous_period(now, istanbul, WrappedPeriod::Week),
        (date("2026-11-23"), date("2026-11-29"))
    );
    assert_eq!(
        previous_period(now, istanbul, WrappedPeriod::Month),
        (date("2026-11-01"), date("2026-11-30"))
    );
    assert_eq!(
        previous_period(now, istanbul, WrappedPeriod::Year),
        (date("2025-01-01"), date("2025-12-31"))
    );
    // In UTC it is still 2 December: the same finished month.
    assert_eq!(
        previous_period(now, Tz::UTC, WrappedPeriod::Month),
        (date("2026-11-01"), date("2026-11-30"))
    );
    // 1 January 00:30 in Istanbul is still 31 December in UTC: the year differs.
    let new_year = Utc.with_ymd_and_hms(2026, 12, 31, 21, 30, 0).unwrap();
    assert_eq!(
        previous_period(new_year, istanbul, WrappedPeriod::Year),
        (date("2026-01-01"), date("2026-12-31"))
    );
    assert_eq!(
        previous_period(new_year, Tz::UTC, WrappedPeriod::Year),
        (date("2025-01-01"), date("2025-12-31"))
    );
}

#[test]
fn day_start_is_local_midnight() {
    let istanbul = timezone("Europe/Istanbul");
    assert_eq!(
        day_start(date("2026-11-01"), istanbul),
        Utc.with_ymd_and_hms(2026, 10, 31, 21, 0, 0).unwrap()
    );
}

#[test]
fn r9_longest_run_skips_days_off_and_breaks_on_a_miss() {
    let d = |n: u64| date("2026-11-01").checked_add_days(Days::new(n)).unwrap();
    let days = vec![
        day(d(0), true, true),
        day(d(1), false, false),
        day(d(2), true, true),
        day(d(3), true, false),
        day(d(4), true, true),
        day(d(5), true, true),
        day(d(6), true, true),
    ];
    assert_eq!(longest_run(&days), 3);
    assert_eq!(longest_run(&[]), 0);
}

#[test]
fn oz3_wrapped_shares_the_weekly_calculation() {
    let routine = RoutineWeek {
        id: Uuid::now_v7(),
        title: "Su iç".into(),
        days: vec![
            day(date("2026-10-31"), true, true), // before the period: left out
            day(date("2026-11-01"), true, true),
            day(date("2026-11-02"), true, true),
            day(date("2026-11-03"), true, false),
        ],
        streak: 0,
    };
    let reading = reading(vec![routine.clone()]);
    let task = Uuid::now_v7();
    let wrapped = wrap(WrappedPeriod::Month, &reading, &[task, task]);
    let mut summary = reading.summarize();
    summary.forgotten.clear();
    assert_eq!(wrapped.summary, summary);
    assert_eq!(wrapped.tasks_completed, 1);
    assert_eq!(
        (wrapped.routine_days_done, wrapped.routine_days_scheduled),
        (2, 3)
    );
    assert_eq!(wrapped.longest_streak, 2);
    assert_eq!(wrapped.longest_streak_routine, Some(routine.id));
    assert_eq!(wrapped.summary.work_minutes, 90);
    assert!(wrapped.summary.forgotten.is_empty());
    assert!(!wrapped.empty);
}

#[test]
fn oz4_only_shown_own_items_are_listed() {
    let mine = Uuid::now_v7();
    let shared = Uuid::now_v7();
    let mut reading = reading(vec![
        RoutineWeek {
            id: mine,
            title: "Benim".into(),
            days: vec![day(date("2026-11-01"), true, true)],
            streak: 1,
        },
        RoutineWeek {
            id: shared,
            title: "Ortak".into(),
            days: vec![day(date("2026-11-01"), true, true)],
            streak: 1,
        },
    ]);
    let stray = Uuid::now_v7();
    reading.own = vec![mine, mine, stray];
    let wrapped = wrap(WrappedPeriod::Month, &reading, &[]);
    assert_eq!(wrapped.own, vec![mine]);
}

#[test]
fn an_idle_period_is_empty() {
    let mut idle = reading(Vec::new());
    idle.sessions.clear();
    assert!(wrap(WrappedPeriod::Week, &idle, &[]).empty);
}

proptest! {
    /// OZ2: the period is the last finished one in the user's zone, of the right shape.
    #[test]
    fn oz2_previous_period_is_finished_and_whole(
        secs in 0i64..(60 * 365 * 24 * 3600),
        zone in prop::sample::select(vec!["Europe/Istanbul", "America/New_York", "Pacific/Auckland", "UTC", "Asia/Kolkata"]),
        period in prop::sample::select(vec![WrappedPeriod::Week, WrappedPeriod::Month, WrappedPeriod::Year]),
    ) {
        let tz = timezone(zone);
        let now = Utc.with_ymd_and_hms(1990, 1, 1, 0, 0, 0).unwrap() + Duration::seconds(secs);
        let today = now.with_timezone(&tz).date_naive();
        let (start, end) = previous_period(now, tz, period);
        prop_assert!(end < today);
        prop_assert!(start <= end);
        let next = end.succ_opt().unwrap();
        match period {
            WrappedPeriod::Week => {
                prop_assert_eq!(start.weekday(), Weekday::Mon);
                prop_assert_eq!((end - start).num_days(), 6);
                prop_assert!((today - end).num_days() <= 7);
            }
            WrappedPeriod::Month => {
                prop_assert_eq!(start.day(), 1);
                prop_assert_eq!(next.day(), 1);
                prop_assert_eq!(start.month(), end.month());
                prop_assert_eq!((next.year(), next.month()), (today.year(), today.month()));
            }
            WrappedPeriod::Year => {
                prop_assert_eq!((start.month(), start.day()), (1, 1));
                prop_assert_eq!((end.month(), end.day()), (12, 31));
                prop_assert_eq!(end.year() + 1, today.year());
            }
        }
    }

    /// R9: the longest run never exceeds the completed days and does not depend on order.
    #[test]
    fn longest_run_is_bounded_and_order_free(pattern in prop::collection::vec((any::<bool>(), any::<bool>()), 0..60)) {
        let start = date("2026-01-01");
        let mut days: Vec<routines::RoutineDay> = pattern
            .iter()
            .enumerate()
            .map(|(i, (scheduled, complete))| {
                day(start.checked_add_days(Days::new(i as u64)).unwrap(), *scheduled, *complete)
            })
            .collect();
        let run = longest_run(&days);
        let completed = days.iter().filter(|d| d.complete).count();
        prop_assert!(run as usize <= completed);
        prop_assert_eq!(run == 0, completed == 0);
        days.reverse();
        prop_assert_eq!(longest_run(&days), run);
    }
}
