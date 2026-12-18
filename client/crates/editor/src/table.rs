//! Table commands (`Y4`), as the web editor's toolbar has them: a new table, a row or a column
//! after the caret's, deleting the caret's row, column or the whole table, and Tab from cell to
//! cell. A table cannot be made inside a table.
//!
//! The tree they leave follows the web editor's schema (TipTap's tables): a table holds rows, a
//! row holds cells, a cell holds blocks, and none of them is empty. A new table has a header
//! row, as the web editor makes it, and its cells carry the attributes TipTap writes for them.

use crate::blocks::{Block, Cell, span};
use crate::caret::{Point, Selection};
use crate::commands::{Placed, Spot, insert_node, number, parent, prune, remove_node};
use crate::document::{Element, Kind, Node};
use crate::tree::{element, element_mut, empty, holding, inline_len};

/// The size of a new table, as the web editor makes it.
pub const NEW_ROWS: usize = 3;
pub const NEW_COLUMNS: usize = 3;

/// An empty cell, header or not, with the attributes TipTap writes for a new one.
fn new_cell(header: bool) -> Node {
    let mut cell = Element::new(if header {
        Kind::TableHeader
    } else {
        Kind::TableCell
    });
    cell.attributes.insert("colspan".to_owned(), number(1));
    cell.attributes.insert("rowspan".to_owned(), number(1));
    cell.children = vec![empty(Kind::Paragraph)];
    Node::Element(cell)
}

fn new_row(columns: usize, header: bool) -> Node {
    holding(
        Kind::TableRow,
        (0..columns).map(|_| new_cell(header)).collect(),
    )
}

fn with(path: &[usize], more: &[usize]) -> Vec<usize> {
    let mut out = path.to_vec();
    out.extend_from_slice(more);
    out
}

/// The cell the caret is in.
fn caret_cell(blocks: &[Block], selection: Selection) -> Option<&Cell> {
    blocks.get(selection.focus.block)?.cell.as_ref()
}

