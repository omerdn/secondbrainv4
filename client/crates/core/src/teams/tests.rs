#![allow(clippy::unwrap_used)]

use proptest::prelude::*;

use super::*;
use crate::api::Failure;
use crate::contracts::error::ErrorCode;

fn matrix() -> TeamMatrix {
    TeamMatrix {
        roles: ROLES
            .into_iter()
            .map(|role| RoleRights {
                role,
                item: vec![ItemPermission::View],
                team: vec![],
            })
            .collect(),
    }
}

fn error(status: u16) -> ApiError {
    ApiError {
        failure: Failure::Server(ErrorCode::ValidationFailed),
        status: Some(status),
        message: String::new(),
        fields: Vec::new(),
        retry_after: None,
        consent_ticket: None,
    }
}

fn row(matrix: &TeamMatrix, role: TeamRole) -> RoleRights {
    matrix
        .roles
        .iter()
        .find(|row| row.role == role)
        .cloned()
        .unwrap()
}

#[test]
fn tk5_only_admins_and_managers_run_the_team() {
    assert!(can_manage(TeamRole::Admin));
    assert!(can_manage(TeamRole::Manager));
    assert!(!can_manage(TeamRole::Member));
    assert!(!can_manage(TeamRole::Guest));
}

#[test]
fn tk7_only_admins_remove_admins_and_managers() {
    for role in ROLES {
        assert!(may_remove(TeamRole::Admin, role));
        assert!(!may_remove(TeamRole::Member, role));
        assert!(!may_remove(TeamRole::Guest, role));
    }
    assert!(!may_remove(TeamRole::Manager, TeamRole::Admin));
    assert!(!may_remove(TeamRole::Manager, TeamRole::Manager));
    assert!(may_remove(TeamRole::Manager, TeamRole::Member));
    assert!(may_remove(TeamRole::Manager, TeamRole::Guest));
}

#[test]
fn tk2_only_an_admin_invites_admins() {
    assert_eq!(invitable(TeamRole::Admin), ROLES);
    assert!(!invitable(TeamRole::Manager).contains(&TeamRole::Admin));
}

#[test]
fn tk3_the_admin_row_is_not_edited() {
    let matrix = matrix();
    let roles: Vec<TeamRole> = editable(&matrix).map(|row| row.role).collect();
    assert_eq!(
        roles,
        [TeamRole::Manager, TeamRole::Member, TeamRole::Guest]
    );
}

#[test]
fn tk3_a_cell_is_turned_on_and_off_in_its_row_only() {
    let start = matrix();
    let on = with_permission(
        &start,
        TeamRole::Member,
        Permission::Team(TeamPermission::Assign),
    );
    assert_eq!(row(&on, TeamRole::Member).team, [TeamPermission::Assign]);
    assert!(row(&on, TeamRole::Guest).team.is_empty());
    // The order of the permissions is kept whatever order they are turned on in.
    let edit = with_permission(
        &on,
        TeamRole::Member,
        Permission::Item(ItemPermission::Delete),
    );
    let edit = with_permission(
        &edit,
        TeamRole::Member,
        Permission::Item(ItemPermission::Edit),
    );
    assert_eq!(
        row(&edit, TeamRole::Member).item,
        [
            ItemPermission::View,
            ItemPermission::Edit,
            ItemPermission::Delete
        ]
    );
    let off = with_permission(
        &on,
        TeamRole::Member,
        Permission::Team(TeamPermission::Assign),
    );
    assert_eq!(off, start);
}

proptest! {
    #[test]
    fn tk3_toggling_twice_gives_back_the_permissions(
        on in proptest::collection::btree_set(0usize..6, 0..6),
        pick in 0usize..6,
    ) {
        let values: Vec<TeamPermission> = on.iter().map(|at| TEAM_PERMISSIONS[*at]).collect();
        let value = TEAM_PERMISSIONS[pick];
        let twice = toggled(&TEAM_PERMISSIONS, &toggled(&TEAM_PERMISSIONS, &values, value), value);
        prop_assert_eq!(twice, values);
    }
}

#[test]
fn tk3_every_cell_has_a_key_that_reads_back_and_a_text() {
    let cells = ITEM_PERMISSIONS
        .into_iter()
        .map(Permission::Item)
        .chain(TEAM_PERMISSIONS.into_iter().map(Permission::Team));
    for cell in cells {
        assert_eq!(Permission::parse(&cell.key()), Some(cell));
        assert!(
            crate::i18n::Key::find(&format!("teams.{}", cell.key())).is_some(),
            "{cell:?}"
        );
    }
    for role in ROLES {
        assert_eq!(parse_role(role_name(role)), Some(role));
        assert!(crate::i18n::Key::find(&format!("teams.roles.{}", role_name(role))).is_some());
    }
    assert_eq!(Permission::parse("item.fly"), None);
}

#[test]
fn v12_only_going_to_the_whole_team_widens() {
    use TeamVisibilityMode::{All, Assignees};
    assert!(widens(Assignees, All));
    assert!(!widens(All, Assignees));
    assert!(!widens(All, All));
    for mode in [All, Assignees] {
        assert_eq!(parse_visibility(visibility_name(mode)), Some(mode));
        assert!(
            crate::i18n::Key::find(&format!("teams.visibility.{}", visibility_name(mode)))
                .is_some()
        );
    }
}

#[test]
fn tk3_a_refused_role_change_is_the_last_admin_and_a_refused_invitation_the_name() {
    assert_eq!(refused(&error(422), false), Refused::LastAdmin);
    assert_eq!(refused(&error(422), true), Refused::Name);
    assert_eq!(refused(&error(500), true), Refused::Failed);
}
