use chrono::NaiveDate;
use serde_json::json;

use super::*;
use crate::contracts::identity::DateFormat;
use crate::i18n::{Language, Locale};

fn template(
    source: &str,
    visibility: &str,
    shared_with: usize,
    body: serde_json::Value,
) -> Template {
    serde_json::from_value(json!({
        "id": Uuid::from_u128(1), "kind": "goal", "title": "Maraton", "description": null,
        "body": body, "visibility": visibility, "source": source,
        "author": if source == "friend" { Some("mert") } else { None },
        "shared_with": (0..shared_with).map(|n| Uuid::from_u128(n as u128 + 10)).collect::<Vec<_>>(),
        "package": null
    }))
    .unwrap()
}

fn goal() -> serde_json::Value {
    json!({
        "kind": "goal", "duration_days": 29,
        "tasks": [
            { "title": "Ayakkabı al", "subtasks": [], "start_day": 0, "due_day": 3 },
            { "title": "Kayıt ol", "subtasks": [], "due_day": 10 },
            { "title": "Isın", "subtasks": [] }
        ],
        "routines": [{
            "title": "Koş", "rrule": "FREQ=DAILY", "daily_target": 1, "reminder_times": [],
            "completion_mode": "pool", "start_day": 2
        }],
        "trackers": [],
        "pages": ["Plan"]
    })
}

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[test]
fn sb3_own_shared_templates_are_apart_from_the_kept_ones() {
    let all = [
        template("friend", "selected", 0, goal()),
        template("mine", "friends", 0, goal()),
        template("mine", "private", 0, goal()),
        template("system", "public", 0, goal()),
    ];
    let sections: Vec<(Section, usize)> = by_section(&all)
        .into_iter()
        .map(|(section, in_it)| (section, in_it.len()))
        .collect();
    assert_eq!(
        sections,
        [
            (Section::System, 1),
            (Section::Mine, 1),
            (Section::Shared, 1),
            (Section::Friend, 1)
        ]
    );
    let tr = Language::Turkish;
    assert_eq!(audience_text(&all[0], tr), "mert paylaştı");
    assert_eq!(audience_text(&all[1], tr), "Arkadaşlarınla paylaşılıyor");
    assert_eq!(audience_text(&all[2], tr), "Yalnız sen");
    assert_eq!(
        audience_text(&template("mine", "selected", 2, goal()), tr),
        "2 arkadaşınla paylaşılıyor"
    );
    assert_eq!(audience_text(&all[3], tr), "");
}

#[test]
fn sb2_a_goal_template_says_what_it_brings() {
    let maraton = template("mine", "private", 0, goal());
    assert_eq!(
        summary(&maraton.body, Language::Turkish),
        "30 günlük hedef · 3 görev · 1 rutin · 1 sayfa"
    );
}

#[test]
fn sb2_relative_dates_are_worked_out_before_creating() {
    let maraton = template("mine", "private", 0, goal());
    let planned = plan(&maraton, "Bahar maratonu", day(2027, 1, 5));
    let short: Vec<(&str, &str, Option<NaiveDate>, Option<NaiveDate>)> = planned
        .iter()
        .map(|p| (p.kind, p.title.as_str(), p.start, p.end))
        .collect();
    assert_eq!(
        short,
        [
            (
                "goal",
                "Bahar maratonu",
                Some(day(2027, 1, 5)),
                Some(day(2027, 2, 3))
            ),
            (
                "task",
                "Ayakkabı al",
                Some(day(2027, 1, 5)),
                Some(day(2027, 1, 8))
            ),
            ("task", "Kayıt ol", None, Some(day(2027, 1, 15))),
            ("task", "Isın", None, None),
            ("routine", "Koş", Some(day(2027, 1, 7)), None),
            ("page", "Plan", None, None)
        ]
    );
    let locale = Locale {
        language: Language::Turkish,
        date_format: DateFormat::DayMonthYear,
    };
    assert_eq!(planned[0].when(locale), "05.01.2027 – 03.02.2027");
    assert_eq!(planned[2].when(locale), "Son gün 15.01.2027");
    assert_eq!(planned[3].when(locale), "Tarihsiz");
    assert_eq!(planned[4].when(locale), "07.01.2027 başlar");
}

#[test]
fn a_template_is_used_with_a_title_and_a_start() {
    assert_eq!(
        to_use(" Bahar ", Some(day(2027, 1, 5)), true),
        Ok(("Bahar".into(), Some(day(2027, 1, 5))))
    );
    assert_eq!(
        to_use(" ", Some(day(2027, 1, 5)), true),
        Err(UseWrong::Title)
    );
    assert_eq!(to_use("Bahar", None, true), Err(UseWrong::Start));
    assert_eq!(to_use("Defter", None, false), Ok(("Defter".into(), None)));
}

#[test]
fn sb3_sharing_with_chosen_friends_needs_one() {
    assert!(sharing(Audience::Selected, &[]).is_none());
    let chosen = [Uuid::from_u128(3)];
    let request = sharing(Audience::Selected, &chosen).unwrap();
    assert_eq!(request.visibility, Some(TemplateVisibility::Selected));
    assert_eq!(request.shared_with.as_deref(), Some(&chosen[..]));
    let request = sharing(Audience::Friends, &chosen).unwrap();
    assert_eq!(request.visibility, Some(TemplateVisibility::Friends));
    assert_eq!(request.shared_with, None);
    assert_eq!(Audience::of(TemplateVisibility::Public), Audience::Private);
}
