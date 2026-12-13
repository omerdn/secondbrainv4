//! The role × permission matrix (PRD TK3, V5, V8, T5.1.2).
//!
//! Two halves, both edited by the team's admins:
//! - **Item permissions** of each role on the team's items (view, edit, share, link, manage,
//!   delete): an input of the access computation, stored by `access` (`team_role_policies`) so a
//!   change recomputes access at once (V8).
//! - **Team permissions** of each role (create items, assign, invite members, manage team tags,
//!   create team notebooks, see the activity log), stored here (`team_permissions`).
//!
//! Admins always have everything: the matrix never locks a team out of itself.

use access::{Perms, RolePolicy};

pub use contracts::teams::{ItemPermission, RoleRights, TeamMatrix, TeamPermission};

use crate::model::TeamRole;

const fn perms_for(permission: ItemPermission) -> Perms {
    match permission {
        ItemPermission::View => Perms::VIEW,
        ItemPermission::Edit => Perms::EDIT,
        ItemPermission::Share => Perms::SHARE,
        ItemPermission::Link => Perms::LINK,
        ItemPermission::Manage => Perms::MANAGE,
        ItemPermission::Delete => Perms::DELETE,
        // Refused by `set_matrix`.
        ItemPermission::Unknown => Perms::NONE,
    }
}

/// The built-in matrix (TK3): managers run the team, members work in it, guests look.
#[must_use]
pub(crate) fn default_permissions(role: TeamRole) -> Vec<TeamPermission> {
    match role {
        TeamRole::Admin | TeamRole::Manager => TeamPermission::ALL.to_vec(),
        TeamRole::Member => vec![
            TeamPermission::CreateItems,
            TeamPermission::CreateNotebooks,
            TeamPermission::ViewActivity,
        ],
        TeamRole::Guest => Vec::new(),
    }
}

/// Whether the matrix names a right only a newer server knows. Clients read such a right as
/// `Unknown`; nobody may set it here.
pub(crate) fn has_unknown(matrix: &TeamMatrix) -> bool {
    matrix.roles.iter().any(|role| {
        role.item.contains(&ItemPermission::Unknown) || role.team.contains(&TeamPermission::Unknown)
    })
}

/// The item permissions in `perms`.
#[must_use]
pub(crate) fn item_permissions(perms: Perms) -> Vec<ItemPermission> {
    ItemPermission::ALL
        .into_iter()
        .filter(|p| perms.contains(perms_for(*p)))
        .collect()
}

/// `Perms` of a list of item permissions; anything at all includes VIEW (one cannot edit what
/// one cannot see).
#[must_use]
pub(crate) fn perms_of(list: &[ItemPermission]) -> Perms {
    let perms = list.iter().fold(Perms::NONE, |acc, p| acc | perms_for(*p));
    if perms == Perms::NONE {
        perms
    } else {
        perms | Perms::VIEW
    }
}

/// The access policy a matrix asks for; admins always get [`Perms::ALL`].
#[must_use]
pub(crate) fn policy_of(matrix: &TeamMatrix, current: RolePolicy) -> RolePolicy {
    let pick = |role: TeamRole, fallback: Perms| {
        matrix
            .roles
            .iter()
            .find(|r| r.role == role)
            .map_or(fallback, |r| perms_of(&r.item))
    };
    RolePolicy {
        admin: Perms::ALL,
        manager: pick(TeamRole::Manager, current.manager),
        member: pick(TeamRole::Member, current.member),
        guest: pick(TeamRole::Guest, current.guest),
    }
}

/// The team permissions a matrix gives `role`, sorted and without repeats; admins always have
/// all.
#[must_use]
pub(crate) fn team_rights(matrix: &TeamMatrix, role: TeamRole) -> Option<Vec<TeamPermission>> {
    if role == TeamRole::Admin {
        return Some(TeamPermission::ALL.to_vec());
    }
    matrix.roles.iter().find(|r| r.role == role).map(|r| {
        let mut list = r.team.clone();
        list.sort_unstable();
        list.dedup();
        list
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tk3_any_item_right_includes_view_and_admins_keep_everything() {
        assert_eq!(perms_of(&[]), Perms::NONE);
        assert_eq!(perms_of(&[ItemPermission::Edit]), Perms::VIEW | Perms::EDIT);
        let matrix = TeamMatrix {
            roles: vec![
                RoleRights {
                    role: TeamRole::Admin,
                    item: vec![],
                    team: vec![],
                },
                RoleRights {
                    role: TeamRole::Manager,
                    item: vec![ItemPermission::View],
                    team: vec![TeamPermission::Assign, TeamPermission::Assign],
                },
            ],
        };
        let policy = policy_of(&matrix, RolePolicy::default());
        assert_eq!(policy.admin, Perms::ALL);
        assert_eq!(policy.manager, Perms::VIEW);
        assert_eq!(policy.member, RolePolicy::default().member, "untouched");
        assert_eq!(
            team_rights(&matrix, TeamRole::Admin).unwrap().len(),
            TeamPermission::ALL.len()
        );
        assert_eq!(
            team_rights(&matrix, TeamRole::Manager).unwrap(),
            [TeamPermission::Assign]
        );
        assert_eq!(team_rights(&matrix, TeamRole::Guest), None);
    }

    #[test]
    fn unknown_rights_are_noticed() {
        let matrix = |item, team| TeamMatrix {
            roles: vec![RoleRights {
                role: TeamRole::Member,
                item: vec![item],
                team: vec![team],
            }],
        };
        assert!(!has_unknown(&matrix(
            ItemPermission::View,
            TeamPermission::Assign
        )));
        assert!(has_unknown(&matrix(
            ItemPermission::Unknown,
            TeamPermission::Assign
        )));
        assert!(has_unknown(&matrix(
            ItemPermission::View,
            TeamPermission::Unknown
        )));
    }

    #[test]
    fn permissions_round_trip() {
        for p in TeamPermission::ALL {
            assert_eq!(TeamPermission::parse(p.as_str()), Some(p));
        }
        assert_eq!(
            item_permissions(Perms::VIEW | Perms::SHARE),
            [ItemPermission::View, ItemPermission::Share]
        );
        assert!(default_permissions(TeamRole::Guest).is_empty());
        assert!(default_permissions(TeamRole::Manager).contains(&TeamPermission::InviteMembers));
        assert!(!default_permissions(TeamRole::Member).contains(&TeamPermission::InviteMembers));
    }
}
