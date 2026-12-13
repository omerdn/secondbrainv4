//! Goals, their links and progress.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::items::{Item, TeamPlacementRequest};

/// Someone on the goal who waits for the owner of a linked item (D10). Listed only for items the
/// caller can see, so nothing about a hidden item leaks (V9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "GoalPendingAccess")]
pub struct PendingAccess {
    pub user_id: Uuid,
    pub item_id: Uuid,
}

/// A goal running today, with its actual progress and pace (H3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ActiveGoal {
    pub item: Item,
    #[ts(type = "string")]
    pub start_date: NaiveDate,
    #[ts(type = "string")]
    pub end_date: NaiveDate,
    /// 0 to 1 over the whole range.
    pub actual: f64,
    /// Share expected by today, 0 to 1.
    pub expected: f64,
    /// `actual / expected`; 1 is on plan.
    pub pace: f64,
}

/// A goal whose range touches a calendar range (PRD C1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalSpan {
    pub item: Item,
    #[ts(type = "string")]
    pub start_date: NaiveDate,
    #[ts(type = "string")]
    pub end_date: NaiveDate,
}

/// `POST /goals` body. Both dates are required (D1); they are optional here only so a missing
/// one is reported as a field error rather than a malformed body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateGoalRequest {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default)]
    #[ts(type = "string")]
    pub start_date: Option<NaiveDate>,
    #[serde(default)]
    #[ts(type = "string")]
    pub end_date: Option<NaiveDate>,
    /// The team that owns it, with its visibility and people (V12, TK4, T5.1.8); personal
    /// when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// `PATCH /goals/{id}` body: only the dates present change; they can never be cleared (D1). The
/// title and description belong to the item (`PATCH /items/{id}`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateGoalRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub start_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub end_date: Option<NaiveDate>,
}

/// An item linked to a goal as the API returns it. Items the caller cannot see are never
/// listed (V9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalLink {
    pub item: Item,
    /// Whether the item's progress counts towards the goal: false for pages (D2).
    pub contributes: bool,
}

/// A goal as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Goal {
    pub item: Item,
    #[ts(type = "string")]
    pub start_date: NaiveDate,
    #[ts(type = "string")]
    pub end_date: NaiveDate,
    /// When it was marked done by hand (D11); `null` while it is open.
    #[ts(type = "string | null")]
    pub completed_at: Option<DateTime<Utc>>,
    /// Linked items the caller can see, oldest link first.
    pub links: Vec<GoalLink>,
    /// People on the goal who wait for the owner of one of `links` (D10).
    pub pending_access: Vec<PendingAccess>,
}

/// `GET /goals/{id}/progress` query.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct GoalProgressQuery {
    /// The caller's local day; the server's UTC day when absent. At most one day away from it,
    /// so every time zone fits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub today: Option<NaiveDate>,
}

/// One linked item's part of the goal (D6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalItemProgress {
    pub item: Item,
    /// The item's own figures over the goal's range (ARCHITECTURE §7.2).
    pub done: f64,
    pub total: f64,
    pub expected_to_date: f64,
    /// `done / total` and `expected_to_date / total`, 0 to 1.
    pub actual: f64,
    pub expected: f64,
    /// `1 / n` over the `n` items that count, 0 to 1 (D3).
    pub share: f64,
    /// What it adds to the goal's actual: `share × actual`.
    pub contribution: f64,
    /// Nothing to do in the range yet: left out and shown as "not started" (§7.3).
    pub not_started: bool,
}

/// A goal's progress: two indicators (D4) and the breakdown (D6). Only items the caller can see
/// take part (V9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoalProgress {
    #[ts(type = "string")]
    pub today: NaiveDate,
    /// Average actual over the whole range, 0 to 1 ("%30").
    pub actual: f64,
    /// Average share expected by today, 0 to 1.
    pub expected: f64,
    /// `actual / expected`; 1 is on plan ("Planın %95'indesin").
    pub pace: f64,
    /// Linked items that count, oldest link first; pages are left out (D2).
    pub items: Vec<GoalItemProgress>,
}
