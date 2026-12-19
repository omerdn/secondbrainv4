//! A page being edited: its Yjs document, the tree read from it, and the history.
//!
//! Every command changes a copy of the tree ([`commands`](crate::commands)); the difference is
//! written into the document in one transaction marked as this editor's ([`sync`](crate::sync)).
//! Undo and redo are the document's (`yrs::UndoManager`), so they take back only this person's
//! own changes: what others wrote meanwhile stays (ARCHITECTURE §9.1). Changes within half a
//! second of each other are one step, as in the web editor (`y-prosemirror`), and every step
//! remembers the selection before it.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use yrs::sync::time::{Clock, SystemClock};
use yrs::undo::{Options, UndoManager};
use yrs::{Origin, Transact};

use crate::blocks::{Block, blocks};
use crate::caret::{Point, Selection};
use crate::commands::{self, Command, Placed, Spot};
use crate::document::{Kind, MarkKind, Marks, Node, Page, Unreadable};
use crate::rules;
use crate::table::{self, Step};
use crate::tree::{element, empty, marks_at};

/// The origin of this editor's transactions; only these are undone.
const ORIGIN: &str = "client-editor";
/// What mends a page that edits made at once left broken: sent like an edit, never undone.
const MENDING: &str = "client-editor-mending";

/// Changes closer together than this are one undo step.
const GROUP_MILLIS: u64 = 500;

/// What a command did.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// It is not for the editor (the key goes on to the window).
    Pass,
    /// It was taken, and nothing changed on the page.
    Stay,
    /// The page changed: its blocks now, and the selection.
    Changed {
        blocks: Vec<Block>,
        selection: Selection,
    },
    /// Only the selection moved (Tab in a table).
    Selected(Selection),
}

/// What a step remembers: the selection before it.
#[derive(Clone, Copy, Debug, Default)]
struct Before(Option<Selection>);

/// Text typed just now that a shortcut turned into something else; Backspace puts it back.
struct Typed {
    tree: Vec<Node>,
    selection: Selection,
}

pub struct Editor {
    history: UndoManager<Before>,
    page: Page,
    tree: Vec<Node>,
    /// The selection a new step remembers, and the one an undone step had.
    before: Rc<Cell<Option<Selection>>>,
    restored: Rc<Cell<Option<Selection>>>,
    /// Marks for the next text typed, when a format was switched with nothing selected.
    stored: Option<Marks>,
    typed: Option<Typed>,
}

impl std::fmt::Debug for Editor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Editor").finish_non_exhaustive()
    }
}

impl Editor {
    /// Edits `page`.
    #[must_use]
    pub fn new(page: Page) -> Self {
        Self::with_clock(page, Arc::new(SystemClock))
    }

    /// Edits `page`; `clock` tells which changes are one undo step.
    #[must_use]
    pub fn with_clock(page: Page, clock: Arc<dyn Clock>) -> Self {
        let mut history = UndoManager::with_options(Options {
            capture_timeout_millis: GROUP_MILLIS,
            timestamp: clock,
            ..Options::default()
        });
        history.expand_scope(page.doc(), page.root());
        history.include_origin(ORIGIN);
        let before = Rc::new(Cell::new(None));
        let restored = Rc::new(Cell::new(None));
        let saved = before.clone();
        history.observe_item_added(ORIGIN, move |_, event| {
            *event.meta_mut() = Before(saved.get());
        });
        let popped = restored.clone();
        history.observe_item_popped(ORIGIN, move |_, event| {
            popped.set(event.meta().0);
        });
        let tree = page.read();
        Self {
            history,
            page,
            tree,
            before,
            restored,
            stored: None,
            typed: None,
        }
    }

    #[must_use]
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// The page tree.
    #[must_use]
    pub fn tree(&self) -> &[Node] {
        &self.tree
    }

    /// The blocks to show. An empty page shows one empty paragraph to type in; it is written
    /// only when something is typed.
    #[must_use]
    pub fn blocks(&self) -> Vec<Block> {
        if self.tree.is_empty() {
            return blocks(&[empty(Kind::Paragraph)]);
        }
        blocks(&self.tree)
    }

