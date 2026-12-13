//! Work sessions: the timer, who is in it, history and statistics.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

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

/// `POST /sessions` body: the pomodoro lengths, defaults otherwise.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, rename = "OpenSessionRequest")]
pub struct OpenRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pomodoro: Option<PomodoroConfig>,
}

/// `PATCH /sessions/{id}` body: the session's settings, changed mid-session (W2, W8). New
/// lengths apply from the next start; a countdown already running keeps its plan.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "UpdateSessionRequest")]
pub struct UpdateRequest {
    pub pomodoro: PomodoroConfig,
}

/// The timer as clients see it; they compute the remaining time from `server_time`
/// (ARCHITECTURE §11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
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

/// One stretch of work on one item (W3, W4). Statistics only (W5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "SessionSegmentPause")]
pub struct SegmentPause {
    #[ts(type = "string")]
    pub paused_at: DateTime<Utc>,
    #[ts(type = "string | null")]
    pub resumed_at: Option<DateTime<Utc>>,
}

/// A work session with its timer and the caller's segments, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "InviteToSessionRequest")]
pub struct InviteRequest {
    pub user_id: Uuid,
}

/// `POST /sessions/{id}/join` body: what the joiner's time goes to (W3, W6).
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "JoinSessionRequest")]
pub struct JoinRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub item_id: Option<Uuid>,
}

/// An invitation to a friend's open shared session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SessionInvitation {
    pub session_id: Uuid,
    pub invited_by: Uuid,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
}

/// A session in the history (W5): its totals as of its last pause or stop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct StatsQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<NaiveDate>,
}

/// `GET /sessions/stats/items` query; this week by default.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct ItemStatsQuery {
    #[serde(default)]
    pub scope: ItemScope,
}

/// `GET /sessions` query.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct HistoryQuery {
    /// Only sessions opened before this time (the next page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<DateTime<Utc>>,
}

/// One local day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "SessionDayStats")]
pub struct DayStats {
    #[ts(type = "string")]
    pub date: NaiveDate,
    #[ts(type = "number")]
    pub work_ms: i64,
    #[ts(type = "number")]
    pub break_ms: i64,
}

/// Work time on one item; `item_id` none for time on no item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "SessionItemStats")]
pub struct ItemStats {
    pub item_id: Option<Uuid>,
    #[ts(type = "number")]
    pub work_ms: i64,
}

/// Which days the per-item totals cover (W5): today, this week (from Monday) or all time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SessionItemScope")]
pub enum ItemScope {
    Today,
    #[default]
    Week,
    All,
}

/// Work on one item over a scope (W5): total, the sessions it was worked on in and the
/// average per session. `item_id` none for time on no item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "SessionItemTotals")]
pub struct ItemTotals {
    pub item_id: Option<Uuid>,
    #[ts(type = "number")]
    pub work_ms: i64,
    #[ts(type = "number")]
    pub sessions: i64,
    #[ts(type = "number")]
    pub average_ms: i64,
}

/// `GET /sessions/stats/items`: the per-item totals of a scope, most work first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "SessionItemStatsList")]
pub struct ItemStatsList {
    pub scope: ItemScope,
    pub items: Vec<ItemTotals>,
}

/// Statistics of a range of local days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SessionStats {
    #[ts(type = "string")]
    pub from: NaiveDate,
    #[ts(type = "string")]
    pub to: NaiveDate,
    /// Every day of the range, oldest first, zero when nothing happened.
    pub days: Vec<DayStats>,
    /// Items by work time, most first.
    pub items: Vec<ItemStats>,
    #[ts(type = "number")]
    pub work_ms: i64,
    #[ts(type = "number")]
    pub break_ms: i64,
}

/// What a segment measures (W2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SessionMode")]
pub enum Mode {
    /// Counts down from the planned time.
    Pomodoro,
    /// Counts up.
    Stopwatch,
    /// A break, counting down if a time is planned.
    Break,
}

impl Mode {
    /// The name on the wire and in the database.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pomodoro => "pomodoro",
            Self::Stopwatch => "stopwatch",
            Self::Break => "break",
        }
    }

    /// The value with this name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pomodoro" => Some(Self::Pomodoro),
            "stopwatch" => Some(Self::Stopwatch),
            "break" => Some(Self::Break),
            _ => None,
        }
    }
}

/// Whether the timer runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TimerState")]
pub enum State {
    Running,
    Paused,
    Stopped,
}

impl State {
    /// The name on the wire and in the database.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Stopped => "stopped",
        }
    }

    /// The value with this name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "running" => Some(Self::Running),
            "paused" => Some(Self::Paused),
            "stopped" => Some(Self::Stopped),
            _ => None,
        }
    }
}

/// What a countdown does when it reaches zero (W8), a setting of the session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "CountdownEnd")]
pub enum OnEnd {
    /// The segment stops at zero and its planned time is logged.
    #[default]
    Stop,
    /// The timer keeps counting; the time past zero shows as overtime.
    Continue,
}

/// A command sent to a session's timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "command", rename_all = "snake_case")]
#[ts(export, rename = "TimerCommand")]
pub enum Command {
    /// Starts a new segment (from stopped).
    Start {
        mode: Mode,
        /// The item the time goes to (W3).
        #[serde(default)]
        #[ts(optional)]
        item_id: Option<Uuid>,
        /// Countdown length; pomodoro defaults to the session's work length.
        #[serde(default)]
        #[ts(optional, type = "number")]
        planned_ms: Option<i64>,
    },
    Pause,
    Resume,
    /// Ends the current segment.
    Stop,
    /// Another item (or none): a new segment while paused, the next start's item while stopped.
    SwitchItem {
        #[serde(default)]
        #[ts(optional)]
        item_id: Option<Uuid>,
    },
}
