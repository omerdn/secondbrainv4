use chrono::{DateTime, NaiveDate, Utc};
use contracts::items::Owner;
use proptest::prelude::*;

use super::form::{Draft, Field, Problem};
use super::*;

fn date(month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, month, day).unwrap()
}

fn amount(text: &str) -> Decimal {
    text.parse().unwrap()
}

fn tracker(owner_kind: OwnerKind) -> TrackerView {
    let at: DateTime<Utc> = "2026-12-01T08:00:00Z".parse().unwrap();
    TrackerView {
        item: Item {
            id: Uuid::from_u128(7),
            kind: "tracker".to_owned(),
            title: "Bütçe".to_owned(),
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
        },
        unit: "TL".to_owned(),
        target_value: amount("1000"),
        period: Period::Month,
        aggregation: Aggregation::Sum,
        direction: Direction::Limit,
        owner_kind,
        created_at: at,
        updated_at: at,
    }
}

fn entry(day: NaiveDate, hour: u32, value: &str, user: u128) -> EntryView {
    let at: DateTime<Utc> = format!("{day}T{hour:02}:00:00Z").parse().unwrap();
    EntryView {
        id: Uuid::new_v4(),
        tracker_item_id: Uuid::from_u128(7),
        user_id: Uuid::from_u128(user),
        value: amount(value),
        occurred_at: at,
        local_date: day,
        note: None,
        created_at: at,
    }
}

#[test]
fn k5_presets_set_direction_and_aggregation() {
    for preset in Preset::ALL {
        let (direction, aggregation) = preset.settings();
        assert_eq!(Preset::of(direction, aggregation), Some(preset));
        assert_eq!(Preset::at(preset.index()), Some(preset));
    }
    assert_eq!(Preset::of(Direction::Limit, Aggregation::Max), None);
    let mut draft = Draft::default();
    draft.choose(Preset::Count, "kez");
    assert_eq!(
        (draft.unit.as_str(), draft.preset()),
        ("kez", Some(Preset::Count))
    );
    draft.unit = "bardak".to_owned();
    draft.choose(Preset::Count, "kez");
    assert_eq!(draft.unit, "bardak");
    draft.choose(Preset::Limit, "kez");
    assert_eq!(draft.direction, Direction::Limit);
    for kind in PeriodKind::ALL {
        assert_eq!(PeriodKind::at(kind.index()), Some(kind));
    }
    assert_eq!(
        PeriodKind::of(Period::Range {
            start: date(12, 1),
            end: date(12, 2)
        }),
        PeriodKind::Range
    );
}

#[test]
fn k1_t1_the_form_says_what_each_field_needs() {
    let mut draft = Draft::default();
    assert_eq!(
        draft.check(),
        [
            (Field::Title, Problem::Required),
            (Field::Unit, Problem::Required),
            (Field::Target, Problem::Required)
        ]
    );
    assert!(draft.request().is_none());
    draft.title = " Bütçe ".to_owned();
    draft.unit = "TL".to_owned();
    draft.target = "abc".to_owned();
    assert_eq!(draft.check(), [(Field::Target, Problem::InvalidNumber)]);
    draft.target = "0".to_owned();
    assert_eq!(draft.check(), [(Field::Target, Problem::Positive)]);
    draft.target = "2500,75".to_owned();
    draft.period = PeriodKind::Range;
    assert_eq!(
        draft.check(),
        [
            (Field::RangeStart, Problem::InvalidDay),
            (Field::RangeEnd, Problem::InvalidDay)
        ]
    );
    draft.start = Some(date(12, 10));
    draft.end = Some(date(12, 1));
    assert_eq!(draft.check(), [(Field::RangeEnd, Problem::EndBeforeStart)]);
    draft.end = Some(date(12, 31));
    draft.choose(Preset::Limit, "kez");
    let request = draft.request().unwrap();
    assert_eq!(request.title, "Bütçe");
    assert_eq!(request.description, None);
    assert_eq!(request.target_value, amount("2500.75"));
    assert_eq!(
        serde_json::to_value(&request).unwrap()["target_value"],
        "2500.75"
    );
    assert_eq!(
        request.period,
        Period::Range {
            start: date(12, 10),
            end: date(12, 31)
        }
    );
    assert_eq!(request.direction, Direction::Limit);
}

