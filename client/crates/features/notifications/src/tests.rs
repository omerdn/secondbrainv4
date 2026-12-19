use client_core::api::{ApiError, Failure};
use client_core::contracts::error::ErrorCode;

use super::*;

fn refused() -> ApiError {
    ApiError {
        failure: Failure::Server(ErrorCode::NotFound),
        status: None,
        message: String::new(),
        fields: Vec::new(),
        retry_after: None,
        consent_ticket: None,
    }
}

#[test]
fn bl4_a_failed_answer_is_told_on_its_own_notification_only() {
    let (one, two) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut state = State::default();
    state.answering.extend([(one, true), (two, false)]);
    let kind = |notification| Kind::Answer {
        notification,
        answer: InvitationAnswer::Accepted,
    };
    settled(&mut state, kind(one), Err(&refused()));
    assert!(state.answer_failed.contains(&one));
    assert!(!state.answering.contains_key(&one));
    assert!(state.answering.contains_key(&two));
    settled(&mut state, kind(two), Ok(()));
    assert!(!state.answer_failed.contains(&two));
}

#[test]
fn bl3_saving_is_one_at_a_time_and_a_failure_is_told() {
    let mut state = State {
        saving: true,
        ..State::default()
    };
    settled(&mut state, Kind::Save, Err(&refused()));
    assert!(!state.saving);
    assert!(state.save_failed);
    settled(&mut state, Kind::ReadAll, Ok(()));
    assert!(!state.reading_all);
    assert!(!state.read_failed);
}
