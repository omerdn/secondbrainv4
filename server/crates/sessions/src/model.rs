//! Work session DTOs (PRD W1–W4, ARCHITECTURE §11).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use contracts::sessions::{
    HistoryQuery, InviteRequest, ItemStatsQuery, JoinRequest, OpenRequest, PomodoroConfig, Segment,
    SegmentPause, SessionInvitation, SessionSummary, StatsQuery, TimerView, UpdateRequest,
    WorkSession,
};

use crate::timer::Timer;

/// Longest pomodoro phase accepted.
pub(crate) const MAX_PHASE_MS: i64 = 4 * 60 * 60_000;

/// Whether every length is between a minute and four hours.
#[must_use]
pub(crate) fn is_valid(config: &PomodoroConfig) -> bool {
    [config.work_ms, config.short_break_ms, config.long_break_ms]
        .iter()
        .all(|ms| (60_000..=MAX_PHASE_MS).contains(ms))
}

impl From<Timer> for TimerView {
    fn from(t: Timer) -> Self {
        Self {
            state: t.state,
            mode: t.mode,
            item_id: t.item_id,
            started_at: t.started_at,
            accumulated_ms: t.accumulated_ms,
            planned_ms: t.planned_ms,
        }
    }
}

/// Someone invited a friend to a shared session (W6, BL2, T7.7.6); published in the
/// invitation's transaction. The notification center tells the friend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInvited {
    pub session_id: Uuid,
    pub from_user: Uuid,
    pub to_user: Uuid,
}

impl kernel::DomainEvent for SessionInvited {
    const EVENT_TYPE: &'static str = "session.invited";
}
