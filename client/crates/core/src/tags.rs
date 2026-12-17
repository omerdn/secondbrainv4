//! The tag strip and the app-wide tag filter (PRD `E5`–`E7`, ADR-0027).
//!
//! The strip's selection is kept on the device per user. While something is selected, the server
//! says which visible objects carry one of the selected tags, and every screen keeps only those
//! ([`Filter::keeps`]). Screens follow the filter through a [`TagFilter`].

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use tokio::sync::watch;
use uuid::Uuid;

use crate::contracts::items::{Tag, TaggedItemIds};
use crate::contracts::teams::Team;
use crate::state::{Query, Topic};

/// The most tags the server filters by at once (`TAGGED_IDS_MAX_TAGS`).
pub const MOST_SELECTED: usize = 50;

/// The tags the user sees, in their own order (`E5a`).
pub fn tags() -> Query<Vec<Tag>> {
    Query::new("/tags").about(Topic::Tags)
}

/// The visible objects that carry one of `selected` (`E6`). Any object that changes may change it.
pub fn tagged(selected: &BTreeSet<Uuid>) -> Query<TaggedItemIds> {
    let ids: Vec<String> = selected.iter().map(Uuid::to_string).collect();
    Query::new("/tags/item-ids")
        .param("tag_ids", ids.join(","))
        .about(Topic::Items)
        .about(Topic::Tags)
}

/// What became of a press on a tag of the strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggled {
    Selected,
    Unselected,
    /// [`MOST_SELECTED`] are selected already; nothing changed and the user is told.
    TooMany,
}

/// Selects `tag`, or unselects it if it was selected.
pub fn toggle(selected: &mut BTreeSet<Uuid>, tag: Uuid) -> Toggled {
    if selected.remove(&tag) {
        Toggled::Unselected
    } else if selected.len() >= MOST_SELECTED {
        Toggled::TooMany
    } else {
        selected.insert(tag);
        Toggled::Selected
    }
}

/// The selection without tags that were deleted or that the user no longer sees (`E7`).
pub fn still_visible(selected: &BTreeSet<Uuid>, tags: &[Tag]) -> BTreeSet<Uuid> {
    let visible: HashSet<Uuid> = tags.iter().map(|tag| tag.id).collect();
    selected
        .iter()
        .filter(|id| visible.contains(id))
        .copied()
        .collect()
}

/// The order after moving `tag` one place up (`-1`) or down (`1`); `None` at an end (`E5a`).
pub fn moved(tags: &[Tag], tag: Uuid, by: i32) -> Option<Vec<Uuid>> {
    let mut order: Vec<Uuid> = tags.iter().map(|tag| tag.id).collect();
    let from = order.iter().position(|id| *id == tag)?;
    let to = if by < 0 {
        from.checked_sub(1)?
    } else {
        from + 1
    };
    if to >= order.len() {
        return None;
    }
    order.swap(from, to);
    Some(order)
}

/// Puts `order` on the tags, for showing a new order before the server has it.
pub fn in_order(tags: &mut [Tag], order: &[Uuid]) {
    tags.sort_by_key(|tag| {
        order
            .iter()
            .position(|id| *id == tag.id)
            .unwrap_or(usize::MAX)
    });
}

/// A tag as the strip, the Tags screen and the search box show it (`E3`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub id: Uuid,
    pub name: String,
    /// The team it belongs to; `None` for a personal tag, or while the team is not known.
    pub team: Option<Uuid>,
    pub team_name: String,
    /// Its color code: the team's for a team tag, its own (or empty) for a personal one.
    pub code: String,
    pub selected: bool,
}

impl Shown {
    /// The color to draw it with. A team's tag needs one to be filled with, so until the team is
    /// known it is grey; a personal tag without a color has none.
    pub fn rgb(&self) -> Option<[u8; 3]> {
        crate::colors::channels(&self.code).or(self.team.map(|_| [0x8a, 0x84, 0x7a]))
    }
}

