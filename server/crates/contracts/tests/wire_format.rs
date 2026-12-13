//! The JSON of every type here is a contract with installed clients (T8.2.2). Each sample is the
//! literal text on the wire: it must be read, and written back exactly the same.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashSet;
use std::fmt::Debug;
use std::fs;
use std::path::Path;

use contracts::access::{
    AccessPreview, Explanation, MemberRole as NewMemberRole, Permission, PreviewItem,
    PreviewObject, PreviewPerson, PreviewRequest, PreviewVisibility, Reason, TeamRole,
};
use contracts::client::{ClientPolicy, Health};
use contracts::error::{ErrorBody, ErrorCode, FieldErrorCode};
use contracts::goals::{
    ActiveGoal, CreateGoalRequest, Goal, GoalItemProgress, GoalLink, GoalProgress,
    GoalProgressQuery, GoalSpan, PendingAccess, UpdateGoalRequest,
};
use contracts::identity::{
    AccountDeletion, AppleNativeRequest, AuthResponse, ChangePasswordRequest, ConsentRequest,
    CsrfResponse, CurrentUser, DateFormat, ForgotPasswordRequest, GoogleNativeRequest,
    LegalDocument, LegalDocumentSummary, LegalKind, LoginRequest, RegisterRequest,
    ResetPasswordRequest, SessionInfo, UpdateProfileRequest, VerifyEmailRequest,
};
use contracts::items::{
    Activity, ActivityFilter, ActivityKind, AddTeamMemberRequest, CreateInvitationRequest,
    CreateItemRequest, CreateSavedViewRequest, CreateTagRequest, CreateTeamItemRequest, DateField,
    DateFilter, FilterQuery, Invitation, InvitationRole, InvitationStatus, Item, ItemFilter,
    ItemLink, ItemMember, ItemMembers, LinkDirection, ListQuery, ListState, MemberRole,
    ModuleState, OwnedSharedItem, Owner, PendingMember, ReactRequest, ReactionCount, SavedView,
    SetModuleRequest, SetTagOrderRequest, SetTeamVisibilityRequest, SyncedItem, Tag, TaggedItemIds,
    TaggedQuery, TeamPlacementRequest, TeamVisibilityMode, TransferOwnershipRequest,
    UpdateItemRequest, UpdateSavedViewRequest, UpdateTagRequest,
};
use contracts::page::{Page, PageParams};
use contracts::routines::{
    AssignmentView, ChangePlanRequest, CompleteRoutineRequest, CompletionMode,
    CreateRoutineRequest, LinkedTracker, PeopleDays, PersonDay, PlanVersionView, RotationQuery,
    RotationView, RoutineAdherence, RoutineDay, RoutineDaysQuery, RoutineOccurrences,
    RoutineRotation, RoutineStreak, RoutineToday, RoutineView, SetRoutineTrackersRequest,
    SwapRequest, TrackerAmount, UndoCompletionQuery, UpdateRoutineRequest,
};
use contracts::tasks::{
    Board, BoardCard, BoardColumn, CreateBoardColumnRequest, CreateSubtaskRequest,
    CreateTaskRequest, DatedTask, DueTask, MoveBoardTaskRequest, SubtaskView, TaskView,
    UpdateBoardColumnRequest, UpdateSubtaskRequest, UpdateTaskRequest,
};
use contracts::tracking::{
    Aggregation, CreateEntryRequest, CreateTrackerRequest, Direction, EntryView, ListEntriesQuery,
    OwnerKind, Period, PersonValue, TrackerSummary, TrackerView, UpdateTrackerRequest,
};
use contracts::ws::{ClientMessage, ServerMessage, UnsubscribeReason};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const ID: &str = "01936d3c-7a8e-7cc1-9a3b-2f4e5d6c7b8a";
const TIME: &str = "2026-11-21T12:00:00Z";
const DAY: &str = "2026-11-21";

/// Reads the sample as `T` and expects the same JSON back.
#[track_caller]
fn same<T: Serialize + DeserializeOwned + Debug>(sample: Value) {
    let value: T = serde_json::from_value(sample.clone()).expect("the sample is readable");
    assert_eq!(serde_json::to_value(&value).unwrap(), sample, "{value:?}");
}

fn user() -> Value {
    json!({
        "id": ID, "email": "ada@example.test", "username": "ada", "display_name": "ada",
        "avatar_url": null, "timezone": "Europe/Istanbul", "locale": "tr",
        "date_format": "dd.mm.yyyy", "created_at": TIME, "email_verified": true
    })
}

