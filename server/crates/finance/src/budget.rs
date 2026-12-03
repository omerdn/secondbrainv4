//! The budget module (PRD M2, K2, T6.2.1): categories with a monthly limit. A category is an
//! item of kind `module:budget` with a tracker in TL that sums the month's spending and must stay
//! below the limit. Spending is entered, changed and removed through the tracker routes
//! (`/trackers/{id}/entries`); renaming and deleting a category through the item routes.

use identity::IdentityService;
use items::{ItemFilter, ItemsService, ModuleManifest, TeamPlacementRequest};
use kernel::{AppError, PageParams, PageRequest};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use tracking::{
    Aggregation, CreateTrackerRequest, Direction, Period, TrackerEntries, TrackerSummary,
    TrackerView,
};

/// The budget module's item kind.
pub const BUDGET_KIND: &str = "module:budget";

/// The currency budgets are kept in.
pub const BUDGET_UNIT: &str = "TL";

/// The budget module's manifest (M1).
pub const BUDGET: ModuleManifest = ModuleManifest {
    key: "budget",
    item_kinds: &[BUDGET_KIND, crate::subscriptions::SUBSCRIPTION_KIND],
};

/// The most categories one overview lists.
pub const CATEGORY_LIMIT: u32 = kernel::pagination::MAX_LIMIT;

/// `POST /budget/categories` body.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateBudgetCategoryRequest {
    pub name: String,
    /// Decimal string, in [`BUDGET_UNIT`].
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub monthly_limit: Decimal,
    /// A team's budget; personal when absent (V12).
    #[serde(default)]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A category with this month's spending (K2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct BudgetCategory {
    pub tracker: TrackerView,
    pub month: TrackerSummary,
}

/// `GET /budget`: the caller's visible categories and this month's totals (K2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct BudgetOverview {
    pub categories: Vec<BudgetCategory>,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub total_limit: Decimal,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub total_spent: Decimal,
    /// What is left of the total limit; never negative.
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub total_remaining: Decimal,
    /// Categories past their limit.
    pub over_limit: u32,
}

/// Totals of `categories`, in their order.
#[must_use]
pub fn overview(categories: Vec<BudgetCategory>) -> BudgetOverview {
    let total_limit: Decimal = categories.iter().map(|c| c.month.target_value).sum();
    let total_spent: Decimal = categories
        .iter()
        .map(|c| c.month.value.unwrap_or(Decimal::ZERO))
        .sum();
    let over_limit = categories.iter().filter(|c| c.month.over_limit).count();
    BudgetOverview {
        total_remaining: (total_limit - total_spent).max(Decimal::ZERO).normalize(),
        total_limit: total_limit.normalize(),
        total_spent: total_spent.normalize(),
        over_limit: u32::try_from(over_limit).unwrap_or(u32::MAX),
        categories,
    }
}

/// The budget module's service. Cheap to clone.
#[derive(Clone)]
pub struct Budget {
    pub items: ItemsService,
    pub trackers: TrackerEntries,
    pub identity: IdentityService,
}

impl Budget {
    /// Creates a category: a monthly "stay below" tracker in TL (K2).
    ///
    /// # Errors
    /// [`AppError::Validation`] for a bad name or limit, or while the module is off for the owner;
    /// team placement errors as for any team item; [`AppError::Internal`].
    pub async fn create_category(
        &self,
        actor: Uuid,
        request: CreateBudgetCategoryRequest,
    ) -> Result<BudgetCategory, AppError> {
        let tracker = self
            .trackers
            .create_tracker_of_kind(
                actor,
                BUDGET_KIND,
                CreateTrackerRequest {
                    title: request.name,
                    description: None,
                    unit: BUDGET_UNIT.into(),
                    target_value: request.monthly_limit,
                    period: Period::Month,
                    aggregation: Aggregation::Sum,
                    direction: Direction::Limit,
                    team: request.team,
                },
            )
            .await?;
        let month = self.trackers.summary(actor, tracker.item.id).await?;
        Ok(BudgetCategory { tracker, month })
    }

    /// The categories the caller can see, by name, with this month's spending and totals.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn overview(&self, actor: Uuid) -> Result<BudgetOverview, AppError> {
        let page = PageRequest::from_params(PageParams {
            limit: Some(CATEGORY_LIMIT),
            cursor: None,
        })?;
        let filter = ItemFilter {
            kinds: Some(vec![BUDGET_KIND.into()]),
            ..ItemFilter::default()
        };
        let mut found = self.items.filter_items(actor, &filter, &page).await?.items;
        found.sort_by_cached_key(|item| (item.title.to_lowercase(), item.id));
        let mut categories = Vec::with_capacity(found.len());
        for item in found {
            categories.push(BudgetCategory {
                tracker: self.trackers.tracker(actor, item.id).await?,
                month: self.trackers.summary(actor, item.id).await?,
            });
        }
        Ok(overview(categories))
    }
}
