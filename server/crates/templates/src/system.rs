//! The system templates shipped with the app: the public catalog (T7.3.3). They live in code,
//! not in the database, so changing one is a code change; their ids are fixed UUIDv7s.

use routines::counts::CompletionMode;
use rust_decimal::Decimal;
use tracking::{Aggregation, Direction};
use uuid::Uuid;

use crate::model::{Template, TemplateBody, TemplatePeriod, TemplateSource, TemplateVisibility};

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
        package: None,
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

/// Every system template, in gallery order.
#[must_use]
pub fn all() -> Vec<Template> {
    vec![
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0001,
            "Taşınma",
            "Ev taşırken atlanmaması gerekenler.",
            TemplateBody::Task {
                subtasks: strings(&[
                    "Nakliye firmasından teklif al",
                    "Koli ve bant al",
                    "Abonelikleri (elektrik, su, doğalgaz, internet) taşı",
                    "Adres değişikliğini bildir",
                    "Eşyaları paketle",
                    "Eski evi teslim et",
                ]),
                duration_days: Some(30),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0002,
            "Haftalık planlama",
            "Haftaya başlamadan kısa bir gözden geçirme.",
            TemplateBody::Task {
                subtasks: strings(&[
                    "Geçen haftanın görevlerine bak",
                    "Takvimdeki randevuları kontrol et",
                    "Bu haftanın üç önceliğini seç",
                    "Görevleri günlere dağıt",
                ]),
                duration_days: None,
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0003,
            "Sabah rutini",
            "Her sabah aynı saatte tekrarlanan kısa bir başlangıç.",
            TemplateBody::Routine {
                rrule: "FREQ=DAILY".into(),
                daily_target: 1,
                reminder_times: strings(&["07:30"]),
                completion_mode: CompletionMode::Pool,
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0004,
            "Haftada üç gün spor",
            "Pazartesi, çarşamba ve cuma antrenman.",
            TemplateBody::Routine {
                rrule: "FREQ=WEEKLY;BYDAY=MO,WE,FR".into(),
                daily_target: 1,
                reminder_times: strings(&["18:00"]),
                completion_mode: CompletionMode::Pool,
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0005,
            "30 günlük meydan okuma",
            "Bir alışkanlığı 30 gün sürdürmek için hedef; rutin ve görevleri sonradan bağlayın.",
            TemplateBody::Goal { duration_days: 29 },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0006,
            "Günlük su",
            "Gün içinde içilen bardak sayısı.",
            TemplateBody::Tracker {
                unit: "bardak".into(),
                target_value: Decimal::from(8),
                period: TemplatePeriod::Day,
                aggregation: Aggregation::Sum,
                direction: Direction::Increase,
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0007,
            "Aylık okuma",
            "Ay boyunca okunan sayfa sayısı.",
            TemplateBody::Tracker {
                unit: "sayfa".into(),
                target_value: Decimal::from(300),
                period: TemplatePeriod::Month,
                aggregation: Aggregation::Sum,
                direction: Direction::Increase,
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0008,
            "Proje defteri",
            "Bir projenin amacı, kapsamı, toplantıları ve kararları için sayfalar.",
            TemplateBody::Notebook {
                pages: strings(&["Amaç", "Kapsam", "Toplantı notları", "Kararlar"]),
            },
        ),
        template(
            0x0193_a000_0000_7000_8000_0000_0000_0009,
            "Okuma notları",
            "Kitap ve makalelerden notlar.",
            TemplateBody::Notebook {
                pages: strings(&["Okuma listesi", "Alıntılar", "Özetler"]),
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
        }
    }
}
