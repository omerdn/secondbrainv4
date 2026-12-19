//! The archive, the trash and saved views (T8.7.8, PRD `N4`, `F1`–`F3`).
//!
//! - Archived items and those in the trash come back with one press; an item in the trash is
//!   deleted for good before its 30 days only after the word is typed.
//! - A filter is a set of alternatives per row, the rows narrowing each other. It is kept in one
//!   canonical form, so the same filter reads the same list and a saved view knows when it was
//!   changed.

use chrono::{DateTime, Duration, Utc};
use contracts::items::{DateField, DateFilter, Item, ItemFilter, ListState, SavedView};
use contracts::page::Page;
use uuid::Uuid;

use crate::i18n::{self, Key, Language};
use crate::key;
use crate::state::{Query, Topic};

/// How long an item stays in the trash before it is purged (`N4`).
pub const TRASH_DAYS: i64 = 30;

/// Kinds the filter offers; module kinds are found through their own screens.
pub const KINDS: [&str; 6] = ["task", "routine", "goal", "tracker", "notebook", "page"];

/// Which list the filter reads.
pub const STATES: [ListState; 3] = [ListState::Active, ListState::Archived, ListState::Trash];

/// Task statuses the server writes on the item.
pub const STATUSES: [&str; 2] = ["open", "done"];

/// Ranges a saved view keeps as "the last N days", so it keeps moving.
pub const LAST_DAYS: [u16; 3] = [7, 30, 90];

/// Which date the range is about.
pub const DATE_FIELDS: [DateField; 3] = [
    DateField::Updated,
    DateField::Created,
    DateField::LastTouched,
];

/// How many results are read at first, and how many more each time.
pub const STEP: usize = 50;

/// The server reads at most this many at once.
pub const MOST: usize = 200;

/// The archive or the trash, newest first.
pub fn in_state(state: ListState) -> Query<Vec<Item>> {
    Query::new("/items")
        .param("state", state_word(state))
        .about(Topic::Items)
}

/// What the filter finds: the first `count` of them.
pub fn filtered(filter: &ItemFilter, count: usize) -> Query<Page<Item>> {
    Query::new("/items/filter")
        .param(
            "filter",
            serde_json::to_string(&clean(filter)).unwrap_or_default(),
        )
        .param("limit", count.clamp(1, MOST).to_string())
        .about(Topic::Items)
}

/// The user's saved views, in their order.
pub fn views() -> Query<Vec<SavedView>> {
    Query::new("/saved-views").about(Topic::Views)
}

fn state_word(state: ListState) -> &'static str {
    match state {
        ListState::Active => "active",
        ListState::Archived => "archived",
        ListState::Trash => "trash",
    }
}

/// Whole days left before an item trashed at `deleted_at` is purged, rounded up, so that 1 means
/// "less than a day". Never below zero: the daily purge may run a little late.
pub fn days_left(deleted_at: DateTime<Utc>, now: DateTime<Utc>) -> i64 {
    let left = deleted_at + Duration::days(TRASH_DAYS) - now;
    let seconds = left.num_seconds().max(0);
    (seconds + 86_399) / 86_400
}

/// The word to type before deleting for good.
pub fn purge_word(language: Language) -> &'static str {
    language.text(key!("archive.purgeWord"))
}

/// Whether what was typed allows deleting for good.
pub fn purge_allowed(typed: &str, language: Language) -> bool {
    i18n::same(purge_word(language), typed)
}

/// "Görev", the name of an item's kind; modules are named as modules.
pub fn kind_name(kind: &str, language: Language) -> &'static str {
    let name = if kind.starts_with("module:") {
        "module"
    } else {
        kind
    };
    Key::find(&format!("items.kinds.{name}")).map_or("", |key| language.text(key))
}

/// The name of a list in the filter.
pub fn state_text(state: ListState) -> Key {
    match state {
        ListState::Active => key!("views.states.active"),
        ListState::Archived => key!("views.states.archived"),
        ListState::Trash => key!("views.states.trash"),
    }
}

/// The name of a date in the filter.
pub fn date_field_text(field: DateField) -> Key {
    match field {
        DateField::Updated => key!("views.dateFields.updated"),
        DateField::Created => key!("views.dateFields.created"),
        DateField::LastTouched => key!("views.dateFields.last_touched"),
    }
}

/// The name of a task status in the filter.
pub fn status_text(status: &str) -> Key {
    match status {
        "done" => key!("views.statuses.done"),
        _ => key!("views.statuses.open"),
    }
}

/// `list` with `value` added, or taken out if it was there.
pub fn toggled<T: PartialEq + Clone>(list: Option<&[T]>, value: &T) -> Option<Vec<T>> {
    let mut list = list.map(<[T]>::to_vec).unwrap_or_default();
    if let Some(at) = list.iter().position(|it| it == value) {
        list.remove(at);
    } else {
        list.push(value.clone());
    }
    (!list.is_empty()).then_some(list)
}

/// The range after choosing `days`: choosing the current one again clears it, and the date it is
/// about stays as it was (the last change at first).
pub fn with_last_days(date: Option<DateFilter>, days: u16) -> Option<DateFilter> {
    if date.and_then(|date| date.last_days) == Some(days) {
        return None;
    }
    Some(DateFilter {
        field: date.map_or(DateField::Updated, |date| date.field),
        from: None,
        to: None,
        last_days: Some(days),
    })
}

/// The canonical form: no empty rows, values in order, and no list when it is the active one.
pub fn clean(filter: &ItemFilter) -> ItemFilter {
    fn sorted<T: Ord + Clone>(list: Option<&Vec<T>>) -> Option<Vec<T>> {
        let mut list = list.filter(|list| !list.is_empty())?.clone();
        list.sort();
        list.dedup();
        Some(list)
    }
    ItemFilter {
        tag_ids: sorted(filter.tag_ids.as_ref()),
        kinds: sorted(filter.kinds.as_ref()),
        people: sorted(filter.people.as_ref()),
        team_ids: sorted(filter.team_ids.as_ref()),
        date: filter.date,
        statuses: sorted(filter.statuses.as_ref()),
        state: filter.state.filter(|state| *state != ListState::Active),
        unshared: filter.unshared.filter(|unshared| *unshared),
    }
}

/// Whether two filters show the same.
pub fn same(a: &ItemFilter, b: &ItemFilter) -> bool {
    clean(a) == clean(b)
}

/// Whether the filter shows everything.
pub fn is_empty(filter: &ItemFilter) -> bool {
    clean(filter) == ItemFilter::default()
}

/// What is wrong with a view's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameWrong {
    Empty,
    Taken,
}

impl NameWrong {
    pub fn text(self) -> Key {
        match self {
            Self::Empty => key!("views.nameMissing"),
            Self::Taken => key!("views.nameTaken"),
        }
    }
}

/// The longest name a view may have.
pub const NAME_MOST: usize = 60;

/// The name to save, or what is wrong with it. Names are unique per user, ignoring case.
pub fn to_name(typed: &str, others: &[SavedView]) -> Result<String, NameWrong> {
    let name: String = typed.trim().chars().take(NAME_MOST).collect();
    if name.is_empty() {
        return Err(NameWrong::Empty);
    }
    if others.iter().any(|view| i18n::same(&view.name, &name)) {
        return Err(NameWrong::Taken);
    }
    Ok(name)
}

/// The view with `id`, if it is still there.
pub fn view(views: &[SavedView], id: Uuid) -> Option<&SavedView> {
    views.iter().find(|view| view.id == id)
}

#[cfg(test)]
mod tests;
