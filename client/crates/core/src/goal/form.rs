//! The new goal wizard (T8.5.6, PRD `D1`, `D8`, `UX11`): its name, its dates, then the user's own
//! tasks, routines and trackers to link, and the review. What each step checks and what the
//! server hears are here.
//!
//! A new goal is personal and has only its owner on it, so only objects nobody else sees link
//! without a refusal (`D8` K1); the lists offer only those. Each is linked after the goal is made;
//! one that fails leaves the goal as it is.

use chrono::NaiveDate;
use uuid::Uuid;

use super::{DatesProblem, dates_problem};
use crate::contracts::goals::CreateGoalRequest;
use crate::contracts::items::{Item, ItemFilter};
use crate::contracts::page::Page;
use crate::state::{Query, Topic};

/// The kinds a new goal takes, each in its own step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PickKind {
    Task,
    Routine,
    Tracker,
}

impl PickKind {
    pub const ALL: [Self; 3] = [Self::Task, Self::Routine, Self::Tracker];

    /// As in `Item::kind`.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Routine => "routine",
            Self::Tracker => "tracker",
        }
    }
}

/// The steps of the wizard, in order; the last is the review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Text,
    Dates,
    Pick(PickKind),
    Review,
}

impl Step {
    pub const ALL: [Self; 6] = [
        Self::Text,
        Self::Dates,
        Self::Pick(PickKind::Task),
        Self::Pick(PickKind::Routine),
        Self::Pick(PickKind::Tracker),
        Self::Review,
    ];

    pub fn at(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|step| *step == self)
            .unwrap_or_default()
    }
}

/// What is wrong, said next to its field (`UX2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    NoTitle,
    Dates(DatesProblem),
}

impl Problem {
    /// The step whose field it is.
    pub fn step(self) -> Step {
        match self {
            Self::NoTitle => Step::Text,
            Self::Dates(_) => Step::Dates,
        }
    }
}

/// What the wizard holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub description: String,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    /// The chosen objects, in the order they were chosen.
    pub picks: Vec<(PickKind, Uuid, String)>,
}

impl Draft {
    /// A new goal starts today.
    pub fn new(today: NaiveDate) -> Self {
        Self {
            start: Some(today),
            ..Self::default()
        }
    }

    /// Chooses `item`, or leaves it out again if it was chosen.
    pub fn toggle(&mut self, kind: PickKind, item: &Item) {
        if let Some(at) = self.picks.iter().position(|(_, id, _)| *id == item.id) {
            self.picks.remove(at);
        } else {
            self.picks.push((kind, item.id, item.title.clone()));
        }
    }

    pub fn is_picked(&self, item: Uuid) -> bool {
        self.picks.iter().any(|(_, id, _)| *id == item)
    }

    /// The titles chosen in one step.
    pub fn picked(&self, kind: PickKind) -> Vec<&str> {
        self.picks
            .iter()
            .filter(|(of, _, _)| *of == kind)
            .map(|(_, _, title)| title.as_str())
            .collect()
    }

    /// What is wrong with `step`; on the review, with everything.
    pub fn check(&self, step: Step) -> Vec<Problem> {
        let text = self.title.trim().is_empty().then_some(Problem::NoTitle);
        let dates = dates_problem(self.start, self.end).map(Problem::Dates);
        match step {
            Step::Text => text.into_iter().collect(),
            Step::Dates => dates.into_iter().collect(),
            Step::Pick(_) => Vec::new(),
            Step::Review => text.into_iter().chain(dates).collect(),
        }
    }

    /// What `POST /goals` sends; only once [`Draft::check`] finds nothing on the review.
    pub fn request(&self) -> CreateGoalRequest {
        let description = self.description.trim();
        CreateGoalRequest {
            title: self.title.trim().to_owned(),
            description: (!description.is_empty()).then(|| description.to_owned()),
            start_date: self.start,
            end_date: self.end,
            team: None,
        }
    }

    /// The objects to link, once each, in the order of the steps.
    pub fn links(&self) -> Vec<Uuid> {
        PickKind::ALL
            .iter()
            .flat_map(|kind| {
                self.picks
                    .iter()
                    .filter(move |(of, _, _)| of == kind)
                    .map(|(_, id, _)| *id)
            })
            .collect()
    }
}

/// The user's objects of `kind` that nobody else sees: what a new personal goal may take
/// (`D8` K1).
pub fn offered(kind: PickKind) -> Query<Page<Item>> {
    let filter = ItemFilter {
        kinds: Some(vec![kind.kind().to_owned()]),
        unshared: Some(true),
        ..ItemFilter::default()
    };
    Query::new("/items/filter")
        .param("filter", serde_json::to_string(&filter).unwrap_or_default())
        .param("limit", "200")
        .about(Topic::kind(kind.kind()))
}

/// The objects of a step that match `search`, not in the trash.
pub fn matching<'a>(items: &'a [Item], search: &str) -> Vec<&'a Item> {
    let needle = search.trim().to_lowercase();
    items
        .iter()
        .filter(|item| item.deleted_at.is_none())
        .filter(|item| needle.is_empty() || item.title.to_lowercase().contains(&needle))
        .collect()
}
