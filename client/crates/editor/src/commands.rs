//! Editing commands on the page tree (ARCHITECTURE §9.1, `Y4`): typing, deleting, splitting and
//! joining blocks, lists, to-do lists, quotes, code blocks, headings and text formats. Tables
//! have their own ([`table`](crate::table)); here no command joins blocks of different table
//! cells, or of a cell and the page around its table.
//!
//! Commands are pure: they take the tree, the blocks the screen shows and the selection, and
//! change the tree. They behave as the web editor (TipTap) does, and every tree they leave
//! follows its schema, or the web editor would drop the nodes it cannot read:
//! - a list item starts with a paragraph; lists, items and quotes are never empty;
//! - a code block holds plain text only, without marks or line break nodes.
//!
//! Attributes are carried along when a block changes type, and the server's attributes on a
//! process page line (`blockId`, `date`, T3) stay with the line: a block split off it does not
//! take them, so two lines never claim the same entry.

use crate::blocks::{Block, Shape};
use crate::caret::{Point, Selection};
use crate::document::{
    Attributes, Element, Kind, MarkKind, Marks, Node, SERVER_LINE_ATTRIBUTES, Value,
};
use crate::tree::{
    children, children_mut, code_inline, concat_inline, element, element_mut, empty, fit_inline,
    holding, inline_len, insert_inline, is_item, is_list, is_textblock, item_of, kind, marks_at,
    plain, plain_mark, prose_inline, remove_inline, runs_in, split_inline, text_piece,
    update_marks,
};

/// A place in a text block, by the block's path; the offset is a byte offset of its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub path: Vec<usize>,
    pub offset: usize,
}

impl Spot {
    #[must_use]
    pub fn new(path: Vec<usize>, offset: usize) -> Self {
        Self { path, offset }
    }
}

/// Where the selection goes after a command.
#[derive(Clone, Debug, PartialEq)]
pub enum Placed {
    /// A caret at this spot.
    At(Spot),
    /// The same blocks by their order on the screen, the same offsets: the command moved blocks
    /// but neither added nor removed any.
    Kept,
    /// A caret in the block that is `block`th on the screen.
    Index { block: usize, offset: usize },
}

/// What a command does.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Text typed at the caret, in place of the selection.
    Insert(String),
    /// Backspace or Delete. `to` is where the caret's motion goes inside the caret's block (a
    /// character, a word, the line's end); `None` at the block's edge.
    Delete {
        forward: bool,
        to: Option<usize>,
    },
    /// Return: splits the block, the list item, or leaves an empty item or quote.
    Enter,
    /// A line break inside the block (Shift+Return); in a code block it leaves the block.
    HardBreak,
    /// Tab and Shift+Tab in a list.
    Indent,
    Outdent,
    /// A text format on the selection, or for what is typed next.
    Mark(MarkKind),
    Paragraph,
    Heading(u8),
    Code,
    /// A bullet, numbered or to-do list.
    List(Kind),
    Quote,
    /// Ticks or unticks the to-do item the block (by its screen index) starts.
    Task(usize),
    /// A new table at the caret; nothing inside a table.
    Table,
    /// A row or a column after the caret's.
    AddRow,
    AddColumn,
    /// Deletes the caret's row, column or table.
    DeleteRow,
    DeleteColumn,
    DeleteTable,
    /// Pasted blocks at the caret, in place of the selection (`clip::pasted` makes them).
    Paste(Vec<Node>),
    /// A player or link card after the caret (`cards::node_of` makes it).
    Card(Node),
    /// A link on the selection or the link at the caret; `None` takes it away. An address that
    /// is not safe changes nothing.
    Link(Option<String>),
    Undo,
    Redo,
}

/// A command's result: the changed tree and where the selection goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Edited {
    pub tree: Vec<Node>,
    pub placed: Placed,
}

pub(crate) fn spot(blocks: &[Block], point: Point) -> Spot {
    Spot::new(blocks[point.block].path.clone(), point.offset)
}

pub(crate) fn parent(path: &[usize]) -> &[usize] {
    &path[..path.len().saturating_sub(1)]
}

pub(crate) fn last(path: &[usize]) -> usize {
    path.last().copied().unwrap_or(0)
}

fn sibling(path: &[usize], index: usize) -> Vec<usize> {
    let mut out = path.to_vec();
    if let Some(last) = out.last_mut() {
        *last = index;
    }
    out
}

fn child(path: &[usize], index: usize) -> Vec<usize> {
    let mut out = path.to_vec();
    out.push(index);
    out
}

fn is_atom(kind: &Kind) -> bool {
    matches!(kind, Kind::HorizontalRule | Kind::Embed | Kind::LinkPreview)
}

/// A new element with the attributes the web editor writes for it.
pub(crate) fn fresh(kind: Kind) -> Element {
    let mut element = Element::new(kind);
    match element.kind {
        Kind::OrderedList => {
            element.attributes.insert("start".to_owned(), number(1));
        }
        Kind::TaskItem => {
            element
                .attributes
                .insert("checked".to_owned(), Value::Bool(false));
        }
        _ => {}
    }
    element
}

