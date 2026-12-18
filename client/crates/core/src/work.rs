//! Work Session (PRD `W1`–`W10`, ADR-0015, T8.5.9, T8.5.10): the queries and commands of personal
//! and shared sessions, and the arithmetic that turns the server's timer into what the clock shows.
//!
//! The server owns the timer (ARCHITECTURE §11). The client keeps only its offset from the
//! server's clock and works out `planned − (accumulated + (now_server − started_at))` whenever it
//! draws, so time spent in the background or asleep is counted like any other. A session
//! completes nothing by itself (`W5`).

#[cfg(test)]
mod tests;

use chrono::{DateTime, Days, NaiveDate, TimeDelta, Utc};
use uuid::Uuid;

use crate::api::{ApiError, Change, Failure};
use crate::contracts::error::ErrorCode;
use crate::contracts::items::{Item, ItemFilter};
use crate::contracts::page::Page;
use crate::contracts::sessions::{
    Command, DayStats, InviteRequest, ItemScope, ItemStatsList, JoinRequest, Mode, OnEnd,
    OpenRequest, PomodoroConfig, Segment, SessionInvitation, SessionStats, SessionSummary, State,
    TimerView, UpdateRequest, WorkSession,
};
use crate::contracts::social::Friend;
use crate::state::{Mutation, Query, Topic};

/// The kinds a slice can go to (`W3`).
pub const SLICE_KINDS: [&str; 3] = ["task", "routine", "tracker"];

/// Pomodoro lengths are whole minutes between these, as the server takes them.
pub const MIN_MINUTES: i64 = 1;
pub const MAX_MINUTES: i64 = 240;

/// How many days the totals widget covers.
pub const STATS_DAYS: u64 = 7;

/// The open session; a 404 says there is none ([`is_none`]).
pub fn current() -> Query<WorkSession> {
    Query::new("/sessions/current").about(Topic::Sessions)
}

/// Whether a failed read of [`current`] only says that no session is open.
pub fn is_none(error: &ApiError) -> bool {
    error.failure == Failure::Server(ErrorCode::NotFound)
}

/// Past sessions, newest first (`W5`).
pub fn history() -> Query<Vec<SessionSummary>> {
    Query::new("/sessions").about(Topic::Sessions)
}

/// Work and breaks per local day of `from..=to` (`W5`).
pub fn stats(from: NaiveDate, to: NaiveDate) -> Query<SessionStats> {
    Query::new("/sessions/stats")
        .param("from", from.to_string())
        .param("to", to.to_string())
        .about(Topic::Sessions)
}

/// Work per item over a scope (`W5`).
pub fn item_stats(scope: ItemScope) -> Query<ItemStatsList> {
    let scope = match scope {
        ItemScope::Today => "today",
        ItemScope::Week => "week",
        ItemScope::All => "all",
    };
    Query::new("/sessions/stats/items")
        .param("scope", scope)
        .about(Topic::Sessions)
}

/// What a slice can go to, and the names the log and the totals show (`W3`).
pub fn items() -> Query<Page<Item>> {
    let filter = ItemFilter {
        kinds: Some(SLICE_KINDS.iter().map(|kind| (*kind).to_owned()).collect()),
        ..ItemFilter::default()
    };
    Query::new("/items/filter")
        .param("filter", serde_json::to_string(&filter).unwrap_or_default())
        .param("limit", "200")
        .about(Topic::Items)
}

/// One session the user is in, personal or shared; a 404 once they are no longer in it.
pub fn session(id: Uuid) -> Query<WorkSession> {
    Query::new(format!("/sessions/{id}")).about(Topic::Sessions)
}

/// The open shared sessions the user is in, newest first (`W6`, `W10`).
pub fn shared() -> Query<Vec<WorkSession>> {
    Query::new("/sessions/shared").about(Topic::Sessions)
}

/// Invitations to friends' open shared sessions (`W6`, `W10`).
pub fn invitations() -> Query<Vec<SessionInvitation>> {
    Query::new("/sessions/invitations").about(Topic::Sessions)
}

/// Who can be called to a shared session, and the names of those in one (`W6`, `V1`).
pub fn friends() -> Query<Vec<Friend>> {
    Query::new("/friends")
}

/// Opens the session, or answers the one already open (`W1`).
pub fn open(pomodoro: PomodoroConfig) -> Mutation {
    Mutation::new(Change::post("/sessions").json(&OpenRequest {
        pomodoro: Some(pomodoro),
    }))
    .affects([Topic::Sessions])
}

/// A command to the timer (`W2`, `W3`).
pub fn command(session: Uuid, command: Command) -> Mutation {
    Mutation::new(Change::post(format!("/sessions/{session}/timer")).json(&command))
        .affects([Topic::Sessions])
}

/// New lengths and what a pomodoro does at zero (`W2`, `W8`).
pub fn settings(session: Uuid, pomodoro: PomodoroConfig) -> Mutation {
    Mutation::new(Change::patch(format!("/sessions/{session}")).json(&UpdateRequest { pomodoro }))
        .affects([Topic::Sessions])
}

