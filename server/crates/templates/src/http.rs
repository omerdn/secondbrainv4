//! Template endpoints. Mount inside `idempotency::protect`.
//!
//! | Method | Path | Response |
//! |---|---|---|
//! | GET    | `/templates` | 200 [`Template`]s: system, own, friends' (query [`TemplateQuery`]) |
//! | POST   | `/templates` | 201 [`Template`]; body [`CreateTemplateRequest`]; goals only (ŞB1) |
//! | GET    | `/templates/{id}` | 200 [`Template`]; 404 when not visible (V9) |
//! | PATCH  | `/templates/{id}` | 200 [`Template`]; body [`UpdateTemplateRequest`]; own only |
//! | DELETE | `/templates/{id}` | 204; own only |
//! | POST   | `/templates/{id}/use` | 201 [`UsedTemplate`]: the new goal, its objects linked (ŞB2) |

use axum::extract::{FromRef, Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;
use uuid::Uuid;

use crate::model::{
    CreateTemplateRequest, Template, TemplateQuery, UpdateTemplateRequest, UseTemplateRequest,
    UsedTemplate,
};
use crate::service::TemplatesService;

/// State of the template routes.
#[derive(Clone)]
pub struct TemplatesHttpState {
    pub templates: TemplatesService,
    pub identity: IdentityService,
}

impl FromRef<TemplatesHttpState> for IdentityService {
    fn from_ref(state: &TemplatesHttpState) -> Self {
        state.identity.clone()
    }
}

/// The template routes.
pub fn router(state: TemplatesHttpState) -> Router {
    Router::new()
        .route("/templates", get(list).post(create))
        .route("/templates/{id}", get(read).patch(update).delete(remove))
        .route("/templates/{id}/use", post(use_template))
        .with_state(state)
}

async fn list(
    State(state): State<TemplatesHttpState>,
    Authenticated(auth): Authenticated,
    Query(query): Query<TemplateQuery>,
) -> Result<Json<Vec<Template>>, AppError> {
    state
        .templates
        .list(auth.user_id.as_uuid(), query)
        .await
        .map(Json)
}

async fn create(
    State(state): State<TemplatesHttpState>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateTemplateRequest>,
) -> Result<(StatusCode, Json<Template>), AppError> {
    let template = state
        .templates
        .create(auth.user_id.as_uuid(), request)
        .await?;
    Ok((StatusCode::CREATED, Json(template)))
}

async fn read(
    State(state): State<TemplatesHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<Json<Template>, AppError> {
    state
        .templates
        .get(auth.user_id.as_uuid(), id)
        .await
        .map(Json)
}

async fn update(
    State(state): State<TemplatesHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
    Json(request): Json<UpdateTemplateRequest>,
) -> Result<Json<Template>, AppError> {
    state
        .templates
        .update(auth.user_id.as_uuid(), id, request)
        .await
        .map(Json)
}

async fn remove(
    State(state): State<TemplatesHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    state.templates.delete(auth.user_id.as_uuid(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn use_template(
    State(state): State<TemplatesHttpState>,
    Authenticated(auth): Authenticated,
    Path(id): Path<Uuid>,
    Json(request): Json<UseTemplateRequest>,
) -> Result<(StatusCode, Json<UsedTemplate>), AppError> {
    let used = state
        .templates
        .use_template(auth.user_id.as_uuid(), id, request)
        .await?;
    Ok((StatusCode::CREATED, Json(used)))
}
