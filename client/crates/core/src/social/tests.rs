use chrono::{TimeZone, Utc};
use proptest::prelude::*;

use super::*;

fn at() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 19, 8, 0, 0).unwrap()
}

fn friend(n: u128, name: &str) -> Friend {
    Friend {
        user_id: Uuid::from_u128(n),
        display_name: name.to_owned(),
        since: at(),
    }
}

fn asked(name: &str) -> OutgoingRequest {
    OutgoingRequest {
        id: Uuid::from_u128(90),
        to: name.to_owned(),
        created_at: at(),
    }
}

fn block(n: u128, name: &str) -> BlockedUser {
    BlockedUser {
        user_id: Uuid::from_u128(n),
        display_name: name.to_owned(),
        since: at(),
    }
}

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

fn event(n: u128, actor: Option<u128>, kind: ActivityKind) -> Activity {
    Activity {
        id: Uuid::from_u128(n),
        actor_id: actor.map(Uuid::from_u128),
        item_id: Uuid::from_u128(1000 + n),
        item_kind: "task".into(),
        item_title: format!("iş {n}"),
        kind,
        related_item_id: None,
        member_user_id: None,
        member_role: None,
        created_at: at(),
        reactions: Vec::new(),
    }
}

#[test]
fn ak6_names_are_compared_as_the_server_compares_them() {
    assert_eq!(key("  Çağrı "), "cagri");
    assert_eq!(key("ALİ"), key("alı"));
    assert_eq!(key("Öykü_ŞEN.9"), "oyku_sen.9");
}

proptest! {
    #[test]
    fn ak6_case_and_turkish_letters_never_count(name in "[a-zA-ZçğıöşüÇĞİÖŞÜ0-9._]{1,30}") {
        let upper: String = name
            .chars()
            .map(|c| match c {
                'i' => 'İ',
                'ı' => 'I',
                other => other.to_uppercase().next().unwrap_or(other),
            })
            .collect();
        prop_assert_eq!(key(&upper), key(&name));
        prop_assert!(key(&name).is_ascii());
    }
}

#[test]
fn ak1_ak2_what_stands_before_a_request_is_said_ahead() {
    let friends = [friend(1, "Mert")];
    let outgoing = [asked("selin")];
    let blocked = [block(2, "Kaan")];
    let ahead = |name| ahead(name, "ada", &friends, &outgoing, &blocked);
    assert_eq!(ahead("ADA"), Ahead::Oneself);
    assert_eq!(ahead("mert"), Ahead::Friends);
    assert_eq!(ahead("Selin"), Ahead::Waiting);
    assert_eq!(ahead("kaan"), Ahead::Blocked);
    assert_eq!(ahead("zeynep"), Ahead::Open);
    assert_eq!(ahead("  "), Ahead::Open);
}

#[test]
fn ak2_each_refusal_has_its_own_words() {
    assert_eq!(refused(&error(ErrorCode::RateLimited)), Refused::TooMany);
    assert_eq!(refused(&error(ErrorCode::Conflict)), Refused::Cooling);
    assert_eq!(refused(&error(ErrorCode::ValidationFailed)), Refused::Name);
    assert_eq!(refused(&error(ErrorCode::Internal)), Refused::Failed);
    assert_eq!(refused(&ApiError::network()), Refused::Failed);
}

#[test]
fn ak3_a_second_nudge_the_same_day_is_told_apart() {
    assert_eq!(nudged(Ok(())), Nudge::Sent);
    assert_eq!(nudged(Err(&error(ErrorCode::RateLimited))), Nudge::Today);
    assert_eq!(nudged(Err(&error(ErrorCode::Forbidden))), Nudge::Failed);
}

#[test]
fn ak4_only_friends_completions_can_get_reactions() {
    let me = 1;
    let friends: HashSet<Uuid> = [Uuid::from_u128(2)].into();
    let feed = [
        event(10, Some(2), ActivityKind::Completed),
        event(11, Some(2), ActivityKind::Created),
        event(12, Some(me), ActivityKind::Completed),
        event(13, Some(3), ActivityKind::Completed),
        event(14, None, ActivityKind::Completed),
        event(15, Some(2), ActivityKind::Recorded),
    ];
    let picked: Vec<u128> = completions(&feed, &friends, Uuid::from_u128(me))
        .map(|event| event.id.as_u128())
        .collect();
    assert_eq!(picked, [10, 15]);
    let many: Vec<_> = (0..30)
        .map(|n| event(n, Some(2), ActivityKind::Completed))
        .collect();
    assert_eq!(
        completions(&many, &friends, Uuid::from_u128(me)).count(),
        SHOWN
    );
}

#[test]
fn ak4_pressing_ones_own_reaction_takes_it_back() {
    let reactions = [
        ReactionCount {
            emoji: "🔥".into(),
            count: 3,
            mine: true,
        },
        ReactionCount {
            emoji: "👏".into(),
            count: 1,
            mine: false,
        },
    ];
    assert!(takes_back(&reactions, "🔥"));
    assert!(!takes_back(&reactions, "👏"));
    assert!(!takes_back(&reactions, "🎉"));
    assert_eq!(count(&reactions, "🔥"), 3);
    assert_eq!(count(&reactions, "🎉"), 0);
}
