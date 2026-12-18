//! The Goals screen and a goal's detail (T8.5.5, PRD `D1`–`D7`, `D11`): what to read, which tab a
//! goal sits on, how the two indicators read and what a change of dates sends. No Slint here.
//!
//! Progress, pace and every linked object's part are the server's (`D3`–`D6`); they are asked for
//! with the user's own day, so the pace is measured against their today.
//!
//! [`form`] is the new goal wizard (T8.5.6). Linking follows `D8`: the server checks the
//! conditions, and its refusal is read with [`link_refusal`] to be said next to the object.
//! Who waits for an object's owner (`D10`) is told only for objects the user sees (`V9`).

pub mod form;

use chrono::NaiveDate;
use uuid::Uuid;

use crate::api::{ApiError, Change, Failure};
use crate::contracts::error::{ErrorCode, FieldErrorCode};
use crate::contracts::goals::{Goal, GoalLink, GoalProgress, UpdateGoalRequest};
use crate::contracts::items::{Item, ItemFilter, ItemMembers};
use crate::contracts::page::Page;
use crate::state::{Mutation, Query, Topic};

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

/// Kinds that can be linked to a goal; pages are linked but never count (`D2`).
pub const LINKABLE_KINDS: [&str; 4] = ["task", "routine", "tracker", "page"];

/// The goal's members, to name whoever waits (`D10`).
pub fn members(id: Uuid) -> Query<ItemMembers> {
    Query::new(format!("/items/{id}/members")).about(Topic::Item(id))
}

/// Everything the user sees that a goal could take.
pub fn candidates() -> Query<Page<Item>> {
    let filter = ItemFilter {
        kinds: Some(
            LINKABLE_KINDS
                .iter()
                .map(|kind| (*kind).to_owned())
                .collect(),
        ),
        ..ItemFilter::default()
    };
    Query::new("/items/filter")
        .param("filter", serde_json::to_string(&filter).unwrap_or_default())
        .param("limit", "200")
        .about(Topic::Items)
}

/// What may still be linked: linkable, not in the trash, not linked yet, and matching `search`.
pub fn link_candidates<'a>(items: &'a [Item], links: &[GoalLink], search: &str) -> Vec<&'a Item> {
    let needle = search.trim().to_lowercase();
    items
        .iter()
        .filter(|item| LINKABLE_KINDS.contains(&item.kind.as_str()))
        .filter(|item| item.deleted_at.is_none())
        .filter(|item| !links.iter().any(|link| link.item.id == item.id))
        .filter(|item| needle.is_empty() || item.title.to_lowercase().contains(&needle))
        .collect()
}

/// Why the server will not link an object to a goal (`D8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkRefusal {
    /// Only the goal's owner and assignees link.
    NotManager,
    /// Someone who sees the object is not on the goal.
    OutsideGoal,
    /// The object's members are not the goal's.
    MembersDiffer,
}

/// The `D8` condition a refusal names, if it is one.
pub fn link_refusal(error: &ApiError) -> Option<LinkRefusal> {
    if error.failure != Failure::Server(ErrorCode::ValidationFailed) {
        return None;
    }
    match error.field("item_id")?.code {
        FieldErrorCode::NotGoalManager => Some(LinkRefusal::NotManager),
        FieldErrorCode::OutsideGoal => Some(LinkRefusal::OutsideGoal),
        FieldErrorCode::MembersDiffer => Some(LinkRefusal::MembersDiffer),
        _ => None,
    }
}

/// Links `item` to the goal. The answer is the goal as it now is.
pub fn link(goal: Uuid, item: Uuid) -> Mutation {
    Mutation::new(Change::put(format!("/goals/{goal}/links/{item}"))).affects([
        Topic::Item(goal),
        Topic::Item(item),
        Topic::Items,
    ])
}

/// Takes `item` off the goal; it leaves the list at once.
pub fn unlink(goal: Uuid, item: Uuid) -> Mutation {
    Mutation::new(Change::delete(format!("/goals/{goal}/links/{item}")))
        .edit(&self::goal(goal), move |goal| {
            goal.links.retain(|link| link.item.id != item);
            goal.pending_access
                .retain(|pending| pending.item_id != item);
        })
        .affects([Topic::Item(goal), Topic::Item(item), Topic::Items])
}

/// Who on the goal waits for the owner of `item` (`D10`). Only linked objects the user sees are
/// asked about, so a hidden object is never named (`V9`).
pub fn waiting(goal: &Goal, item: Uuid) -> Vec<Uuid> {
    if !goal.links.iter().any(|link| link.item.id == item) {
        return Vec::new();
    }
    let mut people: Vec<Uuid> = goal
        .pending_access
        .iter()
        .filter(|pending| pending.item_id == item)
        .map(|pending| pending.user_id)
        .collect();
    people.dedup();
    people
}

/// Each counting link's equal share (`D3`): `1 / n` over the `n` that count; pages take none.
pub fn share_of(links: &[GoalLink], item: Uuid) -> Option<f64> {
    let counting = links.iter().filter(|link| link.contributes).count();
    links
        .iter()
        .find(|link| link.item.id == item && link.contributes)
        .map(|_| 1.0 / counting.max(1) as f64)
}

#[cfg(test)]
mod tests;