#[test]
fn errors() {
    same::<ErrorBody>(json!({ "error": { "code": "not_found", "message": "not found" } }));
    same::<ErrorBody>(json!({ "error": {
        "code": "validation_failed", "message": "validation failed",
        "fields": [{ "field": "title", "code": "required", "message": "must not be blank" }]
    }}));
    same::<ErrorBody>(json!({ "error": {
        "code": "consent_required", "message": "consent required", "consent_ticket": "t"
    }}));
    for code in [
        "not_found",
        "unauthenticated",
        "forbidden",
        "validation_failed",
        "conflict",
        "consent_required",
        "rate_limited",
        "internal",
    ] {
        same::<ErrorCode>(json!(code));
    }
    for code in [
        "required",
        "too_short",
        "too_long",
        "out_of_range",
        "invalid",
        "taken",
        "not_goal_manager",
        "outside_goal",
        "members_differ",
    ] {
        same::<FieldErrorCode>(json!(code));
    }
}

#[test]
fn pages() {
    same::<Page<u32>>(json!({ "items": [1, 2], "next_cursor": "WzFd" }));
    same::<Page<u32>>(json!({ "items": [], "next_cursor": null }));
    same::<PageParams>(json!({}));
    same::<PageParams>(json!({ "limit": 20, "cursor": "WzFd" }));
}

#[test]
fn client_checks() {
    same::<Health>(json!({ "status": "ok" }));
    let none = json!({ "min_version": null, "download_url": null });
    same::<ClientPolicy>(json!({
        "ios": none, "android": none,
        "desktop": { "min_version": "1.2.0", "download_url": "https://example.test" }
    }));
}

#[test]
fn sign_in_requests() {
    same::<RegisterRequest>(json!({
        "email": "a@example.test", "password": "p", "username": "ada", "client": "native",
        "device": "Mac", "accepted_legal": [{ "kind": "kvkk", "version": 1 }]
    }));
    same::<LoginRequest>(json!({ "email": "a@example.test", "password": "p", "client": "web" }));
    same::<VerifyEmailRequest>(json!({ "token": "t" }));
    same::<ForgotPasswordRequest>(json!({ "email": "a@example.test" }));
    same::<ResetPasswordRequest>(json!({ "token": "t", "password": "p" }));
    same::<ChangePasswordRequest>(json!({ "current_password": "p", "new_password": "q" }));
    same::<GoogleNativeRequest>(json!({
        "code": "c", "code_verifier": "v", "redirect_uri": "r", "client_id": "i"
    }));
    same::<AppleNativeRequest>(json!({ "code": "c", "client_id": "i", "given_name": "Ada" }));
    same::<ConsentRequest>(json!({
        "ticket": "t", "accepted": [{ "kind": "terms", "version": 2 }], "client": "native"
    }));
}

#[test]
fn account_responses() {
    same::<CurrentUser>(user());
    same::<AuthResponse>(json!({ "user": user(), "token": "t", "expires_at": TIME }));
    same::<AuthResponse>(json!({ "user": user(), "csrf_token": "c", "expires_at": TIME }));
    same::<CsrfResponse>(json!({ "csrf_token": "c" }));
    same::<SessionInfo>(json!({
        "id": ID, "device": null, "created_at": TIME, "last_seen_at": TIME, "expires_at": TIME,
        "current": true
    }));
    same::<AccountDeletion>(json!({ "requested_at": null, "deletes_at": null }));
    same::<AccountDeletion>(json!({ "requested_at": TIME, "deletes_at": TIME }));
    same::<LegalDocumentSummary>(json!({ "kind": "privacy", "version": 1, "title": "t" }));
    same::<LegalDocument>(json!({ "kind": "terms", "version": 1, "title": "t", "body": "b" }));
    for format in ["dd.mm.yyyy", "yyyy.mm.dd", "mm/dd/yyyy", "yyyy-mm-dd"] {
        same::<DateFormat>(json!(format));
        assert_eq!(DateFormat::parse(format).as_str(), format);
    }
    for kind in ["privacy", "kvkk", "terms"] {
        same::<LegalKind>(json!(kind));
        assert_eq!(LegalKind::parse(kind).map(LegalKind::as_str), Some(kind));
    }
}

