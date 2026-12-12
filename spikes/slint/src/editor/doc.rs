//! The page document: a TipTap/ProseMirror tree in a Yjs XML fragment, read as a flat list of
//! blocks and edited in place. Nodes, attributes and marks this editor does not know are never
//! rewritten; when a node has to move, it is copied with everything it carries.
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use yrs::types::Attrs;
use yrs::types::text::YChange;
use yrs::{Any, Doc, OffsetKind, Options, Out, ReadTxn, Text, TransactionMut, Xml, XmlElementPrelim, XmlElementRef, XmlFragment, XmlFragmentRef, XmlOut, XmlTextPrelim, XmlTextRef};

pub const PAGE_FIELD: &str = "default";
pub const LOCAL: &str = "local";

#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Paragraph, Heading(u8), Code, Foreign(String) }

#[derive(Clone, Debug, PartialEq)]
pub enum Marker { None, Bullet, Number(u32), Task(bool) }

#[derive(Clone, Debug, PartialEq)]
pub struct Span { pub range: Range<usize>, pub marks: Attrs }

#[derive(Clone)]
enum Piece { Text(XmlTextRef, usize), Atom(usize) }
impl Piece { fn len(&self) -> usize { match self { Piece::Text(_, n) | Piece::Atom(n) => *n } } }

#[derive(Clone)]
pub struct Block {
    pub el: XmlElementRef,
    pub kind: Kind,
    pub depth: u32,
    pub marker: Marker,
    pub quote: bool,
    pub text: String,
    pub spans: Vec<Span>,
    pieces: Vec<Piece>,
}

impl Block {
    /// Same look and content: the layout can be reused.
    pub fn same_look(&self, other: &Block) -> bool {
        self.text == other.text && self.kind == other.kind && self.spans == other.spans
            && self.depth == other.depth && self.marker == other.marker && self.quote == other.quote
    }
    pub fn editable(&self) -> bool { !matches!(self.kind, Kind::Foreign(_)) }
    /// Marks typed text gets at `offset`: those of the character before it.
    pub fn marks_at(&self, offset: usize) -> Attrs {
        let mut marks = self.spans.iter().find(|s| if offset == 0 { s.range.start == 0 } else { s.range.start < offset && offset <= s.range.end })
            .map(|s| s.marks.clone()).unwrap_or_default();
        // A link does not grow when typing at its edge (TipTap: inclusive = false).
        marks.remove("link");
        marks
    }
    pub fn has_mark(&self, range: &Range<usize>, mark: &str) -> bool {
        let mut covered = range.start;
        for span in &self.spans {
            if span.range.end <= covered || span.range.start >= range.end { continue; }
            if !span.marks.contains_key(mark) { return false; }
            covered = span.range.end;
        }
        covered >= range.end
    }
}

pub fn id(el: &XmlElementRef) -> yrs::branch::BranchID { AsRef::<yrs::branch::Branch>::as_ref(el).id() }

pub fn new_doc() -> Doc {
    Doc::with_options(Options { offset_kind: OffsetKind::Bytes, ..Options::default() })
}

pub fn blocks<T: ReadTxn>(txn: &T, root: &XmlFragmentRef) -> Vec<Block> {
    let mut out = Vec::new();
    walk(txn, root.children(txn), 0, Marker::None, false, &mut out);
    out
}

fn walk<'a, T: ReadTxn>(txn: &'a T, children: impl Iterator<Item = XmlOut>, depth: u32, marker: Marker, quote: bool, out: &mut Vec<Block>) {
    let mut marker = marker;
    for child in children {
        let XmlOut::Element(el) = child else { continue };
        let tag = el.tag().to_string();
        match tag.as_str() {
            "paragraph" | "heading" | "codeBlock" => {
                let kind = match tag.as_str() {
                    "heading" => Kind::Heading(number(&el, txn, "level").unwrap_or(1.0) as u8),
                    "codeBlock" => Kind::Code,
                    _ => Kind::Paragraph,
                };
                let (text, spans, pieces) = content(txn, &el);
                out.push(Block { el, kind, depth, marker: std::mem::replace(&mut marker, Marker::None), quote, text, spans, pieces });
            }
            "bulletList" | "orderedList" | "taskList" => {
                let start = number(&el, txn, "start").unwrap_or(1.0) as u32;
                for (index, item) in el.children(txn).enumerate() {
                    let XmlOut::Element(item) = item else { continue };
                    let marker = match tag.as_str() {
                        "bulletList" => Marker::Bullet,
                        "orderedList" => Marker::Number(start + index as u32),
                        _ => Marker::Task(matches!(item.get_attribute(txn, "checked"), Some(Out::Any(Any::Bool(true))))),
                    };
                    walk(txn, item.children(txn), depth + 1, marker, quote, out);
                }
            }
            "blockquote" => walk(txn, el.children(txn), depth, Marker::None, true, out),
            _ => out.push(Block { el, kind: Kind::Foreign(tag), depth, marker: Marker::None, quote, text: String::new(), spans: vec![], pieces: vec![] }),
        }
    }
}