#[test]
fn k3_the_chart_combines_each_day_as_the_tracker_does() {
    let today = date(12, 17);
    assert_eq!(first_day(today), date(12, 4));
    let entries = vec![
        entry(date(12, 17), 8, "0.1", 1),
        entry(date(12, 17), 9, "0.2", 1),
        entry(date(12, 15), 9, "5", 1),
        entry(date(12, 15), 8, "7", 2),
        entry(date(12, 1), 8, "99", 1),
    ];
    let sums = daily(&entries, Aggregation::Sum, today);
    assert_eq!(sums.len(), 14);
    assert_eq!(sums[0], (date(12, 4), None));
    // Exact: 0.1 + 0.2 is 0.3.
    assert_eq!(sums[13], (today, Some(amount("0.3"))));
    assert_eq!(sums[11].1, Some(amount("12")));
    assert_eq!(
        daily(&entries, Aggregation::Count, today)[11].1,
        Some(amount("2"))
    );
    assert_eq!(
        daily(&entries, Aggregation::Max, today)[11].1,
        Some(amount("7"))
    );
    // The latest entered counts.
    assert_eq!(
        daily(&entries, Aggregation::Last, today)[11].1,
        Some(amount("5"))
    );
    assert_eq!(combine(Aggregation::Sum, &[]), None);
    let shares = bar_shares(&[
        Some(amount("6")),
        None,
        Some(amount("12")),
        Some(amount("-3")),
    ]);
    assert_eq!(shares, [Some(0.5), None, Some(1.0), Some(0.0)]);
    assert_eq!(bar_shares(&[Some(Decimal::ZERO)]), [Some(0.0)]);
}

#[test]
fn k2_progress_is_capped_and_amounts_stay_exact() {
    assert!((progress(Some(amount("250")), amount("1000")) - 0.25).abs() < f32::EPSILON);
    assert!((progress(Some(amount("1500")), amount("1000")) - 1.0).abs() < f32::EPSILON);
    assert!(progress(None, amount("1000")).abs() < f32::EPSILON);
    assert!(progress(Some(amount("5")), Decimal::ZERO).abs() < f32::EPSILON);
    assert_eq!(plain(amount("12.50")), "12.5");
    assert_eq!(plain(amount("3.0000")), "3");
    assert_eq!(parse_amount("12,5"), Some(amount("12.5")));
    assert_eq!(parse_amount("1.23456"), None);
    assert_eq!(parse_amount("x"), None);
}

#[test]
fn k4_entries_and_trackers_are_deleted_by_whom_they_belong_to() {
    let own = tracker(OwnerKind::Standalone);
    let mine = entry(date(12, 17), 8, "10", 1);
    let theirs = entry(date(12, 17), 9, "10", 2);
    let me = Some(Uuid::from_u128(1));
    assert!(may_delete_entry(&own, &mine, me, false));
    assert!(!may_delete_entry(&own, &theirs, me, false));
    assert!(may_delete_entry(&own, &theirs, me, true));
    assert!(may_delete_tracker(&own, true));
    assert!(!may_delete_tracker(&own, false));
    let routine = tracker(OwnerKind::Routine);
    assert!(!may_delete_entry(&routine, &mine, me, true));
    assert!(!may_delete_tracker(&routine, true));
    let mut trashed = tracker(OwnerKind::Standalone);
    trashed.item.deleted_at = Some("2026-12-10T08:00:00Z".parse().unwrap());
    assert!(!may_delete_entry(&trashed, &mine, me, true));
    assert!(!may_delete_tracker(&trashed, true));
    let many: Vec<EntryView> = (1..=12)
        .map(|day| entry(date(12, day), 8, "1", 1))
        .collect();
    let latest = recent(&many);
    assert_eq!(latest.len(), RECENT_ENTRIES);
    assert_eq!(latest[0].local_date, date(12, 12));
}

proptest! {
    // `T1`: a sum of decimals with up to four places is exact, whatever their number.
    #[test]
    fn t1_sums_never_lose_a_digit(values in prop::collection::vec(0_i64..100_000_000, 1..40)) {
        let entries: Vec<EntryView> = values
            .iter()
            .map(|value| {
                let mut one = entry(date(12, 17), 8, "0", 1);
                one.value = Decimal::new(*value, 4);
                one
            })
            .collect();
        let refs: Vec<&EntryView> = entries.iter().collect();
        let expected = Decimal::new(values.iter().sum::<i64>(), 4);
        prop_assert_eq!(combine(Aggregation::Sum, &refs), Some(expected));
        prop_assert_eq!(parse_amount(&plain(expected)), Some(expected));
    }
}

fn person(n: u128, value: &str) -> PersonValue {
    PersonValue {
        user_id: Uuid::from_u128(n),
        value: value.parse().unwrap(),
    }
}

#[test]
fn ak5_the_user_comes_first_then_the_largest() {
    let me = Uuid::from_u128(1);
    let people = [person(3, "4"), person(1, "2"), person(2, "8")];
    let shown: Vec<(u128, f32)> = side_by_side(&people, me)
        .into_iter()
        .map(|(person, share)| (person.user_id.as_u128(), share))
        .collect();
    assert_eq!(shown, [(1, 0.25), (2, 1.0), (3, 0.5)]);
    // Alone there is nothing to set side by side.
    let alone = [person(1, "3")];
    assert!(side_by_side(&alone, me).is_empty());
    // Nobody has more than nothing: every bar is empty.
    let nobody = [person(1, "0"), person(2, "0")];
    let none = side_by_side(&nobody, me);
    assert!(none.iter().all(|(_, share)| *share == 0.0));
}
