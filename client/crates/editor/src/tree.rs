//! Finding nodes in the page tree by path, and editing a text block's inline content.
//!
//! A path is the child indices from the page root to a node, as [`Block::path`](crate::blocks::Block)
//! gives it. Offsets into a text block's content are byte offsets of the block's text as
//! [`blocks`](crate::blocks) builds it: a line break is one byte (`\n`), any other inline node or
//! embedded value is [`OBJECT`] (three bytes).

use std::sync::Arc;

use crate::blocks::OBJECT;
use crate::document::{Element, Insert, Kind, Marks, Node, Run, Text, Value};

const OBJECT_LEN: usize = OBJECT.len_utf8();

/// The node at `path`.
#[must_use]
pub fn node<'a>(tree: &'a [Node], path: &[usize]) -> Option<&'a Node> {
    let (first, rest) = path.split_first()?;
    let mut node = tree.get(*first)?;
    for index in rest {
        let Node::Element(element) = node else {
            return None;
        };
        node = element.children.get(*index)?;
    }
    Some(node)
}

/// The element at `path`.
#[must_use]
pub fn element<'a>(tree: &'a [Node], path: &[usize]) -> Option<&'a Element> {
    match node(tree, path)? {
        Node::Element(element) => Some(element),
        Node::Text(_) => None,
    }
}

pub fn element_mut<'a>(tree: &'a mut [Node], path: &[usize]) -> Option<&'a mut Element> {
    let (first, rest) = path.split_first()?;
    let mut element = match tree.get_mut(*first)? {
        Node::Element(element) => element,
        Node::Text(_) => return None,
    };
    for index in rest {
        element = match element.children.get_mut(*index)? {
            Node::Element(element) => element,
            Node::Text(_) => return None,
        };
    }
    Some(element)
}

/// The children of the element at `parent`; the page's top level for an empty path.
#[must_use]
pub fn children<'a>(tree: &'a [Node], parent: &[usize]) -> Option<&'a [Node]> {
    if parent.is_empty() {
        return Some(tree);
    }
    element(tree, parent).map(|element| element.children.as_slice())
}

pub fn children_mut<'a>(tree: &'a mut Vec<Node>, parent: &[usize]) -> Option<&'a mut Vec<Node>> {
    if parent.is_empty() {
        return Some(tree);
    }
    element_mut(tree, parent).map(|element| &mut element.children)
}

/// The kind of the element at `path`.
#[must_use]
pub fn kind<'a>(tree: &'a [Node], path: &[usize]) -> Option<&'a Kind> {
    element(tree, path).map(|element| &element.kind)
}

/// A paragraph, a heading or a code block: an element whose children are inline.
#[must_use]
pub fn is_textblock(kind: &Kind) -> bool {
    matches!(kind, Kind::Paragraph | Kind::Heading | Kind::CodeBlock)
}

#[must_use]
pub fn is_list(kind: &Kind) -> bool {
    matches!(kind, Kind::BulletList | Kind::OrderedList | Kind::TaskList)
}

#[must_use]
pub fn is_item(kind: &Kind) -> bool {
    matches!(kind, Kind::ListItem | Kind::TaskItem)
}

/// The item type a list holds.
#[must_use]
pub fn item_of(list: &Kind) -> Kind {
    if *list == Kind::TaskList {
        Kind::TaskItem
    } else {
        Kind::ListItem
    }
}

/// An empty element.
#[must_use]
pub fn empty(kind: Kind) -> Node {
    Node::Element(Element::new(kind))
}

/// An element holding `children`.
#[must_use]
pub fn holding(kind: Kind, children: Vec<Node>) -> Node {
    Node::Element(Element {
        children,
        ..Element::new(kind)
    })
}

/// The value a mark without attributes has, as the web editor writes it (an empty map).
#[must_use]
pub fn plain_mark() -> Value {
    Value::Map(Arc::default())
}

fn run_len(run: &Run) -> usize {
    match &run.insert {
        Insert::Text(text) => text.len(),
        Insert::Embed(_) => OBJECT_LEN,
    }
}

fn element_len(element: &Element) -> usize {
    if element.kind == Kind::HardBreak {
        1
    } else {
        OBJECT_LEN
    }
}

/// The length of inline content in bytes of its text.
#[must_use]
pub fn inline_len(children: &[Node]) -> usize {
    children
        .iter()
        .map(|node| match node {
            Node::Text(text) => text.runs.iter().map(run_len).sum(),
            Node::Element(element) => element_len(element),
        })
        .sum()
}

