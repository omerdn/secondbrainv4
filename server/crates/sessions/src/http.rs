//! Work session endpoints (T2.6.1). Mount inside `idempotency::protect`: every command carries
//! an idempotency key (ADR-0003), and the timer itself ignores a command whose effect holds.
//!
//! | Method | Path | Response |
//! |---|---|---|
//! | POST | `/sessions` | 200 [`WorkSession`]: the open one, opened if needed (W1) |
//! | GET  | `/sessions?before=` | 200 [`SessionSummary`]`[]`, newest first (W5) |
//! | GET  | `/sessions/stats?from=&to=` | 200 [`SessionStats`]: per local day and item (W5) |
//! | GET  | `/sessions/stats/items?scope=today\|week\|all` | 200 [`ItemStatsList`]: per item (W5) |
//! | GET  | `/sessions/current` | 200 [`WorkSession`]; 404 when none is open |
//! | GET  | `/sessions/{id}` | 200 [`WorkSession`]; participants only |
//! | PATCH | `/sessions/{id}` | 200 [`WorkSession`]; body [`UpdateRequest`]: settings (W2, W8) |
//! | POST | `/sessions/{id}/timer` | 200 [`WorkSession`]; body [`Command`] (W2, W3) |
//! | POST | `/sessions/{id}/close` | 200 [`WorkSession`] (W1); a shared one ends for everyone |
//! | POST | `/sessions/shared` | 200 [`WorkSession`]: a new shared session (W6) |
//! | GET  | `/sessions/shared` | 200 [`WorkSession`]`[]`: the open shared ones the caller is in |
//! | GET  | `/sessions/invitations` | 200 [`SessionInvitation`]`[]` |
//! | POST | `/sessions/{id}/invitations` | 204; body [`InviteRequest`]; friends only (V1) |
//! | POST | `/sessions/{id}/join` | 200 [`WorkSession`]; body [`JoinRequest`]; invited only |
//! | POST | `/sessions/{id}/leave` | 204; the last one out closes it |

use std::str::FromStr;

use axum::extract::{FromRef, Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;
use uuid::Uuid;

use crate::model::{
    HistoryQuery, InviteRequest, ItemStatsQuery, JoinRequest, OpenRequest, SessionInvitation,
    SessionSummary, StatsQuery, UpdateRequest, WorkSession,
};
use crate::service::WorkSessions;
use crate::stats::{ItemStatsList, SessionStats};
use crate::timer::Command;

#[derive(Clone)]
pub struct SessionsHttpState {
    pub sessions: WorkSessions,
    pub identity: IdentityService,
}

impl FromRef<SessionsHttpState> for IdentityService {
    fn from_ref(state: &SessionsHttpState) -> Self {
        state.identity.clone()
    }
}

pub fn router(state: SessionsHttpState) -> Router {
    Router::new()
        .route("/sessions", post(open).get(history))
        .route("/sessions/stats", get(stats))
        .route("/sessions/stats/items", get(item_stats))
        .route("/sessions/current", get(current))
        .route("/sessions/shared", post(open_shared).get(shared))
        .route("/sessions/invitations", get(invitations))
        .route("/sessions/{id}/invitations", post(invite))
        .route("/sessions/{id}/join", post(join))
        .route("/sessions/{id}/leave", post(leave))
        .route("/sessions/{id}", get(read).patch(update))
        .route("/sessions/{id}/timer", post(command))
        .route("/sessions/{id}/close", post(close))
        .with_state(state)
}

/// The body is optional: an empty one opens with the default pomodoro lengths.
async fn open(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    body: axum::body::Bytes,
) -> Result<Json<WorkSession>, AppError> {
    let request: OpenRequest = if body.is_empty() {
        OpenRequest::default()
    } else {
        serde_json::from_slice(&body).map_err(|_| {
            AppError::from(kernel::ValidationErrors::from(kernel::FieldError::new(
                "pomodoro",
                kernel::FieldErrorCode::Invalid,
                "not a valid request body",
            )))
        })?
    };
    state
        .sessions
        .open(auth.user_id.as_uuid(), request)
        .await
        .map(Json)
}

async fn open_shared(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Json(request): Json<OpenRequest>,
) -> Result<Json<WorkSession>, AppError> {
    state
        .sessions
        .open_shared(auth.user_id.as_uuid(), request)
        .await
        .map(Json)
}

async fn shared(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
) -> Result<Json<Vec<WorkSession>>, AppError> {
    state
        .sessions
        .shared(auth.user_id.as_uuid())
        .await
        .map(Json)
}

async fn invitations(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
) -> Result<Json<Vec<SessionInvitation>>, AppError> {
    state
        .sessions
        .invitations(auth.user_id.as_uuid())
        .await
        .map(Json)
}

async fn invite(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
    Json(request): Json<InviteRequest>,
) -> Result<axum::http::StatusCode, AppError> {
    state
        .sessions
        .invite(auth.user_id.as_uuid(), id, request)
        .await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn join(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
    Json(request): Json<JoinRequest>,
) -> Result<Json<WorkSession>, AppError> {
    state
        .sessions
        .join(auth.user_id.as_uuid(), id, request)
        .await
        .map(Json)
}

async fn leave(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    state.sessions.leave(auth.user_id.as_uuid(), id).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn current(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
) -> Result<Json<WorkSession>, AppError> {
    state
        .sessions
        .current(auth.user_id.as_uuid())
        .await
        .map(Json)
}

async fn read(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<Json<WorkSession>, AppError> {
    state
        .sessions
        .get(auth.user_id.as_uuid(), id)
        .await
        .map(Json)
}

async fn update(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
    Json(request): Json<UpdateRequest>,
) -> Result<Json<WorkSession>, AppError> {
    state
        .sessions
        .update(auth.user_id.as_uuid(), id, request)
        .await
        .map(Json)
}

async fn command(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
    Json(command): Json<Command>,
) -> Result<Json<WorkSession>, AppError> {
    state
        .sessions
        .command(auth.user_id.as_uuid(), id, command)
        .await
        .map(Json)
}

async fn close(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<Json<WorkSession>, AppError> {
    state
        .sessions
        .close(auth.user_id.as_uuid(), id)
        .await
        .map(Json)
}

async fn history(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<SessionSummary>>, AppError> {
    state
        .sessions
        .history(auth.user_id.as_uuid(), query.before)
        .await
        .map(Json)
}

/// In the caller's time zone (their profile).
async fn stats(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Query(query): Query<StatsQuery>,
) -> Result<Json<SessionStats>, AppError> {
    let user = state.identity.current_user(auth.user_id).await?;
    let timezone = chrono_tz::Tz::from_str(&user.timezone).unwrap_or(chrono_tz::UTC);
    state
        .sessions
        .stats(auth.user_id.as_uuid(), (query.from, query.to), timezone)
        .await
        .map(Json)
}

/// In the caller's time zone (their profile).
async fn item_stats(
    State(state): State<SessionsHttpState>,
    Authenticated(auth): Authenticated,
    Query(query): Query<ItemStatsQuery>,
) -> Result<Json<ItemStatsList>, AppError> {
    let user = state.identity.current_user(auth.user_id).await?;
    let timezone = chrono_tz::Tz::from_str(&user.timezone).unwrap_or(chrono_tz::UTC);
    state
        .sessions
        .item_stats(auth.user_id.as_uuid(), query.scope, timezone)
        .await
        .map(Json)
}
