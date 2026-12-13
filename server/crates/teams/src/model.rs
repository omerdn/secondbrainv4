//! Team DTOs (PRD TK1–TK3).

use access::Relation;
use kernel::{DomainEvent, FieldError, FieldErrorCode, ValidationErrors};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use contracts::teams::{
    CreateTeamRequest, InviteToTeamByUsernameRequest, InviteToTeamRequest, SetRoleRequest, Team,
    TeamDetail, TeamInvitation, TeamMember, TeamRole,
};

/// Longest team name.
pub const NAME_MAX_CHARS: usize = 80;

/// The `access` relation (team → user) of the role.
#[must_use]
pub(crate) const fn relation_of(role: TeamRole) -> Relation {
    match role {
        TeamRole::Admin => Relation::TeamAdmin,
        TeamRole::Manager => Relation::TeamManager,
        TeamRole::Member => Relation::TeamMember,
        TeamRole::Guest => Relation::TeamGuest,
    }
}

fn invalid(field: &str, message: &str) -> FieldError {
    FieldError::new(field, FieldErrorCode::Invalid, message)
}

/// Trims and checks the request.
///
/// # Errors
/// The invalid fields.
pub(crate) fn checked(request: CreateTeamRequest) -> Result<CreateTeamRequest, ValidationErrors> {
    let name = request.name.trim().to_owned();
    let color = request.color.trim().to_ascii_lowercase();
    let logo_url = request
        .logo_url
        .map(|u| u.trim().to_owned())
        .filter(|u| !u.is_empty());
    let mut errors = ValidationErrors::new();
    errors
        .check(kernel::validation::non_blank("name", &name))
        .check(kernel::validation::max_chars("name", &name, NAME_MAX_CHARS));
    let hex = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    if !hex {
        errors.push(invalid("color", "must be #rrggbb"));
    }
    if let Some(url) = &logo_url
        && (!url.starts_with("https://") || url.chars().count() > 2048)
    {
        errors.push(invalid("logo_url", "must be an https:// URL"));
    }
    errors.into_result().map_err(|err| match err {
        kernel::AppError::Validation(errors) => errors,
        _ => ValidationErrors::new(),
    })?;
    Ok(CreateTeamRequest {
        name,
        color,
        logo_url,
    })
}

/// Someone was invited to a team (TK2); published in the invitation's transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamInvitationCreated {
    pub team_id: Uuid,
    pub from_user: Uuid,
    pub to_user: Uuid,
    pub role: TeamRole,
}

impl DomainEvent for TeamInvitationCreated {
    const EVENT_TYPE: &'static str = "team.invitation_created";
}

/// Someone answered a team invitation (TK2, BL4, T7.7.2); published in the answer's
/// transaction. The invitee's notification shows the answer; a decline tells the inviter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamInvitationAnswered {
    pub team_id: Uuid,
    pub user_id: Uuid,
    pub invited_by: Option<Uuid>,
    pub joined: bool,
}

impl DomainEvent for TeamInvitationAnswered {
    const EVENT_TYPE: &'static str = "team.invitation_answered";
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn tk1_a_team_needs_a_name_and_a_color() {
        let ok = checked(CreateTeamRequest {
            name: "  Ev  ".into(),
            color: "#4F46E5".into(),
            logo_url: Some(" ".into()),
        })
        .unwrap();
        assert_eq!(ok.name, "Ev");
        assert_eq!(ok.color, "#4f46e5");
        assert_eq!(ok.logo_url, None);
        let bad = checked(CreateTeamRequest {
            name: " ".into(),
            color: "blue".into(),
            logo_url: Some("http://x".into()),
        })
        .unwrap_err();
        let fields: Vec<_> = bad.errors().iter().map(|e| e.field.clone()).collect();
        assert_eq!(fields, ["name", "color", "logo_url"]);
    }

    #[test]
    fn roles_round_trip() {
        for role in [
            TeamRole::Admin,
            TeamRole::Manager,
            TeamRole::Member,
            TeamRole::Guest,
        ] {
            assert_eq!(TeamRole::parse(role.as_str()), Some(role));
        }
        assert_eq!(TeamRole::parse("owner"), None);
    }
}
