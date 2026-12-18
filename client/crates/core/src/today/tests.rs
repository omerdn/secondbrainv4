use std::collections::BTreeSet;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::{America, Europe};
use contracts::goals::ActiveGoal;
use contracts::items::{Item, Owner, TaggedItemIds};
use contracts::routines::{RoutineDay, RoutineToday};
use contracts::tasks::DueTask;
use contracts::today::ResumeItem;
use proptest::prelude::*;
use uuid::Uuid;

use super::*;
use crate::contracts;

fn date(month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, month, day).unwrap()
}

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn item(number: u128, kind: &str) -> Item {
    let at = at("2026-12-01T08:00:00Z");
    Item {
        id: Uuid::from_u128(number),
        kind: kind.to_owned(),
        title: format!("{kind} {number}"),
        description: None,
        owner: Owner::User {
            user_id: Uuid::from_u128(1),
        },
        team_visibility: None,
        created_by: Uuid::from_u128(1),
        created_at: at,
        updated_at: at,
        last_touched_at: at,
        archived_at: None,
        deleted_at: None,
    }
}

fn routine(number: u128, done: i32, target: i32) -> RoutineToday {
    RoutineToday {
        item: item(number, "routine"),
        timezone: "Europe/Istanbul".to_owned(),
        day: RoutineDay {
            date: date(12, 18),
            scheduled: true,
            target,
            done,
            complete: done >= target,
        },
    }
}

fn task(number: u128, due: NaiveDate) -> DueTask {
    DueTask {
        item: item(number, "task"),
        due_date: due,
        done: 0,
        total: 2,
    }
}

fn day(routines: Vec<RoutineToday>, overdue: Vec<DueTask>) -> Today {
    Today {
        today: date(12, 18),
        routines,
        overdue,
        upcoming: vec![task(30, date(12, 19))],
        goals: vec![ActiveGoal {
            item: item(40, "goal"),
            start_date: date(12, 1),
            end_date: date(12, 31),
            actual: 0.5,
            expected: 0.5,
            pace: 1.0,
        }],
        forgotten: vec![item(50, "task")],
        forgotten_days: 7,
        resume: vec![ResumeItem {
            item: item(60, "task"),
            line: None,
        }],
        session: None,
    }
}

#[test]
fn h1_the_progress_counts_complete_routines_out_of_routines_and_overdue_tasks() {
    let today = day(
        vec![routine(1, 1, 1), routine(2, 0, 2)],
        vec![task(10, date(12, 17))],
    );
    assert_eq!(progress(&today), Progress { done: 1, total: 3 });
    assert!((progress(&today).share() - 1.0 / 3.0).abs() < 1e-6);
    assert!(progress(&day(Vec::new(), Vec::new())).share().abs() < f32::EPSILON);
}

#[test]
fn h1_the_summary_says_what_is_left() {
    let overdue = || vec![task(10, date(12, 17))];
    assert_eq!(
        summary(&day(vec![routine(1, 0, 1)], overdue())),
        Summary::Both {
            routines: 1,
            tasks: 1
        }
    );
    assert_eq!(
        summary(&day(vec![routine(1, 0, 1), routine(2, 1, 1)], Vec::new())),
        Summary::Routines(1)
    );
    assert_eq!(
        summary(&day(vec![routine(1, 1, 1)], overdue())),
        Summary::Tasks(1)
    );
    assert_eq!(
        summary(&day(vec![routine(1, 3, 2)], Vec::new())),
        Summary::Done
    );
    assert_eq!(summary(&day(Vec::new(), Vec::new())), Summary::Empty);
}

