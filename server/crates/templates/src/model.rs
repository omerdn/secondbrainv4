//! The template model and the pure parts of making and using one (T7.3.3).
//!
//! A template is the reusable **structure** of an object: a task's subtasks and length, a
//! routine's plan, a goal's length, a tracker's settings, a notebook's page skeleton. What is
//! personal never enters it: entries, completions, members, assignees, tags, links, page
//! contents, dates (only lengths are kept) and team placement.

use chrono::{Days, NaiveDate};
use kernel::AppError;
use kernel::validation::{FieldError, FieldErrorCode, ValidationErrors, max_chars, non_blank};
use routines::counts::CompletionMode;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tracking::{Aggregation, Direction, Period};
use ts_rs::TS;
use uuid::Uuid;

/// The longest title of a template or of a page or subtask inside it.
pub const TITLE_MAX_CHARS: usize = items::TITLE_MAX_CHARS;
/// The longest description of a template.
pub const DESCRIPTION_MAX_CHARS: usize = 2_000;
/// The most subtasks or pages one template keeps.
pub const MAX_PARTS: usize = 100;
/// The longest a task, goal or tracker range may last in a template, in days.
pub const MAX_DAYS: u16 = 3_660;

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
    /// Its owner and their friends (V1).
    Friends,
    /// The public catalog. Only system templates for now; people publish publicly with the
    /// release (ADR-0026).
    Public,
}

impl TemplateVisibility {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Friends => "friends",
            Self::Public => "public",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "private" => Some(Self::Private),
            "friends" => Some(Self::Friends),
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
    /// A friend's, shared with their friends.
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

/// The structure a template keeps, by kind.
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
}

/// A template as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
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
    /// A placeholder for the package or price a template may belong to later (T7.1.x); always
    /// `null` for now.
    pub package: Option<String>,
}

/// `GET /templates` query.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct TemplateQuery {
    #[serde(default)]
    #[ts(optional)]
    pub kind: Option<TemplateKind>,
    /// Matches the title or description, case-insensitively.
    #[serde(default)]
    #[ts(optional)]
    pub q: Option<String>,
}

/// `POST /templates` body: a template from one of the caller's objects.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateTemplateRequest {
    pub item_id: Uuid,
    /// The object's title when absent.
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub description: Option<String>,
    /// Private when absent.
    #[serde(default)]
    #[ts(optional)]
    pub visibility: Option<TemplateVisibility>,
}

/// `PATCH /templates/{id}` body.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UpdateTemplateRequest {
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub visibility: Option<TemplateVisibility>,
}

/// `POST /templates/{id}/use` body.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UseTemplateRequest {
    /// The template's title when absent.
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    /// IANA time zone of the caller; a routine runs in it and "today" is taken in it.
    pub timezone: String,
    /// Today in `timezone` when absent.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub start_date: Option<NaiveDate>,
}

/// What using a template made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct UsedTemplate {
    pub kind: TemplateKind,
    pub item_id: Uuid,
}

pub(crate) fn invalid(field: &str, code: FieldErrorCode, message: &str) -> AppError {
    let mut errors = ValidationErrors::new();
    errors.push(FieldError::new(field, code, message));
    errors.into()
}

/// Checks a title and description; returns them trimmed.
pub(crate) fn check_text(
    title: &str,
    description: Option<&str>,
) -> Result<(String, Option<String>), AppError> {
    let mut errors = ValidationErrors::new();
    let title = title.trim();
    errors.check(non_blank("title", title));
    errors.check(max_chars("title", title, TITLE_MAX_CHARS));
    let description = description.map(str::trim).filter(|d| !d.is_empty());
    if let Some(d) = description {
        errors.check(max_chars("description", d, DESCRIPTION_MAX_CHARS));
    }
    errors
        .into_result()
        .map(|()| (title.to_owned(), description.map(str::to_owned)))
}

/// People choose private or friends; the public catalog is closed to them until the release.
pub(crate) fn check_visibility(visibility: TemplateVisibility) -> Result<(), AppError> {
    if visibility == TemplateVisibility::Public {
        return Err(invalid(
            "visibility",
            FieldErrorCode::Invalid,
            "public publishing is not open yet",
        ));
    }
    Ok(())
}

/// Days from `start` to `end`, when both are set, in order and not too far apart.
#[must_use]
pub fn span_days(start: Option<NaiveDate>, end: Option<NaiveDate>) -> Option<u16> {
    let (start, end) = (start?, end?);
    let days = end.signed_duration_since(start).num_days();
    u16::try_from(days).ok().filter(|d| *d <= MAX_DAYS)
}

/// `start` plus `days`.
#[must_use]
pub fn after(start: NaiveDate, days: u16) -> NaiveDate {
    start
        .checked_add_days(Days::new(u64::from(days)))
        .unwrap_or(NaiveDate::MAX)
}

