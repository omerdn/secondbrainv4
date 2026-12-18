use chrono::{DateTime, NaiveDate, Utc};
use contracts::sessions::{Segment, SegmentPause};
use contracts::social::Friend;
use proptest::prelude::*;

use super::*;

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn timer(
    state: State,
    started: Option<&str>,
    accumulated_ms: i64,
    planned_ms: Option<i64>,
) -> TimerView {
    TimerView {
        state,
        mode: Some(Mode::Pomodoro),
        item_id: None,
        started_at: started.map(at),
        accumulated_ms,
        planned_ms,
    }
}

const MINUTE: i64 = 60_000;

#[test]
fn w2_a_countdown_is_planned_minus_what_ran() {
    // Started at 09:00:00 with two minutes counted before a pause; 25 minutes planned.
    let running = timer(
        State::Running,
        Some("2026-12-17T09:00:00Z"),
        2 * MINUTE,
        Some(25 * MINUTE),
    );
    let now = at("2026-12-17T09:10:00.400Z");
    assert_eq!(elapsed_ms(&running, now), 12 * MINUTE + 400);
    let shown = face(&running, now);
    assert_eq!(shown.ms, 13 * MINUTE - 400);
    assert!(shown.countdown && !shown.overtime);
    // A started second shows whole: 12:59.6 is "13:00".
    assert_eq!(clock_text(shown.ms, true), "13:00");
    // Paused or stopped, only what was counted.
    let paused = timer(State::Paused, None, 7 * MINUTE, Some(25 * MINUTE));
    assert_eq!(face(&paused, now).ms, 18 * MINUTE);
    // A server clock behind the start counts nothing yet.
    assert_eq!(elapsed_ms(&running, at("2026-12-17T08:59:00Z")), 2 * MINUTE);
}

#[test]
fn w2_a_stopwatch_counts_up() {
    let watch = TimerView {
        mode: Some(Mode::Stopwatch),
        ..timer(State::Running, Some("2026-12-17T09:00:00Z"), 0, None)
    };
    let shown = face(&watch, at("2026-12-17T10:02:03.900Z"));
    assert!(!shown.countdown && !shown.overtime);
    // Counting up drops the started second.
    assert_eq!(clock_text(shown.ms, false), "1:02:03");
    assert_eq!(clock_text(59_999, false), "00:59");
    assert_eq!(clock_text(0, true), "00:00");
    assert_eq!(clock_text(-5, true), "00:00");
}

#[test]
fn w8_zero_stops_or_keeps_counting_as_the_session_says() {
    let running = timer(
        State::Running,
        Some("2026-12-17T09:00:00Z"),
        0,
        Some(25 * MINUTE),
    );
    let before = at("2026-12-17T09:24:59Z");
    let after = at("2026-12-17T09:27:30Z");
    assert!(!ran_out(&running, before, OnEnd::Stop));
    assert!(ran_out(&running, after, OnEnd::Stop));
    // Keeps counting: overtime shown apart, nothing to settle.
    assert!(!ran_out(&running, after, OnEnd::Continue));
    let over = face(&running, after);
    assert!(over.overtime);
    assert_eq!((over.ms, over.over_ms), (0, 2 * MINUTE + 30_000));
    assert_eq!(minutes(over.over_ms), 3);
    // A paused countdown never runs out.
    let paused = timer(State::Paused, None, 30 * MINUTE, Some(25 * MINUTE));
    assert!(!ran_out(&paused, after, OnEnd::Stop));
}

#[test]
fn arch11_the_offset_takes_the_servers_clock() {
    // Our clock is 90 s behind the server's.
    let offset = offset(at("2026-12-17T09:01:30Z"), at("2026-12-17T09:00:00Z"));
    assert_eq!(offset.num_seconds(), 90);
    let running = timer(
        State::Running,
        Some("2026-12-17T09:00:00Z"),
        0,
        Some(25 * MINUTE),
    );
    // Asleep for ten minutes of our clock: the face is worked out again, not counted in ticks.
    let woke = at("2026-12-17T09:10:00Z") + offset;
    assert_eq!(clock_text(face(&running, woke).ms, true), "13:30");
}