/// `null` clears a field and must not be lost on the way; an absent field stays absent.
#[test]
fn profile_changes_tell_null_from_absent() {
    same::<UpdateProfileRequest>(json!({}));
    same::<UpdateProfileRequest>(json!({ "avatar_url": null }));
    same::<UpdateProfileRequest>(json!({ "avatar_url": "https://example.test/a.png" }));
    same::<UpdateProfileRequest>(json!({
        "username": "ada", "timezone": "Europe/Istanbul", "locale": "tr",
        "date_format": "yyyy-mm-dd"
    }));
}

#[test]
fn live_channel() {
    same::<ClientMessage>(json!({ "type": "subscribe", "channel": "user:x" }));
    same::<ClientMessage>(json!({ "type": "unsubscribe", "channel": "user:x" }));
    same::<ClientMessage>(json!({ "type": "ping" }));
    same::<ServerMessage>(json!({
        "type": "hello", "server_time": TIME, "heartbeat_secs": 30, "idle_timeout_secs": 90
    }));
    same::<ServerMessage>(json!({ "type": "pong", "server_time": TIME }));
    same::<ServerMessage>(json!({ "type": "subscribed", "channel": "user:x" }));
    same::<ServerMessage>(json!({ "type": "unsubscribed", "channel": "user:x" }));
    same::<ServerMessage>(
        json!({ "type": "unsubscribed", "channel": "item:x", "reason": "access_revoked" }),
    );
    same::<ServerMessage>(json!({
        "type": "event", "channel": "item:x",
        "event": { "name": "item.changed", "data": { "item_id": ID } }
    }));
    for code in ["bad_request", "forbidden", "too_many_subscriptions"] {
        same::<ServerMessage>(
            json!({ "type": "error", "code": code, "message": "m", "channel": "x" }),
        );
    }
}

#[test]
fn access() {
    for permission in ["view", "edit", "share", "link", "manage", "delete"] {
        same::<Permission>(json!(permission));
    }
    for role in ["admin", "manager", "member", "guest"] {
        same::<TeamRole>(json!(role));
    }
    for role in ["assignee", "watcher", "editor", "viewer"] {
        same::<NewMemberRole>(json!(role));
    }
    for visibility in ["all", "assignees"] {
        same::<PreviewVisibility>(json!(visibility));
    }
    for kind in ["owner", "assignee", "watcher", "editor", "viewer"] {
        same::<Reason>(json!({ "kind": kind }));
    }
    same::<Reason>(json!({ "kind": "team_role", "team_id": ID, "role": "guest" }));
    same::<Reason>(json!({ "kind": "notebook", "notebook_id": ID }));
    same::<Reason>(json!({ "kind": "linked", "item_id": ID }));
    same::<Explanation>(json!({ "permissions": ["view"], "reasons": [{ "kind": "owner" }] }));
}

#[test]
fn access_previews() {
    same::<PreviewRequest>(json!({ "action": "link", "page_id": ID, "item_id": ID }));
    same::<PreviewRequest>(json!({ "action": "goal_link", "goal_id": ID, "item_id": ID }));
    same::<PreviewRequest>(
        json!({ "action": "add_member", "item_id": ID, "user_id": ID, "role": "watcher" }),
    );
    same::<PreviewRequest>(
        json!({ "action": "set_visibility", "item_id": ID, "visibility": "assignees" }),
    );
    same::<PreviewRequest>(json!({ "action": "move_page", "page_id": ID, "notebook_id": ID }));
    same::<PreviewItem>(json!({ "item_id": ID, "new_viewers": [ID] }));
    let object = json!({ "item_id": ID, "kind": "page", "title": "t", "new_viewers": [ID] });
    same::<PreviewObject>(object.clone());
    let person = json!({ "id": ID, "display_name": null });
    same::<PreviewPerson>(person.clone());
    // Empty lists stay away, except the two that always exist.
    same::<AccessPreview>(json!({ "items": [], "people": [] }));
    same::<AccessPreview>(json!({
        "items": [object], "people": [person], "losing": [object], "losing_people": [person],
        "not_seeing": [person]
    }));
}

fn item() -> Value {
    json!({
        "id": ID, "kind": "task", "title": "t", "description": null,
        "owner": { "type": "user", "user_id": ID }, "team_visibility": null, "created_by": ID,
        "created_at": TIME, "updated_at": TIME, "last_touched_at": TIME, "archived_at": null,
        "deleted_at": null
    })
}