    /// The format at `selection`, for the toolbar.
    #[must_use]
    pub fn format(&self, blocks: &[Block], selection: Selection) -> crate::format::Format {
        crate::format::format(&self.tree, blocks, selection, self.stored.as_ref())
    }

    /// Whether there are own changes to undo or redo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// The caret moved by itself: a format switched for the next text and a shortcut's undo
    /// no longer apply.
    pub fn moved(&mut self) {
        self.stored = None;
        self.typed = None;
    }

    /// Takes in a change made elsewhere (`/collab`). It is not undone by this editor.
    ///
    /// # Errors
    /// When the bytes are not a Yjs update.
    pub fn receive(&mut self, update: &[u8]) -> Result<Vec<Block>, Unreadable> {
        self.page.apply(update)?;
        self.tree = self.page.read();
        self.mend();
        self.typed = None;
        Ok(self.blocks())
    }

    /// Two people taking out a list's items at once leave a list with none, which the schema
    /// does not allow. The web editor (y-prosemirror) deletes such a node when it reads it; so
    /// does this one, and the deletion goes out like an edit. Others doing the same at once is
    /// harmless: a node is deleted once.
    fn mend(&mut self) {
        if !has_empty_list(&self.tree) {
            return;
        }
        let mut mended = self.tree.clone();
        drop_empty_lists(&mut mended);
        {
            let mut txn = self.page.doc().transact_mut_with(Origin::from(MENDING));
            crate::sync::write_children(&mut txn, self.page.root(), &self.tree, &mended);
        }
        self.tree = self.page.read();
    }

    /// Runs a command on `blocks` (what [`blocks`](Self::blocks) gave) with `selection`.
    pub fn run(&mut self, blocks: &[Block], selection: Selection, command: Command) -> Outcome {
        if blocks.is_empty() {
            return Outcome::Pass;
        }
        let typed = self.typed.take();
        let stored = self.stored.take();
        let mut tree = self.tree.clone();
        if tree.is_empty() {
            tree.push(empty(Kind::Paragraph));
        }
        let placed = match command {
            Command::Undo => return self.history_step(selection, true),
            Command::Redo => return self.history_step(selection, false),
            Command::Insert(text) => return self.insert(tree, blocks, selection, &text, stored),
            Command::Delete { forward, to } => {
                // Right after a shortcut, Backspace puts back what was typed.
                if let Some(typed) = typed.filter(|_| !forward && selection.is_collapsed()) {
                    return self.commit(typed.tree, selection, |_| typed.selection);
                }
                commands::delete(&mut tree, blocks, selection, forward, to)
            }
            Command::Enter => commands::enter(&mut tree, blocks, selection),
            Command::HardBreak => commands::hard_break(&mut tree, blocks, selection),
            Command::Indent | Command::Outdent => {
                let forward = command == Command::Indent;
                // In a table Tab goes from cell to cell, unless the caret is in a list there.
                if !list_in_cell(&tree, blocks, selection) {
                    match table::step(&mut tree, blocks, selection, forward) {
                        Some(Step::Select(moved)) => {
                            self.typed = None;
                            return Outcome::Selected(moved);
                        }
                        Some(Step::Changed(placed)) => Some(placed),
                        Some(Step::Stay) => return Outcome::Stay,
                        None => match commands::indent(&mut tree, blocks, selection, forward) {
                            None => return Outcome::Pass,
                            Some(_) => Some(Placed::Kept),
                        },
                    }
                } else {
                    commands::indent(&mut tree, blocks, selection, forward).map(|_| Placed::Kept)
                }
            }
            Command::Mark(mark) => {
                if selection.is_collapsed() {
                    self.stored = self.switched(blocks, selection, stored, &mark);
                    return Outcome::Stay;
                }
                commands::toggle_mark(&mut tree, blocks, selection, &mark).then_some(Placed::Kept)
            }
            Command::Paragraph => {
                commands::set_blocks(&mut tree, blocks, selection, &Kind::Paragraph, 1);
                Some(Placed::Kept)
            }
            Command::Heading(level) => {
                commands::toggle_heading(&mut tree, blocks, selection, level.clamp(1, 6));
                Some(Placed::Kept)
            }
            Command::Code => {
                commands::toggle_code(&mut tree, blocks, selection);
                Some(Placed::Kept)
            }
            Command::List(kind) => {
                commands::toggle_list(&mut tree, blocks, selection, &kind);
                Some(Placed::Kept)
            }
            Command::Quote => {
                commands::toggle_quote(&mut tree, blocks, selection);
                Some(Placed::Kept)
            }
            Command::Task(index) => {
                commands::toggle_task(&mut tree, blocks, index).then_some(Placed::Kept)
            }
            Command::Table => table::insert_table(&mut tree, blocks, selection),
            Command::AddRow => table::add_row(&mut tree, blocks, selection),
            Command::AddColumn => table::add_column(&mut tree, blocks, selection),
            Command::DeleteRow => table::delete_row(&mut tree, blocks, selection),
            Command::DeleteColumn => table::delete_column(&mut tree, blocks, selection),
            Command::DeleteTable => table::delete_table(&mut tree, blocks, selection),
            Command::Card(card) => crate::cards::insert_card(&mut tree, blocks, selection, card),
            Command::Paste(fragment) => crate::paste::paste(&mut tree, blocks, selection, fragment),
            Command::Link(href) => {
                crate::paste::set_link(&mut tree, blocks, selection, href.as_deref())
            }
        };
        let Some(placed) = placed else {
            return Outcome::Stay;
        };
        self.commit(tree, selection, |new| place(new, &placed, selection))
    }

