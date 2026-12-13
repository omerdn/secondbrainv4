//! Tracker definitions: create, read, change (PRD T1, T5, K1, T1.3.5). A tracker is created
//! together with its item in one transaction, so neither can exist without the other.

use access::Perms;
use items::Validate as _;
use items::{CreateItemRequest, Item, TouchAction};
use kernel::validation::{max_chars, non_blank};
use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use rust_decimal::Decimal;
use uuid::Uuid;

pub use contracts::tracking::{CreateTrackerRequest, TrackerView, UpdateTrackerRequest};

use crate::model::{NewTracker, OwnerKind, Period, Tracker};
use crate::repo::{self, TrackerChanges};
use crate::service::{TrackerEntries, VALUE_LIMIT, VALUE_MAX_SCALE};

pub const UNIT_MAX_CHARS: usize = 30;

fn view(item: Item, tracker: Tracker) -> TrackerView {
    TrackerView {
        item,
        unit: tracker.unit,
        target_value: tracker.target_value.normalize(),
        period: tracker.period,
        aggregation: tracker.aggregation,
        direction: tracker.direction,
        owner_kind: tracker.owner_kind,
        created_at: tracker.created_at,
        updated_at: tracker.updated_at,
    }
}

fn check_unit(errors: &mut ValidationErrors, unit: &str) {
    errors.check(non_blank("unit", unit));
    errors.check(max_chars("unit", unit, UNIT_MAX_CHARS));
}

fn check_target(errors: &mut ValidationErrors, target: Decimal) {
    if target <= Decimal::ZERO || target >= VALUE_LIMIT {
        errors.push(FieldError::new(
            "target_value",
            FieldErrorCode::OutOfRange,
            "must be positive and below 10^16",
        ));
    }
    if target.normalize().scale() > VALUE_MAX_SCALE {
        errors.push(FieldError::new(
            "target_value",
            FieldErrorCode::Invalid,
            format!("at most {VALUE_MAX_SCALE} decimal places"),
        ));
    }
}

fn check_period(errors: &mut ValidationErrors, period: Period) {
    if let Period::Range { start, end } = period
        && start > end
    {
        errors.push(FieldError::new(
            "period",
            FieldErrorCode::Invalid,
            "the range must not end before it starts",
        ));
    }
}

fn check_create(request: &CreateTrackerRequest) -> Result<(), AppError> {
    let mut errors = ValidationErrors::new();
    check_unit(&mut errors, request.unit.trim());
    check_target(&mut errors, request.target_value);
    check_period(&mut errors, request.period);
    errors.into_result()
}

fn checked_changes(request: UpdateTrackerRequest) -> Result<TrackerChanges, AppError> {
    let mut errors = ValidationErrors::new();
    let unit = request.unit.map(|unit| unit.trim().to_owned());
    if let Some(unit) = &unit {
        check_unit(&mut errors, unit);
    }
    if let Some(target) = request.target_value {
        check_target(&mut errors, target);
    }
    if let Some(period) = request.period {
        check_period(&mut errors, period);
    }
    let changes = TrackerChanges {
        unit,
        target_value: request.target_value,
        period: request.period,
        aggregation: request.aggregation,
        direction: request.direction,
    };
    if changes == TrackerChanges::default() {
        errors.push(FieldError::new(
            "unit",
            FieldErrorCode::Required,
            "nothing to change",
        ));
    }
    errors.into_result()?;
    Ok(changes)
}

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

impl TrackerEntries {
    /// Creates a personal tracker: its item and definition, in one transaction.
    ///
    /// # Errors
    /// [`AppError::Validation`] for an invalid definition, or [`AppError::Internal`].
    pub async fn create_tracker(
        &self,
        actor: Uuid,
        request: CreateTrackerRequest,
    ) -> Result<TrackerView, AppError> {
        self.create_tracker_of_kind(actor, "tracker", request).await
    }

    /// [`Self::create_tracker`] for an add-on module's item kind, e.g. a budget category
    /// (`module:budget`): modules are specialised trackers (PRD T4, M1).
    ///
    /// # Errors
    /// As [`Self::create_tracker`]; [`AppError::Validation`] also while the module is off for the
    /// owner.
    pub async fn create_tracker_of_kind(
        &self,
        actor: Uuid,
        kind: &str,
        request: CreateTrackerRequest,
    ) -> Result<TrackerView, AppError> {
        check_create(&request)?;
        let new_item = CreateItemRequest {
            kind: kind.into(),
            title: request.title,
            description: request.description,
        }
        .validate()?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let item = self
            .items
            .create_placed_in(&mut tx, actor, new_item, request.team)
            .await?;
        let definition = NewTracker {
            item_id: item.id,
            unit: request.unit.trim().to_owned(),
            target_value: request.target_value,
            period: request.period,
            aggregation: request.aggregation,
            direction: request.direction,
            owner_kind: OwnerKind::Standalone,
        };
        let tracker = repo::insert_tracker(&mut *tx, &definition, now)
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        Ok(view(item, tracker))
    }