#[test]
fn e6_the_tag_filter_narrows_every_list_but_the_session() {
    let today = day(
        vec![routine(1, 0, 1), routine(2, 0, 1)],
        vec![task(10, date(12, 17))],
    );
    let kept = Filter::on(BTreeSet::from([Uuid::from_u128(9)])).answered(&TaggedItemIds {
        item_ids: vec![Uuid::from_u128(2), Uuid::from_u128(40)],
        truncated: false,
    });
    let narrowed = narrowed(&today, &kept);
    assert_eq!(narrowed.routines.len(), 1);
    assert_eq!(narrowed.routines[0].item.id, Uuid::from_u128(2));
    assert!(narrowed.overdue.is_empty());
    assert!(narrowed.upcoming.is_empty());
    assert_eq!(narrowed.goals.len(), 1);
    assert!(narrowed.forgotten.is_empty());
    assert!(narrowed.resume.is_empty());
    assert_eq!(narrowed.forgotten_days, 7);
    assert_eq!(super::narrowed(&today, &Filter::default()), today);
}

#[test]
fn h4_the_forgotten_threshold_is_whole_days_from_1_to_365() {
    assert_eq!(parse_forgotten_days(" 7 "), Some(7));
    assert_eq!(parse_forgotten_days("1"), Some(1));
    assert_eq!(parse_forgotten_days("365"), Some(365));
    for wrong in ["", "0", "366", "-3", "2.5", "abc", "0007", "١٢"] {
        assert_eq!(parse_forgotten_days(wrong), None, "{wrong}");
    }
}

#[test]
fn the_greeting_follows_the_hour() {
    assert_eq!(greeting(4), Greeting::Evening);
    assert_eq!(greeting(5), Greeting::Morning);
    assert_eq!(greeting(11), Greeting::Morning);
    assert_eq!(greeting(12), Greeting::Day);
    assert_eq!(greeting(17), Greeting::Day);
    assert_eq!(greeting(18), Greeting::Evening);
    assert_eq!(greeting(23), Greeting::Evening);
}

#[test]
fn days_from_counts_calendar_days() {
    assert_eq!(days_from(date(12, 18), date(12, 17)), -1);
    assert_eq!(days_from(date(12, 18), date(12, 18)), 0);
    assert_eq!(days_from(date(12, 18), date(12, 25)), 7);
}

#[test]
fn the_day_turns_at_the_next_local_midnight() {
    let now = at("2026-12-18T20:30:00Z").with_timezone(&Europe::Istanbul);
    assert_eq!(until_next_day(&now), Duration::from_secs(30 * 60 + 1));
    // The clocks go forward at 02:00 in New York; the next midnight is still 24 hours on.
    let now = at("2026-03-08T05:00:00Z").with_timezone(&America::New_York);
    assert_eq!(until_next_day(&now), Duration::from_secs(23 * 3600 + 1));
}

#[test]
fn h6_the_glance_says_what_the_timer_does() {
    let timer = |state, mode| TimerView {
        state,
        mode,
        item_id: None,
        started_at: None,
        accumulated_ms: 0,
        planned_ms: None,
    };
    assert_eq!(
        glance(&timer(State::Running, Some(Mode::Pomodoro))),
        Glance::Running(Mode::Pomodoro)
    );
    assert_eq!(
        glance(&timer(State::Paused, Some(Mode::Break))),
        Glance::Paused(Mode::Break)
    );
    assert_eq!(
        glance(&timer(State::Stopped, Some(Mode::Stopwatch))),
        Glance::Standing
    );
    assert_eq!(glance(&timer(State::Running, None)), Glance::Standing);
}

proptest! {
    #[test]
    fn the_day_always_turns_within_a_day(seconds in 0i64..(400 * 86_400)) {
        let now = DateTime::from_timestamp(1_767_225_600 + seconds, 0).unwrap();
        for zone in [Europe::Istanbul, America::New_York, chrono_tz::Pacific::Apia] {
            let local = now.with_timezone(&zone);
            let wait = until_next_day(&local);
            prop_assert!(wait >= Duration::from_secs(1));
            prop_assert!(wait <= Duration::from_secs(25 * 3600 + 1));
            let after = local + chrono::TimeDelta::from_std(wait).unwrap();
            prop_assert!(after.date_naive() > local.date_naive());
        }
    }
}
