//! How the screen says things: titles, kinds, people and versions.

use chrono::Local;
use client_core::api::{ApiError, Failure};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::items::ItemMembers;
use client_core::contracts::notebooks::PageVersion;
use client_core::i18n::{Key, Language, Locale};
use client_core::key;
use client_core::notes::Present;
use client_ui::notes::{PagePerson, VersionRow};
use uuid::Uuid;

/// The longest name the server takes.
const LONGEST: usize = 500;

pub(crate) fn title(title: &str, untitled: &str) -> String {
    if title.trim().is_empty() {
        untitled.to_owned()
    } else {
        title.to_owned()
    }
}

/// "Görev", "Rutin"; a module's objects are "Modül".
pub(crate) fn kind(kind: &str, language: Language) -> String {
    let name = if kind.starts_with("module:") {
        "module"
    } else {
        kind
    };
    Key::find(&format!("items.kinds.{name}"))
        .map(|key| language.text(key).to_owned())
        .unwrap_or_default()
}

/// What is wrong with a name, before it is sent.
pub(crate) fn name_problem(name: &str) -> Option<Key> {
    if name.is_empty() {
        Some(key!("notebooks.errors.required"))
    } else if name.chars().count() > LONGEST {
        Some(key!("notebooks.errors.tooLong"))
    } else {
        None
    }
}

pub(crate) fn refusal(error: &ApiError) -> Key {
    match error.failure {
        Failure::Server(ErrorCode::Forbidden) => key!("notebooks.ownerOnly"),
        _ => key!("notebooks.saveFailed"),
    }
}

/// The page's people besides the user, each with whether they have it open; then those who have
/// it open without being added to it, like a notebook's members (`Y9`).
pub(crate) fn people(
    me: Option<Uuid>,
    members: Option<&ItemMembers>,
    present: &[Present],
) -> (Vec<PagePerson>, Vec<PagePerson>) {
    let here = |id: &str| present.iter().any(|person| person.id == id);
    let added: Vec<PagePerson> = members
        .map(|members| {
            members
                .members
                .iter()
                .filter(|member| Some(member.user_id) != me)
                .map(|member| PagePerson {
                    name: member.display_name.as_str().into(),
                    here: here(&member.user_id.to_string()),
                })
                .collect()
        })
        .unwrap_or_default();
    let others: Vec<PagePerson> = present
        .iter()
        .filter(|person| {
            !members.is_some_and(|members| {
                members
                    .members
                    .iter()
                    .any(|member| member.user_id.to_string() == person.id)
            })
        })
        .map(|person| PagePerson {
            name: person.name.as_str().into(),
            here: true,
        })
        .collect();
    (added, others)
}

/// "19.12.2026 14:05" and the version's first line.
pub(crate) fn version(version: &PageVersion, locale: Locale) -> VersionRow {
    VersionRow {
        when: locale
            .moment(&version.created_at.with_timezone(&Local))
            .into(),
        preview: version.preview.as_str().into(),
    }
}

#[cfg(test)]
mod tests {
    use client_core::contracts::items::{ItemMember, MemberRole};

    use super::*;

    fn member(id: u128, name: &str) -> ItemMember {
        ItemMember {
            user_id: Uuid::from_u128(id),
            display_name: name.to_owned(),
            roles: vec![MemberRole::Editor],
            via_goal: false,
        }
    }

    #[test]
    fn y9_members_show_who_is_here_and_others_here_come_after() {
        let members = ItemMembers {
            members: vec![member(1, "Ben"), member(2, "Ayşe"), member(3, "Mert")],
            pending: Vec::new(),
            can_manage: true,
            synced_with: Vec::new(),
        };
        let present = [
            Present {
                id: Uuid::from_u128(2).to_string(),
                name: "Ayşe".to_owned(),
            },
            Present {
                id: Uuid::from_u128(9).to_string(),
                name: "Deniz".to_owned(),
            },
        ];
        let (added, others) = people(Some(Uuid::from_u128(1)), Some(&members), &present);
        let added: Vec<_> = added.iter().map(|p| (p.name.as_str(), p.here)).collect();
        assert_eq!(added, [("Ayşe", true), ("Mert", false)]);
        let others: Vec<_> = others.iter().map(|p| p.name.to_string()).collect();
        assert_eq!(others, ["Deniz"]);
    }

    #[test]
    fn names_are_checked_before_sending() {
        assert_eq!(name_problem(""), Some(key!("notebooks.errors.required")));
        assert_eq!(
            name_problem(&"ş".repeat(501)),
            Some(key!("notebooks.errors.tooLong"))
        );
        assert_eq!(name_problem(&"ş".repeat(500)), None);
        assert_eq!(title("  ", "Adsız"), "Adsız");
    }
}