#[test]
fn w2_w3_presets_start_their_slices() {
    let lengths = PomodoroConfig {
        work_ms: 50 * MINUTE,
        short_break_ms: 10 * MINUTE,
        long_break_ms: 20 * MINUTE,
        on_end: OnEnd::Continue,
    };
    let item = Some(Uuid::from_u128(5));
    assert_eq!(
        Preset::Pomodoro.start(&lengths, item),
        Command::Start {
            mode: Mode::Pomodoro,
            item_id: item,
            planned_ms: Some(50 * MINUTE)
        }
    );
    assert_eq!(
        Preset::Stopwatch.start(&lengths, item),
        Command::Start {
            mode: Mode::Stopwatch,
            item_id: item,
            planned_ms: None
        }
    );
    // A break goes to no item.
    assert_eq!(
        Preset::LongBreak.start(&lengths, item),
        Command::Start {
            mode: Mode::Break,
            item_id: None,
            planned_ms: Some(20 * MINUTE)
        }
    );
    assert_eq!(Preset::ShortBreak.planned_ms(&lengths), Some(10 * MINUTE));
    assert_eq!(Preset::Break.planned_ms(&lengths), None);
    assert_eq!(Preset::at(4), Some(Preset::Break));
    assert_eq!(Preset::at(5), None);
    assert_eq!(Preset::at(-1), None);
}

#[test]
fn w2_lengths_are_whole_minutes_in_range() {
    assert_eq!(parse_minutes(" 25 "), Some(25));
    assert_eq!(parse_minutes("240"), Some(240));
    for wrong in ["0", "241", "2.5", "-3", "", "abc", "1000", "+5"] {
        assert_eq!(parse_minutes(wrong), None, "{wrong}");
    }
    assert_eq!(
        config_of("45", "5", "15", OnEnd::Stop),
        Some(PomodoroConfig {
            work_ms: 45 * MINUTE,
            short_break_ms: 5 * MINUTE,
            long_break_ms: 15 * MINUTE,
            on_end: OnEnd::Stop,
        })
    );
    assert_eq!(config_of("45", "0", "15", OnEnd::Stop), None);
}

#[test]
fn w4_the_log_has_every_slice_with_its_moments() {
    let item = Uuid::from_u128(9);
    let done = Segment {
        id: Uuid::from_u128(1),
        mode: Mode::Pomodoro,
        item_id: Some(item),
        started_at: at("2026-12-17T09:00:00Z"),
        ended_at: Some(at("2026-12-17T09:30:00Z")),
        active_ms: 25 * MINUTE,
        pauses: vec![SegmentPause {
            paused_at: at("2026-12-17T09:10:00Z"),
            resumed_at: Some(at("2026-12-17T09:15:00Z")),
        }],
    };
    let open = Segment {
        id: Uuid::from_u128(2),
        mode: Mode::Break,
        item_id: None,
        started_at: at("2026-12-17T09:30:00Z"),
        ended_at: None,
        active_ms: 0,
        pauses: Vec::new(),
    };
    let running = TimerView {
        mode: Some(Mode::Break),
        ..timer(
            State::Running,
            Some("2026-12-17T09:30:00Z"),
            0,
            Some(5 * MINUTE),
        )
    };
    let entries = log(&[done, open.clone()], &running, at("2026-12-17T09:32:00Z"));
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].active_ms, 25 * MINUTE);
    assert_eq!(entries[0].paused_ms, 5 * MINUTE);
    assert_eq!(
        entries[0]
            .moments
            .iter()
            .map(|(moment, _)| *moment)
            .collect::<Vec<_>>(),
        [Moment::Start, Moment::Pause, Moment::Resume, Moment::Stop]
    );
    assert!(!entries[0].current);
    assert!(entries[1].current);
    assert_eq!(entries[1].active_ms, 2 * MINUTE);
    assert_eq!(
        entries[1].moments,
        [(Moment::Start, at("2026-12-17T09:30:00Z"))]
    );
    // A stopped timer has no current slice.
    let stopped = timer(State::Stopped, None, 0, None);
    assert!(!log(&[open], &stopped, at("2026-12-17T09:32:00Z"))[0].current);
}

