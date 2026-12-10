//! Friendships and blocks (T3.1.1, PRD AK1, AK2, V1) against a real Postgres 17. Requires Docker
//! (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine};
use chrono::{Duration, TimeZone, Utc};
use db::testing::TestDb;
use identity::model::{ClientKind, RegisterRequest};
use identity::{EmailSettings, IdentityService};
use items::{CreateInvitationRequest, InvitationRole, ItemsAccessContext, ItemsService, NewItem};
use kernel::email::RecordingEmailSender;
use kernel::{AppError, FixedClock};
use social::{DECLINE_COOLDOWN, Friendships, REQUESTS_PER_DAY};
use uuid::Uuid;

struct World {
    db: TestDb,
    clock: Arc<FixedClock>,
    identity: IdentityService,
    items: ItemsService,
    social: Friendships,
}

impl World {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let pool = db.pool().clone();
        let clock = Arc::new(FixedClock::new(
            Utc.with_ymd_and_hms(2026, 11, 27, 9, 0, 0).unwrap(),
        ));
        let identity = IdentityService::new(
            pool.clone(),
            clock.clone(),
            EmailSettings {
                sender: Arc::new(RecordingEmailSender::default()),
                web_url: "http://localhost:8081".into(),
            },
        );
        let social = Friendships::new(pool.clone(), clock.clone(), identity.clone());
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let items =
            ItemsService::new(pool, clock.clone(), access).with_sharing(Arc::new(social.clone()));
        Self {
            db,
            clock,
            identity,
            items,
            social,
        }
    }

    async fn user(&self, email: &str, name: &str) -> Uuid {
        let request = RegisterRequest {
            email: email.into(),
            password: "correct horse".into(),
            username: None,
            display_name: Some(name.into()),
            client: ClientKind::Native,
            device: None,
            accepted_legal: identity::legal::current_acceptances(),
        }
        .validate()
        .unwrap();
        let (user, _) = self.identity.register(request).await.unwrap();
        user.id.as_uuid()
    }

    /// Sends a request and has it accepted.
    async fn befriend(&self, a: Uuid, b: Uuid, b_name: &str) {
        self.social.send(a, b_name).await.unwrap();
        let id = self.social.incoming(b).await.unwrap()[0].id;
        self.social.accept(b, id).await.unwrap();
    }

    async fn invite(&self, from: Uuid, to: Uuid) -> Result<(), AppError> {
        let item = self
            .items
            .create(
                from,
                NewItem {
                    kind: "task".into(),
                    title: "Ortak".into(),
                    description: None,
                },
            )
            .await
            .unwrap()
            .id;
        self.items
            .invite(
                from,
                item,
                CreateInvitationRequest {
                    to_user: to,
                    role: InvitationRole::Watcher,
                },
            )
            .await
            .map(|_| ())
    }
}

#[tokio::test]
async fn ak1_request_accept_and_unfriend() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    let bob = w.user("bob@example.com", "Bob").await;

    let sent = w.social.send(ada, "  BOB ").await.unwrap();
    assert_eq!(sent.to, "BOB");
    assert_eq!(
        w.social.outgoing(ada).await.unwrap(),
        std::slice::from_ref(&sent)
    );
    let incoming = w.social.incoming(bob).await.unwrap();
    assert_eq!(incoming.len(), 1);
    assert_eq!(
        (incoming[0].from_user, incoming[0].from_name.as_str()),
        (ada, "Ada")
    );
    // Only the recipient answers.
    assert!(matches!(
        w.social.accept(ada, sent.id).await,
        Err(AppError::NotFound)
    ));

    let friend = w.social.accept(bob, sent.id).await.unwrap();
    assert_eq!((friend.user_id, friend.display_name.as_str()), (ada, "Ada"));
    assert_eq!(w.social.friends(ada).await.unwrap()[0].user_id, bob);
    assert_eq!(w.social.friends(bob).await.unwrap()[0].user_id, ada);
    assert!(w.social.outgoing(ada).await.unwrap().is_empty());
    assert!(matches!(
        w.social.send(ada, "bob").await,
        Err(AppError::Conflict(_))
    ));

    w.social.unfriend(bob, ada).await.unwrap();
    assert!(w.social.friends(ada).await.unwrap().is_empty());
    assert!(matches!(
        w.social.unfriend(bob, ada).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn ak1_decline_and_cancel() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    let bob = w.user("bob@example.com", "Bob").await;
    let cem = w.user("cem@example.com", "Cem").await;

    let to_bob = w.social.send(ada, "bob").await.unwrap();
    w.social.decline(bob, to_bob.id).await.unwrap();
    assert!(w.social.incoming(bob).await.unwrap().is_empty());
    assert!(w.social.friends(ada).await.unwrap().is_empty());

    let to_cem = w.social.send(ada, "cem").await.unwrap();
    // Nobody else takes back or answers Ada's request.
    assert!(matches!(
        w.social.cancel(bob, to_cem.id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.social.decline(bob, to_cem.id).await,
        Err(AppError::NotFound)
    ));
    w.social.cancel(ada, to_cem.id).await.unwrap();
    assert!(w.social.incoming(cem).await.unwrap().is_empty());
    assert!(matches!(
        w.social.accept(cem, to_cem.id).await,
        Err(AppError::NotFound)
    ));
    // Cancelled, not declined: asking again is fine.
    w.social.send(ada, "cem").await.unwrap();
}

#[tokio::test]
async fn ak2_a_declined_request_waits_and_is_not_told_apart() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    let bob = w.user("bob@example.com", "Bob").await;
    let first = w.social.send(ada, "bob").await.unwrap();
    let duplicate = w.social.send(ada, "bob").await;
    w.social.decline(bob, first.id).await.unwrap();
    let too_soon = w.social.send(ada, "bob").await;
    // The same answer for "already pending" and "declined lately".
    let message = |result: Result<_, AppError>| match result {
        Err(AppError::Conflict(message)) => message,
        other => panic!("expected a conflict, got {other:?}"),
    };
    assert_eq!(message(duplicate), message(too_soon));
    w.clock.advance(DECLINE_COOLDOWN + Duration::minutes(1));
    w.social.send(ada, "bob").await.unwrap();
    assert_eq!(w.social.incoming(bob).await.unwrap().len(), 1);
}

#[tokio::test]
async fn ak2_requests_are_rate_limited() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    for n in 0..REQUESTS_PER_DAY {
        w.social.send(ada, &format!("kisi{n}")).await.unwrap();
    }
    assert!(matches!(
        w.social.send(ada, "bir_fazla").await,
        Err(AppError::RateLimited { .. })
    ));
    w.clock.advance(Duration::hours(24));
    w.social.send(ada, "bir_fazla").await.unwrap();
}