/// Opens a shared session with the user in it (`W6`), with the server's lengths.
pub fn open_shared() -> Mutation {
    Mutation::new(Change::post("/sessions/shared").json(&OpenRequest { pomodoro: None }))
        .affects([Topic::Sessions])
}

/// Calls a friend to a shared session (`W6`).
pub fn invite(session: Uuid, friend: Uuid) -> Mutation {
    Mutation::new(
        Change::post(format!("/sessions/{session}/invitations"))
            .json(&InviteRequest { user_id: friend }),
    )
    .affects([Topic::Sessions])
}

/// Joins a shared session one was called to, without an item yet (`W3`, `W6`).
pub fn join(session: Uuid) -> Mutation {
    Mutation::new(
        Change::post(format!("/sessions/{session}/join")).json(&JoinRequest { item_id: None }),
    )
    .affects([Topic::Sessions])
}

/// Leaves a shared session; the others keep it (`W6`).
pub fn leave(session: Uuid) -> Mutation {
    Mutation::new(Change::post(format!("/sessions/{session}/leave"))).affects([Topic::Sessions])
}

/// Whether `me` leaves `session` rather than closing it: a shared session is closed for everyone
/// only by whoever opened it (`W6`).
pub fn leaves(session: &WorkSession, me: Uuid) -> bool {
    session.shared && session.created_by != me
}

/// The name of a participant: "Sen", a friend's name, or "Katılımcı" for someone the user does
/// not know (`W6`).
pub fn participant<'a>(
    id: Uuid,
    me: Option<Uuid>,
    friends: &'a [Friend],
    you: &'a str,
    someone: &'a str,
) -> &'a str {
    if Some(id) == me {
        return you;
    }
    friends
        .iter()
        .find(|friend| friend.user_id == id)
        .map_or(someone, |friend| friend.display_name.as_str())
}

/// Friends who are not in `session` yet, in the order of the list (`W6`).
pub fn invitable<'a>(friends: &'a [Friend], session: &WorkSession) -> Vec<&'a Friend> {
    friends
        .iter()
        .filter(|friend| !session.participants.contains(&friend.user_id))
        .collect()
}

/// Closes the session (`W1`).
pub fn close(session: Uuid) -> Mutation {
    Mutation::new(Change::post(format!("/sessions/{session}/close"))).affects([Topic::Sessions])
}

/// The server's clock minus ours, from an answer read at `local_now`.
pub fn offset(server_time: DateTime<Utc>, local_now: DateTime<Utc>) -> TimeDelta {
    server_time - local_now
}

fn millis(delta: TimeDelta) -> i64 {
    delta.num_milliseconds()
}

/// The slice's active time at `server_now`: what was counted plus the stretch now running.
pub fn elapsed_ms(timer: &TimerView, server_now: DateTime<Utc>) -> i64 {
    match (timer.state, timer.started_at) {
        (State::Running, Some(started)) => {
            timer.accumulated_ms + millis(server_now - started).max(0)
        }
        _ => timer.accumulated_ms,
    }
}

/// What the clock shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Face {
    /// Milliseconds to show, never negative: what is left of a countdown, what was spent otherwise.
    pub ms: i64,
    pub countdown: bool,
    /// A countdown that reached zero (`W8`).
    pub overtime: bool,
    /// How far past zero it is, when the session keeps counting (`W8`).
    pub over_ms: i64,
}

/// The clock at `server_now` (ARCHITECTURE §11).
pub fn face(timer: &TimerView, server_now: DateTime<Utc>) -> Face {
    let elapsed = elapsed_ms(timer, server_now);
    match timer.planned_ms {
        None => Face {
            ms: elapsed,
            countdown: false,
            overtime: false,
            over_ms: 0,
        },
        Some(planned) => {
            let left = planned - elapsed;
            Face {
                ms: left.max(0),
                countdown: true,
                overtime: left <= 0,
                over_ms: (-left).max(0),
            }
        }
    }
}

/// Whether a running countdown reached zero in a session that stops there (`W8`): the server
/// stops it when the session is read next.
pub fn ran_out(timer: &TimerView, server_now: DateTime<Utc>, on_end: OnEnd) -> bool {
    on_end == OnEnd::Stop && timer.state == State::Running && face(timer, server_now).overtime
}

/// `25:00`, or `1:02:03` from an hour on. A countdown rounds a started second up, so it shows
/// `25:00` for its whole first second and `00:00` only at zero.
pub fn clock_text(ms: i64, countdown: bool) -> String {
    let ms = ms.max(0);
    let seconds = if countdown {
        (ms + 999) / 1000
    } else {
        ms / 1000
    };
    let (hours, minutes, seconds) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Whole minutes of a slice, at least 1 once anything was counted.
pub fn minutes(ms: i64) -> i64 {
    if ms <= 0 {
        0
    } else {
        ((ms + 30_000) / 60_000).max(1)
    }
}

/// Hours and minutes of a total, minutes rounded down (`W5`).
pub fn hours_and_minutes(ms: i64) -> (i64, i64) {
    let total = ms.max(0) / 60_000;
    (total / 60, total % 60)
}

/// What a new slice can be (`W2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Pomodoro,
    ShortBreak,
    LongBreak,
    Stopwatch,
    Break,
}