pub(crate) fn number(value: i64) -> Value {
    Value::Number(yrs::any::Number::Int(value))
}

/// The attributes a block split off another takes: its own, without the server's.
pub(crate) fn split_attributes(attributes: &Attributes) -> Attributes {
    let mut out = attributes.clone();
    for name in SERVER_LINE_ATTRIBUTES {
        out.remove(name);
    }
    out
}

pub(crate) fn insert_node(tree: &mut Vec<Node>, parent: &[usize], index: usize, node: Node) {
    if let Some(siblings) = children_mut(tree, parent) {
        let index = index.min(siblings.len());
        siblings.insert(index, node);
    }
}

pub(crate) fn remove_node(tree: &mut Vec<Node>, path: &[usize]) -> Option<Node> {
    let siblings = children_mut(tree, parent(path))?;
    let index = last(path);
    (index < siblings.len()).then(|| siblings.remove(index))
}

fn inline_mut<'a>(tree: &'a mut [Node], path: &[usize]) -> Option<&'a mut Vec<Node>> {
    element_mut(tree, path).map(|element| &mut element.children)
}

/// Fixes the elements from `path` up after something inside was removed: empty lists, items
/// and quotes go, an item that lost its first paragraph gets an empty one, an empty page gets a
/// paragraph.
pub(crate) fn prune(tree: &mut Vec<Node>, path: &[usize]) {
    let mut path = path.to_vec();
    loop {
        if path.is_empty() {
            if tree.is_empty() {
                tree.push(empty(Kind::Paragraph));
            }
            return;
        }
        let Some(found) = element(tree, &path) else {
            return;
        };
        let container =
            is_item(&found.kind) || is_list(&found.kind) || found.kind == Kind::Blockquote;
        let starts_with_paragraph = matches!(
            found.children.first(),
            Some(Node::Element(first)) if first.kind == Kind::Paragraph
        );
        if container && found.children.is_empty() {
            remove_node(tree, &path);
        } else if is_item(&found.kind)
            && !starts_with_paragraph
            && let Some(item) = element_mut(tree, &path)
        {
            item.children.insert(0, empty(Kind::Paragraph));
        }
        path.pop();
    }
}

/// Removes everything between two text blocks in page order, so that `end` follows `start`;
/// returns `end`'s path after it.
fn remove_between(tree: &mut Vec<Node>, start: &[usize], end: &[usize]) -> Vec<usize> {
    let common = start.iter().zip(end).take_while(|(a, b)| a == b).count();
    let mut end = end.to_vec();
    if common >= start.len() || common >= end.len() {
        return end;
    }
    for level in common + 1..end.len() {
        let before = end[level];
        if let Some(siblings) = children_mut(tree, &end[..level]) {
            siblings.drain(..before.min(siblings.len()));
        }
        end[level] = 0;
    }
    if let Some(siblings) = children_mut(tree, &start[..common]) {
        let from = (start[common] + 1).min(siblings.len());
        let to = end[common].min(siblings.len()).max(from);
        siblings.drain(from..to);
    }
    end[common] = start[common] + 1;
    for level in common + 1..start.len() {
        if let Some(siblings) = children_mut(tree, &start[..level]) {
            siblings.truncate(start[level] + 1);
        }
    }
    end
}

/// Joins the text block at `end` from `end_offset` on into the one at `start`, which keeps its
/// type and its text up to `start_offset`; everything between them goes.
fn merge(
    tree: &mut Vec<Node>,
    start: &[usize],
    start_offset: usize,
    end: &[usize],
    end_offset: usize,
) {
    let end = remove_between(tree, start, end);
    let Some(tail) = inline_mut(tree, &end).map(|inline| {
        let (_, tail) = split_inline(std::mem::take(inline), end_offset);
        tail
    }) else {
        return;
    };
    // What follows the end block in its list item stays, after the start block.
    let item = parent(&end).to_vec();
    let mut rest = Vec::new();
    if last(&end) == 0
        && !item.is_empty()
        && kind(tree, &item).is_some_and(is_item)
        && let Some(siblings) = children_mut(tree, &item)
    {
        rest = siblings.drain(1..).collect();
    }
    remove_node(tree, &end);
    prune(tree, &item);
    let Some(target) = element_mut(tree, start) else {
        return;
    };
    let (head, _) = split_inline(std::mem::take(&mut target.children), start_offset);
    target.children = concat_inline(head, fit_inline(&target.kind, tail));
    if let Some(siblings) = children_mut(tree, parent(start)) {
        let at = last(start) + 1;
        siblings.splice(at..at, rest);
    }
}

