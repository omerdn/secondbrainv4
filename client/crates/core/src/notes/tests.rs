//! `Y6`, `Y7`, `Y8`, `Y9`.

use chrono::Utc;
use proptest::prelude::*;
use uuid::Uuid;

use super::*;
use crate::contracts::items::Item;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn item(item_id: Uuid, kind: &str, owner: Uuid) -> Item {
    let now = Utc::now();
    Item {
        id: item_id,
        kind: kind.to_owned(),
        title: format!("{kind} {item_id}"),
        description: None,
        owner: Owner::User { user_id: owner },
        team_visibility: None,
        created_by: owner,
        created_at: now,
        updated_at: now,
        last_touched_at: now,
        archived_at: None,
        deleted_at: None,
    }
}

fn notebook(n: u128, owner: Uuid, is_default: bool, shared: bool) -> NotebookSummary {
    NotebookSummary {
        item: item(id(n), "notebook", owner),
        is_default,
        shared,
    }
}

fn page(notebook: Uuid, owner: Uuid, placed_in: Option<Uuid>) -> Page {
    Page {
        item: item(id(99), "page", owner),
        notebook_id: notebook,
        process_of_item_id: None,
        placed_in,
    }
}

const ME: Uuid = Uuid::from_u128(1);
const OTHER: Uuid = Uuid::from_u128(2);

#[test]
fn y6_the_asked_then_the_last_then_the_default_notebook_opens() {
    let list = [
        notebook(10, ME, false, false),
        notebook(11, ME, true, false),
        notebook(12, OTHER, false, true),
    ];
    assert_eq!(
        pick_notebook(&list, Some(id(12)), Some(id(10))),
        Some(id(12))
    );
    assert_eq!(pick_notebook(&list, None, Some(id(10))), Some(id(10)));
    // One the user cannot see falls back: nothing is shown that the server did not list.
    assert_eq!(
        pick_notebook(&list, Some(id(50)), Some(id(51))),
        Some(id(11))
    );
    assert_eq!(pick_notebook(&list[..1], None, None), Some(id(10)));
    assert_eq!(pick_notebook(&[], Some(id(10)), None), None);
}

#[test]
fn y8_the_owner_moves_among_own_notebooks_others_only_to_private_ones() {
    let list = [
        notebook(10, ME, true, false),
        notebook(11, ME, false, true),
        notebook(12, ME, false, false),
        notebook(13, OTHER, false, true),
    ];
    let mine = page(id(10), ME, None);
    assert_eq!(move_targets(&list, &mine, ME, true), [id(11), id(12)]);
    // Shared with me and placed in my default notebook: only my private notebooks.
    let shared = page(id(13), OTHER, Some(id(10)));
    assert_eq!(shown_in(&shared), id(10));
    assert_eq!(move_targets(&list, &shared, ME, false), [id(12)]);
}

#[test]
fn y9_someone_open_twice_is_one_person_and_the_user_is_left_out() {
    let peers = [
        (Some("b"), "Mert"),
        (Some("a"), "Ayşe"),
        (Some("b"), "Mert"),
        (Some("me"), "Ada"),
        (None, "Misafir"),
    ];
    let names: Vec<_> = present(peers, "me").into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["Ayşe", "Mert", "Misafir"]);
}

proptest! {
    /// `Y8`: whatever the notebooks, a page never moves to where it is, nor to someone else's
    /// notebook, and a placement never to a shared one.
    #[test]
    fn y8_targets_are_always_own_and_elsewhere(
        notebooks in proptest::collection::vec((any::<bool>(), any::<bool>(), any::<bool>()), 0..8),
        here in 0_usize..8,
        owns in any::<bool>(),
    ) {
        let list: Vec<NotebookSummary> = notebooks
            .iter()
            .enumerate()
            .map(|(n, (mine, default, shared))| {
                notebook(10 + n as u128, if *mine { ME } else { OTHER }, *default, *shared)
            })
            .collect();
        let at = id(10 + here as u128);
        let page = page(at, if owns { ME } else { OTHER }, None);
        for target in move_targets(&list, &page, ME, owns) {
            let found = list.iter().find(|n| n.item.id == target).unwrap();
            prop_assert!(target != at);
            prop_assert!(owned_by(found, ME));
            prop_assert!(owns || !found.shared);
        }
    }
}

#[test]
fn y9_a_linked_object_opens_on_its_screen() {
    assert_eq!(
        address_of("task", id(5)).as_deref(),
        Some("routune://tasks/00000000-0000-0000-0000-000000000005")
    );
    assert_eq!(
        address_of("page", id(5)).as_deref(),
        Some("routune://notebooks/00000000-0000-0000-0000-000000000005")
    );
    assert_eq!(address_of("module:books", id(5)), None);
}
