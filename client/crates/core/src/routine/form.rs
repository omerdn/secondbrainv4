//! Creating a routine and changing its plan (T8.5.4, PRD `R1`–`R3`, `R11`, `R13`): what is typed,
//! what is wrong with each field, the RRULE it makes, the next occurrences and the requests.

use chrono::{Datelike, Days, NaiveDate, NaiveTime};

use super::{Frequency, Plan, Rule, WEEKDAY_CODES, current_plan, plan};
use crate::contracts::routines::{
    ChangePlanRequest, CreateRoutineRequest, PlanVersionView, RoutineView, UpdateRoutineRequest,
};

/// "The last day of the month" (`BYMONTHDAY=-1`).
pub const LAST_DAY: i32 = -1;
const INTERVAL_MAX: u32 = 99;
const TARGET_MAX: u32 = 100;
/// Most reminders a routine has, as the server allows (`R13`).
pub const REMINDERS_MAX: usize = 24;
/// Occurrences shown while planning.
pub const PREVIEW: usize = 5;
/// How far ahead they are looked for: a leap day may be eight years away.
const PREVIEW_DAYS: u64 = 366 * 9;

/// What is typed in the new routine window, or while changing a routine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub frequency: Frequency,
    /// Every so many days, weeks, months or years, as typed.
    pub interval: String,
    /// Monday is 0.
    pub weekdays: Vec<u32>,
    /// 1 to 31, or [`LAST_DAY`].
    pub month_days: Vec<i32>,
    /// (month, day) of a year.
    pub dates: Vec<(u32, i32)>,
    /// How many times a day (`R3`), as typed.
    pub target: String,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    /// In order (`R13`).
    pub reminders: Vec<NaiveTime>,
    /// IANA name; the days end in this zone (`R2`).
    pub timezone: String,
    /// The rules of a plan this form does not write, kept until the plan is changed here.
    pub foreign: Option<String>,
}

/// The fields that can be wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Title,
    Interval,
    /// The weekdays, the days of the month or the dates, whichever the frequency asks.
    Days,
    Start,
    End,
    Target,
    Timezone,
}

impl Field {
    /// The step of the window the field is on.
    pub fn step(self) -> usize {
        match self {
            Self::Title => 0,
            Self::Interval | Self::Days | Self::Start | Self::End => 1,
            Self::Target | Self::Timezone => 2,
        }
    }
}

/// What keeps a field from being accepted, said next to it (`UX2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Required,
    WholeNumber,
    IntervalRange,
    TargetRange,
    PickDay,
    PickDate,
    EndBeforeStart,
    /// The end of a routine that runs cannot move into the past (`R11`).
    EndInPast,
    /// The server does not know the time zone.
    UnknownZone,
}

impl Draft {
    /// An empty one: every day, once, from `today`.
    pub fn new(today: NaiveDate, timezone: &str) -> Self {
        Self {
            title: String::new(),
            frequency: Frequency::Daily,
            interval: "1".to_owned(),
            weekdays: Vec::new(),
            month_days: Vec::new(),
            dates: Vec::new(),
            target: "1".to_owned(),
            start: Some(today),
            end: None,
            reminders: Vec::new(),
            timezone: timezone.to_owned(),
            foreign: None,
        }
    }

    /// What `view` is now, to change it. A plan this form does not write starts as every day; it
    /// is replaced only if the plan is changed.
    pub fn of(view: &RoutineView, today: NaiveDate) -> Self {
        let mut draft = Self::new(today, &view.timezone);
        draft.title.clone_from(&view.item.title);
        draft.target = view.daily_target.to_string();
        draft.start = Some(view.start_date);
        draft.end = view.end_date;
        draft.reminders = view
            .reminder_times
            .iter()
            .filter_map(|time| NaiveTime::parse_from_str(time, "%H:%M").ok())
            .collect();
        let Some(version) = current_plan(&view.versions, today) else {
            return draft;
        };
        draft.target = version.daily_target.to_string();
        let from = version.valid_from;
        let every = match plan(&version.rrule) {
            Plan::Daily(every) => every,
            Plan::Weekly(every, days) => {
                draft.frequency = Frequency::Weekly;
                draft.weekdays = if days.is_empty() {
                    vec![from.weekday().num_days_from_monday()]
                } else {
                    days
                };
                every
            }
            Plan::Monthly(every, days) => {
                draft.frequency = Frequency::Monthly;
                draft.month_days = if days.is_empty() {
                    i32::try_from(from.day()).into_iter().collect()
                } else {
                    days
                };
                every
            }
            Plan::Yearly(every, dates) => {
                draft.frequency = Frequency::Yearly;
                draft.dates = dates;
                every
            }
            Plan::Custom => {
                draft.foreign = Some(version.rrule.clone());
                1
            }
        };
        draft.interval = every.to_string();
        draft
    }

