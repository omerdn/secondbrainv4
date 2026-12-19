//! Writes the difference between two page trees into the Yjs document, as small as it can be:
//! nodes that did not change are left alone, a changed text gets only its changed letters, and
//! a format change formats the text in place. So what others type at the same time elsewhere,
//! even in the same paragraph, is kept (ADR-0005).
//!
//! Children are matched from both ends; the ones left in the middle are matched pairwise from
//! the start while they are of the same type, and the rest are removed or written anew.

use std::borrow::Cow;
use std::sync::Arc;

use yrs::types::Attrs;
use yrs::{Any, Text as _, TransactionMut, Xml, XmlFragment, XmlOut, XmlTextRef};

use crate::document::{Attributes, Insert, Marks, Node, Text, write_at};

/// A child as the difference sees it. Consecutive texts are one: two people typing into an empty
/// block at once each make a text of their own, and the editor reads them as one.
struct Child<'a> {
    node: Cow<'a, Node>,
    /// How many children of the document it stands for.
    count: u32,
    /// The length of each of its texts, in the document's units.
    units: Vec<u32>,
}

fn children(nodes: &[Node]) -> Vec<Child<'_>> {
    let mut out: Vec<Child<'_>> = Vec::with_capacity(nodes.len());
    let mut index = 0;
    while index < nodes.len() {
        let Node::Text(first) = &nodes[index] else {
            out.push(Child {
                node: Cow::Borrowed(&nodes[index]),
                count: 1,
                units: Vec::new(),
            });
            index += 1;
            continue;
        };
        let mut end = index + 1;
        while matches!(nodes.get(end), Some(Node::Text(_))) {
            end += 1;
        }
        let texts: Vec<&Text> = nodes[index..end]
            .iter()
            .filter_map(|node| match node {
                Node::Text(text) => Some(text),
                Node::Element(_) => None,
            })
            .collect();
        let units = texts.iter().map(|text| text_units(text)).collect();
        let node = if texts.len() == 1 {
            Cow::Borrowed(&nodes[index])
        } else {
            Cow::Owned(Node::Text(Text {
                runs: texts.iter().flat_map(|text| text.runs.clone()).collect(),
                attributes: first.attributes.clone(),
            }))
        };
        out.push(Child {
            node,
            count: (end - index) as u32,
            units,
        });
        index = end;
    }
    out
}

/// The tree with consecutive texts, and runs with the same marks, joined: what the editor shows.
#[cfg(test)]
pub(crate) fn joined(tree: &[Node]) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::with_capacity(tree.len());
    for node in tree {
        match (out.last_mut(), node) {
            (Some(Node::Text(before)), Node::Text(text)) => before.runs.extend(text.runs.clone()),
            (_, Node::Element(element)) => out.push(Node::Element(crate::document::Element {
                kind: element.kind.clone(),
                attributes: element.attributes.clone(),
                children: joined(&element.children),
            })),
            (_, Node::Text(text)) => out.push(Node::Text(text.clone())),
        }
    }
    for node in &mut out {
        if let Node::Text(text) = node {
            let mut runs: Vec<crate::document::Run> = Vec::new();
            for run in std::mem::take(&mut text.runs) {
                match (runs.last_mut(), &run.insert) {
                    (Some(last), Insert::Text(more)) if last.marks == run.marks => {
                        if let Insert::Text(value) = &mut last.insert {
                            value.push_str(more);
                        } else {
                            runs.push(run);
                        }
                    }
                    _ => runs.push(run),
                }
            }
            text.runs = runs;
        }
    }
    out
}

fn text_units(text: &Text) -> u32 {
    pieces(text).iter().map(|(piece, _)| piece.units()).sum()
}

