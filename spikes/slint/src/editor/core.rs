//! The editor without any UI: document, layout, caret and commands.
use super::doc::{self, Block, Kind, LOCAL, PAGE_FIELD};
use super::layout::{Laid, Motion, Typesetter};
use std::rc::Rc;
use yrs::branch::{BranchID, BranchPtr};
use yrs::sync::{Awareness, Message, MessageReader, SyncMessage};
use yrs::types::Attrs;
use yrs::updates::decoder::{Decode, DecoderV1};
use yrs::updates::encoder::Encode;
use yrs::{Assoc, Doc, IndexedSequence, ReadTxn, StickyIndex, Transact, TransactionMut, UndoManager, Update, XmlFragmentRef};

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)]
pub struct Pos { pub block: usize, pub offset: usize }

/// The focused block as the platform's text field holds it, including text still being composed.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Mirror { pub text: String, pub anchor: usize, pub cursor: usize }

pub struct Core {
    pub blocks: Vec<Block>,
    pub laid: Vec<Rc<Laid>>,
    /// Top of each block's text, plus the total height at the end.
    pub tops: Vec<f32>,
    pub width: f32,
    pub anchor: Pos,
    pub focus: Pos,
    /// Marks switched on or off with nothing selected, for the next typed text.
    pending: Option<Attrs>,
    /// Column kept while moving up and down.
    goal: Option<f32>,
    awareness: Awareness,
    root: XmlFragmentRef,
    undo: UndoManager,
    set: Typesetter,
}

impl Core {
    /// `send` gets every message for the server (document changes made here, awareness).
    pub fn new(set: Typesetter, send: impl Fn(Vec<u8>) + Send + Sync + 'static) -> Self {
        let doc = doc::new_doc();
        let root = doc.get_or_insert_xml_fragment(PAGE_FIELD);
        doc.observe_update_v1("send", move |txn, event| {
            if txn.origin().is_none_or(|o| *o != "remote".into()) { send(Message::Sync(SyncMessage::Update(event.update.clone())).encode_v1()); }
        }).expect("observer");
        let mut undo = UndoManager::new();
        undo.expand_scope(&doc, &root);
        undo.include_origin(LOCAL);
        let mut core = Self { blocks: vec![], laid: vec![], tops: vec![0.0], width: 700.0, anchor: Pos::default(), focus: Pos::default(), pending: None, goal: None, awareness: Awareness::new(doc), root, undo, set };
        core.refresh();
        core
    }
    pub fn doc(&self) -> &Doc { self.awareness.doc() }

    /// First messages after connecting: what we have, and who we are.
    pub fn hello(&mut self, user: serde_json::Value) -> Vec<Vec<u8>> {
        let step1 = Message::Sync(SyncMessage::SyncStep1(self.doc().transact().state_vector())).encode_v1();
        let _ = self.awareness.set_local_state(serde_json::json!({ "user": user }));
        let mut out = vec![step1];
        if let Ok(update) = self.awareness.update() { out.push(Message::Awareness(update).encode_v1()); }
        out
    }

    /// Others on the page, by name.
    pub fn people(&self) -> Vec<String> {
        let own = self.awareness.client_id();
        let mut names: Vec<String> = self.awareness.iter().filter(|(id, _)| *id != own)
            .filter_map(|(_, state)| serde_json::from_str::<serde_json::Value>(state.data.as_deref()?).ok()?["user"]["name"].as_str().map(str::to_owned)).collect();
        names.sort(); names.dedup(); names
    }

    pub fn receive(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut replies = Vec::new();
        let mut decoder = DecoderV1::from(bytes);
        for message in MessageReader::new(&mut decoder) {
            match message {
                Ok(Message::Sync(SyncMessage::SyncStep1(sv))) => {
                    let update = self.doc().transact().encode_state_as_update_v1(&sv);
                    replies.push(Message::Sync(SyncMessage::SyncStep2(update)).encode_v1());
                }
                Ok(Message::Sync(SyncMessage::SyncStep2(u) | SyncMessage::Update(u))) => {
                    let Ok(update) = Update::decode_v1(&u) else { continue };
                    let keep = [self.sticky(self.anchor), self.sticky(self.focus)];
                    let old = (self.anchor, self.focus);
                    if let Err(error) = self.doc().transact_mut_with("remote").apply_update(update) { eprintln!("update: {error}"); continue; }
                    self.refresh();
                    let [a, f] = keep;
                    self.anchor = self.unstick(a, old.0);
                    self.focus = self.unstick(f, old.1);
                }
                Ok(Message::Awareness(update)) => { let _ = self.awareness.apply_update(update); }
                _ => {}
            }
        }
        replies
    }

