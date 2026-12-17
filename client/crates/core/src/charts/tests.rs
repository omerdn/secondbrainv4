use chrono::{Datelike, NaiveDate, Weekday};
use proptest::prelude::*;

use super::*;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn a_day_gets_darker_with_what_was_done() {
    assert_eq!(heat_level(false, 3, 2), HeatLevel::Off);
    assert_eq!(heat_level(true, 0, 3), HeatLevel::None);
    assert_eq!(heat_level(true, 1, 4), HeatLevel::Low);
    assert_eq!(heat_level(true, 1, 2), HeatLevel::Middle);
    assert_eq!(heat_level(true, 3, 4), HeatLevel::High);
    assert_eq!(heat_level(true, 2, 2), HeatLevel::Full);
    assert_eq!(heat_level(true, 5, 2), HeatLevel::Full);
    // A target of zero: anything done is everything.
    assert_eq!(heat_level(true, 1, 0), HeatLevel::Full);
    assert_eq!(heat_level(true, 0, 0), HeatLevel::None);
}

#[test]
fn the_strip_has_a_shape_for_every_day() {
    assert_eq!(strip_state(false, 0, 1), StripState::Off);
    assert_eq!(strip_state(true, 0, 2), StripState::Missed);
    assert_eq!(strip_state(true, 1, 2), StripState::Partial);
    assert_eq!(strip_state(true, 2, 2), StripState::Full);
}

#[test]
fn a_year_is_whole_weeks_ending_today() {
    // Thursday.
    let today = date(2026, 12, 17);
    let grid = Grid::year(today);
    assert_eq!(grid.first.weekday(), Weekday::Mon);
    assert_eq!(grid.first, date(2025, 12, 15));
    assert_eq!(grid.days, 52 * 7 + 4);
    assert_eq!(grid.day(grid.days - 1), Some(today));
    assert_eq!(grid.day(grid.days), None);
}

#[test]
fn months_are_marked_where_they_begin() {
    let grid = Grid::year(date(2026, 12, 17));
    let months = grid.months();
    // December 2025 is in the first column but its first day is not; January comes in the third.
    assert_eq!(months.first(), Some(&(0, 12)));
    assert_eq!(months.get(1), Some(&(2, 1)));
    assert_eq!(months.last(), Some(&(50, 12)));
    assert_eq!(months.len(), 13);
    // A month starting in the second column leaves the first without a label.
    let close = Grid::ending(date(2026, 2, 25), 10);
    assert_eq!(close.first, date(2025, 12, 22));
    assert!(close.months().iter().all(|&(column, _)| column != 0));
}

#[test]
fn bars_are_measured_against_the_highest() {
    let shares = bar_shares(&[Some(2.0), None, Some(4.0), Some(0.0), Some(-1.0)]);
    assert_eq!(shares, [Some(0.5), None, Some(1.0), Some(0.0), Some(0.0)]);
    assert_eq!(bar_shares(&[Some(0.0), None]), [Some(0.0), None]);
    assert!(bar_shares(&[]).is_empty());
}

proptest! {
    #[test]
    fn more_done_is_never_lighter(done in 0_u32..50, more in 0_u32..50, target in 0_u32..20) {
        prop_assert!(heat_level(true, done, target) <= heat_level(true, done + more, target));
        prop_assert!((0.0..=1.0).contains(&share(done, target)));
    }

    #[test]
    fn every_grid_ends_today(days in 0_i64..4000, weeks in 1_u32..60) {
        let today = date(2020, 1, 1) + chrono::Duration::days(days);
        let grid = Grid::ending(today, weeks);
        prop_assert_eq!(grid.first.weekday(), Weekday::Mon);
        prop_assert_eq!(grid.day(grid.days - 1), Some(today));
        prop_assert_eq!(grid.days.div_ceil(7), weeks);
        let columns: Vec<u32> = grid.months().iter().map(|&(column, _)| column).collect();
        prop_assert!(columns.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn bars_stay_in_their_box(values in proptest::collection::vec(proptest::option::of(-10.0_f64..1e6), 0..40)) {
        let shares = bar_shares(&values);
        prop_assert_eq!(shares.len(), values.len());
        for (share, value) in shares.iter().zip(&values) {
            prop_assert_eq!(share.is_some(), value.is_some());
            prop_assert!(share.is_none_or(|share| (0.0..=1.0).contains(&share)));
        }
    }
}