/// Takes the selection out; returns where the caret goes.
fn delete_selection(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) -> Spot {
    let (start, end) = selection.ordered();
    let from = spot(blocks, start);
    if start.block == end.block {
        if let Some(inline) = inline_mut(tree, &from.path) {
            remove_inline(inline, start.offset, end.offset);
        }
        return from;
    }
    if !blocks[start.block].same_cell(&blocks[end.block]) {
        // Across table cells only the text goes; the table keeps its cells.
        for index in (start.block..=end.block).rev() {
            let block = &blocks[index];
            let from_offset = if index == start.block {
                start.offset
            } else {
                0
            };
            let to_offset = if index == end.block {
                end.offset
            } else {
                block.text.len()
            };
            if block.is_text()
                && let Some(inline) = inline_mut(tree, &block.path)
            {
                remove_inline(inline, from_offset, to_offset);
            }
        }
        return from;
    }
    let to = spot(blocks, end);
    merge(tree, &from.path, from.offset, &to.path, to.offset);
    from
}

/// The caret's spot, after taking the selection out.
pub(crate) fn caret_spot(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) -> Spot {
    caret(tree, blocks, selection)
}

fn caret(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) -> Spot {
    if selection.is_collapsed() {
        spot(blocks, selection.focus)
    } else {
        delete_selection(tree, blocks, selection)
    }
}

/// Types text, in place of the selection. `marks` are the formats it gets; by default those of
/// the text before. Returns the caret after it.
pub fn insert(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
    text: &str,
    marks: Option<Marks>,
) -> Option<Spot> {
    if !blocks.get(selection.focus.block)?.is_text() || text.is_empty() {
        return None;
    }
    let (start, _) = selection.ordered();
    let start_path = &blocks[start.block].path;
    let marks = marks.unwrap_or_else(|| {
        let inline = element(tree, start_path).map_or(&[][..], |e| &e.children);
        if selection.is_collapsed() {
            marks_at(inline, start.offset)
        } else {
            marks_at(inline, start.offset + 1)
        }
    });
    let at = caret(tree, blocks, selection);
    let target = element_mut(tree, &at.path)?;
    let piece = if target.kind == Kind::CodeBlock {
        text_piece(text, Marks::new())
    } else {
        prose_inline(text_piece(text, marks))
    };
    insert_inline(&mut target.children, at.offset, piece);
    Some(Spot::new(at.path, at.offset + text.len()))
}

/// Backspace (`forward` false) or Delete.
pub fn delete(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
    forward: bool,
    to: Option<usize>,
) -> Option<Placed> {
    if !selection.is_collapsed() {
        return Some(Placed::At(delete_selection(tree, blocks, selection)));
    }
    let focus = selection.focus;
    // A caret off the text (on a rule, as a page that starts with one opens) deletes nothing.
    let block = blocks.get(focus.block).filter(|block| block.is_text())?;
    let path = block.path.clone();
    if let Some(to) = to.filter(|to| *to != focus.offset) {
        let (from, until) = (to.min(focus.offset), to.max(focus.offset));
        remove_inline(inline_mut(tree, &path)?, from, until);
        return Some(Placed::At(Spot::new(path, from)));
    }
    let len = blocks[focus.block].text.len();
    if forward && focus.offset >= len {
        delete_at_end(tree, blocks, focus.block)
    } else if !forward && focus.offset == 0 {
        backspace_at_start(tree, blocks, focus.block)
    } else {
        None
    }
}

/// Whether `before` is the sibling right before `after`.
fn just_before(before: &[usize], after: &[usize]) -> bool {
    parent(before) == parent(after) && last(before) + 1 == last(after)
}

fn backspace_at_start(tree: &mut Vec<Node>, blocks: &[Block], index: usize) -> Option<Placed> {
    let block = &blocks[index];
    let path = block.path.clone();
    let own = kind(tree, &path)?.clone();
    let first = blocks.iter().position(Block::is_text) == Some(index);
    // An empty code block or heading, or one at the page's start, becomes a paragraph.
    if (own == Kind::CodeBlock && (block.text.is_empty() || first))
        || (own == Kind::Heading && block.text.is_empty() && first)
    {
        set_kind(tree, &path, &Kind::Paragraph, 1);
        return Some(Placed::Kept);
    }
    let up = parent(&path).to_vec();
    if !up.is_empty() {
        let container = kind(tree, &up)?.clone();
        // At the start of a list item: the item moves out one level.
        if is_item(&container) && last(&path) == 0 {
            lift_items(tree, parent(&up), last(&up), last(&up));
            return Some(Placed::Kept);
        }
        // In a quote: the block leaves it.
        if container == Kind::Blockquote {
            lift_out_of_quote(tree, &up, last(&path), last(&path));
            return Some(Placed::Kept);
        }
    }
    let before = blocks.get(index.checked_sub(1)?)?;
    // A cell's first block stays where it is, and so does the block after a table.
    if !before.same_cell(block) {
        return None;
    }
    if !before.is_text() {
        // A rule or embedded content right before it goes; a table stays.
        if just_before(&before.path, &path) && kind(tree, &before.path).is_some_and(is_atom) {
            remove_node(tree, &before.path);
            return Some(Placed::At(Spot::new(sibling(&path, last(&path) - 1), 0)));
        }
        return None;
    }
    // An empty block right before it goes, and this one keeps its type.
    let in_item = kind(tree, &up).is_some_and(is_item);
    if before.text.is_empty()
        && just_before(&before.path, &path)
        && !(in_item && last(&before.path) == 0 && own != Kind::Paragraph)
    {
        remove_node(tree, &before.path);
        return Some(Placed::At(Spot::new(sibling(&path, last(&path) - 1), 0)));
    }
    merge(tree, &before.path, before.text.len(), &path, 0);
    Some(Placed::At(Spot::new(
        before.path.clone(),
        before.text.len(),
    )))
}