    fn sticky(&self, pos: Pos) -> (Option<StickyIndex>, Option<BranchID>) {
        let Some(block) = self.blocks.get(pos.block) else { return (None, None) };
        let mut txn = self.doc().transact_mut_with("remote");
        let index = doc::text_position(block, pos.offset).and_then(|(node, at)| node.sticky_index(&mut txn, at as u32, Assoc::Before));
        // By ID: a reference to a node that a remote change deletes must not outlive the update.
        (index, Some(doc::id(&block.el)))
    }
    fn unstick(&self, (index, el): (Option<StickyIndex>, Option<BranchID>), old: Pos) -> Pos {
        let found = index.and_then(|i| { let txn = self.doc().transact(); i.get_offset(&txn) })
            .and_then(|o| doc::find_position(&self.blocks, &BranchPtr::from(&*o.branch), o.index as usize));
        if let Some((block, offset)) = found { return self.clamp(Pos { block, offset }); }
        let block = el.and_then(|el| self.blocks.iter().position(|b| doc::id(&b.el) == el)).unwrap_or(old.block);
        self.clamp(Pos { block, offset: old.offset })
    }
    fn clamp(&self, mut pos: Pos) -> Pos {
        pos.block = pos.block.min(self.blocks.len().saturating_sub(1));
        let text = self.blocks.get(pos.block).map(|b| b.text.as_str()).unwrap_or_default();
        pos.offset = pos.offset.min(text.len());
        while !text.is_char_boundary(pos.offset) { pos.offset -= 1; }
        pos
    }

    /// Reads the document again and lays out only the blocks that look different.
    pub fn refresh(&mut self) {
        let new = { let txn = self.doc().transact(); doc::blocks(&txn, &self.root) };
        let old = std::mem::replace(&mut self.blocks, new);
        let head = old.iter().zip(&self.blocks).take_while(|(a, b)| a.same_look(b)).count();
        let tail = old[head..].iter().rev().zip(self.blocks[head..].iter().rev()).take_while(|(a, b)| a.same_look(b)).count();
        let middle = self.blocks[head..self.blocks.len() - tail].iter().map(|b| self.set.lay(b, self.width)).collect::<Vec<_>>();
        self.laid.splice(head..old.len() - tail, middle);
        self.place();
    }
    fn place(&mut self) {
        self.tops.clear();
        let mut y = 0.0;
        for laid in &self.laid { y += laid.above; self.tops.push(y); y += laid.height; }
        self.tops.push(y);
    }
    pub fn set_width(&mut self, width: f32) {
        if (width - self.width).abs() < 0.5 { return; }
        self.width = width;
        self.laid = self.blocks.iter().map(|b| self.set.lay(b, width)).collect();
        self.place();
    }
    pub fn height(&self) -> f32 { *self.tops.last().unwrap_or(&0.0) }

    pub fn ordered(&self) -> (Pos, Pos) { if self.anchor <= self.focus { (self.anchor, self.focus) } else { (self.focus, self.anchor) } }
    pub fn collapsed(&self) -> bool { self.anchor == self.focus }
    pub fn block(&self) -> Option<&Block> { self.blocks.get(self.focus.block) }
    fn put(&mut self, pos: Pos) { let pos = self.clamp(pos); self.anchor = pos; self.focus = pos; self.goal = None; }

    fn edit(&mut self, change: impl FnOnce(&mut TransactionMut, &[Block])) {
        { let doc = self.awareness.doc().clone(); let mut txn = doc.transact_mut_with(LOCAL); change(&mut txn, &self.blocks); }
        self.refresh();
    }

    /// An empty page has no paragraph yet; the first edit creates it.
    fn ensure_block(&mut self) {
        if !self.blocks.is_empty() { return; }
        let root = self.root.clone();
        self.edit(|txn, _| { use yrs::XmlFragment; root.push_back(txn, yrs::XmlElementPrelim::empty("paragraph")); });
    }