/// `tags` with their team and whether they are selected, in the user's order (`E3`, `E5a`).
pub fn shown(tags: &[Tag], teams: &[Team], selected: &BTreeSet<Uuid>) -> Vec<Shown> {
    tags.iter()
        .map(|tag| {
            let team = tag
                .team_id
                .and_then(|id| teams.iter().find(|team| team.id == id));
            // A team tag takes its team's color; a personal one its own, or none.
            let code = match tag.team_id {
                Some(_) => team.map(|team| team.color.clone()).unwrap_or_default(),
                None => tag.color.clone().unwrap_or_default(),
            };
            Shown {
                id: tag.id,
                name: tag.name.clone(),
                team: tag.team_id,
                team_name: team.map(|team| team.name.clone()).unwrap_or_default(),
                code,
                selected: selected.contains(&tag.id),
            }
        })
        .collect()
}

/// The filter the screens apply.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// The selected tags; with none there is no filter.
    pub selected: BTreeSet<Uuid>,
    /// The objects to keep; `None` until the server has said.
    pub kept: Option<Arc<HashSet<Uuid>>>,
    /// The server listed only part of the objects (`TAGGED_IDS_LIMIT`); the user is told.
    pub truncated: bool,
}

impl Filter {
    /// A filter on `selected`, its objects not known yet.
    pub fn on(selected: BTreeSet<Uuid>) -> Self {
        Self {
            selected,
            kept: None,
            truncated: false,
        }
    }

    /// The filter with what the server said.
    pub fn answered(&self, answer: &TaggedItemIds) -> Self {
        Self {
            selected: self.selected.clone(),
            kept: Some(Arc::new(answer.item_ids.iter().copied().collect())),
            truncated: answer.truncated,
        }
    }

    /// Whether a tag is selected.
    pub fn is_on(&self) -> bool {
        !self.selected.is_empty()
    }

    /// Whether a screen shows the object `id` (`E6`). Until the server has said, nothing is hidden.
    pub fn keeps(&self, id: Uuid) -> bool {
        match &self.kept {
            Some(kept) if self.is_on() => kept.contains(&id),
            _ => true,
        }
    }
}

/// The filter for the whole app; clones share it. Screens [subscribe](Self::subscribe) and filter
/// their lists again when it changes.
#[derive(Clone)]
pub struct TagFilter(Arc<watch::Sender<Filter>>);

impl Default for TagFilter {
    fn default() -> Self {
        Self(Arc::new(watch::Sender::new(Filter::default())))
    }
}

impl TagFilter {
    /// The filter now.
    pub fn current(&self) -> Filter {
        self.0.borrow().clone()
    }

    /// Changes as they happen.
    pub fn subscribe(&self) -> watch::Receiver<Filter> {
        self.0.subscribe()
    }

