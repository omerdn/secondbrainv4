//! Trackers, entries and summaries. Amounts are decimal strings on the wire.

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::items::{Item, TeamPlacementRequest};

macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "snake_case")]
        $(#[$meta])*
        pub enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl $name {
            /// Every value.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The name on the wire and in the database.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            /// The value with this name.
            pub fn parse(value: &str) -> Option<Self> {
                match value {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

text_enum! {
    /// How a period's entries combine into one value (T1).
    #[ts(export, rename = "TrackerAggregation")]
    Aggregation {
        Sum => "sum",
        Count => "count",
        /// The most recent entry.
        Last => "last",
        Max => "max",
    }
}

text_enum! {
    /// Which way is good (T1).
    #[ts(export, rename = "TrackerDirection")]
    Direction {
        /// Should rise to the target (pages of a book).
        Increase => "increase",
        /// Should stay under the target (budget, calories).
        Limit => "limit",
    }
}

text_enum! {
    /// What the tracker belongs to (ARCHITECTURE §5.5).
    #[ts(export, rename = "TrackerOwnerKind")]
    OwnerKind {
        Standalone => "standalone",
        Routine => "routine",
        Module => "module",
    }
}

/// `POST /trackers` body. The target is a decimal string, so it never passes through a float.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateTrackerRequest {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    pub unit: String,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub target_value: Decimal,
    pub period: Period,
    pub aggregation: Aggregation,
    pub direction: Direction,
    /// The team that owns it, with its visibility and people (V12, TK4, T5.1.8); personal
    /// when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// `PATCH /trackers/{id}` body: only the fields present change. The title and description belong
/// to the item (`PATCH /items/{id}`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateTrackerRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unit: Option<String>,
    #[serde(
        default,
        with = "rust_decimal::serde::str_option",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional, type = "string")]
    pub target_value: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub period: Option<Period>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub aggregation: Option<Aggregation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub direction: Option<Direction>,
}

/// A tracker as the API returns it, with its item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "Tracker")]
pub struct TrackerView {
    pub item: Item,
    pub unit: String,
    /// Decimal string without trailing zeros.
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub target_value: Decimal,
    pub period: Period,
    pub aggregation: Aggregation,
    pub direction: Direction,
    pub owner_kind: OwnerKind,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Which stretch of time a target applies to (T1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, rename = "TrackerPeriod")]
pub enum Period {
    Day,
    Week,
    Month,
    /// All entries, with no time limit.
    Total,
    /// A target range; both dates are included.
    Range {
        #[ts(type = "string")]
        start: NaiveDate,
        #[ts(type = "string")]
        end: NaiveDate,
    },
}

impl Period {
    /// The name on the wire and in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Total => "total",
            Self::Range { .. } => "range",
        }
    }

    pub const fn range_start(self) -> Option<NaiveDate> {
        match self {
            Self::Range { start, .. } => Some(start),
            _ => None,
        }
    }

    pub const fn range_end(self) -> Option<NaiveDate> {
        match self {
            Self::Range { end, .. } => Some(end),
            _ => None,
        }
    }

    /// The value with this name.
    pub fn parse(value: &str, start: Option<NaiveDate>, end: Option<NaiveDate>) -> Option<Self> {
        match (value, start, end) {
            ("day", None, None) => Some(Self::Day),
            ("week", None, None) => Some(Self::Week),
            ("month", None, None) => Some(Self::Month),
            ("total", None, None) => Some(Self::Total),
            ("range", Some(start), Some(end)) => Some(Self::Range { start, end }),
            _ => None,
        }
    }
}

/// `POST /trackers/{id}/entries` body. The value is a decimal string, so it never passes through
/// a float.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, rename = "CreateTrackerEntryRequest")]
pub struct CreateEntryRequest {
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub value: Decimal,
    /// Now when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub occurred_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

/// `GET /trackers/{id}/entries` query: local days, both ends included.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ListEntriesQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// An entry as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "TrackerEntry")]
pub struct EntryView {
    pub id: Uuid,
    pub tracker_item_id: Uuid,
    pub user_id: Uuid,
    /// Decimal string without trailing zeros.
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub value: Decimal,
    pub occurred_at: DateTime<Utc>,
    /// The day it counts for, in the time zone of the person who entered it.
    #[ts(type = "string")]
    pub local_date: NaiveDate,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// `GET /trackers/{id}/summary`. Amounts are decimal strings without trailing zeros.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrackerSummary {
    /// The caller's local day the period was chosen for.
    #[ts(type = "string")]
    pub today: NaiveDate,
    /// First day of the period; `null` for a total.
    #[ts(type = "string | null")]
    pub period_start: Option<NaiveDate>,
    /// Last day of the period; `null` for a total.
    #[ts(type = "string | null")]
    pub period_end: Option<NaiveDate>,
    /// The period's value; `null` when a "last" or "highest" tracker has no entry yet.
    #[serde(with = "rust_decimal::serde::str_option")]
    #[ts(type = "string | null")]
    pub value: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub target_value: Decimal,
    /// How much is left up to the target; never negative.
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub remaining: Decimal,
    /// How far the value went past the target; never negative.
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub exceeded_by: Decimal,
    /// A limit tracker that went past its limit (K2).
    pub over_limit: bool,
    /// Each person's value in the period, for a tracker shared with friends (AK5); people
    /// without an entry are left out.
    pub people: Vec<PersonValue>,
}

/// One person's value in a summary's period (AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "TrackerPersonValue")]
pub struct PersonValue {
    pub user_id: Uuid,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub value: Decimal,
}
