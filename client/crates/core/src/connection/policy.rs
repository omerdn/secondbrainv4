//! What to do when the connection changes (ARCHITECTURE §10.2, PRD `BP1`–`BP5`).
//!
//! Pure: [`transition`] decides, the connection's task carries it out.
//!
//! ```text
//! Starting ──(no connection)──▶ Blocked ──(retry, network back, resumed)──▶ Starting
//! Starting ──(up)──▶ Online ──(lost)──▶ Reconnecting ──(up)──▶ Online (+ refresh everything)
//! ```

use std::time::Duration;

/// Wait before the first repeated attempt; doubles up to [`LONGEST_RETRY`].
pub(super) const FIRST_RETRY: Duration = Duration::from_secs(1);
/// Longest wait between attempts.
pub(super) const LONGEST_RETRY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    /// First attempt after the start; nothing is shown yet.
    Starting,
    /// The first attempt failed: "no connection" with a retry button (`BP1`).
    Blocked,
    Online,
    /// Lost while running: the screen is locked and attempts repeat (`BP2`).
    Reconnecting {
        attempt: u32,
    },
}

/// `BP5`: everything that says something about the connection. Nothing is polled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Event {
    /// The link works.
    LinkUp,
    /// The link could not be opened.
    LinkFailed,
    /// A link that worked is dead.
    LinkLost,
    /// The operating system says there is no network.
    NetworkLost,
    /// The operating system says there is a (different) network.
    NetworkBack,
    /// The app is in front again or the computer woke up: the link may have died unnoticed.
    Resumed,
    /// A request got no answer.
    RequestFailed,
    /// The wait is over, or the user pressed retry.
    Retry,
    /// Somebody signed in or out: the link belongs to the old session.
    SessionChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Effect {
    /// Open a link, closing the current one.
    Open,
    Close,
    /// Make the link prove that it works; a dead one reports [`Event::LinkLost`].
    Check,
    /// Report [`Event::Retry`] after this long, instead of any earlier plan.
    RetryAfter(Duration),
    CancelRetry,
    /// What is on screen may be out of date (`BP2`).
    RefreshAll,
}

/// The wait after failed attempt number `attempt` (from 1): 1 s, 2 s, 4 s … 30 s. `random` in
/// [0, 1) takes up to half off, so that clients do not all come back at once after a restart.
pub(super) fn retry_delay(attempt: u32, random: f64) -> Duration {
    let doublings = attempt.saturating_sub(1).min(10);
    let ceiling = (FIRST_RETRY * 2_u32.pow(doublings)).min(LONGEST_RETRY);
    ceiling.mul_f64(0.5 + random.clamp(0.0, 1.0) / 2.0)
}

