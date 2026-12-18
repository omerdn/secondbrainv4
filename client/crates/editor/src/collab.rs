//! Editing a page with others (T8.6.4, ARCHITECTURE §9): the y-sync protocol and live cursors
//! (awareness) over the frames of `/collab`, without the socket itself (`client_core::collab`).
//! The web editor (y-websocket, y-prosemirror) speaks the same, so both edit one page together.
//!
//! - When a socket opens, both sides say what they have (sync step 1) and send what the other
//!   lacks (step 2). So what was typed while it was down goes out then (`BP4`), and nothing is
//!   lost on either side (`Y3`).
//! - Afterwards every change made here goes out as an update; changes from others arrive the same
//!   way and are applied as [`REMOTE`], which undo leaves alone.
//! - Live cursors are y-prosemirror's: `{"user": {id, name, color}, "cursor": {anchor, head}}`
//!   with Yjs relative positions, so they stay on their letters while others type.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{Value, json};
use yrs::branch::{Branch, BranchPtr};
use yrs::sync::{Awareness, AwarenessUpdate, Message, MessageReader, SyncMessage};
use yrs::updates::decoder::DecoderV1;
use yrs::updates::encoder::Encode;
use yrs::{
    Assoc, ClientID, IndexedSequence, ReadTxn, StickyIndex, Text as _, Transact, TransactionMut,
    XmlFragment, XmlFragmentRef, XmlOut,
};

use crate::blocks::Block;
use crate::caret::{Point, Selection};
use crate::document::{Page, REMOTE};

/// Who this editor is, as others see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Me {
    pub id: String,
    pub name: String,
}

/// Someone else with the page open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    /// Their connection's Yjs client.
    pub client: u64,
    /// Their user id; the same person may be here twice, on two devices.
    pub id: Option<String>,
    pub name: String,
    /// `#rrggbb`.
    pub color: String,
    /// Their selection, when it is in a block of text.
    pub selection: Option<(Point, Point)>,
}

/// What a frame from the server brought.
#[derive(Debug, Default)]
pub struct Received {
    /// Frames to send back.
    pub replies: Vec<Vec<u8>>,
    /// Document updates to apply ([`Editor::receive`](crate::editor::Editor::receive)).
    pub updates: Vec<Vec<u8>>,
    /// Whether the people or their cursors changed.
    pub peers: bool,
}

/// The protocol's state for one page.
pub struct Collab {
    awareness: Awareness,
    /// The page body, taken before any transaction: taking it in one would wait for ever.
    root: XmlFragmentRef,
    me: Me,
    /// Local changes waiting to go out.
    outbox: Rc<RefCell<Vec<Vec<u8>>>>,
    open: bool,
    synced: bool,
}

/// The key of the document observer that collects local changes.
const OBSERVER: &str = "collab";

impl Drop for Collab {
    fn drop(&mut self) {
        let _ = self.awareness.doc().unobserve_update_v1(OBSERVER);
    }
}

impl std::fmt::Debug for Collab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Collab")
            .field("open", &self.open)
            .field("synced", &self.synced)
            .finish_non_exhaustive()
    }
}

