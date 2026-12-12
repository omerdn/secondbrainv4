//! Goal endpoints (T2.3.1). Mount inside `idempotency::protect` (every mutation carries an
//! idempotency key, ADR-0003). Authorization goes through `access::PermissionService` in
//! [`GoalsService`].
//!
//! | Method | Path | Response |
//! |---|---|---|
//! | POST  | `/goals` | 201 [`Goal`]; both dates required (D1) |
//! | GET   | `/goals/{id}` | 200 [`Goal`]; VIEW; only visible links (V9) |
//! | PATCH | `/goals/{id}` | 200 [`Goal`]; dates; EDIT |
//! | GET   | `/goals/{id}/progress?today=` | 200 [`GoalProgress`]; D3-D6; VIEW |
//! | PUT   | `/goals/{id}/completion` | 200 [`Goal`]; marked done (D11); EDIT |
//! | DELETE | `/goals/{id}/completion` | 200 [`Goal`]; open again (D11); EDIT |
//! | PUT   | `/goals/{id}/links/{item_id}` | 200 [`Goal`]; link (D2); EDIT + LINK |
//! | DELETE | `/goals/{id}/links/{item_id}` | 200 [`Goal`]; EDIT |
//! | POST  | `/goal-access-requests/{id}/accept` | 204; the item's owner lets the person in (D10) |
//! | POST  | `/goal-access-requests/{id}/decline` | 204; the item's owner refuses (D10) |

use axum::extract::{FromRef, Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;
use uuid::Uuid;

use crate::model::{CreateGoalRequest, Goal, UpdateGoalRequest};
use crate::progress::{GoalProgress, GoalProgressQuery};
use crate::service::GoalsService;

/// State of the goal routes.
#[derive(Clone)]
pub struct GoalsHttpState {
    pub goals: GoalsService,
    pub identity: IdentityService,
}

impl FromRef<GoalsHttpState> for IdentityService {
    fn from_ref(state: &GoalsHttpState) -> Self {
        state.identity.clone()
    }
}

/// The goal routes.
pub fn router(state: GoalsHttpState) -> Router {
    Router::new()
        .route("/goals", post(create_goal))
        .route("/goals/{id}", patch(update_goal).get(read_goal))
        .route("/goals/{id}/progress", get(read_progress))
        .route("/goals/{id}/completion", put(complete).delete(reopen))
        .route("/goals/{id}/links/{item_id}", put(link).delete(unlink))
        .route("/goal-access-requests/{id}/accept", post(accept_request))
        .route("/goal-access-requests/{id}/decline", post(decline_request))
        .with_state(state)
}

async fn create_goal(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateGoalRequest>,
) -> Result<(StatusCode, Json<Goal>), AppError> {
    let goal = state.goals.create(auth.user_id.as_uuid(), request).await?;
    Ok((StatusCode::CREATED, Json(goal)))
}

async fn read_goal(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<Json<Goal>, AppError> {
    state.goals.goal(auth.user_id.as_uuid(), id).await.map(Json)
}

async fn update_goal(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
    Json(request): Json<UpdateGoalRequest>,
) -> Result<Json<Goal>, AppError> {
    state
        .goals
        .update(auth.user_id.as_uuid(), id, request)
        .await
        .map(Json)
}

async fn complete(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<Json<Goal>, AppError> {
    state
        .goals
        .set_completed(auth.user_id.as_uuid(), id, true)
        .await
        .map(Json)
}

async fn reopen(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<Json<Goal>, AppError> {
    state
        .goals
        .set_completed(auth.user_id.as_uuid(), id, false)
        .await
        .map(Json)
}

async fn link(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path((id, item_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Goal>, AppError> {
    state
        .goals
        .link(auth.user_id.as_uuid(), id, item_id)
        .await
        .map(Json)
}

async fn unlink(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path((id, item_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Goal>, AppError> {
    state
        .goals
        .unlink(auth.user_id.as_uuid(), id, item_id)
        .await
        .map(Json)
}

async fn read_progress(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
    Query(query): Query<GoalProgressQuery>,
) -> Result<Json<GoalProgress>, AppError> {
    state
        .goals
        .progress(auth.user_id.as_uuid(), id, query)
        .await
        .map(Json)
}

async fn accept_request(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    state
        .goals
        .answer_access_request(auth.user_id.as_uuid(), id, true)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn decline_request(
    State(state): State<GoalsHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    state
        .goals
        .answer_access_request(auth.user_id.as_uuid(), id, false)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
