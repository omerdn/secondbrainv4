//! The Goals screen and a goal's detail (T8.5.5, PRD `D1`–`D7`, `D11`): what to read, which tab a
//! goal sits on, how the two indicators read and what a change of dates sends. No Slint here.
//!
//! Progress, pace and every linked object's part are the server's (`D3`–`D6`); they are asked for
//! with the user's own day, so the pace is measured against their today.

use chrono::NaiveDate;
use uuid::Uuid;

use crate::contracts::goals::{Goal, GoalLink, GoalProgress, UpdateGoalRequest};
use crate::contracts::items::{Item, ItemFilter};
use crate::contracts::page::Page;
use crate::state::{Query, Topic};

/// The user's goals, newest first as the server lists them.
pub fn goals() -> Query<Page<Item>> {
    let filter = ItemFilter {
        kinds: Some(vec!["goal".to_owned()]),
        ..ItemFilter::default()
    };
    Query::new("/items/filter")
        .param("filter", serde_json::to_string(&filter).unwrap_or_default())
        .param("limit", "200")
        .about(Topic::kind("goal"))
}

/// A goal with its dates, completion and links.
pub fn goal(id: Uuid) -> Query<Goal> {
    Query::new(format!("/goals/{id}")).about(Topic::Item(id))
}

/// The goal's progress on `today`, the user's day. Any object may be linked to it, so a change to
/// any of them asks for it again.
pub fn progress(id: Uuid, today: NaiveDate) -> Query<GoalProgress> {
    Query::new(format!("/goals/{id}/progress"))
        .param("today", today.to_string())
        .about(Topic::Item(id))
        .about(Topic::Items)
}

/// Not archived or deleted: it takes changes.
pub fn is_live(item: &Item) -> bool {
    item.archived_at.is_none() && item.deleted_at.is_none()
}

/// The tabs of the Goals screen, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Running,
    Completed,
    Ended,
}

impl Phase {
    pub const ALL: [Self; 3] = [Self::Running, Self::Completed, Self::Ended];

    /// Its place among the tabs.
    pub fn index(self) -> usize {
        match self {
            Self::Running => 0,
            Self::Completed => 1,
            Self::Ended => 2,
        }
    }

    /// The tab at `index`.
    pub fn at(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

/// The tab a goal sits on: "Tamamlanan" once marked done by hand, whatever its dates (`D11`);
/// otherwise running until its last day.
pub fn phase(goal: &Goal, today: NaiveDate) -> Phase {
    if goal.completed_at.is_some() {
        Phase::Completed
    } else if goal.end_date < today {
        Phase::Ended
    } else {
        Phase::Running
    }
}

/// What the card says about the time left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    Completed,
    Ended,
    LastDay,
    Days(i64),
}

pub fn left(goal: &Goal, today: NaiveDate) -> Left {
    let days = (goal.end_date - today).num_days();
    if goal.completed_at.is_some() {
        Left::Completed
    } else if days < 0 {
        Left::Ended
    } else if days == 0 {
        Left::LastDay
    } else {
        Left::Days(days)
    }
}

/// A share (0 to 1) as a whole percentage. The pace may pass 100; past ten times it is not read.
pub fn percent(share: f64) -> i64 {
    if !share.is_finite() {
        return 0;
    }
    // At most 1000: always fits.
    #[allow(clippy::cast_possible_truncation)]
    let whole = (share.clamp(0.0, 10.0) * 100.0).round() as i64;
    whole
}

/// How the pace reads (`D4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaceTone {
    /// On plan or ahead of it.
    Ahead,
    /// A little behind.
    OnTrack,
    /// Well behind.
    Behind,
}

pub fn pace_tone(pace: f64) -> PaceTone {
    if pace >= 1.0 {
        PaceTone::Ahead
    } else if pace >= 0.8 {
        PaceTone::OnTrack
    } else {
        PaceTone::Behind
    }
}

/// How many tasks, routines and other objects are linked; pages are among the others.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LinkCounts {
    pub tasks: usize,
    pub routines: usize,
    pub other: usize,
}

impl LinkCounts {
    pub fn total(self) -> usize {
        self.tasks + self.routines + self.other
    }
}

pub fn link_counts(links: &[GoalLink]) -> LinkCounts {
    links
        .iter()
        .fold(LinkCounts::default(), |mut counts, link| {
            match link.item.kind.as_str() {
                "task" => counts.tasks += 1,
                "routine" => counts.routines += 1,
                _ => counts.other += 1,
            }
            counts
        })
}

/// What is wrong with new dates (`D1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatesProblem {
    StartMissing,
    EndMissing,
    EndBeforeStart,
}

/// Both dates are required, and the end is not before the start (`D1`).
pub fn dates_problem(start: Option<NaiveDate>, end: Option<NaiveDate>) -> Option<DatesProblem> {
    match (start, end) {
        (None, _) => Some(DatesProblem::StartMissing),
        (_, None) => Some(DatesProblem::EndMissing),
        (Some(start), Some(end)) if end < start => Some(DatesProblem::EndBeforeStart),
        _ => None,
    }
}

/// What a change of dates sends (`D7`): only the dates that changed, or nothing when none did.
/// The dates must be right first ([`dates_problem`]).
pub fn dates_patch(goal: &Goal, start: NaiveDate, end: NaiveDate) -> Option<UpdateGoalRequest> {
    let start_changed = start != goal.start_date;
    let end_changed = end != goal.end_date;
    (start_changed || end_changed).then(|| UpdateGoalRequest {
        start_date: start_changed.then_some(start),
        end_date: end_changed.then_some(end),
    })
}

#[cfg(test)]
mod tests;
