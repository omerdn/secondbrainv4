//! Players and link cards (`Y4`, ADR-0013, T8.6.7). The app plays nothing and shows no web page:
//! a player (YouTube, Spotify, SoundCloud, Google Drive) and a link preview are both a card
//! with a cover, a title and the source, and a press opens the link in the browser or the
//! provider's own app. The page's nodes are only read here, so blocks written by the web
//! editor keep every attribute.
//!
//! A player node holds only its addresses; its title and cover are asked of the server's
//! preview (which asks the provider) when the card comes into sight, and kept while the app
//! runs. Pictures are fetched by [`client_core::pictures`]: https only, within size limits.

use std::future::Future;

use client_core::api::Api;
use client_core::contracts::notebooks::Preview;
use client_core::pictures::{self, Picture};
use tokio::runtime::Handle;

use crate::blocks::Block;
use crate::caret::Selection;
use crate::clip::safe_link;
use crate::commands::{Placed, Spot, caret_spot, insert_node, parent, remove_node};
use crate::document::{Element, Kind, Node, Value};
use crate::tree::{element, element_mut, empty, inline_len, is_item, is_textblock};

/// What a card shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Card {
    /// The address a press opens: `http` or `https`; empty when the node has none.
    pub url: String,
    /// A player's provider as the node names it (`youtube`…); `None` for a link card.
    pub player: Option<String>,
    pub title: String,
    pub description: String,
    pub site: String,
    /// The picture's address: `https` only; empty when there is none.
    pub image: String,
}

impl Card {
    /// The card of a player or link preview node.
    #[must_use]
    pub fn of(element: &Element) -> Option<Self> {
        let text = |name: &str| {
            element
                .text_attribute(name)
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let url = safe_link(&text("url")).unwrap_or_default();
        match element.kind {
            Kind::Embed => Some(Self {
                url,
                player: Some(text("provider")),
                ..Self::default()
            }),
            Kind::LinkPreview => Some(Self {
                url,
                player: None,
                title: text("title"),
                description: text("description"),
                site: text("site"),
                image: pictures::allowed(&text("image"))
                    .map(|url| url.to_string())
                    .unwrap_or_default(),
            }),
            _ => None,
        }
    }

    /// The source under the title: the site's name, else the provider's, else the link's host.
    #[must_use]
    pub fn source(&self) -> String {
        if !self.site.is_empty() {
            return self.site.clone();
        }
        let host = reqwest::Url::parse(&self.url)
            .ok()
            .and_then(|url| {
                url.host_str()
                    .map(|host| host.trim_start_matches("www.").to_owned())
            })
            .unwrap_or_default();
        match self.player.as_deref() {
            Some("youtube") => "YouTube".to_owned(),
            Some("spotify") => "Spotify".to_owned(),
            Some("soundcloud") => "SoundCloud".to_owned(),
            Some("google_drive") => "Google Drive".to_owned(),
            _ => host,
        }
    }
}

/// A player's title and cover, as the server tells them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    pub title: Option<String>,
    pub image: Option<String>,
}

/// What came, handed back on the interface's thread.
pub type Done<T> = Box<dyn FnOnce(Option<T>)>;

/// Where cards get what their nodes do not hold. It is asked on the interface's thread and
/// answers there, at once or later; the work itself happens elsewhere.
pub trait CardSource {
    /// The server's preview of a link: what the link field inserts, a player's details.
    fn preview(&self, url: &str, done: Done<Preview>);
    /// A picture, decoded and made small.
    fn picture(&self, url: &str, done: Done<Picture>);
}

/// Cards from the server and the web, through the app's runtime.
pub struct ServerCards {
    api: Api,
    runtime: Handle,
}

impl ServerCards {
    #[must_use]
    pub fn new(api: Api, runtime: Handle) -> Self {
        Self { api, runtime }
    }
}

/// Runs `work` on the runtime and hands its result to `done` on the interface's thread.
fn answer<T: Send + 'static>(
    runtime: &Handle,
    work: impl Future<Output = Option<T>> + Send + 'static,
    done: Done<T>,
) {
    let task = runtime.spawn(work);
    let waiting = slint::spawn_local(async move { done(task.await.ok().flatten()) });
    if waiting.is_err() {
        tracing::warn!("no event loop to show a card's details on");
    }
}