fn delete_at_end(tree: &mut Vec<Node>, blocks: &[Block], index: usize) -> Option<Placed> {
    let block = &blocks[index];
    let path = block.path.clone();
    let after = blocks.get(index + 1)?;
    if !after.same_cell(block) {
        return None;
    }
    if !after.is_text() {
        if just_before(&path, &after.path) && kind(tree, &after.path).is_some_and(is_atom) {
            remove_node(tree, &after.path);
            return Some(Placed::At(Spot::new(path, block.text.len())));
        }
        return None;
    }
    // An empty block goes, and the next one keeps its type.
    let in_item = kind(tree, parent(&path)).is_some_and(is_item);
    let next_kind = kind(tree, &after.path)?.clone();
    if block.text.is_empty()
        && just_before(&path, &after.path)
        && !(in_item && last(&path) == 0 && next_kind != Kind::Paragraph)
    {
        remove_node(tree, &path);
        return Some(Placed::At(Spot::new(path, 0)));
    }
    merge(tree, &path, block.text.len(), &after.path, 0);
    Some(Placed::At(Spot::new(path, block.text.len())))
}

/// Return.
pub fn enter(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) -> Option<Placed> {
    if !blocks.get(selection.focus.block)?.is_text() {
        return None;
    }
    let at = caret(tree, blocks, selection);
    let target = element(tree, &at.path)?;
    let own = target.kind.clone();
    let text = plain(&target.children);
    let len = text.len();
    let up = parent(&at.path).to_vec();
    if own == Kind::CodeBlock {
        // A third Return at the end leaves the code block; otherwise it is a new line.
        if at.offset == len && text.ends_with("\n\n") {
            remove_inline(inline_mut(tree, &at.path)?, len - 2, len);
            return Some(Placed::At(paragraph_after(tree, &at.path)));
        }
        insert_inline(
            inline_mut(tree, &at.path)?,
            at.offset,
            text_piece("\n", Marks::new()),
        );
        return Some(Placed::At(Spot::new(at.path, at.offset + 1)));
    }
    let container = if up.is_empty() {
        None
    } else {
        kind(tree, &up).cloned()
    };
    if let Some(container) = container {
        if is_item(&container) {
            let count = element(tree, &up)?.children.len();
            // An empty item at its end leaves the list (one level).
            if len == 0 && last(&at.path) + 1 == count {
                lift_items(tree, parent(&up), last(&up), last(&up));
                return Some(Placed::Kept);
            }
            if own == Kind::Paragraph || at.offset == len {
                return Some(Placed::At(split_item(tree, &at)));
            }
        }
        // An empty block in a quote leaves it.
        if container == Kind::Blockquote && len == 0 {
            lift_out_of_quote(tree, &up, last(&at.path), last(&at.path));
            return Some(Placed::Kept);
        }
    }
    Some(Placed::At(split_block(tree, &at)))
}

/// A new empty paragraph after the block at `path`; returns its start.
fn paragraph_after(tree: &mut Vec<Node>, path: &[usize]) -> Spot {
    let at = last(path) + 1;
    insert_node(tree, parent(path), at, empty(Kind::Paragraph));
    Spot::new(sibling(path, at), 0)
}

fn split_block(tree: &mut Vec<Node>, at: &Spot) -> Spot {
    let Some(target) = element_mut(tree, &at.path) else {
        return at.clone();
    };
    let len = inline_len(&target.children);
    let attributes = split_attributes(&target.attributes);
    let index = last(&at.path);
    if at.offset == 0 && len > 0 {
        // An empty block above; this one stays as it is.
        let above = Element {
            kind: target.kind.clone(),
            attributes,
            children: Vec::new(),
        };
        insert_node(tree, parent(&at.path), index, Node::Element(above));
        return Spot::new(sibling(&at.path, index + 1), 0);
    }
    let (head, tail) = split_inline(std::mem::take(&mut target.children), at.offset);
    target.children = head;
    // At the end the new block is a paragraph; inside, it has the same type.
    let below = if at.offset >= len {
        Element::new(Kind::Paragraph)
    } else {
        Element {
            kind: target.kind.clone(),
            attributes,
            children: tail,
        }
    };
    insert_node(tree, parent(&at.path), index + 1, Node::Element(below));
    Spot::new(sibling(&at.path, index + 1), 0)
}

