//! How a shared routine is completed, its turns and swaps (PRD `R5`, `R5a`, `R6`, T8.5.4), and the
//! trackers a routine writes to (`R14`).

use chrono::NaiveDate;
use uuid::Uuid;

use super::Completion;
use crate::contracts::items::{Item, ItemFilter, Owner};
use crate::contracts::page::Page;
use crate::contracts::routines::{
    CompletionMode, LinkedTracker, RotationView, RoutineRotation, TrackerAmount,
    UpdateRoutineRequest,
};
use crate::i18n::parse_decimal;
use crate::state::{Query, Topic};

/// Upcoming turns shown.
pub const TURNS_SHOWN: usize = 8;

/// The choices of "Tamamlanma", in order.
pub const COMPLETIONS: [Completion; 3] =
    [Completion::Pool, Completion::Individual, Completion::Turns];

/// How turns pass on, in order.
pub const ROTATIONS: [RoutineRotation; 2] =
    [RoutineRotation::EveryOccurrence, RoutineRotation::Weekly];

/// Who is responsible for the next four weeks; only a routine with turns has it.
pub fn rotation(id: Uuid) -> Query<RotationView> {
    Query::new(format!("/routines/{id}/rotation")).about(Topic::Item(id))
}

/// Chooses how a day is completed. Turns exist only in a shared pool; leaving them ends the
/// rotation (`R6`).
pub fn choose(completion: Completion) -> UpdateRoutineRequest {
    let (mode, rotation) = match completion {
        Completion::Pool => (CompletionMode::Pool, None),
        Completion::Individual => (CompletionMode::Individual, None),
        Completion::Turns => (CompletionMode::Pool, Some(RoutineRotation::EveryOccurrence)),
    };
    UpdateRoutineRequest {
        completion_mode: Some(mode),
        rotation: Some(rotation),
        ..UpdateRoutineRequest::default()
    }
}

/// The turn order with the person at `index` one place earlier.
pub fn moved_up(order: &[Uuid], index: usize) -> Option<Vec<Uuid>> {
    let before = index.checked_sub(1)?;
    let mut order = order.to_vec();
    if index >= order.len() {
        return None;
    }
    order.swap(before, index);
    Some(order)
}

/// Picks `date` for a swap, or lets it go; a third one pushes out the first.
pub fn pick_turn(picked: &mut Vec<NaiveDate>, date: NaiveDate) {
    super::form::toggle(picked, date);
    if picked.len() > 2 {
        picked.remove(0);
    }
}

// ---- Linked trackers (`R14`) ----

/// The trackers each completion may write to.
pub fn linked(id: Uuid) -> Query<Vec<LinkedTracker>> {
    Query::new(format!("/routines/{id}/trackers")).about(Topic::Item(id))
}

/// The user's trackers, to choose from.
pub fn trackers() -> Query<Page<Item>> {
    let filter = ItemFilter {
        kinds: Some(vec!["tracker".to_owned()]),
        ..ItemFilter::default()
    };
    Query::new("/items/filter")
        .param("filter", serde_json::to_string(&filter).unwrap_or_default())
        .param("limit", "200")
        .about(Topic::kind("tracker"))
}

/// Whether `me` owns `item` personally: only such routines and trackers can be linked. The server
/// checks that their members are the same too.
pub fn owns(item: &Item, me: Uuid) -> bool {
    matches!(item.owner, Owner::User { user_id } if user_id == me)
}

/// The trackers offered to link.
pub fn own_trackers(items: &[Item], me: Uuid) -> Vec<&Item> {
    items
        .iter()
        .filter(|item| super::is_live(item) && owns(item, me))
        .collect()
}

/// The amounts typed for each tracker; an empty one records nothing. Otherwise the places of those
/// that are no number.
pub fn amounts(typed: &[(Uuid, String)]) -> Result<Vec<TrackerAmount>, Vec<usize>> {
    let mut amounts = Vec::new();
    let mut wrong = Vec::new();
    for (index, (tracker_id, text)) in typed.iter().enumerate() {
        if text.trim().is_empty() {
            continue;
        }
        match parse_decimal(text).and_then(|text| text.parse().ok()) {
            Some(value) => amounts.push(TrackerAmount {
                tracker_id: *tracker_id,
                value,
            }),
            None => wrong.push(index),
        }
    }
    if wrong.is_empty() {
        Ok(amounts)
    } else {
        Err(wrong)
    }
}

#[cfg(test)]
mod tests;
