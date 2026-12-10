//! The template model and the pure parts of making and using one (T7.3.3, T7.7.44).
//!
//! Templates are goal templates only (ŞB1): the reusable **structure** of a goal and what is
//! linked to it (ŞB2): tasks with their subtasks, routines' plans, trackers' settings and page
//! skeletons, with dates kept as days from the goal's start. What is personal never enters it:
//! entries, completions, members, assignees, tags, descriptions of linked objects, page
//! contents and team placement.
//!
//! Templates of other kinds saved before ŞB1 stay stored as they were and read as a goal
//! template that carries that one object ([`as_goal`]).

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
/// How long the goal of a template saved before ŞB1 lasts when its object had no length.
pub const LEGACY_GOAL_DAYS: u16 = 29;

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
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Friends => "friends",
            Self::Selected => "selected",
            Self::Public => "public",
        }
    }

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

impl TemplateBody {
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

/// A template body as a goal template (ŞB1): a goal body as it is; one saved before ŞB1 as a
/// goal named `title` that carries the one object it described, from the goal's first day.
#[must_use]
pub fn as_goal(body: TemplateBody, title: &str) -> TemplateBody {
    let title = title.to_owned();
    match body {
        goal @ TemplateBody::Goal { .. } => goal,
        TemplateBody::Task {
            subtasks,
            duration_days,
        } => TemplateBody::Goal {
            tasks: vec![TemplateTask {
                title,
                subtasks,
                start_day: duration_days.map(|_| 0),
                due_day: duration_days,
            }],
            duration_days: duration_days.unwrap_or(LEGACY_GOAL_DAYS),
            routines: Vec::new(),
            trackers: Vec::new(),
            pages: Vec::new(),
        },
        TemplateBody::Routine {
            rrule,
            daily_target,
            reminder_times,
            completion_mode,
        } => TemplateBody::Goal {
            routines: vec![TemplateRoutine {
                title,
                rrule,
                daily_target,
                reminder_times,
                completion_mode,
                start_day: 0,
            }],
            duration_days: LEGACY_GOAL_DAYS,
            tasks: Vec::new(),
            trackers: Vec::new(),
            pages: Vec::new(),
        },
        TemplateBody::Tracker {
            unit,
            target_value,
            period,
            aggregation,
            direction,
        } => {
            let days = match period {
                TemplatePeriod::Range { days } => days,
                _ => LEGACY_GOAL_DAYS,
            };
            TemplateBody::Goal {
                trackers: vec![TemplateTracker {
                    title,
                    unit,
                    target_value,
                    period,
                    aggregation,
                    direction,
                    start_day: 0,
                }],
                duration_days: days,
                tasks: Vec::new(),
                routines: Vec::new(),
                pages: Vec::new(),
            }
        }
        TemplateBody::Notebook { pages } => TemplateBody::Goal {
            pages,
            duration_days: LEGACY_GOAL_DAYS,
            tasks: Vec::new(),
            routines: Vec::new(),
            trackers: Vec::new(),
        },
    }
}

/// Days from the goal's `start` to `date`, within `0..=MAX_DAYS`: what came before the goal
/// starts with it.
#[must_use]
pub fn day_of(start: NaiveDate, date: NaiveDate) -> u16 {
    let days = date.signed_duration_since(start).num_days().max(0);
    u16::try_from(days).unwrap_or(MAX_DAYS).min(MAX_DAYS)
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
    /// The friends it is shared with when [`TemplateVisibility::Selected`]; only its owner sees
    /// them, others get an empty list.
    pub shared_with: Vec<Uuid>,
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

/// The most friends one template is shared with by name.
pub const MAX_SHARED_WITH: usize = 200;

/// `POST /templates` body: a template from one of the caller's goals.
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
    /// The friends for [`TemplateVisibility::Selected`].
    #[serde(default)]
    #[ts(optional)]
    pub shared_with: Option<Vec<Uuid>>,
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
    /// The friends for [`TemplateVisibility::Selected`]; replaces the list.
    #[serde(default)]
    #[ts(optional)]
    pub shared_with: Option<Vec<Uuid>>,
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
    fn a_template_saved_before_sb1_reads_as_a_goal_that_carries_its_object() {
        let task = as_goal(
            TemplateBody::Task {
                subtasks: vec!["a".into()],
                duration_days: Some(7),
            },
            "Taşınma",
        );
        let TemplateBody::Goal {
            duration_days,
            tasks,
            routines,
            trackers,
            pages,
        } = task
        else {
            panic!("not a goal");
        };
        assert_eq!(duration_days, 7);
        assert_eq!(
            tasks,
            vec![TemplateTask {
                title: "Taşınma".into(),
                subtasks: vec!["a".into()],
                start_day: Some(0),
                due_day: Some(7),
            }]
        );
        assert!(routines.is_empty() && trackers.is_empty() && pages.is_empty());
        let notebook = as_goal(
            TemplateBody::Notebook {
                pages: vec!["Amaç".into()],
            },
            "Proje",
        );
        assert!(matches!(
            notebook,
            TemplateBody::Goal { duration_days: LEGACY_GOAL_DAYS, ref pages, .. } if pages == &["Amaç"]
        ));
        let goal = TemplateBody::goal(10);
        assert_eq!(as_goal(goal.clone(), "x"), goal);
    }

    #[test]
    fn an_old_goal_body_reads_with_nothing_linked() {
        let old: TemplateBody =
            serde_json::from_value(serde_json::json!({"kind": "goal", "duration_days": 29}))
                .unwrap();
        assert_eq!(old, TemplateBody::goal(29));
    }

    #[test]
    fn days_count_from_the_goal_start_and_never_before_it() {
        assert_eq!(day_of(day(2026, 1, 1), day(2026, 1, 8)), 7);
        assert_eq!(day_of(day(2026, 1, 8), day(2026, 1, 1)), 0);
        assert_eq!(day_of(day(2000, 1, 1), day(2100, 1, 1)), MAX_DAYS);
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