fn split_item(tree: &mut Vec<Node>, at: &Spot) -> Spot {
    let item_path = parent(&at.path).to_vec();
    let list_path = parent(&item_path).to_vec();
    let index = last(&item_path);
    let position = last(&at.path);
    let Some(item) = element(tree, &item_path) else {
        return at.clone();
    };
    let mut item_attributes = item.attributes.clone();
    let item_kind = item.kind.clone();
    if item_kind == Kind::TaskItem {
        item_attributes.insert("checked".to_owned(), Value::Bool(false));
    }
    let Some(target) = element_mut(tree, &at.path) else {
        return at.clone();
    };
    let len = inline_len(&target.children);
    if at.offset == 0 && len > 0 && position == 0 {
        // An empty item above; this one stays as it is.
        let above = Element {
            kind: item_kind,
            attributes: item_attributes,
            children: vec![empty(Kind::Paragraph)],
        };
        insert_node(tree, &list_path, index, Node::Element(above));
        return Spot::new(child(&sibling(&item_path, index + 1), 0), 0);
    }
    let attributes = split_attributes(&target.attributes);
    let (head, tail) = split_inline(std::mem::take(&mut target.children), at.offset);
    target.children = head;
    let first = if at.offset >= len {
        Element::new(Kind::Paragraph)
    } else {
        Element {
            kind: target.kind.clone(),
            attributes,
            children: tail,
        }
    };
    let mut moved = vec![Node::Element(first)];
    if let Some(item) = element_mut(tree, &item_path) {
        moved.extend(item.children.drain(position + 1..));
    }
    let below = Element {
        kind: item_kind,
        attributes: item_attributes,
        children: moved,
    };
    insert_node(tree, &list_path, index + 1, Node::Element(below));
    Spot::new(child(&sibling(&item_path, index + 1), 0), 0)
}

/// A line break; in a code block, a new paragraph after it.
pub fn hard_break(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) -> Option<Placed> {
    if !blocks.get(selection.focus.block)?.is_text() {
        return None;
    }
    let at = caret(tree, blocks, selection);
    if kind(tree, &at.path)? == &Kind::CodeBlock {
        return Some(Placed::At(paragraph_after(tree, &at.path)));
    }
    insert_inline(
        inline_mut(tree, &at.path)?,
        at.offset,
        vec![empty(Kind::HardBreak)],
    );
    Some(Placed::At(Spot::new(at.path, at.offset + 1)))
}

/// The nearest ancestor of `path` (not itself) that `test` accepts.
fn ancestor(tree: &[Node], path: &[usize], test: impl Fn(&Kind) -> bool) -> Option<Vec<usize>> {
    (1..path.len())
        .rev()
        .map(|len| &path[..len])
        .find(|prefix| kind(tree, prefix).is_some_and(&test))
        .map(<[usize]>::to_vec)
}

/// The items the selection covers: their list and the first and last item's index in it.
fn items(
    tree: &[Node],
    blocks: &[Block],
    selection: Selection,
) -> Option<(Vec<usize>, usize, usize)> {
    let (start, end) = selection.ordered();
    let item = ancestor(tree, &blocks[start.block].path, is_item)?;
    let list = parent(&item).to_vec();
    let first = last(&item);
    let end_path = &blocks[end.block].path;
    let mut final_index = first;
    if end_path.len() > list.len() && end_path.starts_with(&list) {
        final_index = end_path[list.len()].max(first);
    }
    Some((list, first, final_index))
}

/// Moves items `first..=final_index` of a list out one level: into the list around it, or out
/// of the list altogether, splitting it.
pub(crate) fn lift_items(
    tree: &mut Vec<Node>,
    list_path: &[usize],
    first: usize,
    final_index: usize,
) {
    let outer = parent(list_path).to_vec();
    let nested = !outer.is_empty() && kind(tree, &outer).is_some_and(is_item);
    if nested {
        let outer_list = parent(&outer).to_vec();
        let Some(target_item) = kind(tree, &outer_list).map(item_of) else {
            return;
        };
        let Some(list) = element_mut(tree, list_path) else {
            return;
        };
        let mut lifted: Vec<Node> = list.children.drain(first..=final_index).collect();
        // The items after them come along, inside the last one.
        let tail: Vec<Node> = list.children.drain(first..).collect();
        let (list_kind, list_attributes) = (list.kind.clone(), list.attributes.clone());
        let gone = list.children.is_empty();
        if !tail.is_empty()
            && let Some(Node::Element(last_item)) = lifted.last_mut()
        {
            match last_item.children.last_mut() {
                Some(Node::Element(inner)) if inner.kind == list_kind => {
                    inner.children.extend(tail)
                }
                _ => last_item.children.push(Node::Element(Element {
                    kind: list_kind,
                    attributes: list_attributes,
                    children: tail,
                })),
            }
        }
        for item in &mut lifted {
            convert_item(item, &target_item);
        }
        if gone {
            remove_node(tree, list_path);
        }
        if let Some(siblings) = children_mut(tree, &outer_list) {
            let at = last(&outer) + 1;
            siblings.splice(at..at, lifted);
        }
        return;
    }
    let index = last(list_path);
    let Some(Node::Element(list)) = remove_node(tree, list_path) else {
        return;
    };
    let Element {
        kind: list_kind,
        attributes,
        mut children,
    } = list;
    let after: Vec<Node> = children.drain(final_index + 1..).collect();
    let lifted: Vec<Node> = children.drain(first..).collect();
    let mut replacement = Vec::new();
    if !children.is_empty() {
        replacement.push(Node::Element(Element {
            kind: list_kind.clone(),
            attributes: attributes.clone(),
            children,
        }));
    }
    for item in lifted {
        if let Node::Element(item) = item {
            replacement.extend(item.children);
        }
    }
    if !after.is_empty() {
        replacement.push(Node::Element(Element {
            kind: list_kind,
            attributes,
            children: after,
        }));
    }
    if let Some(siblings) = children_mut(tree, parent(list_path)) {
        siblings.splice(index..index, replacement);
    }
}

