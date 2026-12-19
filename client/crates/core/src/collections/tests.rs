use chrono::TimeZone;
use serde_json::json;

use super::*;

fn at(day: u32, hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap()
}

fn view(name: &str) -> SavedView {
    serde_json::from_value(json!({
        "id": Uuid::from_u128(1), "name": name, "filter": {}, "pinned": true, "position": 0,
        "created_at": "2026-12-01T00:00:00Z", "updated_at": "2026-12-01T00:00:00Z"
    }))
    .unwrap()
}

#[test]
fn n4_an_item_stays_thirty_days_in_the_trash() {
    assert_eq!(days_left(at(1, 9), at(1, 9)), 30);
    // Less than a day left is one day.
    assert_eq!(days_left(at(1, 9), at(31, 8)), 1);
    assert_eq!(days_left(at(1, 9), at(31, 10)), 0);
}

#[test]
fn n4_deleting_for_good_needs_the_word_typed() {
    let tr = Language::Turkish;
    assert!(!purge_allowed("", tr));
    assert!(!purge_allowed("si", tr));
    assert!(purge_allowed(" SİL ", tr));
    assert!(purge_allowed("sil", tr));
    assert!(purge_allowed("delete", Language::English));
    assert!(!purge_allowed("sil", Language::English));
}

#[test]
fn f1_a_filter_has_one_canonical_form() {
    let a = ItemFilter {
        kinds: Some(vec!["task".into(), "goal".into()]),
        tag_ids: Some(vec![]),
        state: Some(ListState::Active),
        ..ItemFilter::default()
    };
    let b = ItemFilter {
        kinds: Some(vec!["goal".into(), "task".into()]),
        ..ItemFilter::default()
    };
    assert!(same(&a, &b));
    assert_eq!(
        clean(&a),
        ItemFilter {
            kinds: Some(vec!["goal".into(), "task".into()]),
            ..ItemFilter::default()
        }
    );
    assert!(is_empty(&ItemFilter {
        state: Some(ListState::Active),
        statuses: Some(vec![]),
        ..ItemFilter::default()
    }));
    assert!(!is_empty(&ItemFilter {
        state: Some(ListState::Archived),
        ..ItemFilter::default()
    }));
}

#[test]
fn f1_choosing_a_value_again_takes_it_out() {
    let kinds = toggled(None, &"task".to_owned());
    assert_eq!(kinds.as_deref(), Some(&["task".to_owned()][..]));
    assert_eq!(toggled(kinds.as_deref(), &"task".to_owned()), None);
    let both = toggled(kinds.as_deref(), &"goal".to_owned()).unwrap();
    assert_eq!(both, ["task", "goal"]);
}

#[test]
fn f1_a_range_is_kept_as_the_last_days() {
    let week = with_last_days(None, 7).unwrap();
    assert_eq!((week.field, week.last_days), (DateField::Updated, Some(7)));
    let created = DateFilter {
        field: DateField::Created,
        ..week
    };
    let month = with_last_days(Some(created), 30).unwrap();
    assert_eq!(
        (month.field, month.last_days),
        (DateField::Created, Some(30))
    );
    assert_eq!(with_last_days(Some(month), 30), None);
}

#[test]
fn f2_a_view_needs_its_own_name() {
    let mine = [view("Bu hafta")];
    assert_eq!(to_name("  Ev işleri ", &mine), Ok("Ev işleri".into()));
    assert_eq!(to_name(" ", &mine), Err(NameWrong::Empty));
    assert_eq!(to_name("BU HAFTA", &mine), Err(NameWrong::Taken));
    assert_eq!(to_name(&"a".repeat(80), &[]).unwrap().len(), NAME_MOST);
}

#[test]
fn kinds_are_named_and_modules_as_modules() {
    let tr = Language::Turkish;
    assert_eq!(kind_name("goal", tr), "Hedef");
    assert_eq!(kind_name("module:books", tr), "Modül");
    assert_eq!(kind_name("garden", tr), "");
}
