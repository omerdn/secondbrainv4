//! What the Bugün screen says, in the user's language.

use chrono::NaiveDate;
use client_core::contracts::items::Item;
use client_core::contracts::sessions::Mode;
use client_core::contracts::tasks::DueTask;
use client_core::contracts::today::Today;
use client_core::i18n::{DayStyle, Key, Language, Width};
use client_core::key;
use client_core::today::{self, Glance, Greeting, Progress, Summary};

/// "18 Aralık Cuma".
pub(crate) fn date_line(day: NaiveDate, language: Language) -> String {
    language.day_in_words(
        day,
        DayStyle {
            weekday: Some(Width::Long),
            month: Width::Long,
            year: false,
        },
    )
}

/// "Günaydın, ada"; without a name, "Günaydın".
pub(crate) fn greeting(greeting: Greeting, name: &str, language: Language) -> String {
    let key = match greeting {
        Greeting::Morning => key!("today.greeting.morning"),
        Greeting::Day => key!("today.greeting.day"),
        Greeting::Evening => key!("today.greeting.evening"),
    };
    let text = language.fill(key, &[("name", name)]);
    text.trim_end().trim_end_matches(',').to_owned()
}

pub(crate) fn summary(summary: Summary, language: Language) -> String {
    let count = |number: usize| number.to_string();
    match summary {
        Summary::Both { routines, tasks } => language.fill(
            key!("today.summary.both"),
            &[("routines", &count(routines)), ("tasks", &count(tasks))],
        ),
        Summary::Routines(routines) => language.fill(
            key!("today.summary.routines"),
            &[("routines", &count(routines))],
        ),
        Summary::Tasks(tasks) => {
            language.fill(key!("today.summary.tasks"), &[("tasks", &count(tasks))])
        }
        Summary::Done => language.text(key!("today.summary.done")).to_owned(),
        Summary::Empty => language.text(key!("today.summary.empty")).to_owned(),
    }
}

/// "Bugünün ilerlemesi: 3 işten 1 tamamlandı".
pub(crate) fn progress(progress: Progress, language: Language) -> String {
    language.fill(
        key!("today.progressOf"),
        &[
            ("total", &progress.total.to_string()),
            ("done", &progress.done.to_string()),
        ],
    )
}

pub(crate) fn progress_hint(progress: Progress, language: Language) -> &'static str {
    language.text(if progress.total == 0 {
        key!("today.progressHint.empty")
    } else if progress.done == progress.total {
        key!("today.progressHint.done")
    } else if progress.done == 0 {
        key!("today.progressHint.start")
    } else {
        key!("today.progressHint.going")
    })
}

/// "1 / 2 bugün", "2 / 2 · tamam".
pub(crate) fn routine_line(done: i32, target: i32, complete: bool, language: Language) -> String {
    language.fill(
        if complete {
            key!("today.routineDone")
        } else {
            key!("today.routineProgress")
        },
        &[("done", &done.to_string()), ("target", &target.to_string())],
    )
}

/// "Dünden kaldı" when every overdue task was due yesterday, else "2 görev bekliyor".
pub(crate) fn overdue_count(day: &Today, language: Language) -> String {
    if day.overdue.is_empty() {
        return String::new();
    }
    if day
        .overdue
        .iter()
        .all(|task| today::days_from(day.today, task.due_date) == -1)
    {
        return language.text(key!("today.overdueYesterday")).to_owned();
    }
    language.count(key!("today.overdueCount"), whole(day.overdue.len()), &[])
}

/// "Dün bitecekti · 1/3 alt adım".
pub(crate) fn task_line(task: &DueTask, today: NaiveDate, language: Language) -> String {
    let days = today::days_from(today, task.due_date);
    let due = match days {
        -1 => language.text(key!("today.dueYesterday")).to_owned(),
        0 => language.text(key!("today.dueToday")).to_owned(),
        1 => language.text(key!("today.dueTomorrow")).to_owned(),
        days if days < 0 => language.count(key!("today.dueAgo"), -days, &[]),
        days => language.count(key!("today.dueIn"), days, &[]),
    };
    let steps = language.fill(
        key!("today.subtasks"),
        &[
            ("done", &task.done.to_string()),
            ("total", &task.total.to_string()),
        ],
    );
    format!("{due} · {steps}")
}

/// "Gerçekleşen %40 · tempo %80".
pub(crate) fn goal_line(actual: f64, pace: f64, language: Language) -> String {
    language.fill(
        key!("today.goalLine"),
        &[
            ("actual", &client_core::goal::percent(actual).to_string()),
            ("pace", &client_core::goal::percent(pace).to_string()),
        ],
    )
}

/// "Görev", "Rutin".
pub(crate) fn kind(item: &Item, language: Language) -> String {
    Key::find(&format!("items.kinds.{}", item.kind))
        .map(|key| language.text(key).to_owned())
        .unwrap_or_default()
}

/// "7 gündür dokunulmayanlar".
pub(crate) fn forgotten_heading(days: i32, language: Language) -> String {
    language.count(key!("today.forgotten"), i64::from(days), &[])
}

/// "Pomodoro", "Pomodoro · Duraklatıldı", "Durduruldu".
pub(crate) fn glance(glance: Glance, language: Language) -> String {
    let mode = |mode: Mode| {
        language.text(match mode {
            Mode::Pomodoro => key!("sessions.modes.pomodoro"),
            Mode::Stopwatch => key!("sessions.modes.stopwatch"),
            Mode::Break => key!("sessions.modes.break"),
        })
    };
    match glance {
        Glance::Running(running) => mode(running).to_owned(),
        Glance::Paused(paused) => format!(
            "{} · {}",
            mode(paused),
            language.text(key!("sessions.paused"))
        ),
        Glance::Standing => language.text(key!("sessions.stopped")).to_owned(),
    }
}

pub(crate) fn whole(number: usize) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}
