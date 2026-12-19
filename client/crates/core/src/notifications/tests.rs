#![allow(clippy::unwrap_used)]

use chrono::NaiveDate;
use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::contracts::notifications::{SummaryGoal, SummaryRoutine, SummarySession};

fn payload(value: serde_json::Value) -> NotificationPayload {
    serde_json::from_value(value).unwrap()
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

#[test]
fn bl3_turning_a_channel_on_keeps_the_order_and_off_removes_it() {
    use Channel::{Email, InApp, Push};
    assert_eq!(toggled(&[Email], InApp), [InApp, Email]);
    assert_eq!(toggled(&[InApp, Email], Push), [InApp, Push, Email]);
    assert_eq!(toggled(&[InApp, Push], InApp), [Push]);
    // With every channel off the type is off.
    assert!(toggled(&[Email], Email).is_empty());
}

proptest! {
    #[test]
    fn bl3_toggling_twice_gives_back_the_channels(on in proptest::collection::vec(0usize..3, 0..3), pick in 0usize..3) {
        let mut channels: Vec<Channel> = CHANNELS
            .into_iter()
            .enumerate()
            .filter(|(at, _)| on.contains(at))
            .map(|(_, channel)| channel)
            .collect();
        channels.dedup();
        let channel = CHANNELS[pick];
        prop_assert_eq!(toggled(&toggled(&channels, channel), channel), channels);
    }
}

#[test]
fn bl3_every_type_and_channel_has_a_name() {
    for kind in NotificationKind::ALL {
        assert!(kind_name(kind).is_some(), "{kind:?}");
    }
    for channel in CHANNELS {
        assert!(channel_name(channel).is_some(), "{channel:?}");
    }
}

#[test]
fn bl1_a_notification_opens_what_it_is_about() {
    let reaction = payload(json!({
        "type": "reaction", "activity_id": id(1), "item_id": id(2), "item_kind": "task",
        "item_title": "Koşu", "from_user": id(3), "from_name": "Mert", "emoji": "🔥"
    }));
    assert_eq!(
        target(&reaction),
        Some(Target::Route(Route {
            screen: Screen::Tasks,
            detail: Some(id(2))
        }))
    );
    let reminder = payload(json!({
        "type": "routine_reminder", "routine_id": id(4), "title": "Su", "local_date": "2026-12-19",
        "time": "09:00"
    }));
    assert_eq!(
        target(&reminder),
        Some(Target::Route(Route {
            screen: Screen::Routines,
            detail: Some(id(4))
        }))
    );
    let session = payload(
        json!({ "type": "session_invitation", "session_id": id(5), "from_user": id(3), "from_name": "Mert" }),
    );
    assert_eq!(
        target(&session),
        Some(Target::Route(Route::screen(Screen::Session)))
    );
    // A shared object's new owner: the kind is not in the notification.
    let owner = payload(json!({
        "type": "sharing_change", "change": "became_owner", "item_id": id(6), "item_title": "Ev",
        "from_user": id(3), "from_name": "Mert"
    }));
    assert_eq!(target(&owner), Some(Target::Item(id(6))));
}

#[test]
fn bl1_what_the_user_was_taken_out_of_is_not_opened() {
    let removed = payload(json!({
        "type": "sharing_change", "change": "removed", "item_id": id(6), "item_title": "Ev",
        "from_user": id(3), "from_name": "Mert"
    }));
    assert_eq!(target(&removed), None);
    let nudge = payload(json!({ "type": "nudge", "from_user": id(3), "from_name": "Mert" }));
    assert_eq!(target(&nudge), None);
    // An object of a kind without a screen here opens nothing rather than the wrong screen.
    let module = payload(json!({
        "type": "assignment", "item_id": id(2), "item_kind": "module:garden", "item_title": "Bahçe",
        "subtask_title": null, "from_user": id(3), "from_name": "Mert"
    }));
    assert_eq!(target(&module), None);
}

#[test]
fn bl4_invitations_are_answered_where_they_are_told() {
    let item = payload(json!({
        "type": "invitation", "invitation_id": id(1), "item_id": id(2), "item_kind": "goal",
        "item_title": "Maraton", "from_user": id(3), "from_name": "Mert", "role": "editor"
    }));
    let (invitation, answer) = Invitation::of(&item).unwrap();
    assert_eq!(answer, None);
    assert_eq!(
        invitation.path(true),
        format!("/invitations/{}/accept", id(1))
    );
    assert_eq!(
        invitation.path(false),
        format!("/invitations/{}/decline", id(1))
    );
    let team = payload(json!({
        "type": "team_invitation", "team_id": id(7), "team_name": "Ev", "role": "member",
        "from_user": id(3), "from_name": "Mert", "answer": "accepted"
    }));
    let (invitation, answer) = Invitation::of(&team).unwrap();
    assert_eq!(answer, Some(InvitationAnswer::Accepted));
    assert_eq!(invitation.path(true), format!("/teams/{}/join", id(7)));
    assert_eq!(
        Language::Turkish.text(invitation.answered_key(InvitationAnswer::Accepted)),
        "Takıma katıldın."
    );
    let access = payload(json!({
        "type": "goal_access_request", "request_id": id(8), "goal_id": id(9), "item_id": id(2),
        "item_kind": "task", "item_title": "Koşu", "user_id": id(3), "user_name": "Mert"
    }));
    let (invitation, _) = Invitation::of(&access).unwrap();
    assert_eq!(
        invitation.path(true),
        format!("/goal-access-requests/{}/accept", id(8))
    );
    assert_eq!(Language::Turkish.text(invitation.accept_key()), "İzin ver");
    assert_eq!(
        Language::Turkish.text(invitation.answered_key(InvitationAnswer::Expired)),
        "Davet artık geçerli değil."
    );
    assert!(
        Invitation::of(&payload(
            json!({ "type": "nudge", "from_user": id(3), "from_name": "M" })
        ))
        .is_none()
    );
}

#[test]
fn bl2_every_type_says_who_and_what() {
    let turkish = Language::Turkish;
    let invitation = payload(json!({
        "type": "invitation", "invitation_id": id(1), "item_id": id(2), "item_kind": "goal",
        "item_title": "Maraton", "from_user": id(3), "from_name": "Mert", "role": "editor"
    }));
    assert_eq!(
        text(&invitation, turkish),
        "Mert seni bir hedef için davet etti: \"Maraton\""
    );
    let forgotten = payload(json!({
        "type": "forgotten_reminder", "local_date": "2026-12-19", "count": 2,
        "titles": ["Rapor", "Fatura"]
    }));
    assert_eq!(
        text(&forgotten, turkish),
        "Bir süredir dokunmadığın 2 şey var: Rapor, Fatura"
    );
    let team = payload(json!({
        "type": "team_invitation", "team_id": id(7), "team_name": "Ev", "role": "manager",
        "from_user": id(3), "from_name": "Mert"
    }));
    assert_eq!(
        text(&team, turkish),
        "Mert seni \"Ev\" takımına yönetici olarak davet etti"
    );
    let subscription = payload(json!({
        "type": "subscription_reminder", "subscription_id": id(1), "title": "Müzik",
        "amount": "59.99", "renewal_date": "2026-12-21"
    }));
    assert_eq!(
        text(&subscription, turkish),
        "\"Müzik\" aboneliğin 21 Ara tarihinde yenileniyor (59,99 TL)"
    );
    let entry = payload(json!({
        "type": "reaction", "activity_id": id(1), "item_id": id(2), "item_kind": "tracker",
        "item_title": "Su", "from_user": id(3), "from_name": "Mert", "emoji": "👏",
        "activity_kind": "recorded"
    }));
    assert_eq!(text(&entry, turkish), "Mert, \"Su\" kaydına 👏 bıraktı");
    // A type this client does not know yet still gets a line.
    let unknown = payload(json!({ "type": "something_new" }));
    assert!(!text(&unknown, turkish).is_empty());
    assert!(!text(&unknown, Language::English).is_empty());
}

#[test]
fn oz1_the_weekly_summary_leaves_out_empty_parts() {
    let summary = WeeklySummary {
        week_start: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        week_end: NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
        routines: vec![SummaryRoutine {
            routine_id: id(1),
            title: "Su".into(),
            done_days: 5,
            scheduled_days: 7,
            streak: 3,
        }],
        goals: vec![SummaryGoal {
            goal_id: id(2),
            title: "Maraton".into(),
            actual_percent: 40,
            expected_percent: 50,
        }],
        sessions: vec![SummarySession {
            item_id: None,
            title: "Okuma".into(),
            minutes: 95,
        }],
        work_minutes: 120,
        forgotten: vec![],
    };
    let parts = summary_parts(&summary, Language::Turkish);
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].lines, ["Su: 5/7 gün · seri 3"]);
    assert_eq!(parts[1].lines, ["Maraton: %40 (beklenen %50)"]);
    assert_eq!(parts[2].title, "Çalışma oturumları · toplam 2 sa");
    assert_eq!(parts[2].lines, ["Okuma: 1 sa 35 dk"]);
    assert_eq!(duration(45, Language::Turkish), "45 dk");
}