#[test]
fn items() {
    same::<Item>(item());
    let mut team = item();
    team["owner"] = json!({ "type": "team", "team_id": ID });
    team["team_visibility"] = json!("assignees");
    team["archived_at"] = json!(TIME);
    same::<Item>(team);
    same::<Owner>(json!({ "type": "team", "team_id": ID }));
    for state in ["active", "archived", "trash"] {
        same::<ListState>(json!(state));
    }
    same::<ListQuery>(json!({}));
    same::<ListQuery>(json!({ "state": "trash" }));
    same::<CreateItemRequest>(json!({ "kind": "goal", "title": "t" }));
    same::<CreateItemRequest>(json!({ "kind": "goal", "title": "t", "description": "d" }));
    same::<UpdateItemRequest>(json!({}));
    same::<UpdateItemRequest>(json!({ "title": "t", "description": "" }));
    same::<OwnedSharedItem>(
        json!({ "item_id": ID, "kind": "task", "title": "t", "heir_id": ID, "heir_name": "ada" }),
    );
    same::<TransferOwnershipRequest>(json!({ "user_id": ID }));
    for direction in ["outgoing", "incoming"] {
        same::<LinkDirection>(json!(direction));
    }
    same::<ItemLink>(json!({
        "id": ID, "direction": "incoming", "item": item(), "created_at": TIME
    }));
    same::<ModuleState>(json!({ "key": "budget", "enabled": false, "available": true }));
    same::<SetModuleRequest>(json!({ "enabled": true }));
}

#[test]
fn members() {
    for role in ["owner", "assignee", "editor", "watcher", "viewer"] {
        same::<MemberRole>(json!(role));
    }
    for role in ["assignee", "watcher", "editor", "viewer"] {
        same::<InvitationRole>(json!(role));
        assert_eq!(
            InvitationRole::parse(role).map(InvitationRole::as_str),
            Some(role)
        );
    }
    for status in ["pending", "accepted", "declined", "expired"] {
        same::<InvitationStatus>(json!(status));
        let parsed = InvitationStatus::parse(status);
        assert_eq!(serde_json::to_value(parsed).unwrap(), json!(status));
    }
    let member = json!({
        "user_id": ID, "display_name": "ada", "roles": ["owner", "assignee"], "via_goal": false
    });
    same::<ItemMember>(member.clone());
    let pending =
        json!({ "invitation_id": ID, "user_id": ID, "display_name": "ada", "role": "watcher" });
    same::<PendingMember>(pending.clone());
    let synced = json!({ "id": ID, "kind": "tracker", "title": "t" });
    same::<SyncedItem>(synced.clone());
    same::<ItemMembers>(json!({
        "members": [member], "pending": [pending], "can_manage": true, "synced_with": [synced]
    }));
    same::<Invitation>(json!({
        "id": ID, "item_id": ID, "item_kind": "task", "item_title": "t", "from_user": ID,
        "to_user": ID, "role": "assignee", "status": "pending", "created_at": TIME,
        "responded_at": null
    }));
    same::<CreateInvitationRequest>(json!({ "to_user": ID, "role": "viewer" }));
}

#[test]
fn team_items() {
    for mode in ["all", "assignees"] {
        same::<TeamVisibilityMode>(json!(mode));
        assert_eq!(
            TeamVisibilityMode::parse(mode).map(TeamVisibilityMode::as_str),
            Some(mode)
        );
    }
    same::<AddTeamMemberRequest>(json!({ "role": "assignee" }));
    same::<SetTeamVisibilityRequest>(json!({ "visibility": "all" }));
    same::<CreateTeamItemRequest>(json!({ "kind": "task", "title": "t" }));
    same::<CreateTeamItemRequest>(json!({
        "kind": "task", "title": "t", "description": "d", "visibility": "all", "assignees": [ID],
        "watchers": []
    }));
    same::<TeamPlacementRequest>(json!({ "team_id": ID }));
    same::<TeamPlacementRequest>(placement());
}

fn placement() -> Value {
    json!({ "team_id": ID, "visibility": "assignees", "assignees": [ID], "watchers": [ID] })
}

fn tag() -> Value {
    json!({
        "id": ID, "team_id": null, "name": "ev", "color": "#aabbcc", "created_at": TIME,
        "updated_at": TIME
    })
}

