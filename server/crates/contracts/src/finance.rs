//! Budget categories and subscriptions. Amounts are decimal strings on the wire.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::items::{Item, TeamPlacementRequest};
use crate::tracking::{TrackerSummary, TrackerView};

/// `POST /budget/categories` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateBudgetCategoryRequest {
    pub name: String,
    /// Decimal string, in [`BUDGET_UNIT`].
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub monthly_limit: Decimal,
    /// A team's budget; personal when absent (V12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A category with this month's spending (K2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BudgetCategory {
    pub tracker: TrackerView,
    pub month: TrackerSummary,
}

/// `GET /budget`: the caller's visible categories and this month's totals (K2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BudgetOverview {
    pub categories: Vec<BudgetCategory>,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub total_limit: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub total_spent: Decimal,
    /// What is left of the total limit; never negative.
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub total_remaining: Decimal,
    /// Categories past their limit.
    pub over_limit: u32,
}

/// How often a subscription renews.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "SubscriptionEvery")]
pub enum Every {
    Month,
    Year,
}

impl Every {
    /// The name on the wire and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    /// The value with this name.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "month" => Some(Self::Month),
            "year" => Some(Self::Year),
            _ => None,
        }
    }
}

/// `POST /budget/subscriptions` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateSubscriptionRequest {
    pub name: String,
    /// The fee, a decimal string in TL.
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub amount: Decimal,
    pub every: Every,
    /// The first renewal day; later ones follow it (`YYYY-MM-DD`).
    #[ts(type = "string")]
    pub first_renewal: NaiveDate,
    /// The budget category the fee is written to.
    pub category_id: Uuid,
    /// Days before a renewal to remind (0–30, 0 is the day itself); no reminder when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remind_days: Option<u8>,
    /// A team's subscription; personal when absent (V12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A subscription with its next renewal, in the caller's calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Subscription {
    pub item: Item,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub amount: Decimal,
    pub every: Every,
    #[ts(type = "string")]
    pub first_renewal: NaiveDate,
    #[ts(type = "string | null")]
    pub next_renewal: Option<NaiveDate>,
    pub category_id: Uuid,
    pub remind_days: Option<u8>,
}