    pub fn delete_selection(&mut self) -> bool {
        if self.collapsed() { return false; }
        let (a, b) = self.ordered();
        self.edit(|txn, blocks| doc::delete_between(txn, blocks, a.block, a.offset, b.block, b.offset));
        self.put(a);
        true
    }

    /// Types or pastes `text`; line breaks start new blocks.
    pub fn insert(&mut self, text: &str) {
        self.ensure_block();
        self.delete_selection();
        for (index, line) in text.replace("\r\n", "\n").split('\n').enumerate() {
            if index > 0 { self.enter(); }
            if line.is_empty() { continue; }
            let pos = self.focus;
            let Some(block) = self.block().filter(|b| b.editable()) else { return };
            let marks = block.marks_at(pos.offset);
            let marks = self.pending.take().unwrap_or(marks);
            self.edit(|txn, blocks| doc::replace(txn, &blocks[pos.block], pos.offset..pos.offset, line, marks));
            self.put(Pos { block: pos.block, offset: pos.offset + line.len() });
        }
    }
    pub fn enter(&mut self) {
        self.ensure_block();
        self.delete_selection();
        let pos = self.focus;
        let Some(block) = self.block() else { return };
        if !block.editable() { return; }
        // Enter in an empty list item leaves the list, in the same place.
        let stays = (block.text.is_empty() && block.marker != doc::Marker::None, block.kind == Kind::Code);
        self.edit(|txn, blocks| doc::split(txn, &blocks[pos.block], pos.offset));
        match stays { (true, _) => self.put(pos), (_, true) => self.put(Pos { offset: pos.offset + 1, ..pos }), _ => self.put(Pos { block: pos.block + 1, offset: 0 }) }
    }
    pub fn backspace(&mut self) {
        if self.delete_selection() { return; }
        let pos = self.focus;
        let Some(block) = self.block() else { return };
        if pos.offset > 0 {
            let start = block.text[..pos.offset].char_indices().next_back().map_or(0, |(i, _)| i);
            let start = self.laid[pos.block].step(pos.offset, block.text.len(), Motion::Left).filter(|s| *s < pos.offset).unwrap_or(start);
            self.edit(|txn, blocks| doc::replace(txn, &blocks[pos.block], start..pos.offset, "", Attrs::new()));
            self.put(Pos { block: pos.block, offset: start });
        } else if block.marker != doc::Marker::None {
            self.edit(|txn, blocks| doc::lift(txn, &blocks[pos.block]));
            self.put(pos);
        } else if pos.block > 0 {
            let to = Pos { block: pos.block - 1, offset: self.blocks[pos.block - 1].text.len() };
            self.edit(|txn, blocks| { doc::join(txn, &blocks[pos.block - 1], &blocks[pos.block]); });
            self.put(to);
        }
    }
    pub fn delete_forward(&mut self) {
        if self.delete_selection() { return; }
        let before = self.focus;
        self.motion(Motion::Right, false);
        if self.focus != before { self.backspace(); }
    }

    /// The platform's text field went from `old` to `new` (typing, IME, autocorrect). Offsets are
    /// taken relative to the caret, so a remote change in the same block does not shift them.
    pub fn field_changed(&mut self, old: &Mirror, new: &Mirror) {
        self.ensure_block();
        if old.text != new.text {
            // What follows the caret did not change; before it, the common start did not either.
            let after = &new.text[new.cursor.min(new.text.len())..];
            let suffix = if old.text.ends_with(after) { after.len() } else { 0 };
            let room = (old.text.len() - suffix).min(new.text.len() - suffix);
            let mut prefix = old.text.bytes().zip(new.text.bytes()).take(room).take_while(|(a, b)| a == b).count();
            while !old.text.is_char_boundary(prefix) || !new.text.is_char_boundary(prefix) { prefix -= 1; }
            let with = new.text[prefix..new.text.len() - suffix].to_owned();
            if self.anchor.block == self.focus.block {
                let (block, here) = (self.focus.block, self.focus.offset);
                let place = |at: usize| Pos { block, offset: (here + at).saturating_sub(old.cursor) };
                let (from, to) = (self.clamp(place(prefix)), self.clamp(place(old.text.len() - suffix)));
                // Keep the marks of the text being replaced (autocorrect inside a bold word).
                if from != to && self.pending.is_none() { self.pending = Some(self.blocks[block].marks_at(to.offset)); }
                self.anchor = from; self.focus = to;
            }
            if with.is_empty() { self.pending = None; if !self.delete_selection() { self.put(self.focus); } } else { self.insert(&with); }
        } else {
            let block = self.focus.block;
            let here = self.focus.offset;
            self.pending = None;
            self.anchor = self.clamp(Pos { block, offset: (here + new.anchor).saturating_sub(old.cursor) });
            self.focus = self.clamp(Pos { block, offset: (here + new.cursor).saturating_sub(old.cursor) });
        }
    }
    /// What the platform field should hold.
    pub fn mirror(&self) -> Mirror {
        let text = self.block().map(|b| b.text.clone()).unwrap_or_default();
        let anchor = if self.anchor.block == self.focus.block { self.anchor.offset } else { self.focus.offset };
        Mirror { text, anchor, cursor: self.focus.offset }
    }

