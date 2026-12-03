//! Budget endpoints (T6.2.1). Mount inside `idempotency::protect` and behind
//! `items::modules::gate` with [`crate::BUDGET`]: they answer 404 while the module is off (M1).
//!
//! | Method | Path | Response |
//! |---|---|---|
//! | GET    | `/budget` | 200 [`BudgetOverview`]: visible categories with this month's spending |
//! | POST   | `/budget/categories` | 201 [`BudgetCategory`]; body [`CreateBudgetCategoryRequest`] |
//! | GET    | `/budget/subscriptions` | 200 [`Subscription`]s, soonest renewal first |
//! | POST   | `/budget/subscriptions` | 201 [`Subscription`]; body [`CreateSubscriptionRequest`] |
//!
//! Spending goes through `/trackers/{id}/entries`, the limit through `PATCH /trackers/{id}`,
//! renaming and deleting (also of subscriptions: archiving one cancels it) through `/items/{id}`.

use axum::extract::{FromRef, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;

use crate::budget::{Budget, BudgetCategory, BudgetOverview, CreateBudgetCategoryRequest};
use crate::subscriptions::{CreateSubscriptionRequest, Subscription, Subscriptions};

impl FromRef<Budget> for IdentityService {
    fn from_ref(budget: &Budget) -> Self {
        budget.identity.clone()
    }
}

impl FromRef<Subscriptions> for IdentityService {
    fn from_ref(subscriptions: &Subscriptions) -> Self {
        subscriptions.identity.clone()
    }
}

/// The budget routes; the app wraps them in the module gate.
pub fn router(budget: Budget, subscriptions: Subscriptions) -> Router {
    Router::new()
        .route("/budget", get(read_overview))
        .route("/budget/categories", post(create_category))
        .with_state(budget)
        .merge(
            Router::new()
                .route(
                    "/budget/subscriptions",
                    get(list_subscriptions).post(create_subscription),
                )
                .with_state(subscriptions),
        )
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

async fn list_subscriptions(
    State(subscriptions): State<Subscriptions>,
    Authenticated(auth): Authenticated,
) -> Result<Json<Vec<Subscription>>, AppError> {
    subscriptions.list(auth.user_id.as_uuid()).await.map(Json)
}

async fn create_subscription(
    State(subscriptions): State<Subscriptions>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateSubscriptionRequest>,
) -> Result<(StatusCode, Json<Subscription>), AppError> {
    let subscription = subscriptions
        .create(auth.user_id.as_uuid(), request)
        .await?;
    Ok((StatusCode::CREATED, Json(subscription)))
}
