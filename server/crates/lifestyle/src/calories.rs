//! Calories (PRD M3, K2, T6.3.3). A calorie limit is an item of kind `module:calories` with a
//! tracker in kcal that sums the day's meals and must stay below the daily limit, like a budget
//! category by the day. Meals are entered, changed and removed through the tracker routes
//! (`/trackers/{id}/entries`, the meal's name in the entry's note); renaming, sharing and
//! deleting through the item routes. Shared with friends, each person's day shows side by side
//! (AK5).

use identity::IdentityService;
use items::{ItemFilter, ItemsService, ModuleManifest, TeamPlacementRequest};
use kernel::validation::{FieldError, FieldErrorCode, ValidationErrors};
use kernel::{AppError, PageParams, PageRequest};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tracking::{
    Aggregation, CreateTrackerRequest, Direction, Period, TrackerEntries, TrackerSummary,
    TrackerView,
};
use ts_rs::TS;
use uuid::Uuid;

use crate::progress::LIST_LIMIT;

/// A calorie limit's item kind.
pub const CALORIES_KIND: &str = "module:calories";

/// The calories module's manifest (M1).
pub const CALORIES: ModuleManifest = ModuleManifest {
    key: "calories",
    item_kinds: &[CALORIES_KIND],
};

/// The unit calories are counted in.
pub const KCAL: &str = "kcal";

/// The highest daily limit.
pub const MAX_DAILY_LIMIT: u32 = 20_000;

/// `POST /calories` body.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateCalorieLimitRequest {
    pub name: String,
    /// kcal a day (1–20,000).
    pub daily_limit: u32,
    /// A team's limit; personal when absent (V12).
    #[serde(default)]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A calorie limit with today's meals summed (K2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CalorieLimit {
    pub tracker: TrackerView,
    pub today: TrackerSummary,
}

fn check(request: &CreateCalorieLimitRequest) -> Result<Decimal, AppError> {
    let mut errors = ValidationErrors::new();
    if !(1..=MAX_DAILY_LIMIT).contains(&request.daily_limit) {
        errors.push(FieldError::new(
            "daily_limit",
            FieldErrorCode::OutOfRange,
            format!("1 to {MAX_DAILY_LIMIT}"),
        ));
    }
    errors
        .into_result()
        .map(|()| Decimal::from(request.daily_limit))
}

/// The calories module's service. Cheap to clone.
#[derive(Clone)]
pub struct Calories {
    pub items: ItemsService,
    pub trackers: TrackerEntries,
    pub identity: IdentityService,
}

impl Calories {
    /// Adds a daily limit: a "stay below" tracker in kcal, summed by the day.
    ///
    /// # Errors
    /// [`AppError::Validation`] for a bad name or limit, or while the module is off for the
    /// owner; team placement errors as for any team item; [`AppError::Internal`].
    pub async fn create(
        &self,
        actor: Uuid,
        request: CreateCalorieLimitRequest,
    ) -> Result<CalorieLimit, AppError> {
        let limit = check(&request)?;
        let tracker = self
            .trackers
            .create_tracker_of_kind(
                actor,
                CALORIES_KIND,
                CreateTrackerRequest {
                    title: request.name,
                    description: None,
                    unit: KCAL.into(),
                    target_value: limit,
                    period: Period::Day,
                    aggregation: Aggregation::Sum,
                    direction: Direction::Limit,
                    team: request.team,
                },
            )
            .await?;
        let today = self.trackers.summary(actor, tracker.item.id).await?;
        Ok(CalorieLimit { tracker, today })
    }

    /// The limits the caller can see, by name, with today's total.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn list(&self, actor: Uuid) -> Result<Vec<CalorieLimit>, AppError> {
        let page = PageRequest::from_params(PageParams {
            limit: Some(LIST_LIMIT),
            cursor: None,
        })?;
        let filter = ItemFilter {
            kinds: Some(vec![CALORIES_KIND.into()]),
            ..ItemFilter::default()
        };
        let mut found = self.items.filter_items(actor, &filter, &page).await?.items;
        found.sort_by_cached_key(|item| (item.title.to_lowercase(), item.id));
        let mut limits = Vec::with_capacity(found.len());
        for item in found {
            limits.push(CalorieLimit {
                tracker: self.trackers.tracker(actor, item.id).await?,
                today: self.trackers.summary(actor, item.id).await?,
            });
        }
        Ok(limits)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_daily_limit_is_1_to_20000_kcal() {
        let request = |daily_limit| CreateCalorieLimitRequest {
            name: "Kalori".into(),
            daily_limit,
            team: None,
        };
        assert_eq!(check(&request(2000)).unwrap(), Decimal::from(2000));
        for bad in [0, MAX_DAILY_LIMIT + 1] {
            assert!(matches!(check(&request(bad)), Err(AppError::Validation(_))));
        }
    }
}
