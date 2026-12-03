//! `finance`: the subscription and budget package of add-on modules (PRD M1, M2, ARCHITECTURE
//! §13). Each module is a specialised tracker (PRD T4) and works through the `tracking` and
//! `items` services; only subscriptions keep tables of their own.
//!
//! - [`budget`]: monthly budget categories, each a "stay below" tracker in TL (K2, T6.2.1).
//! - [`subscriptions`]: monthly or yearly fees written to a category on each renewal day, with a
//!   reminder before it (M2, T6.2.2).

pub mod budget;
pub mod http;
pub mod subscriptions;

pub use budget::{
    BUDGET, BUDGET_KIND, BUDGET_UNIT, Budget, BudgetCategory, BudgetOverview,
    CreateBudgetCategoryRequest,
};
pub use subscriptions::{
    CreateSubscriptionRequest, Every, SUBSCRIPTION_KIND, Subscription, SubscriptionRenewalDue,
    Subscriptions,
};
