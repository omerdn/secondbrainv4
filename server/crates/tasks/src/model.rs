//! Task DTOs, validation and the pure rules of G2 and G4.

use chrono::NaiveDate;
use items::TITLE_MAX_CHARS;
use kernel::validation::{max_chars, non_blank};
use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use uuid::Uuid;

pub use contracts::tasks::{
    CreateSubtaskRequest, CreateTaskRequest, SubtaskView, TaskView, UpdateSubtaskRequest,
    UpdateTaskRequest,
};

/// Most subtasks one task may have.
pub const SUBTASK_LIMIT: usize = 200;

/// A task's item status while a subtask is open (F1, T3.0.3).
pub const STATUS_OPEN: &str = "open";
/// A task's item status once every subtask is done (G3).
pub const STATUS_DONE: &str = "done";

/// The subtasks a new task starts with (G2): the given ones, trimmed. [`CreateTaskRequest`]
/// is checked first, so there is at least one.
#[must_use]
pub fn subtask_titles(subtasks: Option<&[CreateSubtaskRequest]>) -> Vec<String> {
    subtasks
        .unwrap_or_default()
        .iter()
        .map(|s| s.title.trim().to_owned())
        .collect()
}

/// Whether `actor` may mark a subtask done or undone (G4): anyone with EDIT when nobody is
/// assigned; otherwise one of the assignees, or someone who manages the task.
#[must_use]
pub fn may_mark(actor: Uuid, assignees: &[Uuid], can_manage: bool) -> bool {
    assignees.is_empty() || assignees.contains(&actor) || can_manage
}

pub(crate) fn check_subtask_title(errors: &mut ValidationErrors, field: &str, title: &str) {
    errors.check(non_blank(field, title));
    errors.check(max_chars(field, title, TITLE_MAX_CHARS));
}

pub(crate) fn check_dates(
    start: Option<NaiveDate>,
    due: Option<NaiveDate>,
) -> Result<(), AppError> {
    let mut errors = ValidationErrors::new();
    if let (Some(start), Some(due)) = (start, due)
        && start > due
    {
        errors.push(FieldError::new(
            "due_date",
            FieldErrorCode::Invalid,
            "must not be before the start date",
        ));
    }
    errors.into_result()
}

pub(crate) fn check_create(request: &CreateTaskRequest) -> Result<(), AppError> {
    check_dates(request.start_date, request.due_date)?;
    let mut errors = ValidationErrors::new();
    let subtasks = request.subtasks.as_deref().unwrap_or_default();
    if subtasks.is_empty() {
        // G2 (2026-12-06): a task is created with its subtasks; none is made from the title.
        errors.push(FieldError::new(
            "subtasks",
            FieldErrorCode::Required,
            "add at least one subtask",
        ));
    }
    if subtasks.len() > SUBTASK_LIMIT {
        errors.push(FieldError::new(
            "subtasks",
            FieldErrorCode::OutOfRange,
            format!("at most {SUBTASK_LIMIT} subtasks"),
        ));
    }
    for subtask in subtasks {
        check_subtask_title(&mut errors, "subtasks", subtask.title.trim());
    }
    errors.into_result()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
    }

    fn sub(title: &str) -> CreateSubtaskRequest {
        CreateSubtaskRequest {
            title: title.into(),
        }
    }

    fn request(subtasks: Option<Vec<CreateSubtaskRequest>>) -> CreateTaskRequest {
        CreateTaskRequest {
            title: "Write".into(),
            description: None,
            start_date: None,
            due_date: None,
            subtasks,
            team: None,
        }
    }

    #[test]
    fn g2_a_task_is_not_created_without_subtasks() {
        for none in [None, Some(vec![])] {
            let Err(AppError::Validation(errors)) = check_create(&request(none)) else {
                panic!("a task without subtasks must be rejected");
            };
            assert_eq!(errors.errors()[0].field, "subtasks");
            assert_eq!(errors.errors()[0].code, FieldErrorCode::Required);
        }
        assert!(check_create(&request(Some(vec![sub("a")]))).is_ok());
        assert_eq!(subtask_titles(Some(&[sub(" a "), sub("b")])), ["a", "b"]);
    }

    #[test]
    fn g4_who_may_mark() {
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        assert!(may_mark(a, &[], false));
        assert!(may_mark(a, &[b, a], false));
        assert!(!may_mark(a, &[b], false));
        assert!(may_mark(a, &[b], true));
    }

    #[test]
    fn dates_must_be_in_order() {
        assert!(check_dates(Some(day(1)), Some(day(1))).is_ok());
        assert!(check_dates(None, Some(day(1))).is_ok());
        assert!(check_dates(Some(day(2)), Some(day(1))).is_err());
    }

    #[test]
    fn update_tells_null_from_absent() {
        let absent: UpdateTaskRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.due_date, None);
        let cleared: UpdateTaskRequest = serde_json::from_str(r#"{"due_date":null}"#).unwrap();
        assert_eq!(cleared.due_date, Some(None));
        let set: UpdateTaskRequest = serde_json::from_str(r#"{"due_date":"2026-11-02"}"#).unwrap();
        assert_eq!(set.due_date, Some(Some(day(2))));
    }
}

/// Someone assigned another person to a subtask (BL2, T4.3.7); published in the assignment's
/// transaction. Self-assignment publishes nothing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SubtaskAssigned {
    pub task_id: Uuid,
    pub subtask_id: Uuid,
    pub subtask_title: String,
    pub assigned_by: Uuid,
    pub user_id: Uuid,
}

impl kernel::DomainEvent for SubtaskAssigned {
    const EVENT_TYPE: &'static str = "task.subtask_assigned";
}