/// The next state and what to do, in order.
pub(super) fn transition(state: State, event: Event, random: f64) -> (State, Vec<Effect>) {
    use Effect::{CancelRetry, Check, Close, Open, RefreshAll, RetryAfter};
    use Event::{
        LinkFailed, LinkLost, LinkUp, NetworkBack, NetworkLost, RequestFailed, Resumed, Retry,
        SessionChanged,
    };

    match (state, event) {
        (State::Starting, LinkUp) => (State::Online, vec![]),
        (State::Starting, LinkFailed | LinkLost | NetworkLost) => (State::Blocked, vec![Close]),
        (State::Starting, SessionChanged) => (state, vec![Open]),
        (State::Starting, NetworkBack | Resumed | RequestFailed | Retry) => (state, vec![]),

        (State::Blocked, Retry | NetworkBack | Resumed) => (State::Starting, vec![Open]),
        (State::Blocked, _) => (state, vec![]),

        // The first attempt is made right away; only repeated ones wait.
        (State::Online, LinkLost | LinkFailed | NetworkLost) => {
            (State::Reconnecting { attempt: 1 }, vec![Open])
        }
        // A failed request or a new network is not proof that the link is dead.
        (State::Online, NetworkBack | Resumed | RequestFailed) => (state, vec![Check]),
        (State::Online, SessionChanged) => (state, vec![Open]),
        (State::Online, LinkUp | Retry) => (state, vec![]),

        (State::Reconnecting { .. }, LinkUp) => (State::Online, vec![CancelRetry, RefreshAll]),
        (State::Reconnecting { attempt }, LinkFailed | LinkLost) => {
            (state, vec![RetryAfter(retry_delay(attempt, random))])
        }
        (State::Reconnecting { attempt }, Retry | NetworkBack | Resumed) => (
            State::Reconnecting {
                attempt: attempt.saturating_add(1),
            },
            vec![CancelRetry, Open],
        ),
        (State::Reconnecting { .. }, SessionChanged) => (state, vec![CancelRetry, Open]),
        (State::Reconnecting { .. }, NetworkLost | RequestFailed) => (state, vec![]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// What exists while the policy's decisions are carried out.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    enum Link {
        #[default]
        None,
        Opening,
        Up,
    }

    #[derive(Debug, Default)]
    struct World {
        link: Link,
        retry_planned: bool,
    }

    impl World {
        /// Whether the event can happen now: links report only while they exist.
        fn allows(&self, event: Event) -> bool {
            match event {
                Event::LinkUp | Event::LinkFailed => self.link == Link::Opening,
                Event::LinkLost => self.link == Link::Up,
                _ => true,
            }
        }

        fn apply(&mut self, event: Event, effects: &[Effect]) {
            match event {
                Event::LinkUp => self.link = Link::Up,
                Event::LinkFailed | Event::LinkLost => self.link = Link::None,
                Event::Retry => self.retry_planned = false,
                _ => {}
            }
            for effect in effects {
                match effect {
                    Effect::Open => self.link = Link::Opening,
                    Effect::Close => self.link = Link::None,
                    Effect::RetryAfter(_) => self.retry_planned = true,
                    Effect::CancelRetry => self.retry_planned = false,
                    Effect::Check | Effect::RefreshAll => {}
                }
            }
        }
    }

    fn events() -> impl Strategy<Value = Event> {
        use Event::*;
        prop::sample::select(vec![
            LinkUp,
            LinkFailed,
            LinkLost,
            NetworkLost,
            NetworkBack,
            Resumed,
            RequestFailed,
            Retry,
            SessionChanged,
        ])
    }

    proptest! {
        /// BP1, BP2, BP5: whatever happens in whatever order.
        #[test]
        fn the_policy_never_gets_stuck_or_shows_stale_data(
            events in prop::collection::vec(events(), 0..60),
            random in 0.0..1.0,
        ) {
            let mut state = State::Starting;
            let mut world = World { link: Link::Opening, retry_planned: false };
            for event in events {
                if !world.allows(event) {
                    continue;
                }
                let before = state;
                let (next, effects) = transition(state, event, random);
                state = next;
                world.apply(event, &effects);

                let refreshed = effects.contains(&Effect::RefreshAll);
                if state == State::Online && before != State::Online {
                    prop_assert_eq!(event, Event::LinkUp, "only a working link opens the app");
                    prop_assert_eq!(refreshed, before != State::Starting);
                } else {
                    prop_assert!(!refreshed);
                }
                match state {
                    // Waits for its attempt.
                    State::Starting => prop_assert_eq!(world.link, Link::Opening),
                    // Costs nothing until something happens.
                    State::Blocked => prop_assert_eq!(world.link, Link::None),
                    State::Online => prop_assert_ne!(world.link, Link::None),
                    // Either trying or waiting to try, never both and never neither.
                    State::Reconnecting { .. } => {
                        prop_assert_eq!(world.link == Link::Opening, !world.retry_planned);
                        prop_assert_ne!(world.link, Link::Up);
                    }
                }
                if !matches!(state, State::Reconnecting { .. }) {
                    prop_assert!(!world.retry_planned, "a timer runs only while reconnecting");
                }
            }
        }

        #[test]
        fn waits_grow_but_stay_within_the_limits(attempt in 1_u32.., random in 0.0..1.0) {
            let delay = retry_delay(attempt, random);
            prop_assert!(delay >= FIRST_RETRY / 2 && delay <= LONGEST_RETRY);
            prop_assert!(retry_delay(attempt.saturating_add(1), random) >= delay);
        }
    }

    #[test]
    fn coming_back_to_the_front_checks_the_link() {
        let (state, effects) = transition(State::Online, Event::Resumed, 0.0);
        assert_eq!((state, effects), (State::Online, vec![Effect::Check]));
    }

    #[test]
    fn waits_double() {
        let seconds: Vec<_> = (1..=7).map(|n| retry_delay(n, 1.0).as_secs()).collect();
        assert_eq!(seconds, [1, 2, 4, 8, 16, 30, 30]);
    }
}