    /// The marks for the next text after switching `mark` with nothing selected.
    fn switched(
        &self,
        blocks: &[Block],
        selection: Selection,
        stored: Option<Marks>,
        mark: &MarkKind,
    ) -> Option<Marks> {
        let block = &blocks[selection.focus.block];
        if !block.is_text() || block.shape == crate::blocks::Shape::Code {
            return stored;
        }
        let mut marks = stored.unwrap_or_else(|| {
            element(&self.tree, &block.path)
                .map(|block| marks_at(&block.children, selection.focus.offset))
                .unwrap_or_default()
        });
        let on = !marks.contains_key(mark.name());
        commands::switch_mark(&mut marks, mark.name(), on);
        Some(marks)
    }

    fn insert(
        &mut self,
        mut tree: Vec<Node>,
        blocks: &[Block],
        selection: Selection,
        text: &str,
        stored: Option<Marks>,
    ) -> Outcome {
        let Some(at) = commands::insert(&mut tree, blocks, selection, text, stored) else {
            return Outcome::Stay;
        };
        if text.chars().count() == 1 {
            let typed_blocks = crate::blocks::blocks(&tree);
            let index = find(&typed_blocks, &at).block;
            let typed_selection = Selection::caret(Point::new(index, at.offset));
            let mut ruled = tree.clone();
            if let Some(fired) = rules::apply(&mut ruled, &at.path, at.offset, index) {
                let outcome = self.commit(ruled, selection, |new| {
                    place(new, &fired.placed, typed_selection)
                });
                self.typed = Some(Typed {
                    tree,
                    selection: typed_selection,
                });
                if let (Some(mark), Outcome::Changed { blocks, selection }) =
                    (&fired.mark, &outcome)
                {
                    let block = &blocks[selection.focus.block];
                    let mut marks = element(&self.tree, &block.path)
                        .map(|block| marks_at(&block.children, selection.focus.offset))
                        .unwrap_or_default();
                    marks.remove(mark);
                    self.stored = Some(marks);
                }
                return outcome;
            }
        }
        let placed = Placed::At(at);
        self.commit(tree, selection, |new| place(new, &placed, selection))
    }