#[test]
fn tags_and_views() {
    same::<Tag>(tag());
    same::<TaggedItemIds>(json!({ "item_ids": [ID], "truncated": false }));
    same::<TaggedQuery>(json!({ "tag_ids": "a,b" }));
    same::<CreateTagRequest>(json!({ "name": "ev" }));
    same::<CreateTagRequest>(json!({ "name": "ev", "color": "#aabbcc" }));
    same::<UpdateTagRequest>(json!({}));
    same::<UpdateTagRequest>(json!({ "name": "ev", "color": "" }));
    same::<SetTagOrderRequest>(json!({ "tag_ids": [ID] }));
    for field in ["created", "updated", "last_touched"] {
        same::<DateField>(json!(field));
    }
    same::<DateFilter>(json!({ "field": "created", "from": TIME, "to": TIME }));
    same::<DateFilter>(json!({ "field": "updated", "last_days": 7 }));
    same::<ItemFilter>(json!({}));
    let filter = json!({
        "tag_ids": [ID], "kinds": ["task"], "people": [ID], "team_ids": [ID],
        "date": { "field": "last_touched", "last_days": 7 }, "statuses": ["open"],
        "state": "archived", "unshared": true
    });
    same::<ItemFilter>(filter.clone());
    same::<FilterQuery>(json!({}));
    same::<FilterQuery>(json!({ "filter": "{}", "limit": 20, "cursor": "WzFd" }));
    same::<SavedView>(json!({
        "id": ID, "name": "v", "filter": filter, "pinned": true, "position": 0,
        "created_at": TIME, "updated_at": TIME
    }));
    same::<CreateSavedViewRequest>(json!({ "name": "v", "filter": {} }));
    same::<CreateSavedViewRequest>(
        json!({ "name": "v", "filter": {}, "pinned": true, "position": 1 }),
    );
    same::<UpdateSavedViewRequest>(json!({}));
    same::<UpdateSavedViewRequest>(
        json!({ "name": "v", "filter": {}, "pinned": false, "position": 1 }),
    );
}

#[test]
fn activity() {
    for kind in [
        "created",
        "completed",
        "assigned",
        "shared",
        "linked",
        "unlinked",
        "recorded",
        "owner_changed",
    ] {
        same::<ActivityKind>(json!(kind));
        assert_eq!(
            ActivityKind::parse(kind).map(ActivityKind::as_str),
            Some(kind)
        );
    }
    let reaction = json!({ "emoji": "🎉", "count": 2, "mine": true });
    same::<ReactionCount>(reaction.clone());
    same::<ReactRequest>(json!({ "emoji": "🎉" }));
    same::<Activity>(json!({
        "id": ID, "actor_id": null, "item_id": ID, "item_kind": "task", "item_title": "t",
        "kind": "shared", "related_item_id": null, "member_user_id": ID, "member_role": "watcher",
        "created_at": TIME, "reactions": [reaction]
    }));
    same::<ActivityFilter>(json!({}));
    same::<ActivityFilter>(json!({
        "team_ids": [ID], "people": [ID], "kinds": ["completed"], "since": TIME, "until": TIME
    }));
}

#[test]
fn tasks() {
    same::<CreateTaskRequest>(json!({ "title": "t" }));
    same::<CreateTaskRequest>(json!({
        "title": "t", "description": "d", "start_date": DAY, "due_date": DAY,
        "subtasks": [{ "title": "s" }], "team": placement()
    }));
    same::<CreateSubtaskRequest>(json!({ "title": "s" }));
    same::<UpdateSubtaskRequest>(json!({ "title": "s" }));
    // `null` clears a date and must not be lost on the way.
    same::<UpdateTaskRequest>(json!({}));
    same::<UpdateTaskRequest>(json!({ "start_date": null, "due_date": DAY }));
    let subtask = json!({
        "id": ID, "task_id": ID, "title": "s", "position": 0, "done_at": TIME, "done_by": null,
        "assignee_ids": [ID]
    });
    same::<SubtaskView>(subtask.clone());
    let link = json!({ "id": ID, "direction": "outgoing", "item": item(), "created_at": TIME });
    same::<TaskView>(json!({
        "item": item(), "start_date": null, "due_date": DAY, "subtasks": [subtask],
        "tags": [tag()], "pages": [link], "member_ids": [ID]
    }));
    same::<DueTask>(json!({ "item": item(), "due_date": DAY, "done": 1, "total": 2 }));
    same::<DatedTask>(
        json!({ "item": item(), "start_date": null, "due_date": DAY, "done": false }),
    );
}

