//! The lifestyle modules (T8.7.6, PRD `M3`, `AK5`): series and films, books and courses, calories
//! and belongings. The first three are trackers underneath (ADR-0025): progress is the furthest
//! episode, page or lesson each person reached, a meal is an entry with its name as the note. A
//! belonging's place is its item's description.

use std::collections::HashMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use uuid::Uuid;

use crate::contracts::items::ItemMembers;
use crate::contracts::lifestyle::{Belonging, Book, CalorieLimit, Show};
use crate::contracts::page::Page;
use crate::contracts::tracking::{EntryView, PersonValue};
use crate::i18n::contains;
use crate::state::{Query, Topic};

#[cfg(test)]
mod tests;

pub const SERIES_KIND: &str = "module:series";
pub const FILM_KIND: &str = "module:series-film";
pub const BOOK_KIND: &str = "module:books";
pub const COURSE_KIND: &str = "module:books-course";
pub const CALORIES_KIND: &str = "module:calories";
pub const BELONGING_KIND: &str = "module:belongings";

/// The most episodes a series can have.
pub const MOST_EPISODES: u32 = 10_000;
/// The most pages or lessons.
pub const MOST_PARTS: u32 = 100_000;
/// The highest daily limit, and the most kcal of one meal.
pub const MOST_KCAL: u32 = 20_000;
/// The longest place.
pub const LONGEST_PLACE: usize = 200;

pub fn series() -> Query<Vec<Show>> {
    Query::new("/series")
        .about(Topic::kind(SERIES_KIND))
        .about(Topic::kind(FILM_KIND))
        .about(Topic::Modules)
}

pub fn books() -> Query<Vec<Book>> {
    Query::new("/books")
        .about(Topic::kind(BOOK_KIND))
        .about(Topic::kind(COURSE_KIND))
        .about(Topic::Modules)
}

pub fn calories() -> Query<Vec<CalorieLimit>> {
    Query::new("/calories")
        .about(Topic::kind(CALORIES_KIND))
        .about(Topic::Modules)
}

pub fn belongings() -> Query<Vec<Belonging>> {
    Query::new("/belongings")
        .about(Topic::kind(BELONGING_KIND))
        .about(Topic::Modules)
}

/// The meals of `day` under a calorie limit.
pub fn meals(id: Uuid, day: NaiveDate) -> Query<Page<EntryView>> {
    Query::new(format!("/trackers/{id}/entries"))
        .param("from", day.to_string())
        .param("to", day.to_string())
        .param("limit", "200")
        .about(Topic::Item(id))
}

/// Who shares an item, for their names next to their progress (`AK5`).
pub fn members(id: Uuid) -> Query<ItemMembers> {
    crate::tracker::members(id)
}

/// A whole number from 1 to `most`, as typed.
pub fn whole(typed: &str, most: u32) -> Option<u32> {
    let typed = typed.trim();
    if typed.is_empty() || !typed.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    typed
        .parse()
        .ok()
        .filter(|number| (1..=most).contains(number))
}

/// What is wrong with a new progress item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    Name,
    Total,
}

/// A new series, film, book or course: its name and its number of parts (none for a film).
pub fn progress_item(
    name: &str,
    single: bool,
    total: &str,
    most: u32,
) -> Result<(String, Option<u32>), Wrong> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Wrong::Name);
    }
    if single {
        return Ok((name.to_owned(), None));
    }
    let total = whole(total, most).ok_or(Wrong::Total)?;
    Ok((name.to_owned(), Some(total)))
}

fn part_of(value: Decimal) -> u32 {
    value.trunc().to_u32().unwrap_or_default()
}

/// The furthest part `me` reached, 0 when none.
pub fn my_part(people: &[PersonValue], me: Option<Uuid>) -> u32 {
    people
        .iter()
        .find(|person| Some(person.user_id) == me)
        .map_or(0, |person| part_of(person.value))
}

/// The number of parts.
pub fn total_of(target: Decimal) -> u32 {
    part_of(target)
}

/// The part to record next: one after `me`'s, never past the last one.
pub fn next_part(people: &[PersonValue], target: Decimal, me: Option<Uuid>) -> u32 {
    total_of(target).min(my_part(people, me) + 1)
}

/// How far along, 0 to 1.
pub fn share(part: u32, total: u32) -> f32 {
    if total == 0 {
        return 0.0;
    }
    #[expect(clippy::cast_precision_loss, reason = "a bar's fill")]
    let share = part as f32 / total as f32;
    share.clamp(0.0, 1.0)
}

/// Someone sharing an item and how far they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Along {
    pub user: Uuid,
    /// Their name, `None` for the user and for someone no longer on the item.
    pub name: Option<String>,
    pub you: bool,
    pub part: u32,
}

/// Everyone's progress side by side, the user first, then the furthest (`AK5`). Only when more than
/// one person has progress.
pub fn together(
    people: &[PersonValue],
    me: Option<Uuid>,
    names: &HashMap<Uuid, String>,
) -> Vec<Along> {
    if people.len() < 2 {
        return Vec::new();
    }
    let mut along: Vec<Along> = people
        .iter()
        .map(|person| Along {
            user: person.user_id,
            name: names.get(&person.user_id).cloned(),
            you: Some(person.user_id) == me,
            part: part_of(person.value),
        })
        .collect();
    along.sort_by(|a, b| b.you.cmp(&a.you).then(b.part.cmp(&a.part)));
    along
}

/// The names of those who share an item.
pub fn names(members: Option<&ItemMembers>) -> HashMap<Uuid, String> {
    members
        .into_iter()
        .flat_map(|members| members.members.iter())
        .map(|member| (member.user_id, member.display_name.clone()))
        .collect()
}

/// What is wrong with a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceWrong {
    Required,
    Long,
}

/// A place to save.
pub fn place(typed: &str) -> Result<String, PlaceWrong> {
    let place = typed.trim();
    if place.is_empty() {
        return Err(PlaceWrong::Required);
    }
    if place.chars().count() > LONGEST_PLACE {
        return Err(PlaceWrong::Long);
    }
    Ok(place.to_owned())
}

/// Belongings grouped by place, in the server's order (by place, then name); a place is the same
/// whatever its case.
pub fn by_place<'a>(belongings: &[&'a Belonging]) -> Vec<(String, Vec<&'a Belonging>)> {
    let mut groups: Vec<(String, Vec<&Belonging>)> = Vec::new();
    for belonging in belongings {
        match groups.last_mut() {
            Some((place, things)) if same_place(place, &belonging.place) => {
                things.push(belonging);
            }
            _ => groups.push((belonging.place.clone(), vec![belonging])),
        }
    }
    groups
}

/// The belongings whose name or place contains `query`, whatever the case.
pub fn matching<'a>(belongings: &'a [Belonging], query: &str) -> Vec<&'a Belonging> {
    belongings
        .iter()
        .filter(|belonging| {
            contains(&belonging.item.title, query) || contains(&belonging.place, query)
        })
        .collect()
}

/// The places already used, each once, for quick picking.
pub fn places(belongings: &[Belonging]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for belonging in belongings {
        let place = &belonging.place;
        if !place.is_empty() && !seen.iter().any(|known| same_place(known, place)) {
            seen.push(place.clone());
        }
    }
    seen
}

/// Whether two places are the same, whatever the case.
fn same_place(one: &str, other: &str) -> bool {
    contains(one, other) && contains(other, one)
}
