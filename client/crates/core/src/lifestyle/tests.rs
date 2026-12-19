use std::collections::HashMap;

use rust_decimal::Decimal;
use uuid::Uuid;

use super::*;
use crate::contracts::items::Item;

fn person(n: u128, value: &str) -> PersonValue {
    PersonValue {
        user_id: Uuid::from_u128(n),
        value: value.parse().unwrap(),
    }
}

#[test]
fn m3_a_whole_number_is_within_its_range() {
    assert_eq!(whole(" 12 ", 100), Some(12));
    assert_eq!(whole("0", 100), None);
    assert_eq!(whole("101", 100), None);
    assert_eq!(whole("1,5", 100), None);
    assert_eq!(whole("-3", 100), None);
    assert_eq!(whole("", 100), None);
    assert_eq!(whole("99999999999999999999", 100), None);
}

#[test]
fn m3_a_new_item_needs_a_name_and_its_parts() {
    assert_eq!(
        progress_item(" Dark ", false, "26", MOST_EPISODES),
        Ok(("Dark".into(), Some(26)))
    );
    // A film has one part.
    assert_eq!(
        progress_item("Dune", true, "", MOST_EPISODES),
        Ok(("Dune".into(), None))
    );
    assert_eq!(
        progress_item("  ", false, "3", MOST_EPISODES),
        Err(Wrong::Name)
    );
    assert_eq!(
        progress_item("Dark", false, "10001", MOST_EPISODES),
        Err(Wrong::Total)
    );
    assert_eq!(
        progress_item("Kitap", false, "100000", MOST_PARTS),
        Ok(("Kitap".into(), Some(100_000)))
    );
}

#[test]
fn ak5_progress_is_the_furthest_part_and_the_next_one() {
    let me = Some(Uuid::from_u128(1));
    let people = [person(1, "4"), person(2, "7")];
    let total = Decimal::from(8);
    assert_eq!(my_part(&people, me), 4);
    assert_eq!(next_part(&people, total, me), 5);
    assert_eq!(my_part(&people, Some(Uuid::from_u128(3))), 0);
    assert_eq!(next_part(&[person(1, "8")], total, me), 8);
    assert_eq!(share(4, 8), 0.5);
    assert_eq!(share(9, 8), 1.0);
    assert_eq!(share(1, 0), 0.0);
}

#[test]
fn ak5_shared_progress_is_side_by_side_you_first() {
    let me = Some(Uuid::from_u128(1));
    let names = HashMap::from([(Uuid::from_u128(2), "mert".to_owned())]);
    let along = together(
        &[person(3, "9"), person(2, "7"), person(1, "4")],
        me,
        &names,
    );
    let order: Vec<(bool, u32, Option<String>)> =
        along.into_iter().map(|a| (a.you, a.part, a.name)).collect();
    assert_eq!(
        order,
        [
            (true, 4, None),
            (false, 9, None),
            (false, 7, Some("mert".into()))
        ]
    );
    // Alone, nothing is shown side by side.
    assert!(together(&[person(1, "4")], me, &names).is_empty());
}

fn thing(n: u128, name: &str, place: &str) -> Belonging {
    let item: Item = serde_json::from_value(serde_json::json!({
        "id": Uuid::from_u128(n), "kind": BELONGING_KIND, "title": name, "description": place,
        "owner": { "type": "user", "user_id": Uuid::from_u128(1) }, "team_visibility": null,
        "created_by": Uuid::from_u128(1), "created_at": "2026-12-01T08:00:00Z",
        "updated_at": "2026-12-01T08:00:00Z", "last_touched_at": "2026-12-01T08:00:00Z",
        "archived_at": null, "deleted_at": null
    }))
    .unwrap();
    Belonging {
        item,
        place: place.into(),
    }
}

#[test]
fn m3_belongings_are_grouped_found_and_placed() {
    let all = [
        thing(1, "Pasaport", "Çekmece"),
        thing(2, "Şarj aleti", "çekmece"),
        thing(3, "İlaç", "Dolap"),
        thing(4, "Anahtar", ""),
    ];
    let shown = matching(&all, "");
    let groups: Vec<(String, usize)> = by_place(&shown)
        .into_iter()
        .map(|(place, things)| (place, things.len()))
        .collect();
    assert_eq!(
        groups,
        [("Çekmece".into(), 2), ("Dolap".into(), 1), ("".into(), 1)]
    );
    let found: Vec<&str> = matching(&all, "ilaç")
        .iter()
        .map(|b| b.item.title.as_str())
        .collect();
    assert_eq!(found, ["İlaç"]);
    let by_place_found: Vec<&str> = matching(&all, "ÇEKMECE")
        .iter()
        .map(|b| b.item.title.as_str())
        .collect();
    assert_eq!(by_place_found, ["Pasaport", "Şarj aleti"]);
    assert_eq!(places(&all), ["Çekmece", "Dolap"]);
    assert_eq!(place("  Dolap "), Ok("Dolap".into()));
    assert_eq!(place(" "), Err(PlaceWrong::Required));
    assert_eq!(place(&"a".repeat(201)), Err(PlaceWrong::Long));
    assert_eq!(place(&"ş".repeat(200)), Ok("ş".repeat(200)));
}
