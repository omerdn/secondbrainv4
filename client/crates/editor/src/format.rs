//! The format at the caret, for the toolbar to show as selected (`Y4`): the text formats of the
//! selection or of what is typed next, the block's type, and the list, quote or table it is in.

use crate::blocks::{Block, Shape};
use crate::caret::Selection;
use crate::clip::link_of;
use crate::document::{Kind, MarkKind, Marks};
use crate::paste::link_at;
use crate::tree::{element, is_list, kind, marks_at, runs_in};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Format {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    /// The address of the link at the caret or over all of the selection.
    pub link: Option<String>,
    /// The heading's level; 0 when it is not a heading.
    pub heading: u8,
    pub code_block: bool,
    /// The list the caret is in, the nearest one.
    pub list: Option<Kind>,
    pub quote: bool,
    pub table: bool,
}

/// The format at `selection`. `stored` are the formats switched for the next text typed.
#[must_use]
pub fn format(
    tree: &[crate::document::Node],
    blocks: &[Block],
    selection: Selection,
    stored: Option<&Marks>,
) -> Format {
    let Some(block) = blocks.get(selection.focus.block) else {
        return Format::default();
    };
    let mut out = Format {
        heading: match block.shape {
            Shape::Heading(level) => level,
            _ => 0,
        },
        code_block: block.shape == Shape::Code,
        quote: block.quoted,
        table: block.cell.is_some(),
        ..Format::default()
    };
    // The nearest list, not one around the table the caret's cell is in.
    let floor = block.cell.as_ref().map_or(1, |cell| cell.table.len() + 3);
    out.list = (floor..block.path.len()).rev().find_map(|len| {
        kind(tree, &block.path[..len])
            .filter(|kind| is_list(kind))
            .cloned()
    });
    let runs: Vec<Marks> = if selection.is_collapsed() {
        let marks = stored.cloned().unwrap_or_else(|| {
            element(tree, &block.path)
                .map(|block| marks_at(&block.children, selection.focus.offset))
                .unwrap_or_default()
        });
        out.link = link_at(tree, block, selection.focus.offset).map(|(href, _)| href);
        vec![marks]
    } else {
        let (start, end) = selection.ordered();
        let mut runs = Vec::new();
        for (index, block) in blocks
            .iter()
            .enumerate()
            .take(end.block + 1)
            .skip(start.block)
        {
            if !block.is_text() {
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
            if let Some(element) = element(tree, &block.path)
                && from < to
            {
                runs.extend(runs_in(&element.children, from, to));
            }
        }
        let links: Vec<Option<String>> = runs.iter().map(link_of).collect();
        if let Some(Some(first)) = links.first()
            && links
                .iter()
                .all(|link| link.as_deref() == Some(first.as_str()))
        {
            out.link = Some(first.clone());
        }
        runs
    };
    let all = |mark: MarkKind| {
        !runs.is_empty() && runs.iter().all(|marks| marks.contains_key(mark.name()))
    };
    out.bold = all(MarkKind::Bold);
    out.italic = all(MarkKind::Italic);
    out.underline = all(MarkKind::Underline);
    out.strike = all(MarkKind::Strike);
    out.code = all(MarkKind::Code);
    out
}

#[cfg(test)]
mod tests;