#[tokio::test]
async fn ak2_a_blocked_sender_learns_nothing_and_reaches_nobody() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    let bob = w.user("bob@example.com", "Bob").await;
    w.social.block(bob, ada).await.unwrap();

    // To Bob, who blocked her, and to an address with no account: the same answer.
    let to_bob = w.social.send(ada, "bob").await.unwrap();
    let to_nobody = w.social.send(ada, "kimse").await.unwrap();
    assert_eq!(to_bob.to, "bob");
    assert_eq!(to_nobody.to, "kimse");
    assert_eq!(w.social.outgoing(ada).await.unwrap().len(), 2);
    assert!(w.social.incoming(bob).await.unwrap().is_empty());
    assert!(matches!(
        w.social.accept(bob, to_bob.id).await,
        Err(AppError::NotFound)
    ));
    // Nor can she share with him.
    assert!(!w.social.may_share(ada, bob).await.unwrap());
}

#[tokio::test]
async fn ak1_blocking_ends_the_friendship_and_open_requests() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    let bob = w.user("bob@example.com", "Bob").await;
    w.befriend(ada, bob, "bob").await;
    w.social.send(bob, "xavier").await.unwrap();
    let pending = w.social.send(ada, "cem").await.unwrap();

    w.social.block(ada, bob).await.unwrap();
    assert!(w.social.friends(ada).await.unwrap().is_empty());
    assert!(w.social.friends(bob).await.unwrap().is_empty());
    assert_eq!(w.social.blocked(ada).await.unwrap()[0].user_id, bob);
    // Ada cannot ask Bob while she blocks him; her other requests are untouched.
    assert!(matches!(
        w.social.send(ada, "bob").await,
        Err(AppError::Validation(_))
    ));
    assert_eq!(w.social.outgoing(ada).await.unwrap(), [pending]);
    // Blocking oneself is refused; an unknown id changes nothing.
    assert!(matches!(
        w.social.block(ada, ada).await,
        Err(AppError::Validation(_))
    ));
    w.social.block(ada, Uuid::now_v7()).await.unwrap();
    assert_eq!(w.social.blocked(ada).await.unwrap().len(), 1);

    w.social.unblock(ada, bob).await.unwrap();
    assert!(w.social.blocked(ada).await.unwrap().is_empty());
    assert!(matches!(
        w.social.unblock(ada, bob).await,
        Err(AppError::NotFound)
    ));
    w.social.send(ada, "bob").await.unwrap();
}

#[tokio::test]
async fn v1_only_friends_who_did_not_block_each_other_share() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    let bob = w.user("bob@example.com", "Bob").await;
    let cem = w.user("cem@example.com", "Cem").await;
    assert!(w.invite(ada, bob).await.is_err(), "strangers do not share");
    w.befriend(ada, bob, "bob").await;
    w.invite(ada, bob).await.unwrap();
    assert!(w.invite(ada, cem).await.is_err());
    w.social.block(bob, ada).await.unwrap();
    assert!(w.invite(ada, bob).await.is_err(), "a block ends sharing");
    assert!(!w.social.may_share(ada, ada).await.unwrap());
}

#[tokio::test]
async fn requests_are_checked() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    assert!(matches!(
        w.social.send(ada, "ada").await,
        Err(AppError::Validation(_))
    ));
    assert!(matches!(
        w.social.send(ada, "ADA").await,
        Err(AppError::Validation(_))
    ));
}