    /// Switches to `frequency`; a week or month with no day chosen yet starts with the start's,
    /// and a year with its date.
    pub fn choose(&mut self, frequency: Frequency) {
        self.frequency = frequency;
        let Some(start) = self.start else {
            return;
        };
        match frequency {
            Frequency::Weekly if self.weekdays.is_empty() => {
                self.weekdays.push(start.weekday().num_days_from_monday());
            }
            Frequency::Monthly if self.month_days.is_empty() => {
                self.month_days.extend(i32::try_from(start.day()));
            }
            Frequency::Yearly if self.dates.is_empty() => {
                self.dates
                    .extend(i32::try_from(start.day()).map(|day| (start.month(), day)));
            }
            _ => {}
        }
    }

    fn every(&self) -> Result<u32, Problem> {
        whole(&self.interval, INTERVAL_MAX, Problem::IntervalRange)
    }

    fn times(&self) -> Result<u32, Problem> {
        whole(&self.target, TARGET_MAX, Problem::TargetRange)
    }

    /// Everything that is wrong, in the order of the steps.
    pub fn problems(&self) -> Vec<(Field, Problem)> {
        let mut found = Vec::new();
        if self.title.trim().is_empty() {
            found.push((Field::Title, Problem::Required));
        }
        if let Err(problem) = self.every() {
            found.push((Field::Interval, problem));
        }
        match self.frequency {
            Frequency::Weekly if self.weekdays.is_empty() => {
                found.push((Field::Days, Problem::PickDay));
            }
            Frequency::Monthly if self.month_days.is_empty() => {
                found.push((Field::Days, Problem::PickDay));
            }
            Frequency::Yearly if self.dates.is_empty() => {
                found.push((Field::Days, Problem::PickDate));
            }
            _ => {}
        }
        match (self.start, self.end) {
            (None, _) => found.push((Field::Start, Problem::Required)),
            (Some(start), Some(end)) if end < start => {
                found.push((Field::End, Problem::EndBeforeStart));
            }
            _ => {}
        }
        if let Err(problem) = self.times() {
            found.push((Field::Target, problem));
        }
        if self.timezone.trim().is_empty() {
            found.push((Field::Timezone, Problem::Required));
        }
        found
    }

    /// What is wrong when changing the routine that was `opened`: its end may stay in the past,
    /// but not move there.
    pub fn change_problems(&self, opened: &Self, today: NaiveDate) -> Vec<(Field, Problem)> {
        let mut found = self.problems();
        if self.end != opened.end
            && self.end.is_some_and(|end| end < today)
            && !found.iter().any(|(field, _)| *field == Field::End)
        {
            found.push((Field::End, Problem::EndInPast));
        }
        found
    }

