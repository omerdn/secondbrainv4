//! Belongings (PRD M3, T6.3.4): "what did I put where at home". A belonging is an item of kind
//! `module:belongings`; its title is the thing and its description is the place, so search and
//! the item screens find and show it with no table of its own. Moving it is changing the place
//! through `PATCH /items/{id}` (`description`); renaming, sharing and deleting go through the
//! item routes too. No photos: there are no file uploads (PRD §17).

use identity::IdentityService;
use items::Validate as _;
use items::{
    CreateItemRequest, CreateTeamItemRequest, Item, ItemFilter, ItemsService, ModuleManifest,
    TeamPlacementRequest,
};
use kernel::validation::{FieldError, FieldErrorCode, ValidationErrors};
use kernel::{AppError, PageParams, PageRequest};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::progress::LIST_LIMIT;

/// A belonging's item kind.
pub const BELONGING_KIND: &str = "module:belongings";

/// The belongings module's manifest (M1).
pub const BELONGINGS: ModuleManifest = ModuleManifest {
    key: "belongings",
    item_kinds: &[BELONGING_KIND],
};

/// The longest place, in characters.
pub const MAX_PLACE: usize = 200;

/// `POST /belongings` body.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateBelongingRequest {
    /// The thing, e.g. "Pasaport".
    pub name: String,
    /// Where it is, e.g. "Yatak odası, çekmece" (1–200 characters).
    pub place: String,
    /// A team's belonging (a shared home); personal when absent (V12).
    #[serde(default)]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A belonging and its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Belonging {
    pub item: Item,
    /// The item's description; empty if someone cleared it through the item routes.
    pub place: String,
}

impl From<Item> for Belonging {
    fn from(item: Item) -> Self {
        Self {
            place: item.description.clone().unwrap_or_default(),
            item,
        }
    }
}

fn check_place(place: &str) -> Result<String, AppError> {
    let place = place.trim();
    let mut errors = ValidationErrors::new();
    if place.is_empty() {
        errors.push(FieldError::new(
            "place",
            FieldErrorCode::Required,
            "where it is",
        ));
    } else if place.chars().count() > MAX_PLACE {
        errors.push(FieldError::new(
            "place",
            FieldErrorCode::TooLong,
            format!("at most {MAX_PLACE} characters"),
        ));
    }
    errors.into_result().map(|()| place.to_owned())
}

/// Where-to-sort key: by place, then by thing, case-insensitively.
fn order(belonging: &Belonging) -> (String, String, Uuid) {
    (
        belonging.place.to_lowercase(),
        belonging.item.title.to_lowercase(),
        belonging.item.id,
    )
}

/// The belongings module's service. Cheap to clone.
#[derive(Clone)]
pub struct Belongings {
    pub items: ItemsService,
    pub identity: IdentityService,
}

impl Belongings {
    /// Records where a thing is.
    ///
    /// # Errors
    /// [`AppError::Validation`] for a bad name or place, or while the module is off for the
    /// owner; team placement errors as for any team item; [`AppError::Internal`].
    pub async fn create(
        &self,
        actor: Uuid,
        request: CreateBelongingRequest,
    ) -> Result<Belonging, AppError> {
        let place = check_place(&request.place)?;
        let item = match request.team {
            None => {
                let new = CreateItemRequest {
                    kind: BELONGING_KIND.into(),
                    title: request.name,
                    description: Some(place),
                }
                .validate()?;
                self.items.create(actor, new).await?
            }
            Some(team) => {
                let new = CreateTeamItemRequest {
                    kind: BELONGING_KIND.into(),
                    title: request.name,
                    description: Some(place),
                    visibility: team.visibility,
                    assignees: team.assignees,
                    watchers: team.watchers,
                }
                .validate()?;
                self.items
                    .create_team_item(actor, team.team_id, new)
                    .await?
            }
        };
        Ok(item.into())
    }

    /// The belongings the caller can see, by place and then by name.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn list(&self, actor: Uuid) -> Result<Vec<Belonging>, AppError> {
        let page = PageRequest::from_params(PageParams {
            limit: Some(LIST_LIMIT),
            cursor: None,
        })?;
        let filter = ItemFilter {
            kinds: Some(vec![BELONGING_KIND.into()]),
            ..ItemFilter::default()
        };
        let mut found: Vec<Belonging> = self
            .items
            .filter_items(actor, &filter, &page)
            .await?
            .items
            .into_iter()
            .map(Belonging::from)
            .collect();
        found.sort_by_cached_key(order);
        Ok(found)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_needed_and_kept_short() {
        assert_eq!(check_place("  Çekmece ").unwrap(), "Çekmece");
        assert!(check_place(" ").is_err());
        assert!(check_place(&"ç".repeat(MAX_PLACE)).is_ok());
        assert!(check_place(&"ç".repeat(MAX_PLACE + 1)).is_err());
    }
}