impl World {
    async fn in_zone(&self, user: Uuid, timezone: &str) {
        let changes = identity::profile::UpdateProfileRequest {
            timezone: Some(timezone.into()),
            ..identity::profile::UpdateProfileRequest::default()
        }
        .validate()
        .unwrap();
        self.identity
            .update_profile(identity::UserId::from_uuid(user), changes)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn ak3_a_friend_is_nudged_at_most_once_a_day() {
    let w = World::new().await;
    let ali = w.user("ali@example.com", "Ali").await;
    let ayse = w.user("ayse@example.com", "Ayşe").await;
    let can = w.user("can@example.com", "Can").await;
    w.befriend(ali, ayse, "ayse").await;
    w.befriend(ali, can, "can").await;
    w.in_zone(ali, "Europe/Istanbul").await;

    w.social.nudge(ali, ayse).await.unwrap();
    assert!(matches!(
        w.social.nudge(ali, ayse).await,
        Err(AppError::RateLimited { .. })
    ));
    // Another friend, and the other way round, are separate.
    w.social.nudge(ali, can).await.unwrap();
    w.social.nudge(ayse, ali).await.unwrap();
    // 23:59 in Istanbul is still the same day; 00:00 is the next one.
    w.clock
        .set(Utc.with_ymd_and_hms(2026, 11, 27, 20, 59, 0).unwrap());
    assert!(w.social.nudge(ali, ayse).await.is_err());
    w.clock
        .set(Utc.with_ymd_and_hms(2026, 11, 27, 21, 0, 0).unwrap());
    w.social.nudge(ali, ayse).await.unwrap();
}

#[tokio::test]
async fn ak2_only_friends_who_did_not_block_can_be_nudged() {
    let w = World::new().await;
    let ali = w.user("ali@example.com", "Ali").await;
    let ayse = w.user("ayse@example.com", "Ayşe").await;
    let stranger = w.user("x@example.com", "X").await;
    assert!(matches!(
        w.social.nudge(ali, stranger).await,
        Err(AppError::Forbidden)
    ));
    assert!(matches!(
        w.social.nudge(ali, ali).await,
        Err(AppError::Validation(_))
    ));
    w.befriend(ali, ayse, "ayse").await;
    w.social.block(ayse, ali).await.unwrap();
    // Blocked either way: the same answer as for a stranger, so the block does not show.
    assert!(matches!(
        w.social.nudge(ali, ayse).await,
        Err(AppError::Forbidden)
    ));
    assert!(matches!(
        w.social.nudge(ayse, ali).await,
        Err(AppError::Forbidden)
    ));
}

#[tokio::test]
async fn ak6_nobody_is_found_by_email() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    let bob = w.user("bob@example.com", "Bob").await;
    for address in ["bob@example.com", "BOB@EXAMPLE.COM"] {
        assert!(matches!(
            w.social.send(ada, address).await,
            Err(AppError::Validation(_))
        ));
    }
    assert!(w.social.incoming(bob).await.unwrap().is_empty());
    assert!(w.social.outgoing(ada).await.unwrap().is_empty());
    // The username finds them, whatever its case or Turkish letters.
    w.social.send(ada, "BOB").await.unwrap();
    assert_eq!(w.social.incoming(bob).await.unwrap().len(), 1);
}

#[tokio::test]
async fn ak6_a_name_is_asked_once_whatever_its_letters() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "Ada").await;
    w.user("cagri@example.com", "Çağrı").await;
    w.social.send(ada, "Çağrı").await.unwrap();
    assert!(matches!(
        w.social.send(ada, "CAGRI").await,
        Err(AppError::Conflict(_))
    ));
}

#[tokio::test]
async fn ak6_an_older_account_is_shown_to_others_by_its_username() {
    let w = World::new().await;
    let ada = w.user("ada@example.com", "ada").await;
    let bob = w.user("bob@example.com", "bob").await;
    // An account from before usernames (T7.7.12) still has its old shown name in the column.
    sqlx::query("UPDATE users SET display_name = 'Ada Lovelace' WHERE id = $1")
        .bind(ada)
        .execute(w.db.pool())
        .await
        .unwrap();

    w.social.send(ada, "bob").await.unwrap();
    let incoming = w.social.incoming(bob).await.unwrap();
    assert_eq!(incoming[0].from_name, "ada");
    let friend = w.social.accept(bob, incoming[0].id).await.unwrap();
    assert_eq!(friend.display_name, "ada");
    let friends = w.social.friends(bob).await.unwrap();
    assert_eq!(friends[0].display_name, "ada");
    let names = w.identity.display_names(&[ada]).await.unwrap();
    assert_eq!(names[&ada], "ada");
    // The account itself shows the username too, and a name from an older client is ignored.
    let me = w
        .identity
        .current_user(identity::model::UserId::from_uuid(ada))
        .await
        .unwrap();
    assert_eq!(me.display_name, "ada");
    let changes = identity::profile::UpdateProfileRequest {
        display_name: Some("Başka Ad".into()),
        ..Default::default()
    }
    .validate()
    .unwrap();
    let updated = w
        .identity
        .update_profile(identity::model::UserId::from_uuid(ada), changes)
        .await
        .unwrap();
    assert_eq!(updated.display_name, "ada");
}