impl Preset {
    pub const ALL: [Self; 5] = [
        Self::Pomodoro,
        Self::ShortBreak,
        Self::LongBreak,
        Self::Stopwatch,
        Self::Break,
    ];

    pub fn at(index: i32) -> Option<Self> {
        usize::try_from(index)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
    }

    /// Its planned time, if it counts down.
    pub fn planned_ms(self, pomodoro: &PomodoroConfig) -> Option<i64> {
        match self {
            Self::Pomodoro => Some(pomodoro.work_ms),
            Self::ShortBreak => Some(pomodoro.short_break_ms),
            Self::LongBreak => Some(pomodoro.long_break_ms),
            Self::Stopwatch | Self::Break => None,
        }
    }

    /// The command that starts it, for `item` (`W3`). A break goes to no item.
    pub fn start(self, pomodoro: &PomodoroConfig, item: Option<Uuid>) -> Command {
        let mode = match self {
            Self::Pomodoro => Mode::Pomodoro,
            Self::Stopwatch => Mode::Stopwatch,
            Self::ShortBreak | Self::LongBreak | Self::Break => Mode::Break,
        };
        Command::Start {
            mode,
            item_id: if mode == Mode::Break { None } else { item },
            planned_ms: self.planned_ms(pomodoro),
        }
    }
}

/// Minutes typed in a length field: a whole number from [`MIN_MINUTES`] to [`MAX_MINUTES`].
pub fn parse_minutes(typed: &str) -> Option<i64> {
    let typed = typed.trim();
    if typed.is_empty() || typed.len() > 3 || !typed.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    typed
        .parse::<i64>()
        .ok()
        .filter(|minutes| (MIN_MINUTES..=MAX_MINUTES).contains(minutes))
}

/// The lengths typed in minutes, with the session's choice at zero; `None` if one is not
/// [a length](parse_minutes).
pub fn config_of(work: &str, short: &str, long: &str, on_end: OnEnd) -> Option<PomodoroConfig> {
    Some(PomodoroConfig {
        work_ms: parse_minutes(work)? * 60_000,
        short_break_ms: parse_minutes(short)? * 60_000,
        long_break_ms: parse_minutes(long)? * 60_000,
        on_end,
    })
}

/// A moment in a slice's life (`W4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Start,
    Pause,
    Resume,
    Stop,
}

/// One slice of the log (`W4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub mode: Mode,
    pub item_id: Option<Uuid>,
    /// Active time; the current slice's as of now.
    pub active_ms: i64,
    /// How long it stood paused.
    pub paused_ms: i64,
    /// Start, each pause and resume, and the stop, in order.
    pub moments: Vec<(Moment, DateTime<Utc>)>,
    /// Still going.
    pub current: bool,
}

/// The session's slices, oldest first, the open one's time as of `server_now` (`W4`).
pub fn log(segments: &[Segment], timer: &TimerView, server_now: DateTime<Utc>) -> Vec<LogEntry> {
    segments
        .iter()
        .map(|segment| {
            let current = segment.ended_at.is_none() && timer.state != State::Stopped;
            let active_ms = if current {
                elapsed_ms(timer, server_now)
            } else {
                segment.active_ms
            };
            let end = segment.ended_at.unwrap_or(server_now);
            let paused_ms = (millis(end - segment.started_at) - active_ms).max(0);
            let mut moments = vec![(Moment::Start, segment.started_at)];
            for pause in &segment.pauses {
                moments.push((Moment::Pause, pause.paused_at));
                if let Some(resumed) = pause.resumed_at {
                    moments.push((Moment::Resume, resumed));
                }
            }
            if let Some(ended) = segment.ended_at {
                moments.push((Moment::Stop, ended));
            }
            LogEntry {
                mode: segment.mode,
                item_id: segment.item_id,
                active_ms,
                paused_ms,
                moments,
                current,
            }
        })
        .collect()
}

/// The first of the [`STATS_DAYS`] days ending `today`.
pub fn stats_from(today: NaiveDate) -> NaiveDate {
    today
        .checked_sub_days(Days::new(STATS_DAYS - 1))
        .unwrap_or(today)
}

/// Each of the [`STATS_DAYS`] days ending `today`, oldest first, with its work (0 when none).
pub fn last_days(today: NaiveDate, days: &[DayStats]) -> Vec<(NaiveDate, i64)> {
    stats_from(today)
        .iter_days()
        .take_while(|day| *day <= today)
        .map(|day| {
            let work = days
                .iter()
                .find(|stats| stats.date == day)
                .map_or(0, |stats| stats.work_ms);
            (day, work)
        })
        .collect()
}

/// A bar's height: its share of the busiest day, 0 to 1.
pub fn bar_share(ms: i64, busiest: i64) -> f32 {
    if busiest <= 0 {
        return 0.0;
    }
    let share = ms.clamp(0, busiest) as f64 / busiest as f64;
    share as f32
}
