//! Pasting blocks and setting links (`Y4`, T8.6.6).
//!
//! Pasted blocks go in at the caret as the web editor (ProseMirror) puts them: the first
//! paragraph joins the text before the caret and the last one the text after it; the blocks
//! between stand on their own. Into an empty paragraph they go in its place. A code block takes
//! only the text, and a table cell no table.

use crate::blocks::Block;
use crate::caret::Selection;
use crate::clip::{link_mark, link_of, safe_link, without_tables};
use crate::commands::{
    Placed, Spot, caret_spot, insert_node, parent, remove_node, split_attributes,
};
use crate::document::{Element, Kind, MarkKind, Marks, Node};
use crate::tree::{
    concat_inline, element, element_mut, fit_inline, inline_len, insert_inline, is_item,
    is_textblock, kind, plain, runs_in, split_inline, text_piece, update_marks,
};

fn with(path: &[usize], index: usize) -> Vec<usize> {
    let mut out = path.to_vec();
    out.push(index);
    out
}

/// The path of the last text block inside `node` (at `path`), and its length.
fn last_text(node: &Node, path: Vec<usize>) -> Option<(Vec<usize>, usize)> {
    let Node::Element(element) = node else {
        return None;
    };
    if is_textblock(&element.kind) {
        return Some((path, inline_len(&element.children)));
    }
    element
        .children
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, child)| last_text(child, with(&path, index)))
}

/// Pastes `fragment` at the caret, in place of the selection.
pub fn paste(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
    fragment: Vec<Node>,
) -> Option<Placed> {
    let focus = blocks.get(selection.focus.block)?;
    if !focus.is_text() || fragment.is_empty() {
        return None;
    }
    let (start, _) = selection.ordered();
    let in_cell = blocks[start.block].cell.is_some();
    let at = caret_spot(tree, blocks, selection);
    let target = element(tree, &at.path)?.clone();
    let fragment = if in_cell {
        without_tables(fragment)
    } else {
        fragment
    };
    let only_paragraph = fragment.len() == 1
        && matches!(&fragment[0], Node::Element(e) if e.kind == Kind::Paragraph);
    if target.kind == Kind::CodeBlock || only_paragraph {
        let inline = if target.kind == Kind::CodeBlock {
            let text: Vec<String> = fragment.iter().map(text_of).collect();
            text_piece(&text.join("\n"), Marks::new())
        } else {
            match fragment.into_iter().next() {
                Some(Node::Element(paragraph)) => fit_inline(&target.kind, paragraph.children),
                _ => Vec::new(),
            }
        };
        let len = inline_len(&inline);
        insert_inline(
            &mut element_mut(tree, &at.path)?.children,
            at.offset,
            inline,
        );
        return Some(Placed::At(Spot::new(at.path, at.offset + len)));
    }
    let up = parent(&at.path).to_vec();
    let index = *at.path.last()?;
    let first_of_item = index == 0 && !up.is_empty() && kind(tree, &up).is_some_and(is_item);
    let (head, tail) = split_inline(target.children.clone(), at.offset);
    // An empty paragraph is taken over by what is pasted.
    if head.is_empty() && tail.is_empty() && target.kind == Kind::Paragraph && !first_of_item {
        remove_node(tree, &at.path);
        let count = fragment.len();
        let last = fragment.last().cloned();
        for (offset, node) in fragment.into_iter().enumerate() {
            insert_node(tree, &up, index + offset, node);
        }
        let place = last
            .and_then(|node| last_text(&node, with(&up, index + count - 1)))
            .map_or(
                Placed::Index {
                    block: 0,
                    offset: 0,
                },
                |(path, len)| Placed::At(Spot::new(path, len)),
            );
        return Some(place);
    }
    let mut middle = fragment;
    // The first paragraph joins the text before the caret.
    let mut joined_head = head;
    if let Some(Node::Element(first)) = middle.first()
        && first.kind == Kind::Paragraph
    {
        let Node::Element(first) = middle.remove(0) else {
            return None;
        };
        joined_head = concat_inline(joined_head, fit_inline(&target.kind, first.children));
    }
    // The last paragraph joins the text after it.
    let mut tail_block = None;
    let mut caret_in_tail = 0;
    if let Some(Node::Element(last)) = middle.last()
        && last.kind == Kind::Paragraph
    {
        let Node::Element(last) = middle.pop()? else {
            return None;
        };
        caret_in_tail = inline_len(&last.children);
        tail_block = Some(Element {
            kind: Kind::Paragraph,
            attributes: Default::default(),
            children: concat_inline(last.children, tail),
        });
    } else if !tail.is_empty() {
        tail_block = Some(Element {
            kind: target.kind.clone(),
            attributes: split_attributes(&target.attributes),
            children: fit_inline(&target.kind, tail),
        });
    }
    element_mut(tree, &at.path)?.children = joined_head;
    let count = middle.len();
    let last_middle = middle.last().cloned();
    for (offset, node) in middle.into_iter().enumerate() {
        insert_node(tree, &up, index + 1 + offset, node);
    }
    if let Some(tail_block) = tail_block {
        let tail_index = index + 1 + count;
        insert_node(tree, &up, tail_index, Node::Element(tail_block));
        return Some(Placed::At(Spot::new(with(&up, tail_index), caret_in_tail)));
    }
    let place = match last_middle {
        Some(node) => last_text(&node, with(&up, index + count)),
        None => Some((
            at.path.clone(),
            inline_len(&element(tree, &at.path)?.children),
        )),
    };
    Some(place.map_or(Placed::Kept, |(path, len)| Placed::At(Spot::new(path, len))))
}