/// Puts a new table at the caret, in place of the selection; the caret goes into its first
/// cell. Inside a table it does nothing (`Y4`).
pub fn insert_table(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
) -> Option<Placed> {
    let (start, end) = selection.ordered();
    let focus = blocks.get(selection.focus.block)?;
    if !focus.is_text() || blocks[start.block].cell.is_some() || blocks[end.block].cell.is_some() {
        return None;
    }
    let at = crate::commands::caret_spot(tree, blocks, selection);
    let target = element(tree, &at.path)?;
    let len = inline_len(&target.children);
    let up = parent(&at.path).to_vec();
    let index = *at.path.last()?;
    // A list item has to start with a paragraph; the table goes after it there.
    let item_start = index == 0
        && !up.is_empty()
        && crate::tree::kind(tree, &up).is_some_and(crate::tree::is_item);
    let rows = (0..NEW_ROWS)
        .map(|row| new_row(NEW_COLUMNS, row == 0))
        .collect();
    let table = holding(Kind::Table, rows);
    let place = if len == 0 && target.kind == Kind::Paragraph && !item_start {
        remove_node(tree, &at.path);
        index
    } else if at.offset == 0 && !item_start {
        index
    } else if at.offset >= len {
        index + 1
    } else {
        // In the middle of the text the block splits around the table.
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
    insert_node(tree, &up, place, table);
    // A table at the end gets a paragraph after it, so the caret can get past it.
    let count = crate::tree::children(tree, &up).map_or(0, <[Node]>::len);
    if place + 1 == count {
        insert_node(tree, &up, place + 1, empty(Kind::Paragraph));
    }
    Some(Placed::At(Spot::new(with(&up, &[place, 0, 0]), 0)))
}

/// The cells of a row with the first column each covers.
fn row_cells(row: &Element) -> Vec<(usize, u16, u16)> {
    let mut column = 0_u16;
    let mut out = Vec::new();
    for (index, node) in row.children.iter().enumerate() {
        if let Node::Element(cell) = node {
            let span = span(cell);
            out.push((index, column, span));
            column = column.saturating_add(span);
        }
    }
    out
}

/// A new row after the caret's, with an empty cell for every column; the caret goes into its
/// first cell.
pub fn add_row(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) -> Option<Placed> {
    let cell = caret_cell(blocks, selection)?.clone();
    let table = element(tree, &cell.table)?;
    let columns = usize::from(crate::blocks::columns(table));
    insert_node(tree, &cell.table, cell.row + 1, new_row(columns, false));
    Some(Placed::At(Spot::new(
        with(&cell.table, &[cell.row + 1, 0]),
        0,
    )))
}

/// A new column after the caret's; a cell that spans past the caret's column grows instead.
pub fn add_column(tree: &mut [Node], blocks: &[Block], selection: Selection) -> Option<Placed> {
    let cell = caret_cell(blocks, selection)?.clone();
    let after = cell.column.saturating_add(cell.span).saturating_sub(1);
    let table = element_mut(tree, &cell.table)?;
    for node in &mut table.children {
        let Node::Element(row) = node else {
            continue;
        };
        let cells = row_cells(row);
        let covering = cells
            .iter()
            .find(|(_, column, span)| *column <= after && after < column + span);
        match covering {
            Some(&(index, column, span)) if column + span - 1 > after => {
                if let Some(Node::Element(wide)) = row.children.get_mut(index) {
                    wide.attributes
                        .insert("colspan".to_owned(), number(i64::from(span) + 1));
                }
            }
            Some(&(index, ..)) => {
                let header =
                    matches!(&row.children[index], Node::Element(e) if e.kind == Kind::TableHeader);
                row.children.insert(index + 1, new_cell(header));
            }
            // A short row gets its cell at its end.
            None => row.children.push(new_cell(false)),
        }
    }
    Some(Placed::Kept)
}

/// Deletes the caret's row; the last row takes the table with it.
pub fn delete_row(tree: &mut Vec<Node>, blocks: &[Block], selection: Selection) -> Option<Placed> {
    let cell = caret_cell(blocks, selection)?.clone();
    let rows = element(tree, &cell.table)?
        .children
        .iter()
        .filter(|node| matches!(node, Node::Element(_)))
        .count();
    if rows <= 1 {
        return delete_table(tree, blocks, selection);
    }
    remove_node(tree, &with(&cell.table, &[cell.row]));
    let row = cell.row.min(rows - 2);
    Some(Placed::At(Spot::new(
        cell_path(tree, &cell.table, row, cell.column)?,
        0,
    )))
}

/// Deletes the caret's column: its cells go, and a cell that spans over it narrows. The last
/// column takes the table with it.
pub fn delete_column(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
) -> Option<Placed> {
    let cell = caret_cell(blocks, selection)?.clone();
    let table = element_mut(tree, &cell.table)?;
    for node in &mut table.children {
        let Node::Element(row) = node else {
            continue;
        };
        let cells = row_cells(row);
        let covering = cells
            .iter()
            .find(|(_, column, span)| *column <= cell.column && cell.column < column + span);
        match covering {
            Some(&(index, _, span)) if span > 1 => {
                if let Some(Node::Element(wide)) = row.children.get_mut(index) {
                    wide.attributes
                        .insert("colspan".to_owned(), number(i64::from(span) - 1));
                }
            }
            Some(&(index, ..)) => {
                row.children.remove(index);
            }
            None => {}
        }
    }
    table.children.retain(|node| match node {
        Node::Element(row) => row
            .children
            .iter()
            .any(|cell| matches!(cell, Node::Element(_))),
        Node::Text(_) => false,
    });
    if table.children.is_empty() {
        return delete_table(tree, blocks, selection);
    }
    let row = cell.row.min(table.children.len() - 1);
    Some(Placed::At(Spot::new(
        cell_path(tree, &cell.table, row, cell.column.saturating_sub(1))?,
        0,
    )))
}

/// The path of the cell of `row` that covers `column`, or the row's last cell.
fn cell_path(tree: &[Node], table: &[usize], row: usize, column: u16) -> Option<Vec<usize>> {
    let Node::Element(found) = element(tree, table)?.children.get(row)? else {
        return None;
    };
    let cells = row_cells(found);
    let index = cells
        .iter()
        .find(|(_, start, span)| *start <= column && column < start + span)
        .or(cells.last())
        .map(|(index, ..)| *index)?;
    Some(with(table, &[row, index]))
}

/// Deletes the caret's table; the caret goes to the block after it.
pub fn delete_table(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
) -> Option<Placed> {
    let cell = caret_cell(blocks, selection)?.clone();
    let first = blocks
        .iter()
        .position(|block| block.cell.as_ref().is_some_and(|c| c.table == cell.table))?;
    remove_node(tree, &cell.table);
    prune(tree, parent(&cell.table));
    Some(Placed::Index {
        block: first,
        offset: 0,
    })
}

/// What Tab does in a table.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Selects the text of another cell.
    Select(Selection),
    /// The page changed (a row was added at the table's end); the caret goes there.
    Changed(Placed),
    /// Nothing happens: Shift+Tab in the first cell.
    Stay,
}

/// Tab (`forward`) or Shift+Tab in a table: the text of the next or the previous cell gets
/// selected, as in the web editor. Tab in the last cell adds a row. `None` outside tables.
pub fn step(
    tree: &mut Vec<Node>,
    blocks: &[Block],
    selection: Selection,
    forward: bool,
) -> Option<Step> {
    let focus = selection.focus.block;
    let cell = caret_cell(blocks, selection)?.clone();
    let in_table = |index: usize| {
        blocks[index]
            .cell
            .as_ref()
            .is_some_and(|other| other.table == cell.table && !other.same(&cell))
    };
    let next = if forward {
        (focus + 1..blocks.len())
            .take_while(|index| blocks[*index].cell.is_some())
            .find(|index| in_table(*index) && blocks[*index].is_text())
    } else {
        (0..focus)
            .rev()
            .take_while(|index| blocks[*index].cell.is_some())
            .find(|index| in_table(*index) && blocks[*index].is_text())
    };
    let Some(next) = next else {
        if !forward {
            return Some(Step::Stay);
        }
        return Some(add_row(tree, blocks, selection).map_or(Step::Stay, Step::Changed));
    };
    let target = blocks[next].cell.clone()?;
    let mine = |index: &usize| {
        blocks[*index]
            .cell
            .as_ref()
            .is_some_and(|other| other.same(&target))
            && blocks[*index].is_text()
    };
    let first = (0..=next)
        .rev()
        .take_while(|i| blocks[*i].cell.is_some())
        .filter(mine)
        .last()?;
    let last = (next..blocks.len())
        .take_while(|i| blocks[*i].cell.is_some())
        .filter(mine)
        .last()?;
    Some(Step::Select(Selection::new(
        Point::new(first, 0),
        Point::new(last, blocks[last].text.len()),
    )))
}

#[cfg(test)]
mod tests;
