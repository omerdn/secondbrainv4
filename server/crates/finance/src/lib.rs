//! `finance`: the subscription and budget package of add-on modules (PRD M1, M2, ARCHITECTURE
//! §13). Each module is a specialised tracker (PRD T4): this crate keeps no tables of its own and
//! works through the `tracking` and `items` services.
//!
//! - [`budget`]: monthly budget categories, each a "stay below" tracker in TL (K2, T6.2.1).

pub mod budget;
pub mod http;

pub use budget::{
    BUDGET, BUDGET_KIND, BUDGET_UNIT, Budget, BudgetCategory, BudgetOverview,
    CreateBudgetCategoryRequest,
};