#[test]
fn board() {
    same::<CreateBoardColumnRequest>(json!({ "name": "c" }));
    same::<UpdateBoardColumnRequest>(json!({}));
    same::<UpdateBoardColumnRequest>(json!({ "name": "c", "after_column_id": ID, "color": "" }));
    same::<MoveBoardTaskRequest>(json!({ "column_id": ID }));
    same::<MoveBoardTaskRequest>(json!({ "column_id": ID, "after_task_id": ID }));
    let card = json!({
        "task_id": ID, "title": "t", "start_date": DAY, "due_date": null, "subtasks_done": 1,
        "subtasks_total": 2
    });
    same::<BoardCard>(card.clone());
    let column = json!({ "id": ID, "name": "c", "is_inbox": true, "color": null, "cards": [card] });
    same::<BoardColumn>(column.clone());
    same::<Board>(json!({ "columns": [column] }));
}

#[test]
fn routine_requests() {
    for mode in ["pool", "individual"] {
        same::<CompletionMode>(json!(mode));
        assert_eq!(
            CompletionMode::parse(mode).map(CompletionMode::as_str),
            Some(mode)
        );
    }
    for rotation in ["every_occurrence", "weekly"] {
        same::<RoutineRotation>(json!(rotation));
        assert_eq!(
            RoutineRotation::parse(rotation).map(RoutineRotation::as_str),
            Some(rotation)
        );
    }
    same::<CreateRoutineRequest>(
        json!({ "title": "t", "timezone": "Europe/Istanbul", "rrule": "FREQ=DAILY" }),
    );
    same::<CreateRoutineRequest>(json!({
        "title": "t", "description": "d", "timezone": "Europe/Istanbul", "rrule": "FREQ=DAILY",
        "daily_target": 2, "start_date": DAY, "end_date": DAY, "reminder_times": ["09:00"],
        "completion_mode": "individual", "rotation": "weekly", "team": placement()
    }));
    same::<UpdateRoutineRequest>(json!({}));
    same::<UpdateRoutineRequest>(json!({ "end_date": null, "rotation": null }));
    same::<UpdateRoutineRequest>(json!({
        "timezone": "Europe/Istanbul", "end_date": DAY, "reminder_times": [],
        "completion_mode": "pool", "rotation": "weekly", "rotation_order": [ID]
    }));
    same::<ChangePlanRequest>(json!({ "rrule": "FREQ=DAILY" }));
    same::<ChangePlanRequest>(
        json!({ "rrule": "FREQ=DAILY", "daily_target": 2, "valid_from": DAY }),
    );
    same::<CompleteRoutineRequest>(json!({}));
    same::<CompleteRoutineRequest>(json!({
        "date": DAY, "count": 1, "entries": [{ "tracker_id": ID, "value": "1.5" }]
    }));
    same::<TrackerAmount>(json!({ "tracker_id": ID, "value": "1.5" }));
    same::<SetRoutineTrackersRequest>(json!({ "tracker_ids": [ID] }));
    same::<SwapRequest>(json!({ "first": DAY, "second": DAY }));
    same::<UndoCompletionQuery>(json!({}));
    same::<UndoCompletionQuery>(json!({ "date": DAY }));
    same::<RoutineDaysQuery>(json!({ "from": DAY, "to": DAY }));
    same::<RotationQuery>(json!({}));
    same::<RotationQuery>(json!({ "from": DAY, "to": DAY }));
}

#[test]
fn routine_responses() {
    let version = json!({
        "id": ID, "rrule": "FREQ=DAILY", "daily_target": 1, "valid_from": DAY, "valid_to": null
    });
    same::<PlanVersionView>(version.clone());
    same::<RoutineView>(json!({
        "item": item(), "timezone": "Europe/Istanbul", "daily_target": 1, "start_date": DAY,
        "end_date": null, "reminder_times": ["09:00"], "completion_mode": "pool",
        "rotation": null, "versions": [version]
    }));
    let day = json!({ "date": DAY, "scheduled": true, "target": 2, "done": 1, "complete": false });
    same::<RoutineDay>(day.clone());
    let person = json!({ "date": DAY, "user_id": ID, "done": 1 });
    same::<PersonDay>(person.clone());
    same::<PeopleDays>(json!({ "responsible": [ID], "days": [person] }));
    let assignment = json!({ "date": DAY, "user_id": ID });
    same::<AssignmentView>(assignment.clone());
    same::<RotationView>(
        json!({ "rotation": "weekly", "members": [ID], "assignments": [assignment] }),
    );
    same::<RoutineStreak>(json!({ "current": 3, "today_pending": true }));
    same::<LinkedTracker>(
        json!({ "item": item(), "unit": "km", "aggregation": "sum", "last_value": null }),
    );
    same::<LinkedTracker>(
        json!({ "item": item(), "unit": "km", "aggregation": "last", "last_value": "2.5" }),
    );
    same::<RoutineToday>(json!({ "item": item(), "timezone": "Europe/Istanbul", "day": day }));
    same::<RoutineOccurrences>(
        json!({ "item": item(), "timezone": "Europe/Istanbul", "dates": [DAY] }),
    );
    same::<RoutineAdherence>(json!({ "item": item(), "scheduled": 7, "complete": 5 }));
}

