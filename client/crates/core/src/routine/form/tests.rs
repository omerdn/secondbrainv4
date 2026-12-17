use proptest::prelude::*;
use uuid::Uuid;

use super::*;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn today() -> NaiveDate {
    date(2026, 12, 18)
}

fn draft() -> Draft {
    Draft {
        title: " Su iç ".to_owned(),
        ..Draft::new(today(), "Europe/Istanbul")
    }
}

fn view(rrule: &str, target: i32) -> RoutineView {
    serde_json::from_value(serde_json::json!({
        "item": {
            "id": Uuid::nil(), "kind": "routine", "title": "Su iç", "description": null,
            "owner": { "type": "user", "user_id": Uuid::nil() }, "team_visibility": null,
            "created_by": Uuid::nil(), "created_at": "2026-12-01T08:00:00Z",
            "updated_at": "2026-12-01T08:00:00Z", "last_touched_at": "2026-12-01T08:00:00Z",
            "archived_at": null, "deleted_at": null
        },
        "timezone": "Europe/Istanbul", "daily_target": target, "start_date": "2026-12-01",
        "end_date": null, "reminder_times": ["09:00"], "completion_mode": "pool",
        "rotation": null,
        "versions": [{
            "id": Uuid::nil(), "rrule": rrule, "daily_target": target,
            "valid_from": "2026-12-01", "valid_to": null
        }]
    }))
    .unwrap()
}

#[test]
fn r1_every_kind_of_plan_is_written() {
    let mut draft = draft();
    assert_eq!(draft.rrule().as_deref(), Some("FREQ=DAILY"));
    draft.interval = "3".to_owned();
    assert_eq!(draft.rrule().as_deref(), Some("FREQ=DAILY;INTERVAL=3"));
    draft.frequency = Frequency::Weekly;
    assert_eq!(draft.rrule(), None);
    draft.weekdays = vec![3, 0];
    assert_eq!(
        draft.rrule().as_deref(),
        Some("FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,TH")
    );
    draft.interval = "1".to_owned();
    draft.frequency = Frequency::Monthly;
    draft.month_days = vec![LAST_DAY, 20, 15];
    assert_eq!(
        draft.rrule().as_deref(),
        Some("FREQ=MONTHLY;BYMONTHDAY=15,20,-1")
    );
    draft.frequency = Frequency::Yearly;
    assert!(draft.add_date(10, "29"));
    assert!(draft.add_date(3, " 8 "));
    assert!(draft.add_date(3, "8"));
    assert_eq!(
        draft.rrule().as_deref(),
        Some("FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=8\nFREQ=YEARLY;BYMONTH=10;BYMONTHDAY=29")
    );
    assert!(draft.add_date(2, "29"));
    for wrong in ["30", "0", "", "x"] {
        assert!(!draft.add_date(2, wrong));
    }
}

#[test]
fn ux2_each_field_says_what_is_wrong() {
    let mut draft = Draft::new(today(), "");
    draft.interval = "x".to_owned();
    draft.target = "101".to_owned();
    draft.frequency = Frequency::Monthly;
    draft.end = Some(date(2026, 12, 1));
    assert_eq!(
        draft.problems(),
        [
            (Field::Title, Problem::Required),
            (Field::Interval, Problem::WholeNumber),
            (Field::Days, Problem::PickDay),
            (Field::End, Problem::EndBeforeStart),
            (Field::Target, Problem::TargetRange),
            (Field::Timezone, Problem::Required),
        ]
    );
    draft.interval = "100".to_owned();
    draft.frequency = Frequency::Yearly;
    draft.start = None;
    let problems = draft.problems();
    assert!(problems.contains(&(Field::Interval, Problem::IntervalRange)));
    assert!(problems.contains(&(Field::Days, Problem::PickDate)));
    assert!(problems.contains(&(Field::Start, Problem::Required)));
    assert!(draft.request().is_none());
    draft.frequency = Frequency::Weekly;
    assert!(draft.problems().contains(&(Field::Days, Problem::PickDay)));
}

