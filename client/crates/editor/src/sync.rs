//! Writes the difference between two page trees into the Yjs document, as small as it can be:
//! nodes that did not change are left alone, a changed text gets only its changed letters, and
//! a format change formats the text in place. So what others type at the same time elsewhere,
//! even in the same paragraph, is kept (ADR-0005).
//!
//! Children are matched from both ends; the ones left in the middle are matched pairwise from
//! the start while they are of the same type, and the rest are removed or written anew.

use std::sync::Arc;

use yrs::types::Attrs;
use yrs::{Any, Text as _, TransactionMut, Xml, XmlFragment, XmlOut, XmlTextRef};

use crate::document::{Attributes, Insert, Marks, Node, Text, write_at};

/// Writes `new` where `old` is, both the children of `parent`.
pub(crate) fn write_children(
    txn: &mut TransactionMut<'_>,
    parent: &impl XmlFragment,
    old: &[Node],
    new: &[Node],
) {
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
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
    let mut index = prefix as u32;
    let mut paired = 0;
    while paired < old_middle.len()
        && paired < new_middle.len()
        && same_type(&old_middle[paired], &new_middle[paired])
    {
        if let Some(child) = parent.get(txn, index) {
            update(txn, child, &old_middle[paired], &new_middle[paired]);
        }
        index += 1;
        paired += 1;
    }
    let removed = (old_middle.len() - paired) as u32;
    if removed > 0 {
        parent.remove_range(txn, index, removed);
    }
    for node in &new_middle[paired..] {
        write_at(txn, parent, index, node);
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

fn update(txn: &mut TransactionMut<'_>, child: XmlOut, old: &Node, new: &Node) {
    match (child, old, new) {
        (XmlOut::Element(element), Node::Element(old), Node::Element(new)) => {
            write_attributes(txn, &element, &old.attributes, &new.attributes);
            write_children(txn, &element, &old.children, &new.children);
        }
        (XmlOut::Text(text), Node::Text(old), Node::Text(new)) => {
            write_attributes(txn, &text, &old.attributes, &new.attributes);
            write_text(txn, &text, old, new);
        }
        _ => {}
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

fn write_text(txn: &mut TransactionMut<'_>, target: &XmlTextRef, old: &Text, new: &Text) {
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
                target.format(txn, index, units, attrs(new_marks, Some(old_marks)));
            }
            index += units;
            position = end;
        }
        return;
    }
    let removed: u32 = old_middle.iter().map(|(piece, _)| piece.units()).sum();
    if removed > 0 {
        target.remove_range(txn, index, removed);
    }
    let mut position = 0;
    while position < new_middle.len() {
        let marks = new_middle[position].1;
        if let (Piece::Embed(value), _) = &new_middle[position] {
            target.insert_embed_with_attributes(txn, index, (*value).clone(), attrs(marks, None));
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
        target.insert_with_attributes(txn, index, &chunk, attrs(marks, None));
        index += units;
    }
}
