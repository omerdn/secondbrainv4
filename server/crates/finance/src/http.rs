//! Budget endpoints (T6.2.1). Mount inside `idempotency::protect` and behind
//! `items::modules::gate` with [`crate::BUDGET`]: they answer 404 while the module is off (M1).
//!
//! | Method | Path | Response |
//! |---|---|---|
//! | GET    | `/budget` | 200 [`BudgetOverview`]: visible categories with this month's spending |
//! | POST   | `/budget/categories` | 201 [`BudgetCategory`]; body [`CreateBudgetCategoryRequest`] |
//!
//! Spending goes through `/trackers/{id}/entries`, the limit through `PATCH /trackers/{id}`,
//! renaming and deleting through `/items/{id}`.

use axum::extract::{FromRef, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;

use crate::budget::{Budget, BudgetCategory, BudgetOverview, CreateBudgetCategoryRequest};

impl FromRef<Budget> for IdentityService {
    fn from_ref(budget: &Budget) -> Self {
        budget.identity.clone()
    }
}

/// The budget routes; the app wraps them in the module gate.
pub fn router(budget: Budget) -> Router {
    Router::new()
        .route("/budget", get(read_overview))
        .route("/budget/categories", post(create_category))
        .with_state(budget)
}

async fn read_overview(
    State(budget): State<Budget>,
    Authenticated(auth): Authenticated,
) -> Result<Json<BudgetOverview>, AppError> {
    budget.overview(auth.user_id.as_uuid()).await.map(Json)
}

async fn create_category(
    State(budget): State<Budget>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateBudgetCategoryRequest>,
) -> Result<(StatusCode, Json<BudgetCategory>), AppError> {
    let category = budget
        .create_category(auth.user_id.as_uuid(), request)
        .await?;
    Ok((StatusCode::CREATED, Json(category)))
}
