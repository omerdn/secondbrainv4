use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::{America, Europe, Pacific};
use contracts::goals::GoalSpan;
use contracts::items::Owner;
use contracts::routines::RoutineOccurrences;
use contracts::tasks::DatedTask;
use proptest::prelude::*;

use super::*;

fn date(month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, month, day).unwrap()
}

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn item(number: u128, kind: &str, title: &str) -> Item {
    let at = at("2026-12-01T08:00:00Z");
    Item {
        id: Uuid::from_u128(number),
        kind: kind.to_owned(),
        title: title.to_owned(),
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

fn task(number: u128, title: &str, start: Option<NaiveDate>, due: Option<NaiveDate>) -> DatedTask {
    DatedTask {
        item: item(number, "task", title),
        start_date: start,
        due_date: due,
        done: false,
    }
}

fn goal(number: u128, title: &str, start: NaiveDate, end: NaiveDate) -> GoalSpan {
    GoalSpan {
        item: item(number, "goal", title),
        start_date: start,
        end_date: end,
    }
}

fn routine(number: u128, title: &str, zone: &str, dates: Vec<NaiveDate>) -> RoutineOccurrences {
    RoutineOccurrences {
        item: item(number, "routine", title),
        timezone: zone.to_owned(),
        dates,
    }
}

fn empty(from: NaiveDate, to: NaiveDate) -> Calendar {
    Calendar {
        from,
        to,
        tasks: Vec::new(),
        routines: Vec::new(),
        goals: Vec::new(),
    }
}

fn kinds(entries: &[Entry]) -> Vec<(EntryKind, &str)> {
    entries
        .iter()
        .map(|entry| (entry.kind, entry.title.as_str()))
        .collect()
}

#[test]
fn c1_today_is_the_day_of_the_users_zone() {
    // Istanbul is three hours ahead all year: late evening in UTC is already tomorrow there.
    let istanbul = chrono_tz::Europe::Istanbul;
    assert_eq!(
        today_in(at("2026-12-17T20:59:59Z"), &istanbul),
        date(12, 17)
    );
    assert_eq!(
        today_in(at("2026-12-17T21:00:00Z"), &istanbul),
        date(12, 18)
    );
    // Hours ahead of UTC and behind it.
    assert_eq!(
        today_in(at("2026-12-17T10:30:00Z"), &Pacific::Kiritimati),
        date(12, 18)
    );
    assert_eq!(
        today_in(at("2026-12-18T04:59:00Z"), &America::New_York),
        date(12, 17)
    );
}

#[test]
fn c1_summer_time_does_not_move_the_day() {
    // Berlin goes to summer time at 01:00 UTC on 29 March 2026 and back at 01:00 UTC on 25 October.
    let berlin = Europe::Berlin;
    assert_eq!(today_in(at("2026-03-28T22:59:59Z"), &berlin), date(3, 28));
    assert_eq!(today_in(at("2026-03-28T23:00:00Z"), &berlin), date(3, 29));
    assert_eq!(today_in(at("2026-03-29T21:59:59Z"), &berlin), date(3, 29));
    assert_eq!(today_in(at("2026-03-29T22:00:00Z"), &berlin), date(3, 30));
    assert_eq!(today_in(at("2026-10-24T21:59:59Z"), &berlin), date(10, 24));
    assert_eq!(today_in(at("2026-10-24T22:00:00Z"), &berlin), date(10, 25));
    assert_eq!(today_in(at("2026-10-25T22:59:59Z"), &berlin), date(10, 25));
    assert_eq!(today_in(at("2026-10-25T23:00:00Z"), &berlin), date(10, 26));
    // New York changes on 8 March and 1 November.
    let york = America::New_York;
    assert_eq!(today_in(at("2026-03-09T03:59:59Z"), &york), date(3, 8));
    assert_eq!(today_in(at("2026-03-09T04:00:00Z"), &york), date(3, 9));
    assert_eq!(today_in(at("2026-11-02T04:59:59Z"), &york), date(11, 1));
    assert_eq!(today_in(at("2026-11-02T05:00:00Z"), &york), date(11, 2));
    // A week with the change in it still has seven days, and a month view its whole weeks.
    assert_eq!(range(View::Week, date(3, 29)), (date(3, 23), date(3, 29)));
    assert_eq!(days(date(3, 23), date(3, 29)).len(), 7);
    assert_eq!(range(View::Month, date(10, 25)), (date(9, 28), date(11, 1)));
}

#[test]
fn c1_views_cover_whole_weeks_from_monday() {
    // 17 December 2026 is a Thursday.
    assert_eq!(range(View::Day, date(12, 17)), (date(12, 17), date(12, 17)));
    assert_eq!(
        range(View::Week, date(12, 17)),
        (date(12, 14), date(12, 20))
    );
    assert_eq!(
        range(View::Week, date(12, 20)),
        (date(12, 14), date(12, 20))
    );
    assert_eq!(
        range(View::Week, date(12, 14)),
        (date(12, 14), date(12, 20))
    );
    // December starts on a Tuesday and ends on a Thursday.
    assert_eq!(
        range(View::Month, date(12, 17)),
        (date(11, 30), NaiveDate::from_ymd_opt(2027, 1, 3).unwrap())
    );
    // February 2027 starts on a Monday and ends on a Sunday: exactly four weeks.
    let february = NaiveDate::from_ymd_opt(2027, 2, 10).unwrap();
    let (from, to) = range(View::Month, february);
    assert_eq!(days(from, to).len(), 28);
    assert_eq!(View::at(0), Some(View::Day));
    assert_eq!(View::at(3), None);
    assert_eq!(View::default().index(), 2);
}

#[test]
fn c1_steps_go_by_the_view() {
    assert_eq!(
        shift(View::Day, date(12, 31), 1),
        NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
    );
    assert_eq!(shift(View::Week, date(12, 17), -1), date(12, 10));
    // A month step lands on the 1st, so the 31st does not skip a short month.
    assert_eq!(shift(View::Month, date(1, 31), 1), date(2, 1));
    assert_eq!(shift(View::Month, date(3, 31), -1), date(2, 1));
    assert_eq!(
        shift(View::Month, date(12, 5), 1),
        NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
    );
}

#[test]
fn c1_each_thing_falls_on_its_day() {
    let (from, to) = (date(12, 14), date(12, 20));
    let mut calendar = empty(from, to);
    calendar.tasks = vec![
        // Starts and ends inside the week: two entries.
        task(10, "Rapor", Some(date(12, 15)), Some(date(12, 18))),
        // The same day: one entry, as due.
        task(11, "Fatura", Some(date(12, 16)), Some(date(12, 16))),
        // Only a start.
        task(12, "Okuma", Some(date(12, 16)), None),
        // Due outside the week.
        task(13, "Taşınma", Some(date(12, 19)), Some(date(12, 30))),
    ];
    // Dates as the routine's own zone has them, whatever the device's.
    calendar.routines = vec![routine(
        20,
        "Yürüyüş",
        "America/New_York",
        vec![date(12, 16), date(12, 20)],
    )];
    calendar.goals = vec![
        goal(30, "Kitap", date(12, 16), date(12, 16)),
        goal(31, "Koşu", date(12, 1), date(12, 18)),
    ];
    let by_day = entries_by_day(&calendar, from, to);
    assert_eq!(by_day.len(), 7);
    assert_eq!(
        kinds(&by_day[&date(12, 15)]),
        [(EntryKind::TaskStart, "Rapor")]
    );
    assert_eq!(
        kinds(&by_day[&date(12, 16)]),
        [
            (EntryKind::TaskDue, "Fatura"),
            (EntryKind::TaskOn, "Okuma"),
            (EntryKind::Routine, "Yürüyüş"),
            (EntryKind::GoalStart, "Kitap"),
        ]
    );
    assert_eq!(
        kinds(&by_day[&date(12, 18)]),
        [(EntryKind::TaskDue, "Rapor"), (EntryKind::GoalEnd, "Koşu")]
    );
    assert_eq!(
        kinds(&by_day[&date(12, 19)]),
        [(EntryKind::TaskStart, "Taşınma")]
    );
    assert_eq!(
        kinds(&by_day[&date(12, 20)]),
        [(EntryKind::Routine, "Yürüyüş")]
    );
    assert!(by_day[&date(12, 14)].is_empty());
    assert_eq!(EntryKind::GoalEnd.of(), "goal");
    assert_eq!(by_day[&date(12, 16)][2].item_kind, "routine");
    // Running through a day of the week: the goal begun before it, the task begun on the 15th.
    let on: Vec<_> = running_on(&calendar, date(12, 17))
        .into_iter()
        .map(|running| running.title)
        .collect();
    assert_eq!(on, ["Koşu", "Rapor"]);
    assert!(running_on(&calendar, date(12, 18)).is_empty());
}

#[test]
fn c1_what_runs_through_the_whole_range_is_listed_apart() {
    let (from, to) = (date(12, 14), date(12, 20));
    let mut calendar = empty(from, to);
    calendar.tasks = vec![
        task(10, "Tez", Some(date(12, 1)), Some(date(12, 31))),
        task(11, "Ödev", Some(date(12, 1)), Some(date(12, 20))),
        task(12, "Taslak", None, Some(date(12, 31))),
    ];
    calendar.goals = vec![goal(30, "Yıl", date(1, 1), date(12, 31))];
    let through: Vec<_> = running_through(&calendar, from, to)
        .into_iter()
        .map(|running| (running.item_kind, running.title))
        .collect();
    assert_eq!(
        through,
        [
            ("goal".to_owned(), "Yıl".to_owned()),
            ("task".to_owned(), "Tez".to_owned())
        ]
    );
    // None of them falls on a day of the week, the task ending on Sunday does.
    let by_day = entries_by_day(&calendar, from, to);
    assert_eq!(
        kinds(&by_day[&date(12, 20)]),
        [(EntryKind::TaskDue, "Ödev")]
    );
}

#[test]
fn e6_the_tag_filter_narrows_every_kind() {
    let (from, to) = (date(12, 14), date(12, 20));
    let mut calendar = empty(from, to);
    calendar.tasks = vec![task(10, "Rapor", None, Some(date(12, 15)))];
    calendar.routines = vec![routine(
        20,
        "Yürüyüş",
        "Europe/Istanbul",
        vec![date(12, 16)],
    )];
    calendar.goals = vec![goal(30, "Kitap", date(12, 16), date(12, 17))];
    // No tag chosen: everything stays.
    assert_eq!(narrowed(&calendar, &Filter::default()), calendar);
    let selected: BTreeSet<Uuid> = [Uuid::from_u128(99)].into();
    let mut filter = Filter::on(selected);
    // Until the server says which, nothing is hidden.
    assert_eq!(narrowed(&calendar, &filter), calendar);
    filter.kept = Some(Arc::new(HashSet::from([Uuid::from_u128(20)])));
    let kept = narrowed(&calendar, &filter);
    assert!(kept.tasks.is_empty() && kept.goals.is_empty());
    assert_eq!(kept.routines.len(), 1);
    assert_eq!((kept.from, kept.to), (from, to));
}

proptest! {
    // Every view's range holds its anchor, starts on a Monday (but the day view) and stays within
    // the server's 62 days; stepping there and back returns to the same range.
    #[test]
    fn c1_ranges_hold_their_anchor(offset in -4000i64..4000, view in 0i32..3) {
        let anchor = date(6, 15) + TimeDelta::days(offset);
        let view = View::at(view).unwrap();
        let (from, to) = range(view, anchor);
        prop_assert!(from <= anchor && anchor <= to);
        prop_assert!((to - from).num_days() < 62);
        if view != View::Day {
            prop_assert_eq!(from.weekday(), chrono::Weekday::Mon);
            prop_assert_eq!(to.weekday(), chrono::Weekday::Sun);
        }
        let back = shift(view, shift(view, anchor, 1), -1);
        prop_assert_eq!(range(view, back), range(view, anchor));
    }
}