fn number<T: ReadTxn>(el: &XmlElementRef, txn: &T, name: &str) -> Option<f64> {
    match el.get_attribute(txn, name)? {
        Out::Any(Any::Number(n)) => n.as_f64(),
        Out::Any(Any::String(s)) => s.parse().ok(),
        _ => None,
    }
}

/// A JS number; integers are written the way Yjs writes them.
fn int(value: u8) -> Any { Any::Number(i64::from(value).into()) }

fn content<T: ReadTxn>(txn: &T, el: &XmlElementRef) -> (String, Vec<Span>, Vec<Piece>) {
    let (mut text, mut spans, mut pieces) = (String::new(), Vec::<Span>::new(), Vec::new());
    for child in el.children(txn) {
        match child {
            XmlOut::Text(node) => {
                let start = text.len();
                for diff in node.diff(txn, YChange::identity) {
                    let from = text.len();
                    match diff.insert {
                        Out::Any(Any::String(s)) => text.push_str(&s),
                        // One embed counts as one unit in Yjs; keep the same length here.
                        _ => text.push('\u{1}'),
                    }
                    let marks = diff.attributes.map(|a| *a).unwrap_or_default();
                    match spans.last_mut() {
                        Some(last) if last.marks == marks && last.range.end == from => last.range.end = text.len(),
                        _ => spans.push(Span { range: from..text.len(), marks }),
                    }
                }
                pieces.push(Piece::Text(node, text.len() - start));
            }
            XmlOut::Element(atom) => {
                let start = text.len();
                text.push(if &**atom.tag() == "hardBreak" { '\n' } else { '\u{fffc}' });
                pieces.push(Piece::Atom(text.len() - start));
            }
            XmlOut::Fragment(_) => pieces.push(Piece::Atom(0)),
        }
    }
    (text, spans, pieces)
}

// --- edits -------------------------------------------------------------------------------------

/// Replaces `range` with `with`. Atoms inside the range (line breaks, unknown inline nodes) go only
/// when the range really covers them.
pub fn replace(txn: &mut TransactionMut, block: &Block, range: Range<usize>, with: &str, marks: Attrs) {
    // Insert first: it decides its piece by the old offsets, and the deletion below skips it.
    if !with.is_empty() {
        let (mut at, mut target) = (0, None);
        for piece in &block.pieces {
            if let Piece::Text(node, len) = piece && (at..=at + len).contains(&range.start) { target = Some((node.clone(), range.start - at)); break; }
            at += piece.len();
        }
        let (node, offset) = target.unwrap_or_else(|| {
            let (mut at, mut index) = (0, 0);
            for piece in &block.pieces { if at >= range.start { break; } at += piece.len(); index += 1; }
            (block.el.insert(txn, index, XmlTextPrelim::new("")), 0)
        });
        node.insert_with_attributes(txn, offset as u32, with, marks);
        let shifted = !range.is_empty();
        if shifted { delete(txn, block, range, Some((node, offset, with.len()))); }
        return;
    }
    delete(txn, block, range, None);
}

fn delete(txn: &mut TransactionMut, block: &Block, range: Range<usize>, inserted: Option<(XmlTextRef, usize, usize)>) {
    let mut end = block.pieces.iter().map(Piece::len).sum::<usize>();
    // The node `replace` created is not in `pieces`; look children up by identity.
    for piece in block.pieces.iter().rev() {
        let start = end - piece.len();
        let (from, to) = (range.start.max(start), range.end.min(end));
        if from < to {
            match piece {
                Piece::Text(node, _) => {
                    let shift = match &inserted { Some((n, offset, len)) if n == node && from - start >= *offset => *len, _ => 0 };
                    node.remove_range(txn, (from - start + shift) as u32, (to - from) as u32);
                }
                Piece::Atom(_) => {
                    // Position among the block's children: count the pieces before it.
                    let ordinal = block.pieces.iter().scan(0, |at, p| { let s = *at; *at += p.len(); Some((s, p)) })
                        .filter(|(s, p)| *s < start && matches!(p, Piece::Atom(_))).count();
                    let index = block.el.children(txn).enumerate().filter(|(_, c)| !matches!(c, XmlOut::Text(_))).nth(ordinal).map(|(i, _)| i);
                    if let Some(index) = index { block.el.remove(txn, index as u32); }
                }
            }
        }
        end = start;
    }
}