/// The text of inline content, as [`blocks`](crate::blocks) builds it.
#[must_use]
pub fn plain(children: &[Node]) -> String {
    let mut out = String::new();
    for node in children {
        match node {
            Node::Text(text) => {
                for run in &text.runs {
                    match &run.insert {
                        Insert::Text(value) => out.push_str(value),
                        Insert::Embed(_) => out.push(OBJECT),
                    }
                }
            }
            Node::Element(element) if element.kind == Kind::HardBreak => out.push('\n'),
            Node::Element(_) => out.push(OBJECT),
        }
    }
    out
}

/// Splits inline content at a byte offset. An inline node the offset falls inside goes right.
#[must_use]
pub fn split_inline(children: Vec<Node>, at: usize) -> (Vec<Node>, Vec<Node>) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut position = 0;
    for node in children {
        match node {
            Node::Element(element) => {
                let len = element_len(&element);
                if position + len <= at {
                    left.push(Node::Element(element));
                } else {
                    right.push(Node::Element(element));
                }
                position += len;
            }
            Node::Text(text) => {
                let (mut before, mut after) = (Vec::new(), Vec::new());
                for run in text.runs {
                    let len = run_len(&run);
                    if position + len <= at {
                        before.push(run);
                    } else if position >= at {
                        after.push(run);
                    } else if let Insert::Text(value) = &run.insert {
                        let cut = value.floor_char_boundary(at - position);
                        before.push(Run {
                            insert: Insert::Text(value[..cut].to_owned()),
                            marks: run.marks.clone(),
                        });
                        after.push(Run {
                            insert: Insert::Text(value[cut..].to_owned()),
                            marks: run.marks,
                        });
                    } else {
                        after.push(run);
                    }
                    position += len;
                }
                if !before.is_empty() {
                    left.push(Node::Text(Text {
                        runs: before,
                        attributes: text.attributes.clone(),
                    }));
                }
                if !after.is_empty() {
                    right.push(Node::Text(Text {
                        runs: after,
                        attributes: text.attributes,
                    }));
                }
            }
        }
    }
    tidy(&mut left);
    tidy(&mut right);
    (left, right)
}

/// Inline content followed by more; touching texts become one.
#[must_use]
pub fn concat_inline(mut first: Vec<Node>, second: Vec<Node>) -> Vec<Node> {
    first.extend(second);
    tidy(&mut first);
    first
}

/// Puts `piece` into inline content at `at`.
pub fn insert_inline(children: &mut Vec<Node>, at: usize, piece: Vec<Node>) {
    let (left, right) = split_inline(std::mem::take(children), at);
    *children = concat_inline(concat_inline(left, piece), right);
}

/// Takes a byte range out of inline content and returns it.
pub fn remove_inline(children: &mut Vec<Node>, start: usize, end: usize) -> Vec<Node> {
    let (left, rest) = split_inline(std::mem::take(children), start);
    let (middle, right) = split_inline(rest, end.saturating_sub(start));
    *children = concat_inline(left, right);
    middle
}

/// Text with marks, as inline content.
#[must_use]
pub fn text_piece(value: &str, marks: Marks) -> Vec<Node> {
    if value.is_empty() {
        return Vec::new();
    }
    vec![Node::Text(Text {
        runs: vec![Run {
            insert: Insert::Text(value.to_owned()),
            marks,
        }],
        ..Text::default()
    })]
}

/// The marks text typed at `at` takes: those of the character before, or at a block's start
/// those of the character after.
#[must_use]
pub fn marks_at(children: &[Node], at: usize) -> Marks {
    let mut position = 0;
    let mut after = None;
    for node in children {
        match node {
            Node::Text(text) => {
                for run in &text.runs {
                    let len = run_len(run);
                    if position < at && at <= position + len {
                        return run.marks.clone();
                    }
                    if position >= at && after.is_none() {
                        after = Some(&run.marks);
                    }
                    position += len;
                }
            }
            Node::Element(element) => {
                let len = element_len(element);
                if position < at && at <= position + len {
                    return Marks::new();
                }
                position += len;
            }
        }
    }
    if at == 0 {
        after.cloned().unwrap_or_default()
    } else {
        Marks::new()
    }
}

/// Changes the marks of every run in a byte range.
pub fn update_marks(
    children: &mut Vec<Node>,
    start: usize,
    end: usize,
    change: impl Fn(&mut Marks),
) {
    let (left, rest) = split_inline(std::mem::take(children), start);
    let (mut middle, right) = split_inline(rest, end.saturating_sub(start));
    for node in &mut middle {
        if let Node::Text(text) = node {
            for run in &mut text.runs {
                change(&mut run.marks);
            }
        }
    }
    *children = concat_inline(concat_inline(left, middle), right);
}