#[test]
fn a_complete_one_becomes_a_request() {
    let mut draft = draft();
    draft.target = "8".to_owned();
    let at = |hour| NaiveTime::from_hms_opt(hour, 0, 0).unwrap();
    assert!(draft.remind_at(at(15)));
    assert!(draft.remind_at(at(9)));
    assert!(draft.remind_at(at(9)));
    let request = draft.request().unwrap();
    assert_eq!(
        serde_json::to_value(request).unwrap(),
        serde_json::json!({
            "title": "Su iç", "timezone": "Europe/Istanbul", "rrule": "FREQ=DAILY",
            "daily_target": 8, "start_date": "2026-12-18", "reminder_times": ["09:00", "15:00"]
        })
    );
}

#[test]
fn r13_at_most_24_reminders() {
    let mut draft = draft();
    for hour in 0..24 {
        assert!(draft.remind_at(NaiveTime::from_hms_opt(hour, 0, 0).unwrap()));
    }
    assert!(!draft.remind_at(NaiveTime::from_hms_opt(0, 30, 0).unwrap()));
    assert_eq!(draft.reminders.len(), REMINDERS_MAX);
}

#[test]
fn r3_the_buttons_stay_within_the_target() {
    let mut draft = draft();
    draft.step_target(-1);
    assert_eq!(draft.target, "1");
    draft.step_target(1);
    assert_eq!(draft.target, "2");
    draft.target = "100".to_owned();
    draft.step_target(1);
    assert_eq!(draft.target, "100");
    draft.target = "x".to_owned();
    draft.step_target(1);
    assert_eq!(draft.target, "2");
}

#[test]
fn r11_only_what_changed_is_sent() {
    let opened = Draft::of(&view("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH", 3), today());
    assert_eq!(opened.frequency, Frequency::Weekly);
    assert_eq!(opened.interval, "2");
    assert_eq!(opened.weekdays, [0, 3]);
    assert_eq!(opened.target, "3");
    assert!(matches!(opened.changes(&opened), (None, None)));

    let mut replanned = opened.clone();
    replanned.target = "4".to_owned();
    let (settings, plan) = replanned.changes(&opened);
    assert!(settings.is_none());
    assert_eq!(
        serde_json::to_value(plan.unwrap()).unwrap(),
        serde_json::json!({ "rrule": "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH", "daily_target": 4 })
    );

    let mut ended = opened.clone();
    ended.end = Some(date(2026, 12, 31));
    ended.reminders.clear();
    let (settings, plan) = ended.changes(&opened);
    assert!(plan.is_none());
    assert_eq!(
        serde_json::to_value(settings.unwrap()).unwrap(),
        serde_json::json!({ "end_date": "2026-12-31", "reminder_times": [] })
    );
    // Taking the end away says so, instead of leaving it out.
    let (settings, _) = opened.changes(&ended);
    assert_eq!(
        serde_json::to_value(settings.unwrap()).unwrap(),
        serde_json::json!({ "end_date": null, "reminder_times": ["09:00"] })
    );
}

#[test]
fn a_plan_the_form_cannot_write_is_left_alone() {
    let opened = Draft::of(&view("FREQ=DAILY\nFREQ=WEEKLY;BYDAY=MO", 1), today());
    let mut ended = opened.clone();
    ended.end = Some(today());
    assert!(ended.changes(&opened).1.is_none());
    ended.target = "2".to_owned();
    let plan = ended.changes(&opened).1.unwrap();
    assert_eq!(plan.rrule, "FREQ=DAILY\nFREQ=WEEKLY;BYDAY=MO");
    ended.interval = "2".to_owned();
    let plan = ended.changes(&opened).1.unwrap();
    assert_eq!(plan.rrule, "FREQ=DAILY;INTERVAL=2");
}

#[test]
fn every_plan_opens_as_it_was_written() {
    for rrule in [
        "FREQ=DAILY;INTERVAL=3",
        "FREQ=WEEKLY;BYDAY=MO,SU",
        "FREQ=MONTHLY;INTERVAL=2;BYMONTHDAY=15,-1",
        "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29\nFREQ=YEARLY;BYMONTH=10;BYMONTHDAY=29",
    ] {
        assert_eq!(
            Draft::of(&view(rrule, 1), today()).rrule().as_deref(),
            Some(rrule)
        );
    }
    // Without days, the first day of the plan decides (a Tuesday, the 1st).
    let weekly = Draft::of(&view("FREQ=WEEKLY", 1), today());
    assert_eq!(weekly.weekdays, [1]);
    let monthly = Draft::of(&view("FREQ=MONTHLY", 1), today());
    assert_eq!(monthly.month_days, [1]);
}