/// Writes `new` where `old` is, both the children of `parent`.
pub(crate) fn write_children(
    txn: &mut TransactionMut<'_>,
    parent: &impl XmlFragment,
    old: &[Node],
    new: &[Node],
) {
    let old = children(old);
    let new = children(new);
    let prefix = old
        .iter()
        .zip(&new)
        .take_while(|(a, b)| a.node == b.node)
        .count();
    let most = old.len().min(new.len()) - prefix;
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(most)
        .take_while(|(a, b)| a.node == b.node)
        .count();
    let old_middle = &old[prefix..old.len() - suffix];
    let new_middle = &new[prefix..new.len() - suffix];
    let mut index: u32 = old[..prefix].iter().map(|child| child.count).sum();
    let mut paired = 0;
    while paired < old_middle.len()
        && paired < new_middle.len()
        && same_type(&old_middle[paired].node, &new_middle[paired].node)
    {
        update(
            txn,
            parent,
            index,
            &old_middle[paired],
            &new_middle[paired].node,
        );
        index += old_middle[paired].count;
        paired += 1;
    }
    let removed: u32 = old_middle[paired..].iter().map(|child| child.count).sum();
    if removed > 0 {
        parent.remove_range(txn, index, removed);
    }
    for child in &new_middle[paired..] {
        write_at(txn, parent, index, &child.node);
        index += 1;
    }
}

fn same_type(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Text(_), Node::Text(_)) => true,
        (Node::Element(a), Node::Element(b)) => a.kind == b.kind,
        _ => false,
    }
}

fn update(
    txn: &mut TransactionMut<'_>,
    parent: &impl XmlFragment,
    index: u32,
    old: &Child<'_>,
    new: &Node,
) {
    match (old.node.as_ref(), new) {
        (Node::Element(old), Node::Element(new)) => {
            if let Some(XmlOut::Element(element)) = parent.get(txn, index) {
                write_attributes(txn, &element, &old.attributes, &new.attributes);
                write_children(txn, &element, &old.children, &new.children);
            }
        }
        (Node::Text(old_text), Node::Text(new)) => {
            let texts: Vec<XmlTextRef> = (index..index + old.count)
                .filter_map(|at| match parent.get(txn, at) {
                    Some(XmlOut::Text(text)) => Some(text),
                    _ => None,
                })
                .collect();
            let Some(first) = texts.first() else {
                return;
            };
            if texts.len() != old.units.len() {
                return;
            }
            write_attributes(txn, first, &old_text.attributes, &new.attributes);
            let mut target = Segments {
                texts,
                units: old.units.clone(),
            };
            write_text(txn, &mut target, old_text, new);
        }
        _ => {}
    }
}

/// The texts a text of the editor is written into, one after the other.
struct Segments {
    texts: Vec<XmlTextRef>,
    units: Vec<u32>,
}

impl Segments {
    /// The text that holds `index`, and where in it. At the border of two, an insertion goes at
    /// the end of the first and anything else starts in the second.
    fn locate(&self, index: u32, inserting: bool) -> (usize, u32) {
        let mut start = 0;
        for (at, units) in self.units.iter().enumerate() {
            let end = start + units;
            if index < end || (inserting && index == end) {
                return (at, index - start);
            }
            start = end;
        }
        let last = self.units.len() - 1;
        (last, self.units[last])
    }

    /// Runs `apply` on each text's share of `length` units from `index`.
    fn span(&self, index: u32, length: u32, mut apply: impl FnMut(usize, u32, u32)) {
        let (mut at, mut offset) = self.locate(index, false);
        let mut left = length;
        while left > 0 && at < self.units.len() {
            let take = left.min(self.units[at] - offset);
            if take > 0 {
                apply(at, offset, take);
                left -= take;
            }
            at += 1;
            offset = 0;
        }
    }

    fn remove(&mut self, txn: &mut TransactionMut<'_>, index: u32, length: u32) {
        let mut cuts = Vec::new();
        self.span(index, length, |at, offset, take| {
            cuts.push((at, offset, take))
        });
        for (at, offset, take) in cuts {
            self.texts[at].remove_range(txn, offset, take);
            self.units[at] -= take;
        }
    }

    fn format(&self, txn: &mut TransactionMut<'_>, index: u32, length: u32, marks: &Attrs) {
        let mut parts = Vec::new();
        self.span(index, length, |at, offset, take| {
            parts.push((at, offset, take))
        });
        for (at, offset, take) in parts {
            self.texts[at].format(txn, offset, take, marks.clone());
        }
    }

