//! The system templates shipped with the app: the public catalog (T7.3.3), goal templates
//! only (ŞB1, T7.7.44). They live in code,
//! not in the database, so changing one is a code change; their ids are fixed UUIDv7s.

use routines::counts::CompletionMode;
use rust_decimal::Decimal;
use tracking::{Aggregation, Direction};
use uuid::Uuid;

use crate::model::{
    Template, TemplateBody, TemplatePeriod, TemplateRoutine, TemplateSource, TemplateTask,
    TemplateTracker, TemplateVisibility,
};

fn template(id: u128, title: &str, description: &str, body: TemplateBody) -> Template {
    Template {
        id: Uuid::from_u128(id),
        kind: body.kind(),
        title: title.to_owned(),
        description: Some(description.to_owned()),
        body,
        visibility: TemplateVisibility::Public,
        source: TemplateSource::System,
        author: None,
        shared_with: Vec::new(),
        package: None,
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

fn task(
    title: &str,
    subtasks: &[&str],
    start_day: Option<u16>,
    due_day: Option<u16>,
) -> TemplateTask {
    TemplateTask {
        title: title.to_owned(),
        subtasks: strings(subtasks),
        start_day,
        due_day,
    }
}

fn routine(title: &str, rrule: &str, reminder: &[&str]) -> TemplateRoutine {
    TemplateRoutine {
        title: title.to_owned(),
        rrule: rrule.to_owned(),
        daily_target: 1,
        reminder_times: strings(reminder),
        completion_mode: CompletionMode::Pool,
        start_day: 0,
    }
}

fn tracker(title: &str, unit: &str, target: i64, period: TemplatePeriod) -> TemplateTracker {
    TemplateTracker {
        title: title.to_owned(),
        unit: unit.to_owned(),
        target_value: Decimal::from(target),
        period,
        aggregation: Aggregation::Sum,
        direction: Direction::Increase,
        start_day: 0,
    }
}

/// Every system template, in gallery order: goal templates only (ŞB1). Their ids are the ones
/// the catalog had before, so nothing that points at them breaks.
#[must_use]
pub fn all() -> Vec<Template> {
    vec![
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0001,
            "Taşınma",
            "Bir ayda ev taşımak: hazırlık, abonelikler ve teslim.",
            TemplateBody::Goal {
                tasks: vec![
                    task(
                        "Taşınma hazırlığı",
                        &[
                            "Nakliye firmasından teklif al",
                            "Koli ve bant al",
                            "Eşyaları paketle",
                        ],
                        Some(0),
                        Some(21),
                    ),
                    task(
                        "Adres ve abonelikler",
                        &[
                            "Abonelikleri (elektrik, su, doğalgaz, internet) taşı",
                            "Adres değişikliğini bildir",
                        ],
                        Some(14),
                        Some(28),
                    ),
                    task(
                        "Eski evi teslim et",
                        &["Sayaçları okut", "Anahtarları teslim et"],
                        None,
                        Some(29),
                    ),
                ],
                pages: strings(&["Taşınma notları"]),
                duration_days: 29,
                routines: Vec::new(),
                trackers: Vec::new(),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0002,
            "Haftalık planlama",
            "Her pazartesi haftayı planlama alışkanlığı.",
            TemplateBody::Goal {
                routines: vec![routine(
                    "Haftalık planlama",
                    "FREQ=WEEKLY;BYDAY=MO",
                    &["09:00"],
                )],
                pages: strings(&["Haftanın öncelikleri"]),
                duration_days: 27,
                tasks: Vec::new(),
                trackers: Vec::new(),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0003,
            "Sabah rutini",
            "Bir ay boyunca her sabah aynı saatte kısa bir başlangıç.",
            TemplateBody::Goal {
                routines: vec![routine("Sabah rutini", "FREQ=DAILY", &["07:30"])],
                duration_days: 29,
                tasks: Vec::new(),
                trackers: Vec::new(),
                pages: Vec::new(),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0004,
            "Haftada üç gün spor",
            "Pazartesi, çarşamba ve cuma antrenman; bir ayda on iki antrenman.",
            TemplateBody::Goal {
                routines: vec![routine(
                    "Antrenman",
                    "FREQ=WEEKLY;BYDAY=MO,WE,FR",
                    &["18:00"],
                )],
                trackers: vec![tracker(
                    "Antrenman sayısı",
                    "antrenman",
                    12,
                    TemplatePeriod::Range { days: 29 },
                )],
                duration_days: 29,
                tasks: Vec::new(),
                pages: Vec::new(),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0005,
            "30 günlük meydan okuma",
            "Bir alışkanlığı 30 gün boyunca her gün sürdürmek.",
            TemplateBody::Goal {
                routines: vec![routine("Her gün bir adım", "FREQ=DAILY", &[])],
                duration_days: 29,
                tasks: Vec::new(),
                trackers: Vec::new(),
                pages: Vec::new(),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0006,
            "Günlük su",
            "Bir ay boyunca günde sekiz bardak su.",
            TemplateBody::Goal {
                trackers: vec![tracker("Su", "bardak", 8, TemplatePeriod::Day)],
                duration_days: 29,
                tasks: Vec::new(),
                routines: Vec::new(),
                pages: Vec::new(),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0007,
            "Aylık okuma",
            "Ay boyunca 300 sayfa okumak.",
            TemplateBody::Goal {
                routines: vec![routine("Oku", "FREQ=DAILY", &["21:30"])],
                trackers: vec![tracker("Okunan sayfa", "sayfa", 300, TemplatePeriod::Month)],
                duration_days: 29,
                tasks: Vec::new(),
                pages: Vec::new(),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0008,
            "Proje",
            "Üç aylık bir proje: amaç, kapsam, toplantılar ve kararlar.",
            TemplateBody::Goal {
                tasks: vec![task(
                    "Kapsamı netleştir",
                    &["Amacı yaz", "Kapsam dışını yaz"],
                    Some(0),
                    Some(7),
                )],
                pages: strings(&["Amaç", "Kapsam", "Toplantı notları", "Kararlar"]),
                duration_days: 89,
                routines: Vec::new(),
                trackers: Vec::new(),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0009,
            "Okuma notları",
            "Kitap ve makalelerden notlar, okuma listesiyle.",
            TemplateBody::Goal {
                pages: strings(&["Okuma listesi", "Alıntılar", "Özetler"]),
                duration_days: 89,
                tasks: Vec::new(),
                routines: Vec::new(),
                trackers: Vec::new(),
            },
        ),
    ]
}

/// The system template with this id.
#[must_use]
pub fn find(id: Uuid) -> Option<Template> {
    all().into_iter().find(|t| t.id == id)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn ids_are_unique_v7() {
        let all = all();
        let ids: HashSet<Uuid> = all.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), all.len());
        assert!(all.iter().all(|t| t.id.get_version_num() == 7));
    }

    #[test]
    fn system_templates_are_valid_and_public() {
        for t in all() {
            assert!(crate::model::check_text(&t.title, t.description.as_deref()).is_ok());
            assert_eq!(t.visibility, TemplateVisibility::Public);
            assert_eq!(t.kind, t.body.kind());
            // ŞB1: the catalog has goal templates only.
            assert_eq!(t.kind, crate::model::TemplateKind::Goal);
            // A task needs a subtask (G-rules), so every task in the catalog has one.
            if let TemplateBody::Goal { tasks, .. } = &t.body {
                assert!(tasks.iter().all(|task| !task.subtasks.is_empty()));
            }
        }
    }
}