    pub fn motion(&mut self, motion: Motion, extend: bool) {
        let pos = self.focus;
        if self.blocks.is_empty() { return; }
        let (start, end) = self.ordered();
        let next = match motion {
            Motion::Left if !extend && !self.collapsed() => start,
            Motion::Right if !extend && !self.collapsed() => end,
            _ => match self.laid[pos.block].step(pos.offset, self.blocks[pos.block].text.len(), motion) {
                Some(offset) => Pos { block: pos.block, offset },
                None if matches!(motion, Motion::Left | Motion::WordLeft) => if pos.block == 0 { pos } else { Pos { block: pos.block - 1, offset: usize::MAX } },
                None => if pos.block + 1 == self.blocks.len() { pos } else { Pos { block: pos.block + 1, offset: 0 } },
            },
        };
        self.go(next, extend);
    }
    fn go(&mut self, pos: Pos, extend: bool) {
        self.focus = self.clamp(pos);
        if !extend { self.anchor = self.focus; }
        self.goal = None; self.pending = None;
    }
    pub fn vertical(&mut self, delta: f32, extend: bool) {
        if self.blocks.is_empty() { return; }
        let (x, y, h) = self.caret();
        let goal = self.goal.unwrap_or(x);
        let target = if delta < 0.0 { y + delta } else { y + h + delta };
        self.go(self.hit(goal, target), extend);
        // The gap between blocks can swallow a step: go to the neighbour then.
        if self.caret().1 == y {
            let block = self.focus.block;
            if delta < 0.0 && block > 0 { let y = self.tops[block - 1] + self.laid[block - 1].height - 4.0; self.go(self.hit(goal, y), extend); }
            else if delta > 0.0 && block + 1 < self.blocks.len() { let y = self.tops[block + 1] + 4.0; self.go(self.hit(goal, y), extend); }
        }
        self.goal = Some(goal);
    }
    pub fn select_all(&mut self) { self.anchor = Pos::default(); self.focus = self.clamp(Pos { block: usize::MAX, offset: usize::MAX }); }

