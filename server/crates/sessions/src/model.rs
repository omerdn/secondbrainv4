//! Work session DTOs (PRD W1–W4, ARCHITECTURE §11).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::timer::{Mode, OnEnd, State, Timer};

/// Pomodoro lengths of a session (W2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PomodoroConfig {
    #[ts(type = "number")]
    pub work_ms: i64,
    #[ts(type = "number")]
    pub short_break_ms: i64,
    #[ts(type = "number")]
    pub long_break_ms: i64,
    /// What a countdown does at zero (W8); sessions stored before it stop.
    #[serde(default)]
    #[ts(as = "Option<OnEnd>", optional)]
    pub on_end: OnEnd,
}

impl Default for PomodoroConfig {
    fn default() -> Self {
        Self {
            work_ms: 25 * 60_000,
            short_break_ms: 5 * 60_000,
            long_break_ms: 15 * 60_000,
            on_end: OnEnd::Stop,
        }
    }
}

/// Longest pomodoro phase accepted.
pub(crate) const MAX_PHASE_MS: i64 = 4 * 60 * 60_000;

impl PomodoroConfig {
    /// Whether every length is between a minute and four hours.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        [self.work_ms, self.short_break_ms, self.long_break_ms]
            .iter()
            .all(|ms| (60_000..=MAX_PHASE_MS).contains(ms))
    }
}

/// `POST /sessions` body: the pomodoro lengths, defaults otherwise.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export, rename = "OpenSessionRequest")]
pub struct OpenRequest {
    #[serde(default)]
    #[ts(optional)]
    pub pomodoro: Option<PomodoroConfig>,
}

/// `PATCH /sessions/{id}` body: the session's settings, changed mid-session (W2, W8). New
/// lengths apply from the next start; a countdown already running keeps its plan.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "UpdateSessionRequest")]
pub struct UpdateRequest {
    pub pomodoro: PomodoroConfig,
}

/// The timer as clients see it; they compute the remaining time from `server_time`
/// (ARCHITECTURE §11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "SessionTimer")]
pub struct TimerView {
    pub state: State,
    pub mode: Option<Mode>,
    pub item_id: Option<Uuid>,
    #[ts(type = "string | null")]
    pub started_at: Option<DateTime<Utc>>,
    #[ts(type = "number")]
    pub accumulated_ms: i64,
    #[ts(type = "number | null")]
    pub planned_ms: Option<i64>,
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

/// One stretch of work on one item (W3, W4). Statistics only (W5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "SessionSegment")]
pub struct Segment {
    pub id: Uuid,
    pub mode: Mode,
    pub item_id: Option<Uuid>,
    #[ts(type = "string")]
    pub started_at: DateTime<Utc>,
    #[ts(type = "string | null")]
    pub ended_at: Option<DateTime<Utc>>,
    /// Active time; for the open segment, as of its last pause or stop.
    #[ts(type = "number")]
    pub active_ms: i64,
    /// When it was paused and resumed, oldest first (W4). A pause without a resume lasted
    /// until the segment ended, or still goes on.
    pub pauses: Vec<SegmentPause>,
}

/// One pause of a segment (W4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "SessionSegmentPause")]
pub struct SegmentPause {
    #[ts(type = "string")]
    pub paused_at: DateTime<Utc>,
    #[ts(type = "string | null")]
    pub resumed_at: Option<DateTime<Utc>>,
}

/// A work session with its timer and the caller's segments, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct WorkSession {
    pub id: Uuid,
    pub open: bool,
    /// Shared with friends (W6): one timer, everyone's own item and log.
    pub shared: bool,
    pub created_by: Uuid,
    /// Who is in it now, in the order they joined.
    pub participants: Vec<Uuid>,
    pub timer: TimerView,
    pub pomodoro: PomodoroConfig,
    pub segments: Vec<Segment>,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    #[ts(type = "string | null")]
    pub closed_at: Option<DateTime<Utc>>,
    /// The server's clock when this was read, for the client's offset.
    #[ts(type = "string")]
    pub server_time: DateTime<Utc>,
}

/// `POST /sessions/{id}/invitations` body (W6).
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "InviteToSessionRequest")]
pub struct InviteRequest {
    pub user_id: Uuid,
}

/// `POST /sessions/{id}/join` body: what the joiner's time goes to (W3, W6).
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "JoinSessionRequest")]
pub struct JoinRequest {
    #[serde(default)]
    #[ts(optional)]
    pub item_id: Option<Uuid>,
}

/// An invitation to a friend's open shared session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SessionInvitation {
    pub session_id: Uuid,
    pub invited_by: Uuid,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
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

/// A session in the history (W5): its totals as of its last pause or stop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SessionSummary {
    pub id: Uuid,
    pub open: bool,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    #[ts(type = "string | null")]
    pub closed_at: Option<DateTime<Utc>>,
    #[ts(type = "number")]
    pub work_ms: i64,
    #[ts(type = "number")]
    pub break_ms: i64,
    #[ts(type = "number")]
    pub segments: i64,
}

/// `GET /sessions/stats` query: local days, both ends included; the last 7 days by default.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct StatsQuery {
    pub from: Option<chrono::NaiveDate>,
    pub to: Option<chrono::NaiveDate>,
}

/// `GET /sessions/stats/items` query; this week by default.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct ItemStatsQuery {
    #[serde(default)]
    pub scope: crate::stats::ItemScope,
}

/// `GET /sessions` query.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct HistoryQuery {
    /// Only sessions opened before this time (the next page).
    pub before: Option<DateTime<Utc>>,
}