#[test]
fn goals() {
    same::<CreateGoalRequest>(json!({ "title": "t", "start_date": DAY, "end_date": DAY }));
    same::<CreateGoalRequest>(json!({
        "title": "t", "description": "d", "start_date": DAY, "end_date": DAY,
        "team": placement()
    }));
    same::<UpdateGoalRequest>(json!({}));
    same::<UpdateGoalRequest>(json!({ "start_date": DAY, "end_date": DAY }));
    let link = json!({ "item": item(), "contributes": true });
    same::<GoalLink>(link.clone());
    let pending = json!({ "user_id": ID, "item_id": ID });
    same::<PendingAccess>(pending.clone());
    same::<Goal>(json!({
        "item": item(), "start_date": DAY, "end_date": DAY, "completed_at": null,
        "links": [link], "pending_access": [pending]
    }));
    same::<ActiveGoal>(json!({
        "item": item(), "start_date": DAY, "end_date": DAY, "actual": 0.3, "expected": 0.5,
        "pace": 0.6
    }));
    same::<GoalSpan>(json!({ "item": item(), "start_date": DAY, "end_date": DAY }));
    same::<GoalProgressQuery>(json!({}));
    same::<GoalProgressQuery>(json!({ "today": DAY }));
    let part = json!({
        "item": item(), "done": 1.0, "total": 2.0, "expected_to_date": 1.5, "actual": 0.5,
        "expected": 0.75, "share": 1.0, "contribution": 0.5, "not_started": false
    });
    same::<GoalItemProgress>(part.clone());
    same::<GoalProgress>(json!({
        "today": DAY, "actual": 0.5, "expected": 0.75, "pace": 0.67, "items": [part]
    }));
}

#[test]
fn trackers() {
    for value in ["sum", "count", "last", "max"] {
        same::<Aggregation>(json!(value));
        assert_eq!(
            Aggregation::parse(value).map(Aggregation::as_str),
            Some(value)
        );
    }
    for value in ["increase", "limit"] {
        same::<Direction>(json!(value));
        assert_eq!(Direction::parse(value).map(Direction::as_str), Some(value));
    }
    for value in ["standalone", "routine", "module"] {
        same::<OwnerKind>(json!(value));
        assert_eq!(OwnerKind::parse(value).map(OwnerKind::as_str), Some(value));
    }
    for period in ["day", "week", "month", "total"] {
        same::<Period>(json!({ "type": period }));
    }
    let range = json!({ "type": "range", "start": DAY, "end": DAY });
    same::<Period>(range.clone());
    same::<CreateTrackerRequest>(json!({
        "title": "t", "unit": "km", "target_value": "12.5", "period": { "type": "week" },
        "aggregation": "sum", "direction": "increase"
    }));
    same::<CreateTrackerRequest>(json!({
        "title": "t", "description": "d", "unit": "km", "target_value": "12.5", "period": range,
        "aggregation": "sum", "direction": "increase", "team": placement()
    }));
    same::<UpdateTrackerRequest>(json!({}));
    same::<UpdateTrackerRequest>(json!({
        "unit": "km", "target_value": "3", "period": { "type": "day" }, "aggregation": "max",
        "direction": "limit"
    }));
    same::<TrackerView>(json!({
        "item": item(), "unit": "km", "target_value": "12.5", "period": { "type": "total" },
        "aggregation": "sum", "direction": "increase", "owner_kind": "standalone",
        "created_at": TIME, "updated_at": TIME
    }));
    same::<CreateEntryRequest>(json!({ "value": "0.25" }));
    same::<CreateEntryRequest>(json!({ "value": "0.25", "occurred_at": TIME, "note": "n" }));
    same::<ListEntriesQuery>(json!({}));
    same::<ListEntriesQuery>(json!({ "from": DAY, "to": DAY, "limit": 20, "cursor": "WzFd" }));
    same::<EntryView>(json!({
        "id": ID, "tracker_item_id": ID, "user_id": ID, "value": "0.25", "occurred_at": TIME,
        "local_date": DAY, "note": null, "created_at": TIME
    }));
    let person = json!({ "user_id": ID, "value": "4" });
    same::<PersonValue>(person.clone());
    same::<TrackerSummary>(json!({
        "today": DAY, "period_start": DAY, "period_end": DAY, "value": "4", "target_value": "12.5",
        "remaining": "8.5", "exceeded_by": "0", "over_limit": false, "people": [person]
    }));
    same::<TrackerSummary>(json!({
        "today": DAY, "period_start": null, "period_end": null, "value": null,
        "target_value": "1", "remaining": "1", "exceeded_by": "0", "over_limit": false,
        "people": []
    }));
}

