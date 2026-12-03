//! Series and films (PRD M3, AK5, T6.3.1). A series is an item of kind `module:series` with a
//! tracker of its episodes: each entry is the last episode someone watched, the tracker keeps the
//! highest, over all time, and the target is the episode count. A film is a `module:series-film`
//! with a single part. Shared with friends like any item, each person's progress shows side by
//! side (`TrackerSummary::people`). Progress is entered through the tracker routes
//! (`/trackers/{id}/entries`); renaming, sharing and deleting through the item routes.

use items::{ModuleManifest, TeamPlacementRequest};
use kernel::AppError;
use kernel::validation::{FieldError, FieldErrorCode, ValidationErrors};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tracking::{TrackerSummary, TrackerView};
use ts_rs::TS;
use uuid::Uuid;

use crate::progress::{NewProgress, ProgressItems};

/// A series' item kind.
pub const SERIES_KIND: &str = "module:series";

/// A film's item kind.
pub const FILM_KIND: &str = "module:series-film";

/// The series module's manifest (M1).
pub const SERIES: ModuleManifest = ModuleManifest {
    key: "series",
    item_kinds: &[SERIES_KIND, FILM_KIND],
};

/// The most episodes a series can have.
pub const MAX_EPISODES: u32 = 10_000;

/// Whether it is a series or a film.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShowKind {
    Series,
    Film,
}

/// `POST /series` body.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateShowRequest {
    pub name: String,
    pub kind: ShowKind,
    /// A series' episode count (1–10,000); not given for a film.
    #[serde(default)]
    #[ts(optional)]
    pub episodes: Option<u32>,
    /// A team's series; personal when absent (V12).
    #[serde(default)]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A series or film with everyone's progress (AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Show {
    pub kind: ShowKind,
    pub tracker: TrackerView,
    pub progress: TrackerSummary,
}

fn check(request: &CreateShowRequest) -> Result<Decimal, AppError> {
    let mut errors = ValidationErrors::new();
    let target = match (request.kind, request.episodes) {
        (ShowKind::Series, Some(episodes)) if (1..=MAX_EPISODES).contains(&episodes) => {
            Decimal::from(episodes)
        }
        (ShowKind::Series, _) => {
            errors.push(FieldError::new(
                "episodes",
                FieldErrorCode::OutOfRange,
                format!("a series has 1 to {MAX_EPISODES} episodes"),
            ));
            Decimal::ONE
        }
        (ShowKind::Film, None) => Decimal::ONE,
        (ShowKind::Film, Some(_)) => {
            errors.push(FieldError::new(
                "episodes",
                FieldErrorCode::Invalid,
                "a film has no episodes",
            ));
            Decimal::ONE
        }
    };
    errors.into_result().map(|()| target)
}

fn kind_of(view: &TrackerView) -> ShowKind {
    if view.item.kind == FILM_KIND {
        ShowKind::Film
    } else {
        ShowKind::Series
    }
}

/// The series module's service. Cheap to clone.
#[derive(Clone)]
pub struct Series(pub ProgressItems);

impl Series {
    /// Adds a series (up to its episode count) or a film (a single part).
    ///
    /// # Errors
    /// [`AppError::Validation`] for a bad name or episode count, or while the module is off for
    /// the owner; team placement errors as for any team item; [`AppError::Internal`].
    pub async fn create(&self, actor: Uuid, request: CreateShowRequest) -> Result<Show, AppError> {
        let total = check(&request)?;
        let (kind, unit) = match request.kind {
            ShowKind::Series => (SERIES_KIND, ("bölüm", "episode")),
            ShowKind::Film => (FILM_KIND, ("film", "film")),
        };
        let (tracker, progress) = self
            .0
            .create(
                actor,
                NewProgress {
                    kind,
                    name: request.name,
                    unit,
                    total,
                    team: request.team,
                },
            )
            .await?;
        Ok(Show {
            kind: request.kind,
            tracker,
            progress,
        })
    }

    /// The series and films the caller can see: unfinished ones first, then by name.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn list(&self, actor: Uuid) -> Result<Vec<Show>, AppError> {
        Ok(self
            .0
            .list(actor, &[SERIES_KIND, FILM_KIND])
            .await?
            .into_iter()
            .map(|(tracker, progress)| Show {
                kind: kind_of(&tracker),
                tracker,
                progress,
            })
            .collect())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn request(kind: ShowKind, episodes: Option<u32>) -> CreateShowRequest {
        CreateShowRequest {
            name: "Dizi".into(),
            kind,
            episodes,
            team: None,
        }
    }

    #[test]
    fn a_series_needs_episodes_and_a_film_has_none() {
        assert_eq!(
            check(&request(ShowKind::Series, Some(10))).unwrap(),
            Decimal::from(10)
        );
        assert_eq!(check(&request(ShowKind::Film, None)).unwrap(), Decimal::ONE);
        for bad in [
            request(ShowKind::Series, None),
            request(ShowKind::Series, Some(0)),
            request(ShowKind::Series, Some(MAX_EPISODES + 1)),
            request(ShowKind::Film, Some(1)),
        ] {
            assert!(matches!(check(&bad), Err(AppError::Validation(_))));
        }
    }
}
