//! Live refresh without leaks (T7.7.50, ARCHITECTURE §10.1): a change to a shared object reaches
//! everyone who can view it as `item.changed {id, kind}` on their own channel, and nobody else.
//! Changes other members must not notice (V9: links, E2: personal tags) send nothing.

use std::time::Duration;

use access::Relation as R;
use identity::{SessionId, UserId};
use items::{ItemChanges, TouchAction};
use realtime::{Bridge, Channel, Hub, Notifier, ServerMessage};
use tokio::sync::mpsc::Receiver;

use crate::support::{World, id, t};

async fn next(rx: &mut Receiver<ServerMessage>) -> Option<ServerMessage> {
    tokio::time::timeout(Duration::from_millis(1500), rx.recv())
        .await
        .ok()
        .flatten()
}

#[tokio::test]
async fn a_change_reaches_everyone_who_can_view_the_item_and_nobody_else() {
    let world = World::new().await;
    let (ali, ayse, cem) = (id(), id(), id());
    let task = world.item(ali, "task", "Taşınma").await;
    world.grant(&[t(task.id, R::Assignee, ayse)]).await;

    let hub = Hub::new();
    let bridge = Bridge::start(world.pool(), world.schema(), hub.clone())
        .await
        .unwrap();
    let inbox = |user| {
        let connection = hub.connect(UserId::from_uuid(user), SessionId::new());
        hub.subscribe(connection.id, Channel::User(UserId::from_uuid(user)));
        connection.outbox
    };
    let (mut ali_rx, mut ayse_rx, mut cem_rx) = (inbox(ali), inbox(ayse), inbox(cem));
    let items = world.items().with_notifier(Notifier::new(world.schema()));

    items
        .update(
            ali,
            task.id,
            ItemChanges {
                title: Some("Ev taşıma".into()),
                description: None,
            },
        )
        .await
        .unwrap();
    for rx in [&mut ali_rx, &mut ayse_rx] {
        let Some(ServerMessage::Event { channel, event }) = next(rx).await else {
            panic!("a viewer gets the change");
        };
        assert!(channel.starts_with("user:"));
        assert_eq!(event.name, items::CHANGED_EVENT);
        assert_eq!(
            event.data,
            serde_json::json!({ "id": task.id, "kind": "task" }),
            "ids only, never content"
        );
    }
    assert_eq!(
        next(&mut cem_rx).await,
        None,
        "no event for someone who cannot view it"
    );

    // Invisible to other members: nothing is sent.
    let mut tx = world.pool().begin().await.unwrap();
    items
        .touch(&mut tx, task.id, TouchAction::Tagged)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(next(&mut ayse_rx).await, None);

    // A rolled-back change sends nothing either.
    let mut tx = world.pool().begin().await.unwrap();
    items
        .touch(&mut tx, task.id, TouchAction::Edited)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(next(&mut ayse_rx).await, None);

    // Archiving changes what every member sees.
    items.set_archived(ali, task.id, true).await.unwrap();
    assert!(matches!(
        next(&mut ayse_rx).await,
        Some(ServerMessage::Event { .. })
    ));
    bridge.stop().await;
}