    fn insert(&mut self, txn: &mut TransactionMut<'_>, index: u32, chunk: &str, marks: Attrs) {
        let (at, offset) = self.locate(index, true);
        self.texts[at].insert_with_attributes(txn, offset, chunk, marks);
        self.units[at] += chunk.encode_utf16().count() as u32;
    }

    fn embed(&mut self, txn: &mut TransactionMut<'_>, index: u32, value: Any, marks: Attrs) {
        let (at, offset) = self.locate(index, true);
        self.texts[at].insert_embed_with_attributes(txn, offset, value, marks);
        self.units[at] += 1;
    }
}

fn write_attributes(
    txn: &mut TransactionMut<'_>,
    node: &impl Xml,
    old: &Attributes,
    new: &Attributes,
) {
    for (name, value) in new {
        if old.get(name) != Some(value) {
            node.insert_attribute(txn, name.as_str(), value.clone());
        }
    }
    for name in old.keys() {
        if !new.contains_key(name) {
            node.remove_attribute(txn, &name.as_str());
        }
    }
}

/// One character, or one embedded value, with its marks.
#[derive(PartialEq)]
enum Piece<'a> {
    Char(char),
    Embed(&'a Any),
}

impl Piece<'_> {
    fn units(&self) -> u32 {
        match self {
            Self::Char(character) => character.len_utf16() as u32,
            Self::Embed(_) => 1,
        }
    }
}

fn pieces(text: &Text) -> Vec<(Piece<'_>, &Marks)> {
    let mut out = Vec::new();
    for run in &text.runs {
        match &run.insert {
            Insert::Text(value) => out.extend(value.chars().map(|c| (Piece::Char(c), &run.marks))),
            Insert::Embed(value) => out.push((Piece::Embed(value), &run.marks)),
        }
    }
    out
}

fn attrs(marks: &Marks, old: Option<&Marks>) -> Attrs {
    let mut out: Attrs = marks
        .iter()
        .map(|(name, value)| (Arc::from(name.as_str()), value.clone()))
        .collect();
    if let Some(old) = old {
        for name in old.keys() {
            if !marks.contains_key(name) {
                out.insert(Arc::from(name.as_str()), Any::Null);
            }
        }
    }
    out
}

fn write_text(txn: &mut TransactionMut<'_>, target: &mut Segments, old: &Text, new: &Text) {
    let old = pieces(old);
    let new = pieces(new);
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let most = old.len().min(new.len()) - prefix;
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(most)
        .take_while(|(a, b)| a == b)
        .count();
    let old_middle = &old[prefix..old.len() - suffix];
    let new_middle = &new[prefix..new.len() - suffix];
    let mut index: u32 = old[..prefix].iter().map(|(piece, _)| piece.units()).sum();
    let same_letters = old_middle.len() == new_middle.len()
        && old_middle
            .iter()
            .zip(new_middle)
            .all(|((a, _), (b, _))| a == b);
    if same_letters {
        // Only the marks changed: format in place.
        let mut position = 0;
        while position < new_middle.len() {
            let (old_marks, new_marks) = (old_middle[position].1, new_middle[position].1);
            let mut end = position;
            let mut units = 0;
            while end < new_middle.len()
                && old_middle[end].1 == old_marks
                && new_middle[end].1 == new_marks
            {
                units += new_middle[end].0.units();
                end += 1;
            }
            if old_marks != new_marks {
                target.format(txn, index, units, &attrs(new_marks, Some(old_marks)));
            }
            index += units;
            position = end;
        }
        return;
    }
    let removed: u32 = old_middle.iter().map(|(piece, _)| piece.units()).sum();
    if removed > 0 {
        target.remove(txn, index, removed);
    }
    let mut position = 0;
    while position < new_middle.len() {
        let marks = new_middle[position].1;
        if let (Piece::Embed(value), _) = &new_middle[position] {
            target.embed(txn, index, (*value).clone(), attrs(marks, None));
            index += 1;
            position += 1;
            continue;
        }
        let mut chunk = String::new();
        while let Some((Piece::Char(character), piece_marks)) = new_middle.get(position)
            && *piece_marks == marks
        {
            chunk.push(*character);
            position += 1;
        }
        let units = chunk.encode_utf16().count() as u32;
        target.insert(txn, index, &chunk, attrs(marks, None));
        index += units;
    }
}