pub fn set_mark(txn: &mut TransactionMut, block: &Block, range: Range<usize>, mark: &str, on: bool) {
    let mut at = 0;
    for piece in &block.pieces {
        let (from, to) = (range.start.max(at), range.end.min(at + piece.len()));
        if let Piece::Text(node, _) = piece && from < to {
            let value = if on { Any::Map(Arc::new(HashMap::new())) } else { Any::Null };
            node.format(txn, (from - at) as u32, (to - from) as u32, Attrs::from([(Arc::from(mark), value)]));
        }
        at += piece.len();
    }
}

fn index_in_parent<T: ReadTxn>(txn: &T, el: &XmlElementRef) -> Option<(XmlOut, u32)> {
    let parent = el.parent()?;
    let find = |children: yrs::types::xml::XmlNodes<'_, T>| children.enumerate().find(|(_, c)| matches!(c, XmlOut::Element(e) if e == el)).map(|(i, _)| i as u32);
    let index = match &parent { XmlOut::Element(e) => find(e.children(txn)), XmlOut::Fragment(f) => find(f.children(txn)), XmlOut::Text(_) => None }?;
    Some((parent, index))
}

fn insert_el(txn: &mut TransactionMut, parent: &XmlOut, index: u32, tag: &str) -> XmlElementRef {
    match parent {
        XmlOut::Element(e) => e.insert(txn, index, XmlElementPrelim::empty(tag)),
        XmlOut::Fragment(f) => f.insert(txn, index, XmlElementPrelim::empty(tag)),
        XmlOut::Text(_) => unreachable!("text has no element children"),
    }
}
fn remove_child(txn: &mut TransactionMut, parent: &XmlOut, index: u32) {
    match parent { XmlOut::Element(e) => e.remove(txn, index), XmlOut::Fragment(f) => f.remove(txn, index), XmlOut::Text(_) => {} }
}

fn copy_attributes(txn: &mut TransactionMut, from: &XmlElementRef, to: &XmlElementRef) {
    let attributes: Vec<(String, Any)> = from.attributes(txn).filter_map(|(k, v)| match v { Out::Any(a) => Some((k.to_owned(), a)), _ => None }).collect();
    for (key, value) in attributes { to.insert_attribute(txn, key, value); }
}

/// Deep copy with typed attributes (yrs' own `as_prelim` turns them into strings).
fn copy_into(txn: &mut TransactionMut, node: &XmlOut, to: &XmlElementRef) {
    match node {
        XmlOut::Text(text) => {
            let diffs = text.diff(txn, YChange::identity);
            let copy = to.push_back(txn, XmlTextPrelim::new(""));
            for diff in diffs {
                let marks = diff.attributes.map(|a| *a).unwrap_or_default();
                let at = copy.len(txn);
                match diff.insert {
                    Out::Any(Any::String(s)) => copy.insert_with_attributes(txn, at, &s, marks),
                    Out::Any(any) => { copy.insert_embed_with_attributes(txn, at, any, marks); }
                    _ => {}
                }
            }
        }
        XmlOut::Element(el) => {
            let copy = to.push_back(txn, XmlElementPrelim::empty(el.tag().clone()));
            copy_attributes(txn, el, &copy);
            let children: Vec<_> = el.children(txn).collect();
            for child in children { copy_into(txn, &child, &copy); }
        }
        XmlOut::Fragment(_) => {}
    }
}

/// Copies the inline content from `offset` on to the end of `to`.
fn copy_tail(txn: &mut TransactionMut, block: &Block, offset: usize, to: &XmlElementRef) {
    let children: Vec<_> = block.el.children(txn).collect();
    let (mut at, mut target) = (0, None::<XmlTextRef>);
    for (child, piece) in children.iter().zip(&block.pieces) {
        let end = at + piece.len();
        match piece {
            Piece::Text(..) if end > offset => {
                let node = target.get_or_insert_with(|| to.push_back(txn, XmlTextPrelim::new(""))).clone();
                for span in block.spans.iter().filter(|s| s.range.end > offset.max(at) && s.range.start < end) {
                    let range = span.range.start.max(offset).max(at)..span.range.end.min(end);
                    let len = node.len(txn);
                    node.insert_with_attributes(txn, len, &block.text[range], span.marks.clone());
                }
            }
            Piece::Atom(_) if at >= offset => { copy_into(txn, child, to); target = None; }
            _ => {}
        }
        at = end;
    }
}

