//! Wrapped endpoint (OZ2, T7.3.1). Mount inside `idempotency::protect`.
//!
//! | Method | Path | Response |
//! |---|---|---|
//! | GET | `/wrapped?period=week\|month\|year` | 200 [`Wrapped`]: the last finished period |

use axum::extract::{FromRef, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;

use super::{Wrapped, WrappedQuery, WrappedService};

#[derive(Clone)]
pub struct WrappedHttpState {
    pub wrapped: WrappedService,
    pub identity: IdentityService,
}

impl FromRef<WrappedHttpState> for IdentityService {
    fn from_ref(state: &WrappedHttpState) -> Self {
        state.identity.clone()
    }
}

pub fn router(state: WrappedHttpState) -> Router {
    Router::new()
        .route("/wrapped", get(wrapped))
        .with_state(state)
}

async fn wrapped(
    State(state): State<WrappedHttpState>,
    Authenticated(auth): Authenticated,
    Query(query): Query<WrappedQuery>,
) -> Result<Json<Wrapped>, AppError> {
    state
        .wrapped
        .wrapped(auth.user_id.as_uuid(), query.period)
        .await
        .map(Json)
}