    /// Replaces the filter; nobody is woken if it is the same.
    pub fn set(&self, filter: Filter) {
        self.0.send_if_modified(|current| {
            let changed = *current != filter;
            *current = filter;
            changed
        });
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::*;

    fn tag(n: u128) -> Tag {
        let at = Utc.with_ymd_and_hms(2026, 12, 17, 8, 0, 0).unwrap();
        Tag {
            id: Uuid::from_u128(n),
            team_id: None,
            name: format!("t{n}"),
            color: None,
            created_at: at,
            updated_at: at,
        }
    }

    #[test]
    fn e3_a_team_tag_takes_its_team_s_color_and_a_personal_one_its_own() {
        let at = Utc.with_ymd_and_hms(2026, 12, 17, 8, 0, 0).unwrap();
        let mut team_tag = tag(1);
        team_tag.team_id = Some(Uuid::from_u128(9));
        let mut own = tag(2);
        own.color = Some("#ff0000".into());
        let team = Team {
            id: Uuid::from_u128(9),
            name: "Ev".into(),
            color: "#00ff00".into(),
            logo_url: None,
            created_at: at,
            role: crate::contracts::teams::TeamRole::Member,
        };
        let shown = shown(
            &[team_tag, own, tag(3)],
            &[team],
            &BTreeSet::from([Uuid::from_u128(2)]),
        );
        assert_eq!(
            (shown[0].code.as_str(), shown[0].team_name.as_str()),
            ("#00ff00", "Ev")
        );
        assert_eq!(shown[1].code, "#ff0000");
        assert!(shown[1].selected && !shown[0].selected);
        assert_eq!(shown[2].code, "");
        assert_eq!(shown[1].rgb(), Some([0xff, 0, 0]));
        assert_eq!(shown[2].rgb(), None);
        let unknown = super::shown(&[shown_team_tag()], &[], &BTreeSet::new());
        assert_eq!(unknown[0].rgb(), Some([0x8a, 0x84, 0x7a]));
    }

    fn shown_team_tag() -> Tag {
        let mut tag = tag(4);
        tag.team_id = Some(Uuid::from_u128(8));
        tag
    }

    #[test]
    fn e6_no_more_than_the_server_filters_by_are_selected() {
        let mut selected = BTreeSet::new();
        for n in 0..MOST_SELECTED as u128 {
            assert_eq!(toggle(&mut selected, Uuid::from_u128(n)), Toggled::Selected);
        }
        assert_eq!(
            toggle(&mut selected, Uuid::from_u128(999)),
            Toggled::TooMany
        );
        assert_eq!(selected.len(), MOST_SELECTED);
        assert_eq!(
            toggle(&mut selected, Uuid::from_u128(0)),
            Toggled::Unselected
        );
        assert_eq!(
            toggle(&mut selected, Uuid::from_u128(999)),
            Toggled::Selected
        );
    }

    #[test]
    fn e7_tags_no_longer_seen_drop_out() {
        let selected = BTreeSet::from([Uuid::from_u128(1), Uuid::from_u128(2)]);
        assert_eq!(
            still_visible(&selected, &[tag(2), tag(3)]),
            BTreeSet::from([Uuid::from_u128(2)])
        );
    }

    #[test]
    fn e5a_a_tag_moves_one_place_and_not_past_the_ends() {
        let tags = [tag(1), tag(2), tag(3)];
        let id = Uuid::from_u128;
        assert_eq!(moved(&tags, id(2), -1), Some(vec![id(2), id(1), id(3)]));
        assert_eq!(moved(&tags, id(2), 1), Some(vec![id(1), id(3), id(2)]));
        assert_eq!(moved(&tags, id(1), -1), None);
        assert_eq!(moved(&tags, id(3), 1), None);
        assert_eq!(moved(&tags, id(9), 1), None);
        let mut shown = tags.to_vec();
        in_order(&mut shown, &[id(3), id(1), id(2)]);
        assert_eq!(
            shown.iter().map(|tag| tag.id).collect::<Vec<_>>(),
            [id(3), id(1), id(2)]
        );
    }

    #[test]
    fn e6_only_objects_with_a_selected_tag_are_kept() {
        let none = Filter::default();
        assert!(!none.is_on());
        assert!(none.keeps(Uuid::from_u128(7)));

        let waiting = Filter::on(BTreeSet::from([Uuid::from_u128(1)]));
        assert!(waiting.is_on());
        assert!(waiting.keeps(Uuid::from_u128(7)));

        let answered = waiting.answered(&TaggedItemIds {
            item_ids: vec![Uuid::from_u128(7)],
            truncated: true,
        });
        assert!(answered.keeps(Uuid::from_u128(7)));
        assert!(!answered.keeps(Uuid::from_u128(8)));
        assert!(answered.truncated);
    }

    #[test]
    fn the_shared_filter_wakes_only_on_a_change() {
        let filter = TagFilter::default();
        let seen = filter.subscribe();
        filter.set(Filter::default());
        assert!(!seen.has_changed().unwrap());
        filter.set(Filter::on(BTreeSet::from([Uuid::from_u128(1)])));
        assert!(seen.has_changed().unwrap());
        assert!(filter.current().is_on());
    }
}