/// A type without a sample is a contract nobody checks.
#[test]
fn every_type_has_a_sample() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let samples = fs::read_to_string(folder.join("tests/wire_format.rs")).unwrap();
    let sampled: HashSet<&str> = samples
        .split("same::<")
        .skip(1)
        .flat_map(|rest| rest.split(">(").next().unwrap().split(['<', '>']))
        .collect();
    let mut missing = Vec::new();
    for file in fs::read_dir(folder.join("src")).unwrap() {
        let source = fs::read_to_string(file.unwrap().path()).unwrap();
        for block in source.split("#[derive(").skip(1) {
            let Some(rest) = block
                .split_once("\npub struct ")
                .or_else(|| block.split_once("\npub enum "))
            else {
                continue;
            };
            let name = rest.1.split(|c: char| !c.is_alphanumeric()).next().unwrap();
            if !sampled.contains(name) && !PARTS.contains(&name) {
                missing.push(name.to_owned());
            }
        }
    }
    assert!(missing.is_empty(), "no sample of {missing:?}");
}

/// Covered by the sample of the type that holds them or by a test of their own module, or never
/// on the wire.
const PARTS: &[&str] = &[
    "Channel",
    "ClientKind",
    "Cursor",
    "ErrorPayload",
    "Event",
    "FieldError",
    "FieldErrors",
    "InvalidChannel",
    "LegalAcceptance",
    "PlatformPolicy",
    "UnsubscribeReason",
];

/// An installed client may be older than the server.
#[test]
fn what_a_newer_server_adds_is_survived() {
    let read = |sample: Value| serde_json::from_value::<ServerMessage>(sample).unwrap();
    assert_eq!(
        read(json!({ "type": "presence", "channel": "item:x", "users": [1] })),
        ServerMessage::Unknown
    );
    assert_eq!(
        read(json!({ "type": "unsubscribed", "channel": "x", "reason": "server_busy" })),
        ServerMessage::Unsubscribed {
            channel: "x".to_owned(),
            reason: Some(UnsubscribeReason::Unknown)
        }
    );
    let error: ErrorBody = serde_json::from_value(json!({ "error": {
        "code": "payment_required", "message": "m", "hint": "new field",
        "fields": [{ "field": "f", "code": "too_blue", "message": "m" }]
    }}))
    .unwrap();
    assert_eq!(error.error.code, ErrorCode::Unknown);
    assert_eq!(
        error.error.fields.unwrap().0[0].code,
        FieldErrorCode::Unknown
    );

    // One new word does not cost the whole answer.
    let explanation: Explanation = serde_json::from_value(json!({
        "permissions": ["view", "print"],
        "reasons": [{ "kind": "owner" }, { "kind": "magic", "spell": 7 }]
    }))
    .unwrap();
    assert_eq!(
        explanation.permissions,
        [Permission::View, Permission::Unknown]
    );
    assert_eq!(explanation.reasons, [Reason::Owner, Reason::Unknown]);
    let kind: ActivityKind = serde_json::from_value(json!("levitated")).unwrap();
    assert_eq!(kind, ActivityKind::Unknown);
    let role: MemberRole = serde_json::from_value(json!("levitated")).unwrap();
    assert_eq!(role, MemberRole::Unknown);
}