/// Moves items into the item before them, as a list inside it. `false` when the first is the
/// list's first item.
fn sink_items(tree: &mut [Node], list_path: &[usize], first: usize, final_index: usize) -> bool {
    if first == 0 {
        return false;
    }
    let Some(list) = element_mut(tree, list_path) else {
        return false;
    };
    let list_kind = list.kind.clone();
    let moved: Vec<Node> = list.children.drain(first..=final_index).collect();
    let Some(Node::Element(previous)) = list.children.get_mut(first - 1) else {
        return false;
    };
    match previous.children.last_mut() {
        Some(Node::Element(inner)) if inner.kind == list_kind => inner.children.extend(moved),
        _ => {
            let mut inner = fresh(list_kind);
            inner.children = moved;
            previous.children.push(Node::Element(inner));
        }
    }
    true
}

fn convert_item(item: &mut Node, target: &Kind) {
    let Node::Element(item) = item else {
        return;
    };
    if item.kind == *target {
        return;
    }
    item.kind = target.clone();
    if *target == Kind::TaskItem {
        item.attributes
            .insert("checked".to_owned(), Value::Bool(false));
    } else {
        item.attributes.remove("checked");
    }
}

/// Moves children `first..=final_index` of a quote out of it, splitting it around them.
fn lift_out_of_quote(tree: &mut Vec<Node>, quote_path: &[usize], first: usize, final_index: usize) {
    let index = last(quote_path);
    let Some(Node::Element(quote)) = remove_node(tree, quote_path) else {
        return;
    };
    let Element {
        kind: quote_kind,
        attributes,
        mut children,
    } = quote;
    let after: Vec<Node> = children.drain(final_index + 1..).collect();
    let lifted: Vec<Node> = children.drain(first..).collect();
    let mut replacement = Vec::new();
    if !children.is_empty() {
        replacement.push(Node::Element(Element {
            kind: quote_kind.clone(),
            attributes: attributes.clone(),
            children,
        }));
    }
    replacement.extend(lifted);
    if !after.is_empty() {
        replacement.push(Node::Element(Element {
            kind: quote_kind,
            attributes,
            children: after,
        }));
    }
    if let Some(siblings) = children_mut(tree, parent(quote_path)) {
        siblings.splice(index..index, replacement);
    }
}

/// Tab (`deeper`) or Shift+Tab. `None` outside a list.
pub fn indent(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
    deeper: bool,
) -> Option<bool> {
    let (list, first, final_index) = items(tree, blocks, selection)?;
    if deeper {
        Some(sink_items(tree, &list, first, final_index))
    } else {
        lift_items(tree, &list, first, final_index);
        Some(true)
    }
}

/// Changes a text block's type, fitting its content: a code block holds plain text. `false`
/// when the content cannot be fitted.
pub(crate) fn set_kind(tree: &mut [Node], path: &[usize], target: &Kind, level: u8) -> bool {
    let Some(block) = element_mut(tree, path) else {
        return false;
    };
    if *target == Kind::CodeBlock && block.kind != Kind::CodeBlock {
        let Some(code) = code_inline(&block.children) else {
            return false;
        };
        block.children = code;
    } else if block.kind == Kind::CodeBlock && *target != Kind::CodeBlock {
        block.children = prose_inline(std::mem::take(&mut block.children));
    }
    if block.kind == Kind::Heading && *target != Kind::Heading {
        block.attributes.remove("level");
    }
    if block.kind == Kind::CodeBlock && *target != Kind::CodeBlock {
        block.attributes.remove("language");
    }
    block.kind = target.clone();
    if *target == Kind::Heading {
        block
            .attributes
            .insert("level".to_owned(), number(i64::from(level)));
    }
    true
}

fn selected_text_blocks(blocks: &[Block], selection: Selection) -> Vec<usize> {
    let (start, end) = selection.ordered();
    (start.block..=end.block.min(blocks.len().saturating_sub(1)))
        .filter(|index| blocks[*index].is_text())
        .collect()
}

