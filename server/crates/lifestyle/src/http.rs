//! Series endpoints (T6.3.1). Mount inside `idempotency::protect` and behind
//! `items::modules::gate` with [`crate::SERIES`]: they answer 404 while the module is off (M1).
//!
//! | Method | Path | Response |
//! |---|---|---|
//! | GET    | `/series` | 200 [`Show`]s: visible series and films, unfinished first |
//! | POST   | `/series` | 201 [`Show`]; body [`CreateShowRequest`] |
//!
//! Progress goes through `/trackers/{id}/entries` (the last episode watched), renaming, sharing
//! and deleting through `/items/{id}`.

use axum::extract::{FromRef, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;

use crate::series::{CreateShowRequest, Series, Show};

impl FromRef<Series> for IdentityService {
    fn from_ref(series: &Series) -> Self {
        series.identity.clone()
    }
}

/// The series routes; the app wraps them in the module gate.
pub fn series_router(series: Series) -> Router {
    Router::new()
        .route("/series", get(list_shows).post(create_show))
        .with_state(series)
}

async fn list_shows(
    State(series): State<Series>,
    Authenticated(auth): Authenticated,
) -> Result<Json<Vec<Show>>, AppError> {
    series.list(auth.user_id.as_uuid()).await.map(Json)
}

async fn create_show(
    State(series): State<Series>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateShowRequest>,
) -> Result<(StatusCode, Json<Show>), AppError> {
    let show = series.create(auth.user_id.as_uuid(), request).await?;
    Ok((StatusCode::CREATED, Json(show)))
}
