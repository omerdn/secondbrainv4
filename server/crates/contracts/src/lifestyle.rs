//! Books, shows, belongings and calorie limits.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::items::{Item, TeamPlacementRequest};
use crate::tracking::{TrackerSummary, TrackerView};

/// `POST /belongings` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateBelongingRequest {
    /// The thing, e.g. "Pasaport".
    pub name: String,
    /// Where it is, e.g. "Yatak odası, çekmece" (1–200 characters).
    pub place: String,
    /// A team's belonging (a shared home); personal when absent (V12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A belonging and its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Belonging {
    pub item: Item,
    /// The item's description; empty if someone cleared it through the item routes.
    pub place: String,
}

impl From<Item> for Belonging {
    fn from(item: Item) -> Self {
        Self {
            place: item.description.clone().unwrap_or_default(),
            item,
        }
    }
}

/// Whether it is a book or a course.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum BookKind {
    Book,
    Course,
}

/// `POST /books` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateBookRequest {
    pub name: String,
    pub kind: BookKind,
    /// The page count of a book or the lesson count of a course (1–100,000).
    pub total: u32,
    /// A team's book; personal when absent (V12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A book or course with everyone's progress (AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Book {
    pub kind: BookKind,
    pub tracker: TrackerView,
    pub progress: TrackerSummary,
}

/// `POST /calories` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateCalorieLimitRequest {
    pub name: String,
    /// kcal a day (1–20,000).
    pub daily_limit: u32,
    /// A team's limit; personal when absent (V12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A calorie limit with today's meals summed (K2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CalorieLimit {
    pub tracker: TrackerView,
    pub today: TrackerSummary,
}

/// Whether it is a series or a film.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShowKind {
    Series,
    Film,
}

/// `POST /series` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateShowRequest {
    pub name: String,
    pub kind: ShowKind,
    /// A series' episode count (1–10,000); not given for a film.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub episodes: Option<u32>,
    /// A team's series; personal when absent (V12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A series or film with everyone's progress (AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Show {
    pub kind: ShowKind,
    pub tracker: TrackerView,
    pub progress: TrackerSummary,
}
