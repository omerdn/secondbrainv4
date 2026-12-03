//! What the progress modules share (series, books): an item whose tracker keeps the furthest
//! point each person reached, over all time, up to a total (episodes, pages, lessons). Entries go
//! through the tracker routes; shared with friends, each person's point shows side by side
//! (`TrackerSummary::people`, AK5).

use identity::{IdentityService, UserId};
use items::{ItemFilter, ItemsService, TeamPlacementRequest};
use kernel::{AppError, PageParams, PageRequest};
use rust_decimal::Decimal;
use tracking::{
    Aggregation, CreateTrackerRequest, Direction, Period, TrackerEntries, TrackerSummary,
    TrackerView,
};
use uuid::Uuid;

/// The most items one module list holds.
pub const LIST_LIMIT: u32 = kernel::pagination::MAX_LIMIT;

/// Whether a BCP 47 tag is Turkish, for units written in the creator's language: the generic
/// tracker screens show the unit after the value ("5 bölüm").
#[must_use]
pub fn turkish(locale: &str) -> bool {
    locale.split(['-', '_']).next() == Some("tr")
}

/// A progress tracker to create.
pub struct NewProgress<'a> {
    pub kind: &'a str,
    pub name: String,
    /// The unit as (Turkish, English).
    pub unit: (&'a str, &'a str),
    pub total: Decimal,
    pub team: Option<TeamPlacementRequest>,
}

/// The services a progress module works through. Cheap to clone.
#[derive(Clone)]
pub struct ProgressItems {
    pub items: ItemsService,
    pub trackers: TrackerEntries,
    pub identity: IdentityService,
}

impl ProgressItems {
    /// Creates the item and its tracker; returns it with everyone's progress.
    ///
    /// # Errors
    /// As `TrackerEntries::create_tracker_of_kind`; [`AppError::Internal`].
    pub async fn create(
        &self,
        actor: Uuid,
        new: NewProgress<'_>,
    ) -> Result<(TrackerView, TrackerSummary), AppError> {
        let locale = self
            .identity
            .current_user(UserId::from_uuid(actor))
            .await?
            .locale;
        let unit = if turkish(&locale) {
            new.unit.0
        } else {
            new.unit.1
        };
        let tracker = self
            .trackers
            .create_tracker_of_kind(
                actor,
                new.kind,
                CreateTrackerRequest {
                    title: new.name,
                    description: None,
                    unit: unit.into(),
                    target_value: new.total,
                    period: Period::Total,
                    aggregation: Aggregation::Max,
                    direction: Direction::Increase,
                    team: new.team,
                },
            )
            .await?;
        let progress = self.trackers.summary(actor, tracker.item.id).await?;
        Ok((tracker, progress))
    }

    /// The caller's visible items of `kinds`: unfinished ones first, then by name.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn list(
        &self,
        actor: Uuid,
        kinds: &[&str],
    ) -> Result<Vec<(TrackerView, TrackerSummary)>, AppError> {
        let page = PageRequest::from_params(PageParams {
            limit: Some(LIST_LIMIT),
            cursor: None,
        })?;
        let filter = ItemFilter {
            kinds: Some(kinds.iter().map(|&kind| kind.to_owned()).collect()),
            ..ItemFilter::default()
        };
        let found = self.items.filter_items(actor, &filter, &page).await?.items;
        let mut list = Vec::with_capacity(found.len());
        for item in found {
            list.push((
                self.trackers.tracker(actor, item.id).await?,
                self.trackers.summary(actor, item.id).await?,
            ));
        }
        list.sort_by_cached_key(|(tracker, progress)| {
            (
                finished(progress),
                tracker.item.title.to_lowercase(),
                tracker.item.id,
            )
        });
        Ok(list)
    }
}

/// Whether someone reached the total.
#[must_use]
pub fn finished(progress: &TrackerSummary) -> bool {
    progress
        .value
        .is_some_and(|value| value >= progress.target_value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_turkish_tags_are_turkish() {
        assert!(turkish("tr"));
        assert!(turkish("tr-TR"));
        assert!(turkish("tr_TR"));
        assert!(!turkish("en"));
        assert!(!turkish("trk"));
    }
}
