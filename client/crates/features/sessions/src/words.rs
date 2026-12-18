//! What the session screen says, in the user's language.

use std::collections::HashMap;

use chrono::{DateTime, Local, Utc};
use client_core::contracts::sessions::{Mode, State, TimerView};
use client_core::i18n::{DayStyle, Key, Language, Width};
use client_core::key;
use client_core::work::{self, Face, LogEntry, Moment, Preset};
use client_ui::sessions::SessionLogRow;
use uuid::Uuid;

/// "Görev", "Rutin", "Takip".
pub(crate) fn kind(kind: &str, language: Language) -> String {
    let name = if kind.starts_with("module:") {
        "module"
    } else {
        kind
    };
    Key::find(&format!("items.kinds.{name}"))
        .map(|key| language.text(key).to_owned())
        .unwrap_or_default()
}

/// "Pomodoro", "Kronometre", "Mola"; nothing before the first slice.
pub(crate) fn mode_name(mode: Option<Mode>, language: Language) -> String {
    mode.map(|mode| {
        language
            .text(match mode {
                Mode::Pomodoro => key!("sessions.modes.pomodoro"),
                Mode::Stopwatch => key!("sessions.modes.stopwatch"),
                Mode::Break => key!("sessions.modes.break"),
            })
            .to_owned()
    })
    .unwrap_or_default()
}

pub(crate) fn preset_name(preset: Preset, language: Language) -> &'static str {
    language.text(match preset {
        Preset::Pomodoro => key!("sessions.presets.pomodoro"),
        Preset::ShortBreak => key!("sessions.presets.shortBreak"),
        Preset::LongBreak => key!("sessions.presets.longBreak"),
        Preset::Stopwatch => key!("sessions.presets.stopwatch"),
        Preset::Break => key!("sessions.presets.break"),
    })
}

/// What a screen reader says of the clock: "13:00 kaldı · Pomodoro", "Süre: 42:10".
pub(crate) fn clock_label(mode: &str, clock: &str, countdown: bool, language: Language) -> String {
    if countdown {
        format!(
            "{clock} {}",
            language.fill(key!("sessions.focus.left"), &[("mode", mode)])
        )
    } else {
        format!("{}: {clock}", language.text(key!("sessions.clock")))
    }
}

/// A session in the list (`W10`): "Pomodoro", "Pomodoro · Duraklatıldı", "Durduruldu".
pub(crate) fn state_of(timer: &TimerView, language: Language) -> String {
    let mode = match (timer.state, timer.mode) {
        (State::Stopped, _) | (_, None) => language.text(key!("sessions.stopped")).to_owned(),
        (_, mode) => mode_name(mode, language),
    };
    if timer.state == State::Paused {
        format!("{mode} · {}", language.text(key!("sessions.paused")))
    } else {
        mode
    }
}

/// "Duraklatıldı", "Süre doldu · +3 dk" (`W8`); nothing while it simply runs or stands.
pub(crate) fn status(state: State, face: Face, language: Language) -> String {
    match state {
        State::Paused => language.text(key!("sessions.paused")).to_owned(),
        State::Running if face.overtime && face.over_ms >= 60_000 => language.fill(
            key!("sessions.overtime"),
            &[("minutes", &(face.over_ms / 60_000).to_string())],
        ),
        State::Running if face.overtime => language.text(key!("sessions.timeUp")).to_owned(),
        State::Running | State::Stopped => String::new(),
    }
}

/// "2 sa 5 dk", "40 dk", "1 dk'dan az" (`W5`).
pub(crate) fn total(ms: i64, language: Language) -> String {
    let (hours, minutes) = work::hours_and_minutes(ms);
    if hours > 0 {
        language.fill(
            key!("sessions.stats.hoursMinutes"),
            &[
                ("hours", &hours.to_string()),
                ("minutes", &minutes.to_string()),
            ],
        )
    } else if minutes == 0 && ms > 0 {
        language.text(key!("sessions.stats.underMinute")).to_owned()
    } else {
        language.fill(
            key!("sessions.stats.minutes"),
            &[("minutes", &minutes.to_string())],
        )
    }
}

fn time_of(at: DateTime<Utc>, language: Language) -> String {
    language.time(at.with_timezone(&Local).time())
}

/// "17 Aralık 2026 Perşembe".
pub(crate) fn day_of(at: DateTime<Utc>, language: Language) -> String {
    language.day_in_words(
        at.with_timezone(&Local).date_naive(),
        DayStyle {
            weekday: Some(Width::Long),
            month: Width::Long,
            year: true,
        },
    )
}

/// The log's rows (`W4`): "25 dk · Rapor", "5 dk mola", with their moments.
pub(crate) fn log_rows(
    log: &[LogEntry],
    titles: &HashMap<Uuid, String>,
    language: Language,
) -> Vec<SessionLogRow> {
    log.iter()
        .map(|entry| {
            let minutes = work::minutes(entry.active_ms).to_string();
            let rest = entry.mode == Mode::Break;
            let title = match entry.item_id {
                _ if rest => language.fill(key!("sessions.logBreak"), &[("minutes", &minutes)]),
                Some(id) => {
                    let name = titles
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| language.text(key!("sessions.hiddenItem")).to_owned());
                    language.fill(
                        key!("sessions.logItem"),
                        &[("minutes", &minutes), ("title", &name)],
                    )
                }
                None => language.fill(key!("sessions.logWork"), &[("minutes", &minutes)]),
            };
            let detail = entry
                .moments
                .iter()
                .map(|(moment, at)| {
                    let key = match moment {
                        Moment::Start => key!("sessions.events.start"),
                        Moment::Pause => key!("sessions.events.pause"),
                        Moment::Resume => key!("sessions.events.resume"),
                        Moment::Stop => key!("sessions.events.stop"),
                    };
                    language.fill(key, &[("time", &time_of(*at, language))])
                })
                .collect::<Vec<_>>()
                .join(" · ");
            let paused = if entry.paused_ms >= 60_000 {
                language.fill(
                    key!("sessions.logPaused"),
                    &[("minutes", &work::minutes(entry.paused_ms).to_string())],
                )
            } else {
                String::new()
            };
            SessionLogRow {
                title: title.into(),
                detail: detail.into(),
                paused: paused.into(),
                current: entry.current,
                rest,
            }
        })
        .collect()
}