    /// Writes `tree` into the document as one change made with `selection`; `place` finds the
    /// selection after it on the new blocks.
    fn commit(
        &mut self,
        tree: Vec<Node>,
        selection: Selection,
        place: impl FnOnce(&[Block]) -> Selection,
    ) -> Outcome {
        if tree == self.tree {
            return Outcome::Stay;
        }
        self.before.set(Some(selection));
        {
            let mut txn = self.page.doc().transact_mut_with(Origin::from(ORIGIN));
            crate::sync::write_children(&mut txn, self.page.root(), &self.tree, &tree);
        }
        self.tree = self.page.read();
        // What the document holds now is exactly what the command made.
        #[cfg(test)]
        assert_eq!(
            crate::sync::joined(&self.tree),
            crate::sync::joined(&tree),
            "the document differs from the command's tree"
        );
        let blocks = self.blocks();
        let selection = place(&blocks);
        Outcome::Changed { blocks, selection }
    }

    fn history_step(&mut self, selection: Selection, undo: bool) -> Outcome {
        self.before.set(Some(selection));
        self.restored.set(None);
        let done = if undo {
            self.history.undo_blocking()
        } else {
            self.history.redo_blocking()
        };
        if !done {
            return Outcome::Stay;
        }
        self.tree = self.page.read();
        let blocks = self.blocks();
        let selection = clamp(&blocks, self.restored.get().unwrap_or(selection));
        Outcome::Changed { blocks, selection }
    }
}

/// Whether the caret is in a list inside a table cell, where Tab moves list items.
fn list_in_cell(tree: &[Node], blocks: &[Block], selection: Selection) -> bool {
    let Some(block) = blocks.get(selection.focus.block) else {
        return false;
    };
    let Some(cell) = &block.cell else {
        return false;
    };
    (cell.table.len() + 3..block.path.len())
        .any(|len| crate::tree::kind(tree, &block.path[..len]).is_some_and(crate::tree::is_item))
}

/// The point a spot names on these blocks.
fn find(blocks: &[Block], spot: &Spot) -> Point {
    match blocks.binary_search_by(|block| block.path.cmp(&spot.path)) {
        Ok(index) => Point::new(
            index,
            blocks[index]
                .text
                .floor_char_boundary(spot.offset.min(blocks[index].text.len())),
        ),
        Err(index) => clamp_point(blocks, Point::new(index, 0)),
    }
}

fn place(blocks: &[Block], placed: &Placed, before: Selection) -> Selection {
    match placed {
        Placed::At(spot) => Selection::caret(find(blocks, spot)),
        Placed::Kept => clamp(blocks, before),
        Placed::Index { block, offset } => {
            Selection::caret(clamp_point(blocks, Point::new(*block, *offset)))
        }
    }
}

fn has_empty_list(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) => {
            (crate::tree::is_list(&element.kind) && element.children.is_empty())
                || has_empty_list(&element.children)
        }
        Node::Text(_) => false,
    })
}

fn drop_empty_lists(nodes: &mut Vec<Node>) {
    nodes.retain(|node| {
        !matches!(node, Node::Element(element)
            if crate::tree::is_list(&element.kind) && element.children.is_empty())
    });
    for node in nodes {
        if let Node::Element(element) = node {
            drop_empty_lists(&mut element.children);
        }
    }
}

pub(crate) fn clamp(blocks: &[Block], selection: Selection) -> Selection {
    let anchor = clamp_point(blocks, selection.anchor);
    let focus = clamp_point(blocks, selection.focus);
    Selection::new(anchor, focus)
}

/// The nearest place the caret can stand: in a text block, on a character's edge.
fn clamp_point(blocks: &[Block], point: Point) -> Point {
    if blocks.is_empty() {
        return Point::default();
    }
    let index = point.block.min(blocks.len() - 1);
    let index = (index..blocks.len())
        .chain((0..index).rev())
        .find(|index| blocks[*index].is_text())
        .unwrap_or(index);
    let text = &blocks[index].text;
    let offset = if index == point.block.min(blocks.len() - 1) {
        text.floor_char_boundary(point.offset.min(text.len()))
    } else {
        0
    };
    Point::new(index, offset)
}

#[cfg(test)]
mod tests;
