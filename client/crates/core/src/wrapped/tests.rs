use serde_json::json;

use super::*;

const MINE: u128 = 1;
const THEIRS: u128 = 2;
const TEAM: u128 = 3;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// A week with the user's own items and items of others they can see.
fn week() -> Wrapped {
    serde_json::from_value(json!({
        "period": "week", "start": "2026-12-07", "end": "2026-12-13",
        "tasks_completed": 12, "routine_days_done": 9, "routine_days_scheduled": 14,
        "longest_streak": 6, "longest_streak_routine": id(THEIRS),
        "summary": {
            "week_start": "2026-12-07", "week_end": "2026-12-13",
            "routines": [
                { "routine_id": id(THEIRS), "title": "Mert'in koşusu", "done_days": 6, "scheduled_days": 7, "streak": 6 },
                { "routine_id": id(MINE), "title": "Kitap <oku>", "done_days": 3, "scheduled_days": 7, "streak": 3 }
            ],
            "goals": [
                { "goal_id": id(TEAM), "title": "Takımın hedefi", "actual_percent": 40, "expected_percent": 50 },
                { "goal_id": id(MINE), "title": "Maraton", "actual_percent": 25, "expected_percent": 30 }
            ],
            "sessions": [
                { "item_id": id(TEAM), "title": "Ekip raporu", "minutes": 120 },
                { "item_id": id(MINE), "title": "Tez", "minutes": 95 }
            ],
            "work_minutes": 215, "forgotten": ["Eski iş"]
        },
        "own": [id(MINE)], "empty": false
    }))
    .unwrap()
}

#[test]
fn oz2_a_period_is_named_with_its_days() {
    let tr = Language::Turkish;
    let mut wrapped = week();
    assert_eq!(title(&wrapped, tr, false), "Geçen haftan");
    assert_eq!(title(&wrapped, tr, true), "Haftam");
    assert_eq!(range(&wrapped, tr), "7 Ara – 13 Ara");
    wrapped.period = WrappedPeriod::Month;
    assert_eq!(title(&wrapped, tr, false), "Aralık ayın");
    wrapped.period = WrappedPeriod::Year;
    assert_eq!(title(&wrapped, tr, true), "2026 yılım");
}

#[test]
fn oz3_the_numbers_are_totals() {
    let stats: Vec<(String, String)> = stats(&week(), Language::Turkish)
        .into_iter()
        .map(|stat| (stat.value, stat.label))
        .collect();
    assert_eq!(
        stats,
        [
            ("12".into(), "Tamamlanan görev".into()),
            ("9/14".into(), "Rutin günü".into()),
            ("6 gün".into(), "En uzun seri".into()),
            ("3 sa 35 dk".into(), "Çalışma süresi".into())
        ]
    );
}

#[test]
fn oz4_the_card_names_what_the_user_sees() {
    assert_eq!(
        lines(&week(), Language::Turkish, false),
        [
            "Öne çıkan rutin: Mert'in koşusu",
            "En çok çalıştığın: Ekip raporu · 2 sa",
            "Takımın hedefi: %40",
            "Maraton: %25"
        ]
    );
}

#[test]
fn oz4_the_image_names_only_what_the_user_owns() {
    let card = card(&week(), Language::Turkish);
    assert_eq!(
        card.lines,
        [
            "Öne çıkan rutin: Kitap <oku>",
            "En çok çalıştığın: Tez · 1 sa 35 dk",
            "Maraton: %25"
        ]
    );
    assert_eq!(card.name, "routune-week-2026-12-07");
    let image = svg(&card);
    for theirs in ["Mert", "Takımın hedefi", "Ekip raporu", "Eski iş"] {
        assert!(!image.contains(theirs), "{theirs} is on the image");
    }
    // Titles are text, never markup.
    assert!(image.contains("Kitap &lt;oku&gt;"));
    assert!(image.contains("Haftam") && image.contains("3 sa 35 dk"));
}

#[test]
fn oz4_time_without_an_item_names_nothing() {
    let mut wrapped = week();
    wrapped.summary.sessions = serde_json::from_value(json!([
        { "item_id": null, "title": "Serbest", "minutes": 30 }
    ]))
    .unwrap();
    assert!(
        lines(&wrapped, Language::Turkish, true)
            .iter()
            .all(|line| !line.contains("Serbest"))
    );
}

#[test]
fn long_lines_are_cut_on_the_image() {
    assert_eq!(shorten("kısa", 44), "kısa");
    let long = "a".repeat(60);
    assert_eq!(shorten(&long, 44).chars().count(), 44);
    assert!(shorten(&long, 44).ends_with('…'));
}
