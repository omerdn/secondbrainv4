//! Templates of items and what they make.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::routines::CompletionMode;
use crate::tracking::{Aggregation, Direction};

/// What kind of object a template makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TemplateKind {
    Task,
    Routine,
    Goal,
    Tracker,
    Notebook,
}

impl TemplateKind {
    /// The kind as stored and as the item kind it makes.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Routine => "routine",
            Self::Goal => "goal",
            Self::Tracker => "tracker",
            Self::Notebook => "notebook",
        }
    }

    /// The kind of an item kind; `None` for kinds that cannot become a template (pages, add-on
    /// module objects).
    #[must_use]
    pub fn of_item(kind: &str) -> Option<Self> {
        match kind {
            "task" => Some(Self::Task),
            "routine" => Some(Self::Routine),
            "goal" => Some(Self::Goal),
            "tracker" => Some(Self::Tracker),
            "notebook" => Some(Self::Notebook),
            _ => None,
        }
    }
}

/// Who sees a template in the gallery.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TemplateVisibility {
    /// Only its owner.
    #[default]
    Private,
    /// Its owner and all their friends (V1).
    Friends,
    /// Its owner and the friends they chose (ŞB3, V1).
    Selected,
    /// The public catalog. Only system templates for now; people publish publicly with the
    /// release (ADR-0026).
    Public,
}

impl TemplateVisibility {
    /// The name on the wire and in the database.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Friends => "friends",
            Self::Selected => "selected",
            Self::Public => "public",
        }
    }

    /// The value with this name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "private" => Some(Self::Private),
            "friends" => Some(Self::Friends),
            "selected" => Some(Self::Selected),
            "public" => Some(Self::Public),
            _ => None,
        }
    }
}

/// Where a template in the gallery comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TemplateSource {
    /// Shipped with the app; the public catalog.
    System,
    /// The caller's own.
    Mine,
    /// A friend's, shared with the caller (all friends or chosen ones).
    Friend,
}

/// A tracker's period without dates: a range becomes its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum TemplatePeriod {
    Day,
    Week,
    Month,
    Total,
    /// A range of this many days from the day it is used.
    Range {
        days: u16,
    },
}

/// A task a goal template carries (ŞB2): its subtasks and its dates as days from the goal's
/// start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TemplateTask {
    pub title: String,
    pub subtasks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_day: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub due_day: Option<u16>,
}

/// A routine a goal template carries: its plan, starting this many days into the goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TemplateRoutine {
    pub title: String,
    /// One RRULE per line (R2).
    pub rrule: String,
    pub daily_target: i32,
    /// `HH:MM` local times.
    pub reminder_times: Vec<String>,
    pub completion_mode: CompletionMode,
    pub start_day: u16,
}

/// A tracker a goal template carries; a range period starts this many days into the goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TemplateTracker {
    pub title: String,
    pub unit: String,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub target_value: Decimal,
    pub period: TemplatePeriod,
    pub aggregation: Aggregation,
    pub direction: Direction,
    pub start_day: u16,
}

/// The structure a template keeps, by kind. New templates are always [`TemplateBody::Goal`]
/// (ŞB1); the other kinds are read from templates saved before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum TemplateBody {
    Task {
        /// Subtask titles in order.
        subtasks: Vec<String>,
        /// Days from start to due; `None` when the task had no both dates.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_days: Option<u16>,
    },
    Routine {
        /// One RRULE per line (R2).
        rrule: String,
        daily_target: i32,
        /// `HH:MM` local times.
        reminder_times: Vec<String>,
        completion_mode: CompletionMode,
    },
    Goal {
        /// Days from start to end.
        duration_days: u16,
        /// Linked tasks, routines, trackers and pages (ŞB2); empty in templates saved before.
        #[serde(default)]
        tasks: Vec<TemplateTask>,
        #[serde(default)]
        routines: Vec<TemplateRoutine>,
        #[serde(default)]
        trackers: Vec<TemplateTracker>,
        /// Titles of pages linked to the goal; they start empty.
        #[serde(default)]
        pages: Vec<String>,
    },
    Tracker {
        unit: String,
        #[serde(with = "rust_decimal::serde::str")]
        #[ts(type = "string")]
        target_value: Decimal,
        period: TemplatePeriod,
        aggregation: Aggregation,
        direction: Direction,
    },
    Notebook {
        /// Page titles in order; pages start empty.
        pages: Vec<String>,
    },
}

impl TemplateBody {
    /// What it is about.
    #[must_use]
    pub const fn kind(&self) -> TemplateKind {
        match self {
            Self::Task { .. } => TemplateKind::Task,
            Self::Routine { .. } => TemplateKind::Routine,
            Self::Goal { .. } => TemplateKind::Goal,
            Self::Tracker { .. } => TemplateKind::Tracker,
            Self::Notebook { .. } => TemplateKind::Notebook,
        }
    }

    /// A goal of `duration_days` with nothing linked.
    #[must_use]
    pub const fn goal(duration_days: u16) -> Self {
        Self::Goal {
            duration_days,
            tasks: Vec::new(),
            routines: Vec::new(),
            trackers: Vec::new(),
            pages: Vec::new(),
        }
    }
}

/// A template as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Template {
    pub id: Uuid,
    pub kind: TemplateKind,
    pub title: String,
    pub description: Option<String>,
    pub body: TemplateBody,
    pub visibility: TemplateVisibility,
    pub source: TemplateSource,
    /// The friend's display name for [`TemplateSource::Friend`].
    pub author: Option<String>,
    /// The friends it is shared with when [`TemplateVisibility::Selected`]; only its owner sees
    /// them, others get an empty list.
    pub shared_with: Vec<Uuid>,
    /// A placeholder for the package or price a template may belong to later (T7.1.x); always
    /// `null` for now.
    pub package: Option<String>,
}

/// `GET /templates` query.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TemplateQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<TemplateKind>,
    /// Matches the title or description, case-insensitively.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub q: Option<String>,
}

/// `POST /templates` body: a template from one of the caller's goals.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateTemplateRequest {
    pub item_id: Uuid,
    /// The object's title when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// Private when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub visibility: Option<TemplateVisibility>,
    /// The friends for [`TemplateVisibility::Selected`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shared_with: Option<Vec<Uuid>>,
}

/// `PATCH /templates/{id}` body.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UpdateTemplateRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub visibility: Option<TemplateVisibility>,
    /// The friends for [`TemplateVisibility::Selected`]; replaces the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shared_with: Option<Vec<Uuid>>,
}

/// `POST /templates/{id}/use` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UseTemplateRequest {
    /// The template's title when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// IANA time zone of the caller; a routine runs in it and "today" is taken in it.
    pub timezone: String,
    /// Today in `timezone` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub start_date: Option<NaiveDate>,
}

/// What using a template made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UsedTemplate {
    pub kind: TemplateKind,
    pub item_id: Uuid,
}
