//! `V3` Access inherited through a link follows the role on the linked item: its owner and
//! assignees view and edit the page, its watchers only view it. Never share, link, manage or
//! delete.

use access::{Perms, Relation as R};
use items::{CreateInvitationRequest, InvitationRole, ItemChanges};
use kernel::AppError;

use crate::support::{World, id, t};

/// Ali's page P is linked to task T. Deniz, T's assignee, views and edits P; Ayşe, T's watcher,
/// only views it. Sharing it, linking it elsewhere, managing its members and deleting it are
/// forbidden to both.
#[tokio::test]
async fn link_inheritance_grants_view_and_edit_only() {
    let world = World::new().await;
    let (ali, ayse, can, deniz) = (id(), id(), id(), id());
    let items = world.items();
    let page = world.item(ali, "page", "P").await;
    let task = world.item(ali, "task", "T").await;
    let elsewhere = world.item(ayse, "task", "Ayşe's").await;
    world
        .grant(&[t(task.id, R::Watcher, ayse), t(task.id, R::Assignee, deniz)])
        .await;
    items.link(ali, page.id, task.id).await.unwrap();

    // Both view; only the assignee edits.
    assert_eq!(items.get(ayse, page.id).await.unwrap().id, page.id);
    assert_eq!(items.get(deniz, page.id).await.unwrap().id, page.id);
    let edit = ItemChanges {
        title: Some("P, edited".into()),
        description: None,
    };
    items.update(deniz, page.id, edit.clone()).await.unwrap();
    assert!(matches!(
        items.update(ayse, page.id, edit).await,
        Err(AppError::Forbidden)
    ));

    // Never share, link, manage members or delete (V3).
    let permissions = world.permissions();
    for perm in [Perms::SHARE, Perms::LINK, Perms::MANAGE, Perms::DELETE] {
        assert!(
            !permissions
                .check(world.pool(), ayse, page.id, perm)
                .await
                .unwrap()
        );
    }
    let invite = items
        .invite(
            ayse,
            page.id,
            CreateInvitationRequest {
                to_user: can,
                role: InvitationRole::Viewer,
            },
        )
        .await;
    assert!(matches!(invite, Err(AppError::Forbidden)));
    assert!(matches!(
        items.link(ayse, page.id, elsewhere.id).await,
        Err(AppError::Forbidden)
    ));
    assert!(matches!(
        items.remove_member(ayse, page.id, ali).await,
        Err(AppError::Forbidden | AppError::Validation(_))
    ));
    assert!(matches!(
        items.set_trashed(ayse, page.id, true).await,
        Err(AppError::Forbidden)
    ));
    assert!(matches!(
        items.set_archived(ayse, page.id, true).await,
        Err(AppError::Forbidden)
    ));
}
