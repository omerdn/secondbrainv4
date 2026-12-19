use client_core::api::Failure;
use client_core::contracts::error::ErrorCode;

use super::*;

fn error(code: ErrorCode) -> ApiError {
    ApiError {
        failure: Failure::Server(code),
        status: None,
        message: String::new(),
        fields: Vec::new(),
        retry_after: None,
        consent_ticket: None,
    }
}

#[test]
fn ak2_every_refusal_of_a_request_is_told() {
    for (code, note) in [
        (ErrorCode::RateLimited, SendNote::TooMany),
        (ErrorCode::Conflict, SendNote::Cooling),
        (ErrorCode::ValidationFailed, SendNote::Name),
        (ErrorCode::Internal, SendNote::Failed),
    ] {
        let mut state = State {
            busy: true,
            ..State::default()
        };
        answered(&mut state, Kind::Send, Err(&error(code)));
        assert_eq!(state.send_note, note);
        assert!(!state.busy);
        assert_eq!(state.sent, 0);
    }
    let mut state = State::default();
    answered(&mut state, Kind::Send, Ok(()));
    assert_eq!(state.send_note, SendNote::Sent);
    assert_eq!(state.sent, 1);
}

#[test]
fn ak3_a_nudge_says_how_it_went_and_leaves_the_rest_alone() {
    let mut state = State {
        busy: true,
        nudging: true,
        ..State::default()
    };
    answered(&mut state, Kind::Nudge, Err(&error(ErrorCode::RateLimited)));
    assert_eq!(state.nudge_note, NudgeNote::Today);
    assert!(!state.nudging);
    // Something else being sent is still being sent.
    assert!(state.busy);
}

#[test]
fn ak1_unfriending_or_blocking_closes_the_dialog_only_when_it_went() {
    let mut state = State::default();
    answered(&mut state, Kind::Parting, Err(&error(ErrorCode::Internal)));
    assert_eq!(state.parted, 0);
    assert!(state.failed);
    answered(&mut state, Kind::Parting, Ok(()));
    assert_eq!(state.parted, 1);
    assert!(!state.failed);
}