impl CardSource for ServerCards {
    fn preview(&self, url: &str, done: Done<Preview>) {
        let api = self.api.clone();
        let url = url.to_owned();
        answer(
            &self.runtime,
            async move {
                api.get::<Preview>("/embeds/preview", &[("url", &url)])
                    .await
                    .ok()
            },
            done,
        );
    }

    fn picture(&self, url: &str, done: Done<Picture>) {
        let api = self.api.clone();
        let url = url.to_owned();
        answer(
            &self.runtime,
            async move { pictures::fetch(&api, &url).await },
            done,
        );
    }
}

/// A player's details from a preview.
#[must_use]
pub fn details(preview: &Preview) -> Details {
    match preview {
        Preview::Embed { title, image, .. } => Details {
            title: title.clone(),
            image: image
                .as_deref()
                .and_then(pictures::allowed)
                .map(|url| url.to_string()),
        },
        _ => Details::default(),
    }
}

/// The node the web editor writes for a preview (`previewNode` there).
#[must_use]
pub fn node_of(preview: &Preview) -> Option<Node> {
    let attribute = |value: &Option<String>| value.clone().map_or(Value::Null, Value::from);
    let (kind, attributes) = match preview {
        Preview::Embed {
            url,
            provider,
            embed_url,
            ..
        } => (
            Kind::Embed,
            vec![
                ("src", Value::from(embed_url.clone())),
                (
                    "provider",
                    serde_json::to_value(provider)
                        .ok()
                        .and_then(|value| value.as_str().map(|name| Value::from(name.to_owned())))
                        .unwrap_or(Value::Null),
                ),
                ("url", Value::from(url.clone())),
            ],
        ),
        Preview::Link {
            url,
            title,
            description,
            image,
            site_name,
        } => (
            Kind::LinkPreview,
            vec![
                ("url", Value::from(url.clone())),
                ("title", attribute(title)),
                ("description", attribute(description)),
                ("image", attribute(image)),
                ("site", attribute(site_name)),
            ],
        ),
        Preview::Unknown => return None,
    };
    let mut element = Element::new(kind);
    for (name, value) in attributes {
        if value != Value::Null {
            element.attributes.insert(name.to_owned(), value);
        }
    }
    Some(Node::Element(element))
}

/// Puts a card after the caret, as the web editor does: in place of an empty paragraph, else
/// after the caret's text, splitting it in the middle; a card at the end gets a paragraph after
/// it. The caret goes to the text after the card.
pub fn insert_card(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
    card: Node,
) -> Option<Placed> {
    let focus = blocks.get(selection.focus.block)?;
    if !focus.is_text() {
        return None;
    }
    let at = caret_spot(tree, blocks, selection);
    let target = element(tree, &at.path)?.clone();
    let len = inline_len(&target.children);
    let up = parent(&at.path).to_vec();
    let index = *at.path.last()?;
    let item_start =
        index == 0 && !up.is_empty() && crate::tree::kind(tree, &up).is_some_and(is_item);
    let place = if len == 0 && target.kind == Kind::Paragraph && !item_start {
        remove_node(tree, &at.path);
        index
    } else if at.offset >= len || (item_start && at.offset == 0) {
        // After the text; a list item's first paragraph stays first.
        index + 1
    } else if at.offset == 0 {
        index
    } else {
        let target = element_mut(tree, &at.path)?;
        let (head, tail) =
            crate::tree::split_inline(std::mem::take(&mut target.children), at.offset);
        target.children = head;
        let below = Element {
            kind: target.kind.clone(),
            attributes: crate::commands::split_attributes(&target.attributes),
            children: tail,
        };
        insert_node(tree, &up, index + 1, Node::Element(below));
        index + 1
    };
    insert_node(tree, &up, place, card);
    let count = crate::tree::children(tree, &up).map_or(0, <[Node]>::len);
    let mut after = up.clone();
    after.push(place + 1);
    let text_after = place + 1 < count && crate::tree::kind(tree, &after).is_some_and(is_textblock);
    if !text_after {
        insert_node(tree, &up, place + 1, empty(Kind::Paragraph));
    }
    Some(Placed::At(Spot::new(after, 0)))
}

#[cfg(test)]
mod tests;