#[test]
fn w5_totals_are_minutes_and_days() {
    assert_eq!(minutes(0), 0);
    assert_eq!(minutes(10_000), 1);
    assert_eq!(minutes(89_999), 1);
    assert_eq!(minutes(90_000), 2);
    assert_eq!(hours_and_minutes(125 * MINUTE + 59_999), (2, 5));
    let today = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
    assert_eq!(
        stats_from(today),
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap()
    );
    let days = last_days(
        today,
        &[DayStats {
            date: NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(),
            work_ms: 40 * MINUTE,
            break_ms: 0,
        }],
    );
    assert_eq!(days.len(), 7);
    assert_eq!(
        days[4],
        (NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(), 40 * MINUTE)
    );
    assert_eq!(days[6], (today, 0));
    assert!((bar_share(20 * MINUTE, 40 * MINUTE) - 0.5).abs() < f32::EPSILON);
    assert!(bar_share(5, 0).abs() < f32::EPSILON);
}

proptest! {
    // However long the device slept, the face is the server's arithmetic: what is left and
    // what ran add up to the plan, and the shown text never goes up while it runs.
    #[test]
    fn arch11_a_countdown_only_goes_down(
        accumulated in 0i64..3_600_000,
        planned in 1i64..14_400_000,
        first in 0i64..20_000_000,
        later in 0i64..20_000_000,
    ) {
        let running = timer(State::Running, Some("2026-12-17T09:00:00Z"), accumulated, Some(planned));
        let start = at("2026-12-17T09:00:00Z");
        let (a, b) = (first.min(later), first.max(later));
        let early = face(&running, start + TimeDelta::milliseconds(a));
        let late = face(&running, start + TimeDelta::milliseconds(b));
        prop_assert!(late.ms <= early.ms);
        prop_assert!(late.over_ms >= early.over_ms);
        let elapsed = elapsed_ms(&running, start + TimeDelta::milliseconds(a));
        prop_assert_eq!(early.ms - early.over_ms, planned - elapsed);
    }
}

fn shared_session(created_by: Uuid, participants: Vec<Uuid>) -> WorkSession {
    WorkSession {
        id: Uuid::from_u128(9),
        open: true,
        shared: true,
        created_by,
        participants,
        timer: timer(State::Stopped, None, 0, None),
        pomodoro: PomodoroConfig::default(),
        segments: Vec::new(),
        created_at: at("2026-12-18T08:00:00Z"),
        closed_at: None,
        server_time: at("2026-12-18T08:00:00Z"),
    }
}

fn friend(id: u128, name: &str) -> Friend {
    Friend {
        user_id: Uuid::from_u128(id),
        display_name: name.to_owned(),
        since: at("2026-12-01T08:00:00Z"),
    }
}

#[test]
fn w6_only_whoever_opened_a_shared_session_closes_it_for_everyone() {
    let (me, ada) = (Uuid::from_u128(1), Uuid::from_u128(2));
    assert!(!leaves(&shared_session(me, vec![me, ada]), me));
    assert!(leaves(&shared_session(ada, vec![ada, me]), me));
    let mut personal = shared_session(me, vec![me]);
    personal.shared = false;
    assert!(!leaves(&personal, me));
}

#[test]
fn w6_participants_are_named_and_friends_outside_can_be_called() {
    let me = Uuid::from_u128(1);
    let friends = [friend(2, "Ada"), friend(3, "Can")];
    let session = shared_session(me, vec![me, Uuid::from_u128(2), Uuid::from_u128(7)]);
    let names: Vec<&str> = session
        .participants
        .iter()
        .map(|id| participant(*id, Some(me), &friends, "Sen", "Katılımcı"))
        .collect();
    assert_eq!(names, ["Sen", "Ada", "Katılımcı"]);
    let outside: Vec<&str> = invitable(&friends, &session)
        .iter()
        .map(|friend| friend.display_name.as_str())
        .collect();
    assert_eq!(outside, ["Can"]);
}