#[test]
fn r11_the_end_does_not_move_into_the_past() {
    let opened = Draft::of(&view("FREQ=DAILY", 1), today());
    let mut ended = opened.clone();
    ended.end = Some(date(2026, 12, 17));
    assert_eq!(
        ended.change_problems(&opened, today()),
        [(Field::End, Problem::EndInPast)]
    );
    // One that is there already may stay.
    assert!(ended.change_problems(&ended, today()).is_empty());
    ended.end = Some(today());
    assert!(ended.change_problems(&opened, today()).is_empty());
}

#[test]
fn r11_a_change_applies_from_today_or_the_first_day() {
    let running = view("FREQ=DAILY", 1).versions;
    assert_eq!(applies_from(&running, today()), today());
    let mut later = running;
    later[0].valid_from = date(2027, 1, 5);
    assert_eq!(applies_from(&later, today()), date(2027, 1, 5));
}

#[test]
fn the_next_occurrences_follow_the_plan() {
    let next = |rrule: &str, start, end| next_occurrences(rrule, start, today(), end);
    // Every other week, counted from the week of the first day.
    assert_eq!(
        next(
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR",
            date(2026, 12, 9),
            None
        ),
        [
            date(2026, 12, 21),
            date(2026, 12, 25),
            date(2027, 1, 4),
            date(2027, 1, 8),
            date(2027, 1, 18),
        ]
    );
    assert_eq!(
        next(
            "FREQ=MONTHLY;BYMONTHDAY=31,-1",
            date(2026, 12, 1),
            Some(date(2027, 3, 1))
        ),
        [date(2026, 12, 31), date(2027, 1, 31), date(2027, 2, 28)]
    );
    assert_eq!(
        next(
            "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29",
            date(2026, 1, 1),
            None
        )[0],
        date(2028, 2, 29)
    );
    assert_eq!(
        next("FREQ=DAILY;INTERVAL=3", date(2027, 1, 1), None)[..2],
        [date(2027, 1, 1), date(2027, 1, 4)]
    );
    assert!(next("FREQ=HOURLY", today(), None).is_empty());
}

proptest! {
    #[test]
    fn previews_are_in_order_and_within_the_dates(
        interval in 1_u32..20, ahead in -40_i64..40, length in 0_i64..400,
        days in proptest::collection::vec(0_u32..7, 1..4),
    ) {
        let start = today() + chrono::Duration::days(ahead);
        let end = start + chrono::Duration::days(length);
        let mut draft = draft();
        draft.frequency = Frequency::Weekly;
        draft.interval = interval.to_string();
        draft.weekdays = days.clone();
        draft.start = Some(start);
        draft.end = Some(end);
        let next = draft.next(today());
        prop_assert!(next.len() <= PREVIEW);
        prop_assert!(next.windows(2).all(|pair| pair[0] < pair[1]));
        for day in next {
            prop_assert!(day >= start.max(today()) && day <= end);
            prop_assert!(days.contains(&day.weekday().num_days_from_monday()));
        }
    }
}

#[test]
fn a_new_frequency_starts_with_the_start_day() {
    let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
    let mut draft = Draft::new(today, "Europe/Istanbul");
    draft.choose(Frequency::Weekly);
    assert_eq!(draft.rrule().as_deref(), Some("FREQ=WEEKLY;BYDAY=TH"));
    draft.choose(Frequency::Monthly);
    assert_eq!(draft.rrule().as_deref(), Some("FREQ=MONTHLY;BYMONTHDAY=17"));
    draft.choose(Frequency::Yearly);
    assert_eq!(
        draft.rrule().as_deref(),
        Some("FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=17")
    );
    // Chosen days stay.
    draft.weekdays = vec![0];
    draft.choose(Frequency::Weekly);
    assert_eq!(draft.rrule().as_deref(), Some("FREQ=WEEKLY;BYDAY=MO"));
}