impl Collab {
    #[must_use]
    pub fn new(page: &Page, me: Me) -> Self {
        let outbox: Rc<RefCell<Vec<Vec<u8>>>> = Rc::default();
        let kept = outbox.clone();
        // Everything but what came from the server: typing, undo and redo alike.
        let _ = page
            .doc()
            .observe_update_v1(OBSERVER, move |txn: &TransactionMut<'_>, event| {
                if txn.origin() != Some(&REMOTE.into()) {
                    kept.borrow_mut().push(event.update.clone());
                }
            });
        let mut awareness = Awareness::new(page.doc().clone());
        awareness.set_local_state_raw(state(&me, None).to_string());
        Self {
            awareness,
            root: page.root().clone(),
            me,
            outbox,
            open: false,
            synced: false,
        }
    }

    /// Whether the page is in step with the server: editing is safe.
    #[must_use]
    pub fn is_synced(&self) -> bool {
        self.synced
    }

    /// A socket opened: the frames that start the sync.
    pub fn opened(&mut self) -> Vec<Vec<u8>> {
        self.open = true;
        self.synced = false;
        // What was typed while it was down goes out with step 2.
        self.outbox.borrow_mut().clear();
        let state_vector = self.awareness.doc().transact().state_vector();
        let mut frames = vec![Message::Sync(SyncMessage::SyncStep1(state_vector)).encode_v1()];
        frames.extend(self.presence());
        frames
    }

    /// The socket dropped. Others' cursors go: who is still there is told again on the next one.
    /// Returns whether there were any.
    pub fn dropped(&mut self) -> bool {
        self.open = false;
        self.synced = false;
        self.outbox.borrow_mut().clear();
        let own = self.awareness.client_id();
        let others: Vec<ClientID> = self
            .awareness
            .iter()
            .map(|(client, _)| client)
            .filter(|client| *client != own)
            .collect();
        for client in &others {
            self.awareness.remove_state(*client);
        }
        !others.is_empty()
    }

    /// Takes in a frame from the server.
    pub fn receive(&mut self, frame: &[u8]) -> Received {
        let mut received = Received::default();
        let mut decoder = DecoderV1::from(frame);
        for message in MessageReader::new(&mut decoder) {
            let Ok(message) = message else { break };
            match message {
                Message::Sync(SyncMessage::SyncStep1(state_vector)) => {
                    let missing = self
                        .awareness
                        .doc()
                        .transact()
                        .encode_state_as_update_v1(&state_vector);
                    received
                        .replies
                        .push(Message::Sync(SyncMessage::SyncStep2(missing)).encode_v1());
                }
                Message::Sync(SyncMessage::SyncStep2(update)) => {
                    self.synced = true;
                    received.updates.push(update);
                }
                Message::Sync(SyncMessage::Update(update)) => received.updates.push(update),
                Message::Awareness(update) => {
                    if self.awareness.apply_update(update).is_ok() {
                        received.peers = true;
                    }
                }
                Message::AwarenessQuery => received.replies.extend(self.presence()),
                _ => {}
            }
        }
        received
    }

    /// Local changes to send, as frames; none while the socket is down (the next sync sends
    /// them).
    pub fn outgoing(&mut self) -> Vec<Vec<u8>> {
        let updates = std::mem::take(&mut *self.outbox.borrow_mut());
        if !self.open {
            return Vec::new();
        }
        updates
            .into_iter()
            .map(|update| Message::Sync(SyncMessage::Update(update)).encode_v1())
            .collect()
    }

    /// Shows this editor's selection to others; `None` when it has none. Returns the frame to
    /// send, if anything changed.
    pub fn select(&mut self, blocks: &[Block], selection: Option<Selection>) -> Option<Vec<u8>> {
        let cursor = selection.and_then(|selection| {
            let txn = self.awareness.doc().transact();
            let anchor = sticky(&txn, &self.root, blocks, selection.anchor)?;
            let head = sticky(&txn, &self.root, blocks, selection.focus)?;
            Some((anchor, head))
        });
        let next = state(&self.me, cursor.as_ref()).to_string();
        if self.awareness.local_state_raw().as_deref() == Some(next.as_str()) {
            return None;
        }
        self.awareness.set_local_state_raw(next);
        self.presence()
    }

    /// This editor's state again, so others do not drop it: Yjs forgets a state not renewed
    /// within 30 seconds. Send it every 15 seconds while the socket is open.
    pub fn renew(&self) -> Option<Vec<u8>> {
        self.presence()
    }

    /// The others with the page open, by their connection, with their selections in `blocks`.
    #[must_use]
    pub fn peers(&self, blocks: &[Block]) -> Vec<Peer> {
        let own = self.awareness.client_id();
        let txn = self.awareness.doc().transact();
        let mut locator = None;
        let mut peers: Vec<Peer> = self
            .awareness
            .iter()
            .filter(|(client, _)| *client != own)
            .filter_map(|(client, entry)| {
                let value: Value = serde_json::from_str(entry.data.as_deref()?).ok()?;
                let user = value.get("user")?;
                let name = user.get("name")?.as_str()?.to_owned();
                let id = user.get("id").and_then(Value::as_str).map(str::to_owned);
                let color = user
                    .get("color")
                    .and_then(Value::as_str)
                    .filter(|color| is_color(color))
                    .map_or_else(|| cursor_color(id.as_deref().unwrap_or("")), str::to_owned);
                let selection = value.get("cursor").and_then(|cursor| {
                    let locator =
                        locator.get_or_insert_with(|| Locator::new(&txn, &self.root, blocks));
                    let anchor = locator.point(&txn, blocks, cursor.get("anchor")?)?;
                    let head = locator.point(&txn, blocks, cursor.get("head")?)?;
                    Some((anchor, head))
                });
                Some(Peer {
                    client: client.get(),
                    id,
                    name,
                    color,
                    selection,
                })
            })
            .collect();
        peers.sort_by_key(|peer| peer.client);
        peers
    }

    fn presence(&self) -> Option<Vec<u8>> {
        let own = self.awareness.client_id();
        let update: AwarenessUpdate = self.awareness.update_with_clients([own]).ok()?;
        Some(Message::Awareness(update).encode_v1())
    }
}

/// A selection kept as Yjs positions across changes from others, which move the letters under it.
#[derive(Clone, Debug)]
pub struct Anchored {
    anchor: StickyIndex,
    focus: StickyIndex,
}

impl Anchored {
    /// `selection` in `blocks` of `page`.
    #[must_use]
    pub fn new(page: &Page, blocks: &[Block], selection: Selection) -> Option<Self> {
        let txn = page.doc().transact();
        Some(Self {
            anchor: sticky(&txn, page.root(), blocks, selection.anchor)?,
            focus: sticky(&txn, page.root(), blocks, selection.focus)?,
        })
    }