    /// The RRULE, one rule per line (`R1`): each date of a yearly plan is a rule of its own.
    /// `None` while the plan is not complete.
    pub fn rrule(&self) -> Option<String> {
        let every = match self.every().ok()? {
            1 => String::new(),
            every => format!(";INTERVAL={every}"),
        };
        match self.frequency {
            Frequency::Daily => Some(format!("FREQ=DAILY{every}")),
            Frequency::Weekly => {
                let mut days = self.weekdays.clone();
                days.sort_unstable();
                let codes: Vec<&str> = days
                    .iter()
                    .filter_map(|day| WEEKDAY_CODES.get(*day as usize).copied())
                    .collect();
                (!codes.is_empty()).then(|| format!("FREQ=WEEKLY{every};BYDAY={}", codes.join(",")))
            }
            Frequency::Monthly => {
                let mut days = self.month_days.clone();
                // The last day comes after the numbered ones.
                days.sort_unstable_by_key(|day| (*day < 0, *day));
                let days: Vec<String> = days.iter().map(ToString::to_string).collect();
                (!days.is_empty())
                    .then(|| format!("FREQ=MONTHLY{every};BYMONTHDAY={}", days.join(",")))
            }
            Frequency::Yearly => {
                let mut dates = self.dates.clone();
                dates.sort_unstable();
                let rules: Vec<String> = dates
                    .iter()
                    .map(|(month, day)| {
                        format!("FREQ=YEARLY{every};BYMONTH={month};BYMONTHDAY={day}")
                    })
                    .collect();
                (!rules.is_empty()).then(|| rules.join("\n"))
            }
        }
    }

    /// The request for a new routine, once nothing is wrong.
    pub fn request(&self) -> Option<CreateRoutineRequest> {
        if !self.problems().is_empty() {
            return None;
        }
        Some(CreateRoutineRequest {
            title: self.title.trim().to_owned(),
            description: None,
            timezone: self.timezone.trim().to_owned(),
            rrule: self.rrule()?,
            daily_target: Some(i32::try_from(self.times().ok()?).ok()?),
            start_date: self.start,
            end_date: self.end,
            reminder_times: (!self.reminders.is_empty()).then(|| self.reminder_texts()),
            completion_mode: None,
            rotation: None,
            team: None,
        })
    }

    /// The reminders as the server reads them.
    pub fn reminder_texts(&self) -> Vec<String> {
        self.reminders
            .iter()
            .map(|time| time.format("%H:%M").to_string())
            .collect()
    }

    /// What to send to turn `opened` into this: the settings, and the plan if it changed, which
    /// starts a new version (`R11`). Only what changed is sent.
    pub fn changes(
        &self,
        opened: &Self,
    ) -> (Option<UpdateRoutineRequest>, Option<ChangePlanRequest>) {
        let settings = UpdateRoutineRequest {
            timezone: (self.timezone.trim() != opened.timezone)
                .then(|| self.timezone.trim().to_owned()),
            end_date: (self.end != opened.end).then_some(self.end),
            reminder_times: (self.reminders != opened.reminders).then(|| self.reminder_texts()),
            ..UpdateRoutineRequest::default()
        };
        let changed = settings.timezone.is_some()
            || settings.end_date.is_some()
            || settings.reminder_times.is_some();
        let rrule = self.rrule();
        let target = self.times().ok();
        let replanned = rrule != opened.rrule() || target != opened.times().ok();
        let rrule = if rrule == opened.rrule() {
            opened.foreign.clone().or(rrule)
        } else {
            rrule
        };
        (
            changed.then_some(settings),
            rrule.filter(|_| replanned).map(|rrule| ChangePlanRequest {
                rrule,
                daily_target: target.and_then(|target| i32::try_from(target).ok()),
                valid_from: None,
            }),
        )
    }

    /// Adds a reminder once, in order; `false` when there are already [`REMINDERS_MAX`].
    pub fn remind_at(&mut self, time: NaiveTime) -> bool {
        if self.reminders.contains(&time) {
            return true;
        }
        if self.reminders.len() >= REMINDERS_MAX {
            return false;
        }
        self.reminders.push(time);
        self.reminders.sort_unstable();
        true
    }

    /// Adds a day of the year; `false` when no year has it. 29 February is one.
    pub fn add_date(&mut self, month: u32, day: &str) -> bool {
        let Some(day) = day
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|day| NaiveDate::from_ymd_opt(2024, month, *day).is_some())
            .and_then(|day| i32::try_from(day).ok())
        else {
            return false;
        };
        if !self.dates.contains(&(month, day)) {
            self.dates.push((month, day));
            self.dates.sort_unstable();
        }
        true
    }

    /// The target moved by `by` with the buttons; what is not a number starts from 1.
    pub fn step_target(&mut self, by: i32) {
        let now = self.target.trim().parse::<u32>().unwrap_or(1);
        self.target = now
            .saturating_add_signed(by)
            .clamp(1, TARGET_MAX)
            .to_string();
    }

    /// The next occurrences as typed so far; empty when the plan is not complete.
    pub fn next(&self, today: NaiveDate) -> Vec<NaiveDate> {
        match (self.rrule(), self.start) {
            (Some(rrule), Some(start)) => next_occurrences(&rrule, start, today, self.end),
            _ => Vec::new(),
        }
    }
}