/// The marks of every run in a byte range.
pub fn runs_in(children: &[Node], start: usize, end: usize) -> Vec<Marks> {
    let (_, rest) = split_inline(children.to_vec(), start);
    let (middle, _) = split_inline(rest, end.saturating_sub(start));
    middle
        .iter()
        .filter_map(|node| match node {
            Node::Text(text) => Some(text.runs.iter().map(|run| run.marks.clone())),
            Node::Element(_) => None,
        })
        .flatten()
        .collect()
}

/// Inline content as a code block holds it: plain text, line breaks as `\n`. `None` when it
/// holds something that is not text, which a code block cannot.
#[must_use]
pub fn code_inline(children: &[Node]) -> Option<Vec<Node>> {
    let mut value = String::new();
    let mut attributes = None;
    for node in children {
        match node {
            Node::Text(text) => {
                attributes.get_or_insert_with(|| text.attributes.clone());
                for run in &text.runs {
                    match &run.insert {
                        Insert::Text(chunk) => value.push_str(chunk),
                        Insert::Embed(_) => return None,
                    }
                }
            }
            Node::Element(element) if element.kind == Kind::HardBreak => value.push('\n'),
            Node::Element(_) => return None,
        }
    }
    if value.is_empty() {
        return Some(Vec::new());
    }
    Some(vec![Node::Text(Text {
        runs: vec![Run::text(&value)],
        attributes: attributes.unwrap_or_default(),
    })])
}

/// Inline content as prose holds it: a `\n` in the text becomes a line break.
#[must_use]
pub fn prose_inline(children: Vec<Node>) -> Vec<Node> {
    if !children.iter().any(|node| matches!(node, Node::Text(text) if text.runs.iter().any(|run| matches!(&run.insert, Insert::Text(value) if value.contains('\n'))))) {
        return children;
    }
    let mut out = Vec::new();
    for node in children {
        let Node::Text(text) = node else {
            out.push(node);
            continue;
        };
        let mut runs = Vec::new();
        for run in text.runs {
            let Insert::Text(value) = &run.insert else {
                runs.push(run);
                continue;
            };
            for (index, line) in value.split('\n').enumerate() {
                if index > 0 {
                    if !runs.is_empty() {
                        out.push(Node::Text(Text {
                            runs: std::mem::take(&mut runs),
                            attributes: text.attributes.clone(),
                        }));
                    }
                    out.push(empty(Kind::HardBreak));
                }
                if !line.is_empty() {
                    runs.push(Run {
                        insert: Insert::Text(line.to_owned()),
                        marks: run.marks.clone(),
                    });
                }
            }
        }
        if !runs.is_empty() {
            out.push(Node::Text(Text {
                runs,
                attributes: text.attributes,
            }));
        }
    }
    tidy(&mut out);
    out
}

/// Inline content fitted to a block of `kind`: plain text in a code block, line breaks as
/// nodes elsewhere.
#[must_use]
pub fn fit_inline(kind: &Kind, children: Vec<Node>) -> Vec<Node> {
    if *kind == Kind::CodeBlock {
        code_inline(&children).unwrap_or(children)
    } else {
        prose_inline(children)
    }
}

/// Joins touching texts and runs with the same marks; drops empty ones.
pub fn tidy(children: &mut Vec<Node>) {
    let mut out: Vec<Node> = Vec::with_capacity(children.len());
    for node in children.drain(..) {
        match node {
            Node::Text(mut text) => {
                text.runs
                    .retain(|run| !matches!(&run.insert, Insert::Text(value) if value.is_empty()));
                if text.runs.is_empty() {
                    continue;
                }
                if let Some(Node::Text(last)) = out.last_mut() {
                    last.runs.extend(text.runs);
                } else {
                    out.push(Node::Text(text));
                }
            }
            element => out.push(element),
        }
    }
    for node in &mut out {
        if let Node::Text(text) = node {
            merge_runs(&mut text.runs);
        }
    }
    *children = out;
}

fn merge_runs(runs: &mut Vec<Run>) {
    let mut out: Vec<Run> = Vec::with_capacity(runs.len());
    for run in runs.drain(..) {
        if let (Some(last), Insert::Text(value)) = (out.last_mut(), &run.insert)
            && last.marks == run.marks
            && let Insert::Text(before) = &mut last.insert
        {
            before.push_str(value);
            continue;
        }
        out.push(run);
    }
    *runs = out;
}

#[cfg(test)]
mod tests;