/// A dated period as a template keeps it.
#[must_use]
pub fn template_period(period: Period) -> TemplatePeriod {
    match period {
        Period::Day => TemplatePeriod::Day,
        Period::Week => TemplatePeriod::Week,
        Period::Month => TemplatePeriod::Month,
        Period::Total => TemplatePeriod::Total,
        Period::Range { start, end } => TemplatePeriod::Range {
            days: span_days(Some(start), Some(end)).unwrap_or(0),
        },
    }
}

/// The dated period of a template's period used on `start`.
#[must_use]
pub fn dated_period(period: TemplatePeriod, start: NaiveDate) -> Period {
    match period {
        TemplatePeriod::Day => Period::Day,
        TemplatePeriod::Week => Period::Week,
        TemplatePeriod::Month => Period::Month,
        TemplatePeriod::Total => Period::Total,
        TemplatePeriod::Range { days } => Period::Range {
            start,
            end: after(start, days),
        },
    }
}

/// Trims titles, drops blank ones and keeps at most [`MAX_PARTS`].
#[must_use]
pub fn clean_titles<I, S>(titles: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    titles
        .into_iter()
        .map(|t| {
            t.as_ref()
                .trim()
                .chars()
                .take(TITLE_MAX_CHARS)
                .collect::<String>()
        })
        .filter(|t| !t.is_empty())
        .take(MAX_PARTS)
        .collect()
}

/// Whether a template matches a gallery query.
#[must_use]
pub fn matches(template: &Template, query: &TemplateQuery) -> bool {
    if query.kind.is_some_and(|kind| kind != template.kind) {
        return false;
    }
    let Some(q) = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) else {
        return true;
    };
    let needle = q.to_lowercase();
    template.title.to_lowercase().contains(&needle)
        || template
            .description
            .as_deref()
            .is_some_and(|d| d.to_lowercase().contains(&needle))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use proptest::prelude::*;

    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn a_span_needs_both_dates_in_order() {
        assert_eq!(
            span_days(Some(day(2026, 1, 1)), Some(day(2026, 1, 8))),
            Some(7)
        );
        assert_eq!(span_days(None, Some(day(2026, 1, 8))), None);
        assert_eq!(
            span_days(Some(day(2026, 1, 8)), Some(day(2026, 1, 1))),
            None
        );
    }

    #[test]
    fn a_range_keeps_its_length_only() {
        let kept = template_period(Period::Range {
            start: day(2026, 3, 1),
            end: day(2026, 3, 31),
        });
        assert_eq!(kept, TemplatePeriod::Range { days: 30 });
        assert_eq!(
            dated_period(kept, day(2027, 1, 10)),
            Period::Range {
                start: day(2027, 1, 10),
                end: day(2027, 2, 9)
            }
        );
    }

    #[test]
    fn titles_are_trimmed_and_blank_ones_dropped() {
        assert_eq!(clean_titles([" a ", "", "  ", "b"]), vec!["a", "b"]);
        assert_eq!(clean_titles(vec!["x"; MAX_PARTS + 5]).len(), MAX_PARTS);
    }

    #[test]
    fn people_cannot_publish_publicly() {
        assert!(check_visibility(TemplateVisibility::Public).is_err());
        assert!(check_visibility(TemplateVisibility::Friends).is_ok());
    }

    #[test]
    fn bodies_round_trip_through_json() {
        let body = TemplateBody::Tracker {
            unit: "km".into(),
            target_value: Decimal::new(105, 1),
            period: TemplatePeriod::Range { days: 3 },
            aggregation: Aggregation::Sum,
            direction: Direction::Increase,
        };
        let json = serde_json::to_value(&body).unwrap();
        assert_eq!(json["kind"], "tracker");
        assert_eq!(json["target_value"], "10.5");
        assert_eq!(serde_json::from_value::<TemplateBody>(json).unwrap(), body);
    }

    proptest! {
        /// A period kept in a template and used again has the same shape and length.
        #[test]
        fn periods_keep_their_length(offset in 0i64..20_000, days in 0u16..=MAX_DAYS, used in 0i64..20_000) {
            let start = day(2000, 1, 1) + chrono::Duration::days(offset);
            let end = after(start, days);
            let kept = template_period(Period::Range { start, end });
            prop_assert_eq!(kept, TemplatePeriod::Range { days });
            let on = day(2000, 1, 1) + chrono::Duration::days(used);
            match dated_period(kept, on) {
                Period::Range { start, end } => {
                    prop_assert_eq!(start, on);
                    prop_assert_eq!(span_days(Some(start), Some(end)), Some(days));
                }
                other => prop_assert!(false, "unexpected {other:?}"),
            }
        }
    }
}