/// Turns the selected text blocks into `target` (a paragraph, a heading of `level`, a code
/// block). A list item must start with a paragraph, so a block that starts one leaves the list
/// first, as in the web editor.
pub fn set_blocks(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
    target: &Kind,
    level: u8,
) {
    for index in selected_text_blocks(blocks, selection).into_iter().rev() {
        if *target != Kind::Paragraph {
            // Blocks keep their order on the screen through every move.
            loop {
                let path = crate::blocks::blocks(tree)[index].path.clone();
                let up = parent(&path);
                if up.is_empty() || last(&path) != 0 || !kind(tree, up).is_some_and(is_item) {
                    break;
                }
                lift_items(tree, parent(up), last(up), last(up));
            }
        }
        let path = crate::blocks::blocks(tree)[index].path.clone();
        set_kind(tree, &path, target, level);
    }
}

/// Toggles a heading of `level` on the selected blocks: off when they all are one.
pub fn toggle_heading(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection, level: u8) {
    let all = selected_text_blocks(blocks, selection)
        .iter()
        .all(|index| blocks[*index].shape == Shape::Heading(level));
    let target = if all { Kind::Paragraph } else { Kind::Heading };
    set_blocks(tree, blocks, selection, &target, level);
}

pub fn toggle_code(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) {
    let all = selected_text_blocks(blocks, selection)
        .iter()
        .all(|index| blocks[*index].shape == Shape::Code);
    let target = if all {
        Kind::Paragraph
    } else {
        Kind::CodeBlock
    };
    set_blocks(tree, blocks, selection, &target, 1);
}

/// The children of a common parent the selection runs over: the parent and the first and last
/// child's index.
fn sibling_range(blocks: &[Block], selection: Selection) -> (Vec<usize>, usize, usize) {
    let (start, end) = selection.ordered();
    let (from, to) = (&blocks[start.block].path, &blocks[end.block].path);
    let common = from.iter().zip(to).take_while(|(a, b)| a == b).count();
    if common >= from.len() || common >= to.len() {
        return (parent(from).to_vec(), last(from), last(from));
    }
    (from[..common].to_vec(), from[common], to[common])
}

/// Whether the selection stays in one table cell, or outside tables: a list or a quote cannot
/// take blocks of several cells.
fn in_one_cell(blocks: &[Block], selection: Selection) -> bool {
    let (start, end) = selection.ordered();
    blocks[start.block].same_cell(&blocks[end.block])
}

/// A text block as a list item's paragraph.
fn as_paragraph(node: Node) -> Node {
    let Node::Element(mut block) = node else {
        return node;
    };
    if block.kind != Kind::Paragraph {
        let path = [0];
        let mut holder = vec![Node::Element(block)];
        set_kind(&mut holder, &path, &Kind::Paragraph, 1);
        let Some(Node::Element(converted)) = holder.pop() else {
            return empty(Kind::Paragraph);
        };
        block = converted;
    }
    Node::Element(block)
}

/// Toggles a list of `list_kind` (bullet, numbered or to-do) on the selection: the items leave it
/// when they are in one; a list of another kind changes kind; other blocks become its items.
pub fn toggle_list(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection, list_kind: &Kind) {
    if !in_one_cell(blocks, selection) {
        return;
    }
    let (start, _) = selection.ordered();
    let start_path = blocks[start.block].path.clone();
    if let Some(list) = ancestor(tree, &start_path, is_list) {
        if kind(tree, &list) == Some(list_kind) {
            if let Some((list, first, final_index)) = items(tree, blocks, selection) {
                lift_items(tree, &list, first, final_index);
            }
        } else {
            convert_list(tree, &list, list_kind);
            join_lists(tree, &list);
        }
        return;
    }
    let (up, first, final_index) = sibling_range(blocks, selection);
    let Some(siblings) = children_mut(tree, &up) else {
        return;
    };
    let range: Vec<Node> = siblings
        .drain(first..=final_index.min(siblings.len() - 1))
        .collect();
    let mut replacement = Vec::new();
    let mut made = Vec::new();
    let mut group: Vec<Node> = Vec::new();
    let item_kind = item_of(list_kind);
    let flush = |group: &mut Vec<Node>, replacement: &mut Vec<Node>, made: &mut Vec<usize>| {
        if group.is_empty() {
            return;
        }
        let mut list = fresh(list_kind.clone());
        list.children = std::mem::take(group);
        made.push(first + replacement.len());
        replacement.push(Node::Element(list));
    };
    for node in range {
        let text = matches!(&node, Node::Element(block) if is_textblock(&block.kind));
        if text {
            let mut item = fresh(item_kind.clone());
            item.children = vec![as_paragraph(node)];
            group.push(Node::Element(item));
        } else {
            flush(&mut group, &mut replacement, &mut made);
            replacement.push(node);
        }
    }
    flush(&mut group, &mut replacement, &mut made);
    siblings.splice(first..first, replacement);
    for index in made.into_iter().rev() {
        join_lists(tree, &child(&up, index));
    }
}

fn convert_list(tree: &mut [Node], path: &[usize], target: &Kind) {
    let Some(list) = element_mut(tree, path) else {
        return;
    };
    if list.kind == Kind::OrderedList && *target != Kind::OrderedList {
        list.attributes.remove("start");
        list.attributes.remove("type");
    }
    if *target == Kind::OrderedList && list.kind != Kind::OrderedList {
        list.attributes.insert("start".to_owned(), number(1));
    }
    list.kind = target.clone();
    let item_kind = item_of(target);
    for item in &mut list.children {
        convert_item(item, &item_kind);
    }
}

