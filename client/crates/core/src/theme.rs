//! Which look the chosen theme gives at a moment (PRD `UX8`, T8.3.1).

use std::time::Duration;

use chrono::{DateTime, Days, NaiveDateTime, NaiveTime, TimeZone};

use crate::preferences::Theme;

/// The hours "Otomatik" changes at, on the device's clock.
const DAY_FROM: u32 = 7;
const EVENING_FROM: u32 = 19;

/// What to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// What the operating system shows, also when it changes.
    System,
    /// Gündüz, the light one.
    Day,
    /// Akşam, the dark one.
    Evening,
}

impl Theme {
    /// The look at `now`, the device's time, and how long until it must be asked again. `None`:
    /// time does not change it.
    pub fn look<Tz: TimeZone>(self, now: &DateTime<Tz>) -> (Look, Option<Duration>) {
        match self {
            Self::System => (Look::System, None),
            Self::Day => (Look::Day, None),
            Self::Evening => (Look::Evening, None),
            Self::Automatic => {
                let (look, until) = by_the_hour(now.naive_local());
                (look, Some(wait(now, until)))
            }
        }
    }
}

/// The look at this time of a device, and when it ends.
fn by_the_hour(now: NaiveDateTime) -> (Look, NaiveDateTime) {
    let today = now.date();
    let at = |hour| NaiveTime::MIN + chrono::TimeDelta::hours(i64::from(hour));
    if now.time() < at(DAY_FROM) {
        (Look::Evening, today.and_time(at(DAY_FROM)))
    } else if now.time() < at(EVENING_FROM) {
        (Look::Day, today.and_time(at(EVENING_FROM)))
    } else {
        let tomorrow = today.checked_add_days(Days::new(1)).unwrap_or(today);
        (Look::Evening, tomorrow.and_time(at(DAY_FROM)))
    }
}

/// The real time until the clocks show `until`: a night with a clock change is shorter or longer.
fn wait<Tz: TimeZone>(now: &DateTime<Tz>, until: NaiveDateTime) -> Duration {
    let shown = now.timezone().from_local_datetime(&until).earliest();
    let real = shown.map(|it| it.signed_duration_since(now));
    // Where the clocks jump over that very minute, the difference on the dial is close enough.
    let wait = real.unwrap_or_else(|| until - now.naive_local());
    // Never zero: the caller would ask again and again.
    wait.to_std()
        .unwrap_or_default()
        .max(Duration::from_millis(1))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use chrono::{FixedOffset, NaiveDate, Timelike};
    use proptest::prelude::*;

    use super::*;

    fn automatic(now: &str) -> (Look, Option<Duration>) {
        Theme::Automatic.look(&DateTime::parse_from_rfc3339(now).unwrap())
    }

    const fn hours(hours: u64) -> Option<Duration> {
        Some(Duration::from_secs(hours * 3600))
    }

    #[test]
    fn automatic_changes_at_seven_and_at_nineteen() {
        let second = Some(Duration::from_secs(1));
        assert_eq!(automatic("2026-12-13T06:59:59+03:00").1, second);
        assert_eq!(automatic("2026-12-13T06:59:59+03:00").0, Look::Evening);
        assert_eq!(
            automatic("2026-12-13T07:00:00+03:00"),
            (Look::Day, hours(12))
        );
        assert_eq!(automatic("2026-12-13T18:59:59+03:00"), (Look::Day, second));
        assert_eq!(
            automatic("2026-12-13T19:00:00+03:00"),
            (Look::Evening, hours(12))
        );
        // Over midnight and the end of the year.
        assert_eq!(
            automatic("2026-12-31T23:00:00+03:00"),
            (Look::Evening, hours(8))
        );
    }

    #[test]
    fn a_chosen_look_does_not_wait_for_anything() {
        let now = DateTime::parse_from_rfc3339("2026-12-13T23:00:00+03:00").unwrap();
        assert_eq!(Theme::System.look(&now), (Look::System, None));
        assert_eq!(Theme::Day.look(&now), (Look::Day, None));
        assert_eq!(Theme::Evening.look(&now), (Look::Evening, None));
    }

    proptest! {
        #[test]
        fn at_the_end_of_the_wait_the_look_is_the_other_one(
            second in 0_i64..4 * 366 * 86_400,
            millisecond in 0_i64..1000,
            offset in -12_i32..=14,
        ) {
            let zone = FixedOffset::east_opt(offset * 3600).unwrap();
            let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_time(NaiveTime::MIN);
            let now = zone.from_utc_datetime(&start)
                + chrono::TimeDelta::seconds(second)
                + chrono::TimeDelta::milliseconds(millisecond);
            let (look, wait) = Theme::Automatic.look(&now);
            let then = now + wait.unwrap();
            prop_assert!([7, 19].contains(&then.hour()) && then.minute() == 0);
            prop_assert_ne!(Theme::Automatic.look(&then).0, look);
            prop_assert!(wait.unwrap() <= Duration::from_secs(12 * 3600));
        }
    }
}