    /// A tracker with its item (VIEW).
    ///
    /// # Errors
    /// [`AppError::NotFound`] if it is not visible or the item has no tracker, or
    /// [`AppError::Internal`].
    pub async fn tracker(&self, actor: Uuid, id: Uuid) -> Result<TrackerView, AppError> {
        let item = self.items.get(actor, id).await?;
        let tracker = repo::get_tracker(&self.pool, id)
            .await
            .map_err(internal)?
            .ok_or(AppError::NotFound)?;
        Ok(view(item, tracker))
    }

    /// Changes a tracker's definition (EDIT). Past entries stay as they are.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Forbidden`], [`AppError::Validation`],
    /// [`AppError::Conflict`] for an item in the trash, or [`AppError::Internal`].
    pub async fn update_tracker(
        &self,
        actor: Uuid,
        id: Uuid,
        request: UpdateTrackerRequest,
    ) -> Result<TrackerView, AppError> {
        self.permissions
            .require(&self.pool, actor, id, Perms::EDIT)
            .await?;
        self.require_live_tracker(actor, id).await?;
        let changes = checked_changes(request)?;
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let tracker = repo::update_tracker(&mut *tx, id, &changes, self.clock.now())
            .await
            .map_err(internal)?
            .ok_or(AppError::NotFound)?;
        self.items
            .touch(&mut tx, id, TouchAction::Edited)
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        let item = self.items.get(actor, id).await?;
        Ok(view(item, tracker))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::model::{Aggregation, Direction};

    fn request() -> CreateTrackerRequest {
        CreateTrackerRequest {
            team: None,
            title: "Reading".into(),
            description: None,
            unit: "sayfa".into(),
            target_value: Decimal::from(300),
            period: Period::Total,
            aggregation: Aggregation::Sum,
            direction: Direction::Increase,
        }
    }

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 5, d).unwrap()
    }

    #[test]
    fn valid_definition() {
        assert!(check_create(&request()).is_ok());
        let ranged = CreateTrackerRequest {
            team: None,
            period: Period::Range {
                start: day(1),
                end: day(1),
            },
            target_value: Decimal::new(12_345, 4),
            ..request()
        };
        assert!(check_create(&ranged).is_ok());
    }

    #[test]
    fn invalid_definitions() {
        let bad = [
            CreateTrackerRequest {
                team: None,
                unit: "  ".into(),
                ..request()
            },
            CreateTrackerRequest {
                team: None,
                unit: "x".repeat(UNIT_MAX_CHARS + 1),
                ..request()
            },
            CreateTrackerRequest {
                team: None,
                target_value: Decimal::ZERO,
                ..request()
            },
            CreateTrackerRequest {
                team: None,
                target_value: Decimal::from(-1),
                ..request()
            },
            CreateTrackerRequest {
                team: None,
                target_value: VALUE_LIMIT,
                ..request()
            },
            CreateTrackerRequest {
                team: None,
                target_value: Decimal::new(12_345, 5),
                ..request()
            },
            CreateTrackerRequest {
                team: None,
                period: Period::Range {
                    start: day(2),
                    end: day(1),
                },
                ..request()
            },
        ];
        for item in bad {
            assert!(check_create(&item).is_err(), "{item:?}");
        }
    }

    #[test]
    fn update_validation() {
        assert!(checked_changes(UpdateTrackerRequest::default()).is_err());
        let trimmed = UpdateTrackerRequest {
            unit: Some(" dakika ".into()),
            ..UpdateTrackerRequest::default()
        };
        assert_eq!(
            checked_changes(trimmed).unwrap().unit.as_deref(),
            Some("dakika")
        );
        let changes = UpdateTrackerRequest {
            direction: Some(Direction::Limit),
            aggregation: Some(Aggregation::Max),
            ..UpdateTrackerRequest::default()
        };
        assert!(checked_changes(changes).is_ok());
        for bad in [
            UpdateTrackerRequest {
                unit: Some(" ".into()),
                ..UpdateTrackerRequest::default()
            },
            UpdateTrackerRequest {
                target_value: Some(Decimal::ZERO),
                ..UpdateTrackerRequest::default()
            },
            UpdateTrackerRequest {
                period: Some(Period::Range {
                    start: day(2),
                    end: day(1),
                }),
                ..UpdateTrackerRequest::default()
            },
        ] {
            assert!(checked_changes(bad).is_err());
        }
    }

    #[test]
    fn period_json_shape() {
        let week: Period = serde_json_period(r#"{"type":"week"}"#);
        assert_eq!(week, Period::Week);
        let range: Period =
            serde_json_period(r#"{"type":"range","start":"2026-05-01","end":"2026-05-02"}"#);
        assert_eq!(
            range,
            Period::Range {
                start: day(1),
                end: day(2)
            }
        );
    }

    fn serde_json_period(raw: &str) -> Period {
        serde_json::from_str(raw).unwrap()
    }
}