fn text_of(node: &Node) -> String {
    match node {
        Node::Element(element) if is_textblock(&element.kind) => plain(&element.children),
        Node::Element(element) => element
            .children
            .iter()
            .map(text_of)
            .collect::<Vec<_>>()
            .join("\n"),
        Node::Text(_) => String::new(),
    }
}

/// The link at a place: its address and the byte range it covers in the block.
#[must_use]
pub fn link_at(
    tree: &[Node],
    block: &Block,
    offset: usize,
) -> Option<(String, std::ops::Range<usize>)> {
    let inline = &element(tree, &block.path)?.children;
    // The runs with their ranges.
    let mut runs: Vec<(std::ops::Range<usize>, Option<String>)> = Vec::new();
    let mut position = 0;
    for node in inline {
        match node {
            Node::Text(text) => {
                for run in &text.runs {
                    let len = match &run.insert {
                        crate::document::Insert::Text(value) => value.len(),
                        crate::document::Insert::Embed(_) => crate::blocks::OBJECT.len_utf8(),
                    };
                    runs.push((position..position + len, link_of(&run.marks)));
                    position += len;
                }
            }
            Node::Element(element) => {
                let len = if element.kind == Kind::HardBreak {
                    1
                } else {
                    crate::blocks::OBJECT.len_utf8()
                };
                runs.push((position..position + len, None));
                position += len;
            }
        }
    }
    // The run the offset is in, or the one it ends.
    let found = runs
        .iter()
        .position(|(range, href)| href.is_some() && range.start < offset && offset < range.end)
        .or_else(|| {
            runs.iter().position(|(range, href)| {
                href.is_some() && range.start <= offset && offset <= range.end
            })
        })?;
    let href = runs[found].1.clone()?;
    let mut range = runs[found].0.clone();
    for (other, other_href) in runs[..found].iter().rev() {
        if other_href.as_deref() != Some(href.as_str()) || other.end != range.start {
            break;
        }
        range.start = other.start;
    }
    for (other, other_href) in &runs[found + 1..] {
        if other_href.as_deref() != Some(href.as_str()) || other.start != range.end {
            break;
        }
        range.end = other.end;
    }
    Some((href, range))
}

/// Puts a link to `href` on the selected text, or takes links away (`None`). With nothing
/// selected it changes the link at the caret, and a new link without text writes its address.
/// Only safe addresses are taken; `None` when the address is not one.
pub fn set_link(
    tree: &mut [Node],
    blocks: &[Block],
    selection: Selection,
    href: Option<&str>,
) -> Option<Placed> {
    let href = match href {
        Some(href) => Some(safe_link(href)?),
        None => None,
    };
    let (start, end) = selection.ordered();
    let mut ranges: Vec<(Vec<usize>, usize, usize)> = Vec::new();
    if selection.is_collapsed() {
        let block = blocks.get(start.block)?;
        if let Some((_, range)) = link_at(tree, block, start.offset) {
            ranges.push((block.path.clone(), range.start, range.end));
        } else if let Some(href) = &href {
            if block.shape == crate::blocks::Shape::Code || !block.is_text() {
                return None;
            }
            let mut marks =
                crate::tree::marks_at(&element(tree, &block.path)?.children, start.offset);
            marks.remove(MarkKind::Code.name());
            marks.insert(MarkKind::Link.name().to_owned(), link_mark(href));
            let inline = &mut element_mut(tree, &block.path)?.children;
            insert_inline(inline, start.offset, text_piece(href, marks));
            return Some(Placed::At(Spot::new(
                block.path.clone(),
                start.offset + href.len(),
            )));
        } else {
            return None;
        }
    } else {
        for (index, block) in blocks
            .iter()
            .enumerate()
            .take(end.block + 1)
            .skip(start.block)
        {
            if !block.is_text() || block.shape == crate::blocks::Shape::Code {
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
    }
    let mut changed = false;
    for (path, from, to) in ranges {
        let Some(inline) = element_mut(tree, &path).map(|e| &mut e.children) else {
            continue;
        };
        // Code text takes no other format.
        let coded = runs_in(inline, from, to)
            .iter()
            .all(|marks| marks.contains_key(MarkKind::Code.name()));
        if coded && href.is_some() {
            continue;
        }
        update_marks(inline, from, to, |marks| match &href {
            Some(href) if !marks.contains_key(MarkKind::Code.name()) => {
                marks.insert(MarkKind::Link.name().to_owned(), link_mark(href));
            }
            Some(_) => {}
            None => {
                marks.remove(MarkKind::Link.name());
            }
        });
        changed = true;
    }
    changed.then_some(Placed::Kept)
}

#[cfg(test)]
mod tests;
