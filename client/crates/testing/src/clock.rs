use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeDelta, Utc};
use client_core::clock::Clock;

/// A clock that stands still until told to move. Clones share the time, so a test keeps one and
/// gives away the other.
#[derive(Debug, Clone)]
pub struct TestClock(Arc<Mutex<DateTime<Utc>>>);

impl TestClock {
    /// Stands at `now`, e.g. `2026-12-13T09:30:00+03:00`.
    pub fn at(now: &str) -> Self {
        let now = DateTime::parse_from_rfc3339(now).expect("an RFC 3339 time");
        Self(Arc::new(Mutex::new(now.to_utc())))
    }

    /// Moves by `step`; back, if it is negative.
    pub fn advance(&self, step: TimeDelta) {
        *self.0.lock().unwrap() += step;
    }
}

impl Clock for TestClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_moves_only_when_told() {
        let clock = TestClock::at("2026-12-13T09:30:00+03:00");
        let given_away = clock.clone();
        assert_eq!(given_away.now().to_rfc3339(), "2026-12-13T06:30:00+00:00");
        clock.advance(TimeDelta::hours(1));
        assert_eq!(given_away.now().to_rfc3339(), "2026-12-13T07:30:00+00:00");
    }
}
