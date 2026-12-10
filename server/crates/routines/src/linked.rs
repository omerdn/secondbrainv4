//! A routine's linked trackers (PRD R14, T7.7.29): "Takibe işle". The link is set from the
//! routine, only between items of one owner with the same members; from then on their members
//! stay the same (`items`) and each completion can write an amount to every linked tracker.

use access::Perms;
use items::Item;
use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tracking::{Aggregation, OwnerKind};
use ts_rs::TS;
use uuid::Uuid;

use crate::service::RoutinesService;

/// Most trackers one routine writes to.
pub const LINKED_TRACKERS_MAX: usize = 10;

/// `PUT /routines/{id}/trackers` body: the trackers the routine writes to from now on.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct SetRoutineTrackersRequest {
    pub tracker_ids: Vec<Uuid>,
}

/// A tracker the routine writes to, as the caller sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LinkedTracker {
    pub item: Item,
    pub unit: String,
    pub aggregation: Aggregation,
    /// The caller's latest value on it, offered again when they complete the routine (R14).
    #[serde(with = "rust_decimal::serde::str_option")]
    #[ts(type = "string | null")]
    pub last_value: Option<Decimal>,
}

/// An amount for one linked tracker in `POST /routines/{id}/completions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct TrackerAmount {
    pub tracker_id: Uuid,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub value: Decimal,
}

fn internal(err: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(Box::new(err))
}

fn refuse(message: &'static str) -> AppError {
    ValidationErrors::from(FieldError::new(
        "tracker_ids",
        FieldErrorCode::Invalid,
        message,
    ))
    .into()
}

/// Values a tracker stores: at most 4 decimals and below 10^16, like any entry.
pub(crate) fn check_amount(value: Decimal) -> Result<(), AppError> {
    if value.normalize().scale() > 4 || value.abs() >= Decimal::from(10_i64.pow(16)) {
        return Err(ValidationErrors::from(FieldError::new(
            "entries",
            FieldErrorCode::Invalid,
            "at most 4 decimals and 16 digits",
        ))
        .into());
    }
    Ok(())
}

impl RoutinesService {
    /// Checks the amounts of a completion: each for a different tracker linked to the routine.
    pub(crate) async fn check_amounts(
        &self,
        routine: Uuid,
        amounts: Vec<TrackerAmount>,
    ) -> Result<Vec<tracking::RoutineEntryValue>, AppError> {
        if amounts.is_empty() {
            return Ok(Vec::new());
        }
        let linked = self.items.trackers_of_routine(routine).await?;
        let mut seen = Vec::new();
        let mut values = Vec::new();
        for amount in amounts {
            if !linked.contains(&amount.tracker_id) || seen.contains(&amount.tracker_id) {
                return Err(ValidationErrors::from(FieldError::new(
                    "entries",
                    FieldErrorCode::Invalid,
                    "one amount for each linked tracker",
                ))
                .into());
            }
            check_amount(amount.value)?;
            seen.push(amount.tracker_id);
            values.push(tracking::RoutineEntryValue {
                tracker_id: amount.tracker_id,
                value: amount.value,
            });
        }
        Ok(values)
    }

    /// The routine's linked trackers the caller can view (VIEW on the routine).
    ///
    /// # Errors
    /// [`AppError::NotFound`] or [`AppError::Internal`].
    pub async fn linked_trackers(
        &self,
        actor: Uuid,
        routine: Uuid,
    ) -> Result<Vec<LinkedTracker>, AppError> {
        self.permissions
            .require(&self.pool, actor, routine, Perms::VIEW)
            .await?;
        let mut linked = Vec::new();
        for id in self.items.trackers_of_routine(routine).await? {
            let visible = self
                .permissions
                .check(&self.pool, actor, id, Perms::VIEW)
                .await
                .map_err(internal)?;
            if !visible {
                continue;
            }
            let item = self.items.get(actor, id).await?;
            let Some(definition) = tracking::repo::get_tracker(&self.pool, id)
                .await
                .map_err(internal)?
            else {
                continue;
            };
            let last_value = tracking::repo::last_value(&self.pool, id, actor)
                .await
                .map_err(internal)?
                .map(|value| value.normalize());
            linked.push(LinkedTracker {
                item,
                unit: definition.unit,
                aggregation: definition.aggregation,
                last_value,
            });
        }
        Ok(linked)
    }

    /// Sets the trackers the routine writes to (R14). Only the owner of the routine sets them,
    /// and only to trackers they own whose members are the routine's. Trackers left out are
    /// unlinked.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an item the caller cannot see, [`AppError::Forbidden`] for
    /// someone else's routine, [`AppError::Validation`] for a tracker R14 does not allow,
    /// [`AppError::Conflict`] for a routine in the trash, or [`AppError::Internal`].
    pub async fn set_trackers(
        &self,
        actor: Uuid,
        routine: Uuid,
        request: SetRoutineTrackersRequest,
    ) -> Result<Vec<LinkedTracker>, AppError> {
        self.require_live(actor, routine).await?;
        if self.items.owner_and_assignees(routine).await?.0 != Some(actor) {
            return Err(AppError::Forbidden);
        }
        let mut wanted = request.tracker_ids;
        wanted.sort_unstable();
        wanted.dedup();
        if wanted.len() > LINKED_TRACKERS_MAX {
            return Err(refuse("at most 10 trackers"));
        }
        let current = self.items.trackers_of_routine(routine).await?;
        for &tracker in wanted.iter().filter(|id| !current.contains(id)) {
            self.permissions
                .require(&self.pool, actor, tracker, Perms::VIEW)
                .await?;
            let item = self.items.get(actor, tracker).await?;
            if item.kind != "tracker" {
                return Err(refuse("only trackers can be linked"));
            }
            if item.deleted_at.is_some() {
                return Err(AppError::Conflict(
                    "the item is in the trash; restore it first".into(),
                ));
            }
            let standalone = tracking::repo::get_tracker(&self.pool, tracker)
                .await
                .map_err(internal)?
                .is_some_and(|d| d.owner_kind == OwnerKind::Standalone);
            if !standalone {
                return Err(refuse("only trackers can be linked"));
            }
            if self.items.owner_and_assignees(tracker).await?.0 != Some(actor) {
                return Err(refuse(
                    "the routine and the tracker must have the same owner",
                ));
            }
            if !self.items.same_members(routine, tracker).await? {
                return Err(refuse(
                    "the routine and the tracker must have the same members",
                ));
            }
        }
        for &tracker in current.iter().filter(|id| !wanted.contains(id)) {
            self.items
                .unlink_routine_from_tracker(actor, routine, tracker)
                .await?;
        }
        for &tracker in wanted.iter().filter(|id| !current.contains(id)) {
            self.items
                .link_routine_to_tracker(actor, routine, tracker)
                .await?;
        }
        self.linked_trackers(actor, routine).await
    }
}
