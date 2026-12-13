//! Tasks, subtasks and the board.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::items::{Item, ItemLink, Tag, TeamPlacementRequest};

/// `POST /board/columns` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateBoardColumnRequest {
    pub name: String,
}

/// `PATCH /board/columns/{id}` body: only the fields present change.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateBoardColumnRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// Moves the column right after this one. The inbox stays first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after_column_id: Option<Uuid>,
    /// A `#rrggbb` color for the column (G6a); an empty string removes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<String>,
}

/// `PUT /board/tasks/{task_id}` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MoveBoardTaskRequest {
    pub column_id: Uuid,
    /// The card to land after; the top of the column when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after_task_id: Option<Uuid>,
}

/// A task on the caller's board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BoardCard {
    pub task_id: Uuid,
    pub title: String,
    #[ts(type = "string | null")]
    pub start_date: Option<NaiveDate>,
    #[ts(type = "string | null")]
    pub due_date: Option<NaiveDate>,
    pub subtasks_done: i32,
    pub subtasks_total: i32,
}

/// A column with its cards, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BoardColumn {
    pub id: Uuid,
    pub name: String,
    /// New tasks land here (G6). It is always first and cannot be deleted.
    pub is_inbox: bool,
    /// `#rrggbb`, or none (G6a).
    pub color: Option<String>,
    pub cards: Vec<BoardCard>,
}

/// The caller's board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Board {
    pub columns: Vec<BoardColumn>,
}

/// An unfinished task with a due date (H2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DueTask {
    pub item: Item,
    #[ts(type = "string")]
    pub due_date: NaiveDate,
    #[ts(type = "number")]
    pub done: i64,
    #[ts(type = "number")]
    pub total: i64,
}

/// A task with a date in a calendar range (PRD C1): it starts, ends or runs through it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DatedTask {
    pub item: Item,
    #[ts(type = "string | null")]
    pub start_date: Option<NaiveDate>,
    #[ts(type = "string | null")]
    pub due_date: Option<NaiveDate>,
    /// Every subtask is done (A1).
    pub done: bool,
}

/// `POST /tasks` body. A task is created with at least one subtask (G2).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateTaskRequest {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub start_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub due_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subtasks: Option<Vec<CreateSubtaskRequest>>,
    /// The team that owns it, with its visibility and people (V12, TK4, T5.1.8); personal
    /// when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// `POST /tasks/{id}/subtasks` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateSubtaskRequest {
    pub title: String,
}

/// `PATCH /tasks/{id}/subtasks/{subtask_id}` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateSubtaskRequest {
    pub title: String,
}

/// `PATCH /tasks/{id}` body: only the fields present change, and `null` clears a date. The title
/// and description belong to the item (`PATCH /items/{id}`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateTaskRequest {
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional, type = "string | null")]
    pub start_date: Option<Option<NaiveDate>>,
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional, type = "string | null")]
    pub due_date: Option<Option<NaiveDate>>,
}

/// A subtask as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "Subtask")]
pub struct SubtaskView {
    pub id: Uuid,
    pub task_id: Uuid,
    pub title: String,
    pub position: i32,
    pub done_at: Option<DateTime<Utc>>,
    pub done_by: Option<Uuid>,
    pub assignee_ids: Vec<Uuid>,
}

/// A task as the API returns it, with every G1 field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "Task")]
pub struct TaskView {
    /// Title and description live on the item.
    pub item: Item,
    #[ts(type = "string | null")]
    pub start_date: Option<NaiveDate>,
    #[ts(type = "string | null")]
    pub due_date: Option<NaiveDate>,
    pub subtasks: Vec<SubtaskView>,
    /// The caller's own tags (E2).
    pub tags: Vec<Tag>,
    /// Linked pages the caller can see (V9).
    pub pages: Vec<ItemLink>,
    /// The owner and the subtask assignees.
    pub member_ids: Vec<Uuid>,
}
