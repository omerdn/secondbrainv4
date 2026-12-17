use chrono::NaiveDate;
use contracts::routines::PersonDay;
use proptest::prelude::*;

use super::*;

fn date(month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, month, day).unwrap()
}

fn day(on: NaiveDate, scheduled: bool, done: i32, target: i32) -> RoutineDay {
    RoutineDay {
        date: on,
        scheduled,
        target,
        done,
        complete: scheduled && done >= target,
    }
}

fn user(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

#[test]
fn the_strip_is_the_last_seven_days_ending_today() {
    let days: Vec<RoutineDay> = (1..=30).map(|d| day(date(11, d), true, 0, 1)).collect();
    let strip = strip(&days);
    assert_eq!(strip.len(), STRIP_DAYS);
    assert_eq!(strip[0].date, date(11, 24));
    assert_eq!(today_of(&days).map(|d| d.date), Some(date(11, 30)));
    assert_eq!(super::strip(&days[..3]).len(), 3);
    assert_eq!(today_of(&[]), None);
}

#[test]
fn only_the_last_three_days_may_be_marked() {
    let today = date(12, 17);
    assert!(may_mark(today, today));
    assert!(may_mark(date(12, 14), today));
    assert!(!may_mark(date(12, 13), today));
    assert!(!may_mark(date(12, 18), today));
}

proptest! {
    #[test]
    fn marking_is_never_ahead_nor_beyond_three_days(back in -10_i64..20) {
        let today = date(6, 15);
        let on = today - chrono::Duration::days(back);
        prop_assert_eq!(may_mark(on, today), (0..=3).contains(&back));
    }
}

#[test]
fn the_page_says_how_today_goes() {
    assert_eq!(today_state(&[]), TodayState::None);
    assert_eq!(
        today_state(&[day(date(1, 1), false, 0, 1)]),
        TodayState::None
    );
    let none = day(date(1, 1), true, 0, 2);
    let some = day(date(1, 1), true, 1, 2);
    let full = day(date(1, 1), true, 2, 2);
    assert_eq!(today_state(&[none, none]), TodayState::NotStarted);
    assert_eq!(
        today_state(&[none, some]),
        TodayState::Partly { done: 0, total: 2 }
    );
    assert_eq!(
        today_state(&[full, none]),
        TodayState::Partly { done: 1, total: 2 }
    );
    assert_eq!(today_state(&[full, full]), TodayState::AllDone);
}

#[test]
fn the_last_plus_one_finishes_the_day() {
    let before = day(date(1, 1), true, 1, 2);
    let after = day(date(1, 1), true, 2, 2);
    assert!(finished_the_day(&before, &after));
    assert!(!finished_the_day(&after, &after));
    assert!(!finished_the_day(&before, &day(date(1, 2), true, 2, 2)));
}

fn version(from: NaiveDate, to: Option<NaiveDate>, rrule: &str) -> PlanVersionView {
    PlanVersionView {
        id: Uuid::nil(),
        rrule: rrule.to_owned(),
        daily_target: 1,
        valid_from: from,
        valid_to: to,
    }
}

#[test]
fn the_plan_in_force_today_is_shown() {
    let old = version(date(1, 1), Some(date(5, 31)), "FREQ=DAILY");
    let new = version(date(6, 1), None, "FREQ=WEEKLY;BYDAY=MO");
    let versions = [old.clone(), new.clone()];
    assert_eq!(current_plan(&versions, date(3, 1)), Some(&old));
    assert_eq!(current_plan(&versions, date(7, 1)), Some(&new));
    let future = [version(date(9, 1), None, "FREQ=DAILY")];
    assert_eq!(current_plan(&future, date(1, 1)), future.last());
    assert_eq!(current_plan(&[], date(1, 1)), None);
}

#[test]
fn plans_read_as_one_sentence() {
    assert_eq!(plan("FREQ=DAILY;INTERVAL=1"), Plan::Daily(1));
    assert_eq!(plan("FREQ=DAILY;INTERVAL=3"), Plan::Daily(3));
    assert_eq!(
        plan("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH"),
        Plan::Weekly(2, vec![0, 3])
    );
    assert_eq!(
        plan("FREQ=MONTHLY;BYMONTHDAY=1,-1"),
        Plan::Monthly(1, vec![1, -1])
    );
    assert_eq!(
        plan("FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=8\nFREQ=YEARLY;BYMONTH=10;BYMONTHDAY=29"),
        Plan::Yearly(1, vec![(3, 8), (10, 29)])
    );
    assert_eq!(plan("FREQ=DAILY\nFREQ=WEEKLY"), Plan::Custom);
    assert_eq!(plan("FREQ=DAILY\nFREQ=DAILY"), Plan::Custom);
    assert_eq!(plan("FREQ=HOURLY"), Plan::Custom);
    assert_eq!(plan("FREQ=DAILY;COUNT=3"), Plan::Custom);
    assert_eq!(plan("FREQ=DAILY;INTERVAL=0"), Plan::Custom);
    assert_eq!(plan("FREQ=WEEKLY;BYDAY=XX"), Plan::Custom);
    assert_eq!(plan(""), Plan::Custom);
}

#[test]
fn a_shared_routine_is_one_of_three_choices() {
    assert_eq!(completion(CompletionMode::Pool, None), Completion::Pool);
    assert_eq!(
        completion(CompletionMode::Individual, None),
        Completion::Individual
    );
    assert_eq!(
        completion(CompletionMode::Pool, Some(RoutineRotation::Weekly)),
        Completion::Turns
    );
}

#[test]
fn turkish_distributive_suffixes() {
    let cases = [
        (1, "1'er"),
        (2, "2'şer"),
        (3, "3'er"),
        (6, "6'şar"),
        (9, "9'ar"),
        (10, "10'ar"),
        (20, "20'şer"),
        (100, "100'er"),
    ];
    for (n, text) in cases {
        assert_eq!(distributive_tr(n), text);
    }
}

#[test]
fn every_responsible_person_is_listed_then_the_others() {
    let (ali, ayse, can) = (user(1), user(2), user(3));
    let today = date(12, 17);
    let days = PeopleDays {
        responsible: vec![ayse, ali],
        days: vec![
            PersonDay {
                date: today,
                user_id: can,
                done: 2,
            },
            PersonDay {
                date: today,
                user_id: ali,
                done: 1,
            },
            PersonDay {
                date: date(12, 16),
                user_id: ayse,
                done: 1,
            },
        ],
    };
    let lines = lines_on(&days, today, &[ali, ayse, can]);
    assert_eq!(
        lines,
        vec![
            Line {
                user: ali,
                done: 1,
                responsible: true
            },
            Line {
                user: ayse,
                done: 0,
                responsible: true
            },
            Line {
                user: can,
                done: 2,
                responsible: false
            },
        ]
    );
    assert_eq!(lines_on(&days, date(12, 16), &[]).len(), 2);
}