fn list_item<T: ReadTxn>(_txn: &T, block: &Block) -> Option<XmlElementRef> {
    match block.el.parent()? { XmlOut::Element(e) if matches!(&**e.tag(), "listItem" | "taskItem") => Some(e), _ => None }
}

/// Enter: the text after `offset` moves to a new block below. In a list that is a new item.
pub fn split(txn: &mut TransactionMut, block: &Block, offset: usize) {
    if block.kind == Kind::Code { return replace(txn, block, offset..offset, "\n", Attrs::new()); }
    let len = block.text.len();
    let new = match list_item(txn, block) {
        Some(item) if block.marker != Marker::None => {
            if len == 0 { return lift(txn, block); }
            let Some((list, index)) = index_in_parent(txn, &item) else { return };
            let next = insert_el(txn, &list, index + 1, item.tag());
            if &**item.tag() == "taskItem" { next.insert_attribute(txn, "checked", Any::Bool(false)); }
            let new = next.push_back(txn, XmlElementPrelim::empty("paragraph"));
            // Whatever else the item holds (a nested list, a foreign node) follows the caret.
            let rest: Vec<_> = item.children(txn).skip(1).collect();
            for child in &rest { copy_into(txn, child, &next); }
            if !rest.is_empty() { item.remove_range(txn, 1, rest.len() as u32); }
            new
        }
        _ => {
            let Some((parent, index)) = index_in_parent(txn, &block.el) else { return };
            let tag = if offset == len { "paragraph" } else { &**block.el.tag() };
            let new = insert_el(txn, &parent, index + 1, tag);
            if let Kind::Heading(level) = block.kind && offset < len { new.insert_attribute(txn, "level", int(level)); }
            new
        }
    };
    copy_tail(txn, block, offset, &new);
    replace(txn, block, offset..len, "", Attrs::new());
}

/// Takes a list item out of its list; items below it stay a list.
pub fn lift(txn: &mut TransactionMut, block: &Block) {
    let Some(item) = list_item(txn, block) else { return };
    let Some((list, index)) = index_in_parent(txn, &item) else { return };
    let XmlOut::Element(list) = list else { return };
    let Some((parent, list_index)) = index_in_parent(txn, &list) else { return };
    let after: Vec<_> = list.children(txn).skip(index as usize + 1).collect();
    let content: Vec<_> = item.children(txn).collect();
    // Built in a scratch wrapper order: paragraph(s) after the list, then the rest of the list.
    let mut at = list_index + 1;
    for child in &content {
        if let XmlOut::Element(el) = child {
            let copy = insert_el(txn, &parent, at, el.tag());
            copy_attributes(txn, el, &copy);
            let inner: Vec<_> = el.children(txn).collect();
            for c in &inner { copy_into(txn, c, &copy); }
            at += 1;
        }
    }
    if !after.is_empty() {
        let rest = insert_el(txn, &parent, at, list.tag());
        copy_attributes(txn, &list, &rest);
        if &**list.tag() == "orderedList" { rest.insert_attribute(txn, "start", int(1)); }
        for child in &after { copy_into(txn, child, &rest); }
    }
    if index == 0 { remove_child(txn, &parent, list_index); } else { list.remove_range(txn, index, after.len() as u32 + 1); }
}

/// Removes a block and the list item or list it leaves empty.
fn remove_block(txn: &mut TransactionMut, block: &Block) {
    let mut el = block.el.clone();
    while let Some((parent, index)) = index_in_parent(txn, &el) {
        remove_child(txn, &parent, index);
        match parent { XmlOut::Element(p) if p.len(txn) == 0 => el = p, _ => break }
    }
}

/// Backspace at the start of `block`: joins it to `previous`, returns false if it cannot.
pub fn join(txn: &mut TransactionMut, previous: &Block, block: &Block) -> bool {
    if !previous.editable() || !block.editable() { return false; }
    let only_child = match block.el.parent() { Some(XmlOut::Element(p)) if block.marker != Marker::None => p.len(txn) == 1, _ => true };
    if !only_child { return false; }
    copy_tail(txn, block, 0, &previous.el);
    remove_block(txn, block);
    true
}

/// Deletes from (a, from) to (b, to) over several blocks.
pub fn delete_between(txn: &mut TransactionMut, blocks: &[Block], a: usize, from: usize, b: usize, to: usize) {
    if a == b { return replace(txn, &blocks[a], from..to, "", Attrs::new()); }
    if blocks[a].editable() { replace(txn, &blocks[a], from..blocks[a].text.len(), "", Attrs::new()); }
    let joinable = blocks[a].editable() && blocks[b].editable();
    if joinable { copy_tail(txn, &blocks[b], to, &blocks[a].el); }
    for block in &blocks[a + 1..b] { remove_block(txn, block); }
    // Nested content under the last block keeps its place; only its own paragraph goes.
    if joinable { remove_block(txn, &blocks[b]); }
}