/// `value` put in or taken out of `values`.
pub fn toggle<T: PartialEq>(values: &mut Vec<T>, value: T) {
    match values.iter().position(|known| *known == value) {
        Some(at) => {
            values.remove(at);
        }
        None => values.push(value),
    }
}

fn whole(typed: &str, largest: u32, out_of_range: Problem) -> Result<u32, Problem> {
    let typed = typed.trim();
    if typed.is_empty() || !typed.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Problem::WholeNumber);
    }
    typed
        .parse()
        .ok()
        .filter(|number| (1..=largest).contains(number))
        .ok_or(out_of_range)
}

/// The first day a change made `today` counts for (`R5a`, `R11`): today, or the first day of a
/// plan that has not started.
pub fn applies_from(versions: &[PlanVersionView], today: NaiveDate) -> NaiveDate {
    versions
        .last()
        .map_or(today, |version| version.valid_from.max(today))
}

/// The first [`PREVIEW`] occurrences from `from` on, up to `end`.
pub fn next_occurrences(
    rrule: &str,
    start: NaiveDate,
    from: NaiveDate,
    end: Option<NaiveDate>,
) -> Vec<NaiveDate> {
    let Some(rules) = super::parse_rules(rrule) else {
        return Vec::new();
    };
    let first = from.max(start);
    (0..PREVIEW_DAYS)
        .map_while(|ahead| first.checked_add_days(Days::new(ahead)))
        .take_while(|day| end.is_none_or(|end| *day <= end))
        .filter(|day| rules.iter().any(|rule| rule.matches(start, *day)))
        .take(PREVIEW)
        .collect()
}

fn days_in_month(date: NaiveDate) -> i32 {
    i32::from(date.num_days_in_month())
}

fn week_start(date: NaiveDate) -> NaiveDate {
    date - Days::new(u64::from(date.weekday().num_days_from_monday()))
}

impl Rule {
    /// Whether the rule, started on `start`, has an occurrence on `date`. It reads rules as the
    /// server's `recurrence::Rule::matches` does, for the preview only.
    fn matches(&self, start: NaiveDate, date: NaiveDate) -> bool {
        if date < start {
            return false;
        }
        let interval = i64::from(self.interval);
        let on_month_day = || {
            let day = i32::try_from(date.day()).unwrap_or_default();
            if self.month_days.is_empty() {
                date.day() == start.day()
            } else {
                self.month_days.iter().any(|wanted| {
                    day == *wanted || (*wanted < 0 && day == days_in_month(date) + 1 + wanted)
                })
            }
        };
        match self.frequency {
            Frequency::Daily => (date - start).num_days() % interval == 0,
            Frequency::Weekly => {
                let weeks = (week_start(date) - week_start(start)).num_days() / 7;
                let weekday = date.weekday().num_days_from_monday();
                let on_day = if self.weekdays.is_empty() {
                    date.weekday() == start.weekday()
                } else {
                    self.weekdays.contains(&weekday)
                };
                weeks % interval == 0 && on_day
            }
            Frequency::Monthly => {
                let months = i64::from(date.year() - start.year()) * 12 + i64::from(date.month())
                    - i64::from(start.month());
                months % interval == 0 && on_month_day()
            }
            Frequency::Yearly => {
                let in_month = if self.months.is_empty() {
                    date.month() == start.month()
                } else {
                    self.months.contains(&date.month())
                };
                i64::from(date.year() - start.year()) % interval == 0 && in_month && on_month_day()
            }
        }
    }
}

#[cfg(test)]
mod tests;
