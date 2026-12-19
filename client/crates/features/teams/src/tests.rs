use client_core::api::{ApiError, Failure};
use client_core::contracts::error::ErrorCode;

use super::*;

fn refused(status: u16) -> ApiError {
    ApiError {
        failure: Failure::Server(ErrorCode::ValidationFailed),
        status: Some(status),
        message: String::new(),
        fields: Vec::new(),
        retry_after: None,
        consent_ticket: None,
    }
}

#[test]
fn tk3_the_last_admin_is_said_only_for_a_membership_change() {
    let mut state = State {
        busy: true,
        ..State::default()
    };
    settled(&mut state, Kind::Membership, Err(&refused(422)));
    assert!(!state.busy);
    assert_eq!(state.note, Note::LastAdmin);
    settled(&mut state, Kind::Matrix, Err(&refused(422)));
    assert_eq!(state.note, Note::Failed);
}

#[test]
fn tk2_an_invitation_never_says_whether_the_name_has_an_account() {
    let mut state = State::default();
    settled(&mut state, Kind::Invite, Ok(()));
    assert_eq!(state.note, Note::InviteSent);
    assert_eq!(state.created, 1);
    // Only a malformed name or one's own is refused (`AK6`).
    settled(&mut state, Kind::Invite, Err(&refused(422)));
    assert_eq!(state.note, Note::Name);
    assert_eq!(state.created, 1);
}

#[test]
fn tk3_a_saved_matrix_is_no_longer_a_draft() {
    let mut state = State {
        draft: Some(TeamMatrix { roles: Vec::new() }),
        ..State::default()
    };
    settled(&mut state, Kind::Matrix, Err(&refused(500)));
    assert!(state.draft.is_some());
    settled(&mut state, Kind::Matrix, Ok(()));
    assert!(state.draft.is_none());
}
