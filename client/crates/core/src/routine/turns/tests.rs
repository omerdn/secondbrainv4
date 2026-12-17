use super::*;

fn user(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

#[test]
fn r6_turns_are_a_pool_with_a_rotation() {
    let sent = |completion| serde_json::to_value(choose(completion)).unwrap();
    assert_eq!(
        sent(Completion::Turns),
        serde_json::json!({ "completion_mode": "pool", "rotation": "every_occurrence" })
    );
    // Leaving the turns says so, instead of leaving them out.
    assert_eq!(
        sent(Completion::Individual),
        serde_json::json!({ "completion_mode": "individual", "rotation": null })
    );
}

#[test]
fn r6_the_order_changes_one_place_at_a_time() {
    let order = [user(1), user(2), user(3)];
    assert_eq!(moved_up(&order, 2), Some(vec![user(1), user(3), user(2)]));
    assert_eq!(moved_up(&order, 0), None);
    assert_eq!(moved_up(&order, 3), None);
}

#[test]
fn r6_a_swap_takes_the_last_two_picked() {
    let mut picked = Vec::new();
    for date in [18, 19, 20] {
        pick_turn(&mut picked, day(date));
    }
    assert_eq!(picked, [day(19), day(20)]);
    pick_turn(&mut picked, day(19));
    assert_eq!(picked, [day(20)]);
}

#[test]
fn r14_amounts_are_numbers_and_empty_ones_record_nothing() {
    let typed = |texts: [&str; 2]| {
        amounts(&[
            (user(1), texts[0].to_owned()),
            (user(2), texts[1].to_owned()),
        ])
    };
    let one = typed(["2,5", " "]).unwrap();
    assert_eq!(
        serde_json::to_value(&one).unwrap(),
        serde_json::json!([{ "tracker_id": user(1), "value": "2.5" }])
    );
    assert_eq!(typed(["", ""]).unwrap(), []);
    assert_eq!(typed(["x", "1.23456"]), Err(vec![0, 1]));
}

#[test]
fn r14_only_the_users_own_trackers_are_offered() {
    let item = |owner: serde_json::Value, deleted: Option<&str>| -> Item {
        serde_json::from_value(serde_json::json!({
            "id": user(9), "kind": "tracker", "title": "Su", "description": null,
            "owner": owner, "team_visibility": null, "created_by": user(1),
            "created_at": "2026-12-01T08:00:00Z", "updated_at": "2026-12-01T08:00:00Z",
            "last_touched_at": "2026-12-01T08:00:00Z", "archived_at": null, "deleted_at": deleted
        }))
        .unwrap()
    };
    let of = |n| serde_json::json!({ "type": "user", "user_id": user(n) });
    let items = [
        item(of(1), None),
        item(of(2), None),
        item(of(1), Some("2026-12-02T08:00:00Z")),
        item(
            serde_json::json!({ "type": "team", "team_id": user(1) }),
            None,
        ),
    ];
    assert_eq!(own_trackers(&items, user(1)), [&items[0]]);
}