/// Paragraph ↔ heading. A tag cannot change in Yjs, so the element is replaced; unknown
/// attributes (`blockId`, `date`…) move along.
pub fn set_kind(txn: &mut TransactionMut, block: &Block, kind: &Kind) {
    let Some((parent, index)) = index_in_parent(txn, &block.el) else { return };
    let tag = match kind { Kind::Heading(_) => "heading", Kind::Code => "codeBlock", _ => "paragraph" };
    let new = insert_el(txn, &parent, index, tag);
    copy_attributes(txn, &block.el, &new);
    match kind { Kind::Heading(level) => { new.insert_attribute(txn, "level", int(*level)); } _ => new.remove_attribute(txn, &"level") }
    let children: Vec<_> = block.el.children(txn).collect();
    for child in &children { copy_into(txn, child, &new); }
    remove_child(txn, &parent, index + 1);
}

/// Puts a top-level paragraph in a list, or takes a list item out again.
pub fn toggle_list(txn: &mut TransactionMut, block: &Block, list_tag: &str) {
    if block.marker != Marker::None { return lift(txn, block); }
    let Some((parent, index)) = index_in_parent(txn, &block.el) else { return };
    let item_tag = if list_tag == "taskList" { "taskItem" } else { "listItem" };
    // Joins a list of the same kind right above.
    let above = if index == 0 { None } else {
        match &parent { XmlOut::Element(e) => e.get(txn, index - 1), XmlOut::Fragment(f) => f.get(txn, index - 1), XmlOut::Text(_) => None }
    };
    let list = match above { Some(XmlOut::Element(e)) if &**e.tag() == list_tag => e, _ => insert_el(txn, &parent, index + 1, list_tag) };
    if list_tag == "orderedList" && list.get_attribute(txn, "start").is_none() { list.insert_attribute(txn, "start", int(1)); }
    let item = list.push_back(txn, XmlElementPrelim::empty(item_tag));
    if item_tag == "taskItem" { item.insert_attribute(txn, "checked", Any::Bool(false)); }
    copy_into(txn, &XmlOut::Element(block.el.clone()), &item);
    remove_child(txn, &parent, index);
}

pub fn toggle_task(txn: &mut TransactionMut, block: &Block) {
    if let (Marker::Task(checked), Some(item)) = (&block.marker, list_item(txn, block)) { item.insert_attribute(txn, "checked", Any::Bool(!checked)); }
}

/// The text node and offset holding `offset`, for positions that survive remote edits.
pub fn text_position(block: &Block, offset: usize) -> Option<(XmlTextRef, usize)> {
    let mut at = 0;
    for piece in &block.pieces {
        if let Piece::Text(node, len) = piece && (at..=at + len).contains(&offset) { return Some((node.clone(), offset - at)); }
        at += piece.len();
    }
    None
}
/// The other way round: where `node`/`offset` is in the flat list.
pub fn find_position(blocks: &[Block], node: &yrs::branch::BranchPtr, offset: usize) -> Option<(usize, usize)> {
    for (index, block) in blocks.iter().enumerate() {
        let mut at = 0;
        for piece in &block.pieces {
            if let Piece::Text(text, _) = piece && yrs::branch::BranchPtr::from(AsRef::<yrs::branch::Branch>::as_ref(text)) == *node { return Some((index, at + offset)); }
            at += piece.len();
        }
    }
    None
}

/// The whole tree as text with sorted attributes and typed values, to compare documents.
pub fn dump<T: ReadTxn>(txn: &T, nodes: impl Iterator<Item = XmlOut>) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            XmlOut::Text(text) => for diff in text.diff(txn, YChange::identity) {
                let mut marks: Vec<_> = diff.attributes.map(|a| *a).unwrap_or_default().into_iter().map(|(k, v)| format!("{k}={v:?}")).collect();
                marks.sort();
                out += &format!("[{} {}]", marks.join(" "), diff.insert.to_string(txn));
            },
            XmlOut::Element(el) => {
                let mut attributes: Vec<_> = el.attributes(txn).map(|(k, v)| format!("{k}={v:?}")).collect();
                attributes.sort();
                out += &format!("<{} {}>{}</>", el.tag(), attributes.join(" "), dump(txn, el.children(txn)));
            }
            XmlOut::Fragment(_) => {}
        }
    }
    out
}