    /// Where it is now, in `blocks` of `page`.
    #[must_use]
    pub fn resolve(&self, page: &Page, blocks: &[Block]) -> Option<(Point, Point)> {
        let txn = page.doc().transact();
        let locator = Locator::new(&txn, page.root(), blocks);
        Some((
            locator.resolve(&txn, blocks, &self.anchor)?,
            locator.resolve(&txn, blocks, &self.focus)?,
        ))
    }
}

/// The web editor's colour for a user's cursor (`cursorColor` in `collab.ts`).
#[must_use]
pub fn cursor_color(id: &str) -> String {
    const COLORS: [&str; 6] = [
        "#2563eb", "#db2777", "#16a34a", "#ea580c", "#7c3aed", "#0891b2",
    ];
    let hash = id.encode_utf16().fold(0u32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(u32::from(unit))
    });
    COLORS[hash as usize % COLORS.len()].to_owned()
}

fn is_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|digit| digit.is_ascii_hexdigit())
}

fn state(me: &Me, cursor: Option<&(StickyIndex, StickyIndex)>) -> Value {
    let user = json!({ "id": me.id, "name": me.name, "color": cursor_color(&me.id) });
    match cursor {
        Some((anchor, head)) => {
            json!({ "user": user, "cursor": { "anchor": anchor, "head": head } })
        }
        None => json!({ "user": user, "cursor": null }),
    }
}

/// The element of the `index`th block.
fn element<T: ReadTxn>(
    txn: &T,
    root: &XmlFragmentRef,
    block: &Block,
) -> Option<yrs::XmlElementRef> {
    let mut path = block.path.iter();
    let mut node = root.get(txn, *path.next()? as u32)?;
    for index in path {
        let XmlOut::Element(parent) = node else {
            return None;
        };
        node = parent.get(txn, *index as u32)?;
    }
    match node {
        XmlOut::Element(element) => Some(element),
        _ => None,
    }
}

/// A point as a Yjs position, as y-prosemirror makes it: inside the text it is in, or the
/// block's own position when it has no text there.
fn sticky<T: ReadTxn>(
    txn: &T,
    root: &XmlFragmentRef,
    blocks: &[Block],
    point: Point,
) -> Option<StickyIndex> {
    let block = blocks.get(point.block).filter(|block| block.is_text())?;
    let element = element(txn, root, block)?;
    let mut left = block.utf16(point.offset);
    for child in element.children(txn) {
        match child {
            XmlOut::Text(text) => {
                let length = text.len(txn);
                if left <= length {
                    return text.sticky_index(txn, left, Assoc::Before);
                }
                left -= length;
            }
            _ => left = left.saturating_sub(1),
        }
    }
    Some(StickyIndex::from_type(txn, &element, Assoc::After))
}

/// Where the branches of the text blocks are.
struct Locator {
    places: HashMap<BranchPtr, Place>,
}

enum Place {
    /// Text of a block, from this UTF-16 offset of it.
    Text { block: usize, start: u32 },
    /// A block's element; where each child starts.
    Element { block: usize, starts: Vec<u32> },
}

impl Locator {
    fn new<T: ReadTxn>(txn: &T, root: &XmlFragmentRef, blocks: &[Block]) -> Self {
        let mut places = HashMap::new();
        for (index, block) in blocks.iter().enumerate() {
            if !block.is_text() {
                continue;
            }
            let Some(element) = element(txn, root, block) else {
                continue;
            };
            let mut starts = Vec::new();
            let mut start = 0;
            for child in element.children(txn) {
                starts.push(start);
                match child {
                    XmlOut::Text(text) => {
                        let branch: &Branch = text.as_ref();
                        let branch = BranchPtr::from(branch);
                        places.insert(
                            branch,
                            Place::Text {
                                block: index,
                                start,
                            },
                        );
                        start += text.len(txn);
                    }
                    _ => start += 1,
                }
            }
            starts.push(start);
            let branch: &Branch = element.as_ref();
            places.insert(
                BranchPtr::from(branch),
                Place::Element {
                    block: index,
                    starts,
                },
            );
        }
        Self { places }
    }

    fn point<T: ReadTxn>(&self, txn: &T, blocks: &[Block], value: &Value) -> Option<Point> {
        let index: StickyIndex = serde_json::from_value(value.clone()).ok()?;
        self.resolve(txn, blocks, &index)
    }

    fn resolve<T: ReadTxn>(&self, txn: &T, blocks: &[Block], index: &StickyIndex) -> Option<Point> {
        let offset = index.get_offset(txn)?;
        let (block, utf16) = match self.places.get(&offset.branch)? {
            Place::Text { block, start } => (*block, start + offset.index),
            Place::Element { block, starts } => {
                let last = starts.last().copied().unwrap_or(0);
                (
                    *block,
                    starts.get(offset.index as usize).copied().unwrap_or(last),
                )
            }
        };
        Some(Point::new(block, blocks.get(block)?.byte(utf16)))
    }
}

#[cfg(test)]
mod tests;
