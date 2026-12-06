//! Names the items of an access preview (V7, T7.7.4) through the items module, as the caller
//! sees them: an item the caller cannot view is left out (V9). The access module defines the
//! interface and does not read item tables itself (ADR-0007).

use std::collections::HashMap;

use access::http::{ItemLabel, ItemLabels, LabelsFuture};
use items::ItemsService;
use uuid::Uuid;

/// [`ItemLabels`] backed by [`ItemsService::visible_items`].
#[derive(Clone)]
pub struct ItemsLabels(pub ItemsService);

impl ItemLabels for ItemsLabels {
    fn labels<'a>(&'a self, actor: Uuid, ids: &'a [Uuid]) -> LabelsFuture<'a> {
        Box::pin(async move {
            if ids.is_empty() {
                return Ok(HashMap::new());
            }
            Ok(self
                .0
                .visible_items(actor, ids)
                .await?
                .into_iter()
                .map(|item| {
                    (
                        item.id,
                        ItemLabel {
                            kind: item.kind,
                            title: item.title,
                        },
                    )
                })
                .collect())
        })
    }
}
