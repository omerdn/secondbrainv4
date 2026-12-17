//! One warning for several actions (PRD `V7`, `UX13`): adding several people at once is the same
//! as adding them one by one, so the server's answers only need to be joined.

use std::collections::BTreeMap;

use client_core::contracts::access::{AccessPreview, PreviewObject, PreviewPerson};

/// Every object whose viewers would grow, once, with everyone who would gain access to it; and
/// everyone, once. A name the server gave wins over none.
pub(crate) fn merge(previews: &[AccessPreview]) -> AccessPreview {
    let mut items: Vec<PreviewObject> = Vec::new();
    let mut people: Vec<PreviewPerson> = Vec::new();
    let mut losing: Vec<PreviewObject> = Vec::new();
    let mut losing_people: Vec<PreviewPerson> = Vec::new();
    let mut not_seeing: Vec<PreviewPerson> = Vec::new();
    for preview in previews {
        for item in &preview.items {
            match items.iter_mut().find(|known| known.item_id == item.item_id) {
                Some(known) => {
                    let joined: BTreeMap<_, ()> = known
                        .new_viewers
                        .iter()
                        .chain(&item.new_viewers)
                        .map(|viewer| (*viewer, ()))
                        .collect();
                    known.new_viewers = joined.into_keys().collect();
                }
                None => items.push(item.clone()),
            }
        }
        add_people(&mut people, &preview.people);
        for item in &preview.losing {
            if !losing.iter().any(|known| known.item_id == item.item_id) {
                losing.push(item.clone());
            }
        }
        add_people(&mut losing_people, &preview.losing_people);
        add_people(&mut not_seeing, &preview.not_seeing);
    }
    AccessPreview {
        items,
        people,
        losing,
        losing_people,
        not_seeing,
    }
}

fn add_people(all: &mut Vec<PreviewPerson>, more: &[PreviewPerson]) {
    for person in more {
        match all.iter_mut().find(|known| known.id == person.id) {
            Some(known) if known.display_name.is_none() => {
                known.display_name.clone_from(&person.display_name);
            }
            Some(_) => {}
            None => all.push(person.clone()),
        }
    }
}

/// Nobody would gain access to anything, and nobody would miss what a page links to (`V3`): the
/// action runs without asking.
pub(crate) fn nothing_to_warn(preview: &AccessPreview) -> bool {
    preview.items.is_empty() && preview.losing.is_empty() && preview.not_seeing.is_empty()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn person(id: u128, name: Option<&str>) -> PreviewPerson {
        PreviewPerson {
            id: Uuid::from_u128(id),
            display_name: name.map(str::to_owned),
        }
    }

    fn object(id: u128, viewers: &[u128]) -> PreviewObject {
        PreviewObject {
            item_id: Uuid::from_u128(id),
            kind: "page".to_owned(),
            title: format!("Sayfa {id}"),
            new_viewers: viewers.iter().copied().map(Uuid::from_u128).collect(),
        }
    }

    fn preview(items: Vec<PreviewObject>, people: Vec<PreviewPerson>) -> AccessPreview {
        AccessPreview {
            items,
            people,
            losing: Vec::new(),
            losing_people: Vec::new(),
            not_seeing: Vec::new(),
        }
    }

    #[test]
    fn v7_two_people_get_one_warning() {
        let merged = merge(&[
            preview(vec![object(1, &[10])], vec![person(10, None)]),
            preview(
                vec![object(1, &[11]), object(2, &[11])],
                vec![person(11, Some("ayse")), person(10, Some("mehmet"))],
            ),
        ]);
        assert_eq!(merged.items.len(), 2);
        assert_eq!(
            merged.items[0].new_viewers,
            [Uuid::from_u128(10), Uuid::from_u128(11)]
        );
        assert_eq!(
            merged.people,
            [person(10, Some("mehmet")), person(11, Some("ayse"))]
        );
        assert!(!nothing_to_warn(&merged));
    }

    #[test]
    fn nobody_gaining_anything_is_not_warned_about() {
        let merged = merge(&[
            preview(Vec::new(), Vec::new()),
            preview(Vec::new(), Vec::new()),
        ]);
        assert!(nothing_to_warn(&merged));
        assert!(nothing_to_warn(&merge(&[])));
    }

    #[test]
    fn v3_who_will_not_see_the_linked_item_is_warned_about() {
        let mut linking = preview(Vec::new(), Vec::new());
        linking.not_seeing = vec![person(12, Some("ali"))];
        assert!(!nothing_to_warn(&merge(&[linking])));
    }
}