/// Joins a list with the lists of the same kind right before and after it; returns its path.
pub(crate) fn join_lists(tree: &mut Vec<Node>, path: &[usize]) -> Vec<usize> {
    let Some(list_kind) = kind(tree, path).cloned() else {
        return path.to_vec();
    };
    let mut index = last(path);
    let Some(siblings) = children_mut(tree, parent(path)) else {
        return path.to_vec();
    };
    let same = |node: Option<&Node>| matches!(node, Some(Node::Element(e)) if e.kind == list_kind);
    if same(siblings.get(index + 1))
        && let Node::Element(next) = siblings.remove(index + 1)
        && let Some(Node::Element(current)) = siblings.get_mut(index)
    {
        current.children.extend(next.children);
    }
    if index > 0
        && same(siblings.get(index - 1))
        && let Node::Element(current) = siblings.remove(index)
        && let Some(Node::Element(previous)) = siblings.get_mut(index - 1)
    {
        previous.children.extend(current.children);
        index -= 1;
    }
    sibling(path, index)
}

/// Toggles a quote: the selected blocks leave the quote they are in, or go into a new one.
pub fn toggle_quote(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) {
    if !in_one_cell(blocks, selection) {
        return;
    }
    let (start, end) = selection.ordered();
    let start_path = blocks[start.block].path.clone();
    if let Some(quote) = ancestor(tree, &start_path, |kind| *kind == Kind::Blockquote) {
        let first = start_path[quote.len()];
        let end_path = &blocks[end.block].path;
        let final_index = if end_path.len() > quote.len() && end_path.starts_with(&quote) {
            end_path[quote.len()].max(first)
        } else {
            first
        };
        lift_out_of_quote(tree, &quote, first, final_index);
        return;
    }
    let (up, first, final_index) = sibling_range(blocks, selection);
    // A list item's first paragraph cannot be quoted.
    if first == 0 && !up.is_empty() && kind(tree, &up).is_some_and(is_item) {
        return;
    }
    let Some(siblings) = children_mut(tree, &up) else {
        return;
    };
    let range: Vec<Node> = siblings
        .drain(first..=final_index.min(siblings.len() - 1))
        .collect();
    siblings.insert(first, holding(Kind::Blockquote, range));
}

/// Ticks or unticks the to-do item block `index` starts.
pub fn toggle_task(tree: &mut [Node], blocks: &[Block], index: usize) -> bool {
    let Some(block) = blocks.get(index) else {
        return false;
    };
    let up = parent(&block.path);
    if up.is_empty() || last(&block.path) != 0 {
        return false;
    }
    let Some(item) = element_mut(tree, up).filter(|item| item.kind == Kind::TaskItem) else {
        return false;
    };
    let checked = item.checked();
    item.attributes
        .insert("checked".to_owned(), Value::Bool(!checked));
    true
}

/// Whether the text a mark goes on can take it: `code` keeps every other mark away.
fn takes(marks: &Marks, name: &str) -> bool {
    name == MarkKind::Code.name() || !marks.contains_key(MarkKind::Code.name())
}

/// Adds `name` to marks, or takes it away; code takes every other mark away.
pub(crate) fn switch_mark(marks: &mut Marks, name: &str, on: bool) {
    if !on {
        marks.remove(name);
    } else if name == MarkKind::Code.name() {
        marks.clear();
        marks.insert(name.to_owned(), plain_mark());
    } else if takes(marks, name) {
        marks.insert(name.to_owned(), plain_mark());
    }
}

/// Toggles a mark on the selected text: off when all of it has it. Code blocks take no marks.
pub fn toggle_mark(
    tree: &mut [Node],
    blocks: &[Block],
    selection: Selection,
    mark: &MarkKind,
) -> bool {
    let (start, end) = selection.ordered();
    let name = mark.name();
    let mut ranges = Vec::new();
    for index in selected_text_blocks(blocks, selection) {
        let block = &blocks[index];
        if block.shape == Shape::Code {
            continue;
        }
        let from = if index == start.block {
            start.offset
        } else {
            0
        };
        let to = if index == end.block {
            end.offset
        } else {
            block.text.len()
        };
        if from < to {
            ranges.push((block.path.clone(), from, to));
        }
    }
    let mut considered = Vec::new();
    for (path, from, to) in &ranges {
        let inline = children(tree, path).unwrap_or_default();
        considered.extend(
            runs_in(inline, *from, *to)
                .into_iter()
                .filter(|marks| takes(marks, name)),
        );
    }
    if considered.is_empty() {
        return false;
    }
    let on = !considered.iter().all(|marks| marks.contains_key(name));
    for (path, from, to) in ranges {
        if let Some(inline) = inline_mut(tree, &path) {
            update_marks(inline, from, to, |marks| switch_mark(marks, name, on));
        }
    }
    true
}

#[cfg(test)]
mod tests;