    fn block_at(&self, y: f32) -> usize { self.tops[..self.blocks.len()].partition_point(|t| *t <= y).saturating_sub(1) }
    pub fn hit(&self, x: f32, y: f32) -> Pos {
        if self.blocks.is_empty() { return Pos::default(); }
        let block = self.block_at(y);
        Pos { block, offset: self.laid[block].hit(x - self.laid[block].indent, y - self.tops[block], self.blocks[block].text.len()) }
    }
    pub fn press(&mut self, x: f32, y: f32, extend: bool) { self.go(self.hit(x, y), extend); }
    pub fn select_word(&mut self, x: f32, y: f32) {
        if self.blocks.is_empty() { return; }
        let block = self.block_at(y);
        let range = self.laid[block].word(x - self.laid[block].indent, y - self.tops[block], self.blocks[block].text.len());
        self.anchor = self.clamp(Pos { block, offset: range.start });
        self.focus = self.clamp(Pos { block, offset: range.end });
    }
    pub fn caret(&self) -> (f32, f32, f32) { self.caret_at(self.focus) }
    pub fn caret_at(&self, pos: Pos) -> (f32, f32, f32) {
        let Some(laid) = self.laid.get(pos.block) else { return (0.0, 8.0, 24.0) };
        let (x, y, h) = if self.blocks[pos.block].editable() { laid.caret(pos.offset) } else { (0.0, 0.0, laid.height) };
        (x + laid.indent, y + self.tops[pos.block], h)
    }
    /// A handle was taken: that end moves from now on, the other one stays.
    pub fn grab_end(&mut self, start: bool) { let (a, b) = self.ordered(); (self.anchor, self.focus) = if start { (b, a) } else { (a, b) }; }
    pub fn selection(&self, visible: std::ops::Range<usize>) -> Vec<(f32, f32, f32, f32)> {
        if self.collapsed() { return vec![]; }
        let (a, b) = self.ordered();
        let mut out = Vec::new();
        for block in a.block.max(visible.start)..=b.block.min(visible.end.saturating_sub(1)) {
            let (from, to) = (if block == a.block { a.offset } else { 0 }, if block == b.block { b.offset } else { self.blocks[block].text.len() });
            let (laid, top) = (&self.laid[block], self.tops[block]);
            if !self.blocks[block].editable() { out.push((laid.indent, top, self.width - laid.indent, laid.height)); continue; }
            for (x, y, w, h) in laid.selection(from..to) { out.push((x + laid.indent, y + top, w.max(4.0), h)); }
        }
        out
    }
    pub fn visible(&self, top: f32, height: f32) -> std::ops::Range<usize> {
        if self.blocks.is_empty() { return 0..0; }
        // A screenful more on both sides, so short scrolls do not touch the model.
        self.block_at((top - height).max(0.0))..(self.block_at(top + 2.0 * height) + 1).min(self.blocks.len())
    }

    pub fn active(&self, mark: &str) -> bool {
        if let Some(pending) = &self.pending { return pending.contains_key(mark); }
        let (a, b) = self.ordered();
        let Some(block) = self.blocks.get(a.block) else { return false };
        if a == b { return block.marks_at(a.offset).contains_key(mark); }
        (a.block..=b.block).all(|i| {
            let range = if i == a.block { a.offset } else { 0 }..if i == b.block { b.offset } else { self.blocks[i].text.len() };
            range.is_empty() || self.blocks[i].has_mark(&range, mark)
        })
    }
    pub fn toggle_mark(&mut self, mark: &str) {
        let on = !self.active(mark);
        let (a, b) = self.ordered();
        if a == b {
            let mut marks = self.pending.take().unwrap_or_else(|| self.blocks.get(a.block).map(|b| b.marks_at(a.offset)).unwrap_or_default());
            if on { marks.insert(mark.into(), yrs::Any::Map(Default::default())); } else { marks.remove(mark); }
            self.pending = Some(marks);
            return;
        }
        self.edit(|txn, blocks| for i in a.block..=b.block {
            let range = if i == a.block { a.offset } else { 0 }..if i == b.block { b.offset } else { blocks[i].text.len() };
            if blocks[i].editable() && blocks[i].kind != Kind::Code { doc::set_mark(txn, &blocks[i], range, mark, on); }
        });
    }
    pub fn toggle_kind(&mut self, kind: Kind) {
        self.ensure_block();
        let i = self.focus.block;
        let kind = if self.blocks[i].kind == kind { Kind::Paragraph } else { kind };
        if self.blocks[i].editable() { self.edit(|txn, blocks| doc::set_kind(txn, &blocks[i], &kind)); }
    }
    pub fn toggle_list(&mut self, tag: &str) {
        self.ensure_block();
        let i = self.focus.block;
        if self.blocks[i].editable() { self.edit(|txn, blocks| doc::toggle_list(txn, &blocks[i], tag)); }
    }
    pub fn toggle_task(&mut self, index: usize) { if index < self.blocks.len() { self.edit(|txn, blocks| doc::toggle_task(txn, &blocks[index])); } }
    pub fn undo(&mut self, redo: bool) {
        if redo { self.undo.redo_blocking(); } else { self.undo.undo_blocking(); }
        self.refresh();
        self.anchor = self.clamp(self.anchor); self.focus = self.clamp(self.focus);
    }
    pub fn selected_text(&self) -> String {
        let (a, b) = self.ordered();
        if a == b { return String::new(); }
        (a.block..=b.block).map(|i| {
            let range = if i == a.block { a.offset } else { 0 }..if i == b.block { b.offset } else { self.blocks[i].text.len() };
            self.blocks[i].text[range].replace('\u{fffc}', "")
        }).collect::<Vec<_>>().join("\n")
    }
}
