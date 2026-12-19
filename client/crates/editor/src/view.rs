//! Connects a page to `PageEditor` in a window (`ui/slint/editor/page.slint`).
//!
//! Only the blocks in sight are handed to Slint (ADR-0034): when the view scrolls, the pieces of
//! the blocks that came into sight replace the others; nothing is measured again unless the
//! page column's width changed. Keys and the pointer move the selection and edit the page here
//! ([`Editor`]); Slint only draws.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use client_ui::editor::{
    EditorBackdrop, EditorBlock, EditorBox, EditorCard, EditorEnds, EditorFormat, EditorLine,
    EditorLineKind, EditorMarker, EditorPeer, EditorPeerBox, EditorPiece, EditorSlash,
    EditorSlashEntry, PageEditor,
};
use slint::platform::Key as SlintKey;
use slint::{ComponentHandle, Global, Model as _, ModelRc, SharedString, VecModel, Weak};

use crate::blocks::{Block, Marker, Shape};
use crate::cards::{CardSource, Details};
use crate::caret::{Action, Key, Keys, Point, Press, Selection, action, command as modifier};
use crate::clip::{Clip, Clipboard, safe_link};
use crate::collab::{Anchored, Peer};
use crate::commands::Command;
use crate::document::{Node, Page};
use crate::editor::{Editor, Outcome};
use crate::field::{Edit as FieldEdit, Mirror, edit as field_edit, shifted};
use crate::keymap::{Edit, edit, types};
use crate::layout::{CODE_PADDING, Laid, QUOTE_INDENT, Rect, Typesetter};
use crate::sheet::Sheet;
use crate::slash::{self, Entry};

/// The page column's width before the view first reports it.
const FIRST_WIDTH: f32 = 720.0;

/// What the person did on the page, for whoever sends it to others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The page changed.
    Edited,
    /// Only the selection moved.
    Selected,
}

/// A page shown in `PageEditor`; cheap to clone.
pub struct PageView<W: ComponentHandle> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle> Clone for PageView<W> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

type Changed = Rc<dyn Fn(Change)>;
type Opener = Rc<dyn Fn(&str)>;

struct Inner<W: ComponentHandle> {
    window: Weak<W>,
    keys: Keys,
    state: RefCell<State>,
    changed: RefCell<Option<Changed>>,
    clipboard: RefCell<Option<Rc<dyn Clipboard>>>,
    opener: RefCell<Option<Opener>>,
    cards: RefCell<Option<Rc<dyn CardSource>>>,
    /// The phone's keyboard writes into a hidden field (ADR-0035): what it holds, as last seen
    /// or written, and how much of it is still being composed.
    field: RefCell<Mirror>,
    composing: std::cell::Cell<usize>,
    /// Plain text pasted through the hidden field arrives later; whether only text was asked.
    pasting: std::cell::Cell<bool>,
    /// Drawing now; a card's details that come meanwhile draw again after it (`again`).
    drawing: std::cell::Cell<bool>,
    again: std::cell::Cell<bool>,
    /// What came for cards while the app runs, by address; `None` while it is coming or when
    /// it did not come.
    details: RefCell<HashMap<String, Option<Details>>>,
    pictures: RefCell<HashMap<String, Option<slint::Image>>>,
    /// Every block for the screen reader (T8.6.12), changed row by row.
    lines: Rc<VecModel<EditorLine>>,
}

/// The open "/" menu.
#[derive(Clone, Debug, PartialEq)]
struct Menu {
    block: usize,
    /// Where its "/" is in the block.
    from: usize,
    entries: Vec<Entry>,
    index: usize,
}

struct State {
    sheet: Sheet,
    editor: Option<Editor>,
    selection: Selection,
    /// The view: from the page's top, and its height.
    top: f32,
    height: f32,
    /// The blocks handed to Slint: those in sight and a screen's height around them.
    drawn: Range<usize>,
    reveal: i32,
    editable: bool,
    peers: Vec<Peer>,
    menu: Option<Menu>,
    /// Where a menu closed with Esc had its "/": it stays closed until that "/" is gone.
    dismissed: Option<(usize, usize)>,
}

impl<W> PageView<W>
where
    W: ComponentHandle + 'static,
    for<'a> PageEditor<'a>: Global<'a, W>,
{
    /// Connects `PageEditor` in `window`; `keys` are the platform's keyboard conventions.
    pub fn attach(window: &W, keys: Keys) -> Self {
        let typesetter = Typesetter::new(slint::fontique_012::shared_collection());
        let view = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                keys,
                state: RefCell::new(State {
                    sheet: Sheet::new(typesetter, FIRST_WIDTH),
                    editor: None,
                    selection: Selection::default(),
                    top: 0.0,
                    height: 0.0,
                    drawn: 0..0,
                    reveal: 0,
                    editable: true,
                    peers: Vec::new(),
                    menu: None,
                    dismissed: None,
                }),
                changed: RefCell::new(None),
                clipboard: RefCell::new(None),
                opener: RefCell::new(None),
                cards: RefCell::new(None),
                field: RefCell::new(Mirror::default()),
                composing: std::cell::Cell::new(0),
                pasting: std::cell::Cell::new(false),
                drawing: std::cell::Cell::new(false),
                again: std::cell::Cell::new(false),
                details: RefCell::new(HashMap::new()),
                pictures: RefCell::new(HashMap::new()),
                lines: Rc::new(VecModel::default()),
            }),
        };
        let weak = Rc::downgrade(&view.inner);
        let with = move |run: &dyn Fn(&Self)| {
            if let Some(inner) = weak.upgrade() {
                run(&Self { inner });
            }
        };
        let model = window.global::<PageEditor<'_>>();
        model.set_lines(ModelRc::from(view.inner.lines.clone()));
        let on = with.clone();
        model.on_reach(move |index, press| {
            on(&|view| view.reach(usize::try_from(index).unwrap_or(usize::MAX), press));
        });
        let on = with.clone();
        model.on_view(move |top, height, width| on(&|view| view.sight(top, height, width)));
        let on = with.clone();
        model.on_press(move |x, y, extend| {
            on(&|view| {
                view.close_menu();
                if !extend && let Some(index) = view.task_at(x, y) {
                    view.run(Command::Task(index));
                    return;
                }
                view.pointer(|s, sheet| s.press(sheet, x, y, extend));
            });
        });
        let on = with.clone();
        model.on_drag(move |x, y| on(&|view| view.pointer(|s, sheet| s.drag(sheet, x, y))));
        let on = with.clone();
        model.on_word(move |x, y| on(&|view| view.pointer(|s, sheet| s.word(sheet, x, y))));
        let on = with.clone();
        model.on_follow(move |x, y| on(&|view| view.follow(x, y)));
        let on = with.clone();
        model.on_command(move |name| {
            on(&|view| {
                view.named(&name);
            })
        });
        let on = with.clone();
        model.on_field(move |text, composed, anchor, cursor| {
            on(&|view| view.field(&text, &composed, anchor, cursor));
        });
        let on = with.clone();
        model.on_grab_end(move |start| on(&|view| view.grab_end(start)));
        let on = with.clone();
        model.on_pasted(move |text| on(&|view| view.pasted(&text)));
        let on = with.clone();
        model.on_open_card(move |index| on(&|view| view.open_card(index as usize)));
        let on = with.clone();
        model.on_choose(move |index| on(&|view| view.choose(index as usize)));
        let linked = std::cell::Cell::new(false);
        let on = with.clone();
        model.on_link(move |address| {
            linked.set(false);
            on(&|view| linked.set(view.link(&address)));
            linked.get()
        });
        let handled = std::cell::Cell::new(false);
        model.on_key(move |event| {
            handled.set(false);
            with(&|view| handled.set(view.key(&event)));
            handled.get()
        });
        view
    }

    /// Opens a page to edit; the selection stays where it was as far as the page allows.
    pub fn open(&self, page: Page) {
        {
            let mut state = self.inner.state.borrow_mut();
            let state = &mut *state;
            let editor = Editor::new(page);
            state.sheet.set_blocks(editor.blocks());
            state.editor = Some(editor);
            state.selection.clamp(&state.sheet);
            state.drawn = 0..0;
        }
        self.draw();
    }

    /// The page tree as it is now.
    #[must_use]
    pub fn tree(&self) -> Vec<Node> {
        let state = self.inner.state.borrow();
        state
            .editor
            .as_ref()
            .map(|editor| editor.tree().to_vec())
            .unwrap_or_default()
    }

    /// Closes the page: nothing of it stays on screen (`V10`).
    pub fn close(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.editor = None;
            state.sheet.set_blocks(Vec::new());
            state.selection = Selection::default();
            state.peers.clear();
            state.drawn = 0..0;
        }
        self.draw();
    }

    /// Whether the page can be changed here: not while it is only to read, nor while it is out of
    /// step with the server. The selection still moves.
    pub fn set_editable(&self, editable: bool) {
        self.inner.state.borrow_mut().editable = editable;
        if let Some(window) = self.inner.window.upgrade() {
            window.global::<PageEditor<'_>>().set_editable(editable);
        }
    }

    /// Whether the page can be changed here.
    #[must_use]
    pub fn is_editable(&self) -> bool {
        self.inner.state.borrow().editable
    }

    /// Puts the selection somewhere, as a press would.
    pub fn select(&self, selection: Selection) {
        self.pointer(|current, _| *current = selection);
    }

    /// Where cards get a player's details and pictures from, and the link field its previews.
    pub fn set_cards(&self, cards: Rc<dyn CardSource>) {
        *self.inner.cards.borrow_mut() = Some(cards);
        self.draw();
    }

    /// The system clipboard to copy to and paste from.
    pub fn set_clipboard(&self, clipboard: Rc<dyn Clipboard>) {
        *self.inner.clipboard.borrow_mut() = Some(clipboard);
    }

    /// Calls `open` with a link's address when the person opens it; only safe addresses
    /// (`http`, `https`) get there.
    pub fn on_open_link(&self, open: impl Fn(&str) + 'static) {
        *self.inner.opener.borrow_mut() = Some(Rc::new(open));
    }

    /// Calls `changed` after every change the person makes, to pass it on.
    pub fn on_change(&self, changed: impl Fn(Change) + 'static) {
        *self.inner.changed.borrow_mut() = Some(Rc::new(changed));
    }

    /// Takes in a change from elsewhere (`/collab`); the selection stays on its letters.
    ///
    /// # Errors
    /// When the bytes are not a Yjs update.
    pub fn receive(&self, update: &[u8]) -> Result<(), crate::document::Unreadable> {
        {
            let mut state = self.inner.state.borrow_mut();
            let state = &mut *state;
            let Some(editor) = state.editor.as_mut() else {
                return Ok(());
            };
            let anchored = Anchored::new(editor.page(), state.sheet.blocks(), state.selection);
            let blocks = editor.receive(update)?;
            let kept = anchored.and_then(|anchored| anchored.resolve(editor.page(), &blocks));
            state.sheet.set_blocks(blocks);
            match kept {
                Some((anchor, focus)) => state.selection = Selection::new(anchor, focus),
                None => state.selection.clamp(&state.sheet),
            }
            state.drawn = 0..0;
        }
        self.draw();
        Ok(())
    }

    /// Runs `with` on the blocks as they are now.
    pub fn with_blocks<T>(&self, with: impl FnOnce(&[Block]) -> T) -> T {
        with(self.inner.state.borrow().sheet.blocks())
    }

    /// Runs `with` on the page, if one is open.
    pub fn with_page<T>(&self, with: impl FnOnce(&Page) -> T) -> Option<T> {
        self.inner
            .state
            .borrow()
            .editor
            .as_ref()
            .map(|editor| with(editor.page()))
    }

    /// Shows the others on the page with their selections.
    pub fn set_peers(&self, peers: Vec<Peer>) {
        self.inner.state.borrow_mut().peers = peers;
        self.draw_peers();
    }

    /// Runs an editing command on the selection, as a key or the toolbar does; `false` when it
    /// is not for the page.
    pub fn run(&self, command: Command) -> bool {
        let typing = matches!(command, Command::Insert(_));
        let taken = self.run_only(command);
        self.update_menu(typing);
        taken
    }

    fn run_only(&self, command: Command) -> bool {
        let outcome = {
            let mut state = self.inner.state.borrow_mut();
            let state = &mut *state;
            let Some(editor) = state.editor.as_mut() else {
                return false;
            };
            if !state.editable {
                // Taken, so the key does nothing else either.
                return true;
            }
            editor.run(state.sheet.blocks(), state.selection, command)
        };
        match outcome {
            Outcome::Pass => false,
            Outcome::Stay => true,
            Outcome::Selected(selection) => {
                {
                    let mut state = self.inner.state.borrow_mut();
                    state.selection = selection;
                    state.reveal += 1;
                }
                self.draw_selection(true);
                self.tell(Change::Selected);
                true
            }
            Outcome::Changed { blocks, selection } => {
                {
                    let mut state = self.inner.state.borrow_mut();
                    state.sheet.set_blocks(blocks);
                    state.selection = selection;
                    state.drawn = 0..0;
                    state.reveal += 1;
                }
                self.draw();
                self.draw_selection(true);
                self.tell(Change::Edited);
                true
            }
        }
    }

    fn tell(&self, change: Change) {
        let changed = self.inner.changed.borrow().clone();
        if let Some(changed) = changed {
            changed(change);
        }
    }

    /// The block whose to-do box is at a page point.
    fn task_at(&self, x: f32, y: f32) -> Option<usize> {
        let state = self.inner.state.borrow();
        let sheet = &state.sheet;
        if sheet.is_empty() {
            return None;
        }
        let index = sheet.block_at(x, y);
        let laid = sheet.laid(index);
        if !matches!(sheet.block(index).marker, Marker::Task { .. }) {
            return None;
        }
        let caret = laid.caret(0);
        let top = sheet.top(index) + caret.y;
        let inside = (laid.left - 28.0..=laid.left - 4.0).contains(&x)
            && (top..=top + caret.height).contains(&y);
        inside.then_some(index)
    }

    /// The selection.
    #[must_use]
    pub fn selection(&self) -> Selection {
        self.inner.state.borrow().selection
    }

    /// How many blocks were measured since the view was made.
    #[must_use]
    pub fn measured(&self) -> usize {
        self.inner.state.borrow().sheet.measured()
    }

    fn sight(&self, top: f32, height: f32, width: f32) {
        {
            let mut state = self.inner.state.borrow_mut();
            state.top = top;
            state.height = height;
            if (state.sheet.width() - width).abs() >= 0.5 && width > 0.0 {
                state.sheet.set_width(width);
                state.drawn = 0..0;
            }
        }
        self.draw_if_moved();
    }

    fn pointer(&self, change: impl FnOnce(&mut Selection, &Sheet)) {
        {
            let mut state = self.inner.state.borrow_mut();
            let state = &mut *state;
            change(&mut state.selection, &state.sheet);
            if let Some(editor) = state.editor.as_mut() {
                editor.moved();
            }
        }
        self.update_menu(false);
        self.draw_selection(false);
        self.tell(Change::Selected);
    }

    fn key(&self, event: &slint::language::KeyEvent) -> bool {
        // While the phone's keyboard composes a word, its keys belong to the hidden field.
        if self.inner.composing.get() > 0 {
            return false;
        }
        let keys = self.inner.keys;
        let Some(press) = press(keys, event) else {
            return false;
        };
        if self.menu_key(press) {
            return true;
        }
        if modifier(keys, press) && !press.alt {
            match press.key {
                Key::Char('c' | 'C') if !press.shift => return self.copy(false),
                Key::Char('x' | 'X') if !press.shift => return self.copy(true),
                Key::Char('v' | 'V') => return self.paste(press.shift),
                _ => {}
            }
        }
        if let Some(edit) = edit(keys, press) {
            return match edit {
                Edit::Run(command) => self.run(command),
                Edit::Delete { forward, motion } => self.delete(forward, motion),
            };
        }
        if types(keys, press, &event.text) {
            // On a phone the hidden field takes letters, so the keyboard sees what it wrote;
            // a selection beyond the focused block is replaced here, as the field cannot.
            if self.touch() && !self.beyond_field() {
                return false;
            }
            return self.run(Command::Insert(event.text.to_string()));
        }
        let Some(action) = action(keys, press) else {
            return false;
        };
        {
            let mut state = self.inner.state.borrow_mut();
            let state = &mut *state;
            let height = state.height;
            state.selection.apply(&state.sheet, keys, action, height);
            if let Some(editor) = state.editor.as_mut() {
                editor.moved();
            }
            state.reveal += 1;
        }
        self.update_menu(false);
        self.draw_selection(true);
        self.tell(Change::Selected);
        true
    }

    /// Up, down, Return, Tab and Esc while the "/" menu is open.
    fn menu_key(&self, press: Press) -> bool {
        let Some(menu) = self.inner.state.borrow().menu.clone() else {
            return false;
        };
        if press.control || press.meta || press.alt {
            return false;
        }
        let count = menu.entries.len();
        match press.key {
            Key::Up | Key::Down if count > 0 => {
                let index = if press.key == Key::Up {
                    (menu.index + count - 1) % count
                } else {
                    (menu.index + 1) % count
                };
                if let Some(open) = self.inner.state.borrow_mut().menu.as_mut() {
                    open.index = index;
                }
                self.draw_menu();
                true
            }
            Key::Enter | Key::Tab if count > 0 => {
                self.choose(menu.index);
                true
            }
            Key::Char('\u{1b}') => {
                {
                    let mut state = self.inner.state.borrow_mut();
                    state.dismissed = Some((menu.block, menu.from));
                    state.menu = None;
                }
                self.draw_menu();
                true
            }
            _ => false,
        }
    }

    /// Opens, narrows or closes the "/" menu after a change; it opens only on typing.
    fn update_menu(&self, typing: bool) {
        {
            let mut state = self.inner.state.borrow_mut();
            let state = &mut *state;
            let focus = state.selection.focus;
            let found =
                (state.selection.is_collapsed() && state.editable && !state.sheet.is_empty())
                    .then(|| slash::typed(state.sheet.block(focus.block), focus.offset))
                    .flatten();
            match found {
                None => {
                    state.menu = None;
                    state.dismissed = None;
                }
                Some((from, _)) if state.dismissed == Some((focus.block, from)) => {
                    state.menu = None;
                }
                Some(_) if state.menu.is_none() && !typing => {}
                Some((from, word)) => {
                    state.dismissed = None;
                    let in_table = state.sheet.block(focus.block).cell.is_some();
                    let entries = slash::entries(&word, in_table);
                    let index = match &state.menu {
                        Some(menu) if menu.entries == entries => menu.index,
                        _ => 0,
                    };
                    state.menu = Some(Menu {
                        block: focus.block,
                        from,
                        entries,
                        index,
                    });
                }
            }
        }
        self.draw_menu();
    }

    fn close_menu(&self) {
        let open = self.inner.state.borrow_mut().menu.take().is_some();
        if open {
            self.draw_menu();
        }
    }

    /// Runs the menu's `index`th entry in place of the "/" and the word after it.
    fn choose(&self, index: usize) {
        let Some(menu) = self.inner.state.borrow_mut().menu.take() else {
            return;
        };
        let Some(entry) = menu.entries.get(index).copied() else {
            self.draw_menu();
            return;
        };
        self.run_only(Command::Delete {
            forward: false,
            to: Some(menu.from),
        });
        self.run_only(entry.command());
        self.update_menu(false);
    }

    fn draw_menu(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<PageEditor<'_>>();
        let state = self.inner.state.borrow();
        let Some(menu) = &state.menu else {
            model.set_slash(EditorSlash::default());
            return;
        };
        let caret = state.sheet.laid(menu.block).caret(menu.from);
        let top = state.sheet.top(menu.block);
        let entries = menu
            .entries
            .iter()
            .map(|entry| EditorSlashEntry {
                name: SharedString::from(entry.name()),
                shortcut: SharedString::from(entry.shortcut()),
            })
            .collect();
        model.set_slash(EditorSlash {
            open: true,
            x: caret.x,
            y: top + caret.y + caret.height,
            index: menu.index as i32,
            entries: list(entries),
        });
    }

    /// Copies the selection as text and HTML; with `cut`, takes it out too.
    fn copy(&self, cut: bool) -> bool {
        let clip = {
            let state = self.inner.state.borrow();
            let Some(editor) = state.editor.as_ref() else {
                return false;
            };
            if state.selection.is_collapsed() {
                return true;
            }
            let blocks = state.sheet.blocks();
            let tree = crate::clip::selected_tree(editor.tree(), blocks, state.selection);
            Clip {
                text: Some(crate::clip::selected_text(blocks, state.selection)),
                html: Some(crate::clip::to_html(&tree)),
            }
        };
        let clipboard = self.phone_clipboard_or(self.inner.clipboard.borrow().clone());
        if let Some(clipboard) = clipboard {
            clipboard.write(&clip);
        } else if let Some(window) = self.inner.window.upgrade() {
            // Phones: plain text through the hidden field, the platform's own clipboard.
            let model = window.global::<PageEditor<'_>>();
            model.set_clip_text(SharedString::from(clip.text.as_deref().unwrap_or_default()));
            model.set_copy_request(model.get_copy_request().wrapping_add(1));
        }
        if cut {
            self.run(Command::Delete {
                forward: false,
                to: None,
            });
        }
        true
    }

    /// Pastes the clipboard at the caret; `plain` takes only its text. An address pasted over
    /// selected text makes it a link.
    fn paste(&self, plain: bool) -> bool {
        let clipboard = self.phone_clipboard_or(self.inner.clipboard.borrow().clone());
        let Some(clipboard) = clipboard else {
            // Phones: the hidden field reads the clipboard and hands the text to `pasted`.
            let Some(window) = self.inner.window.upgrade() else {
                return false;
            };
            self.inner.pasting.set(plain);
            let model = window.global::<PageEditor<'_>>();
            model.set_paste_request(model.get_paste_request().wrapping_add(1));
            return true;
        };
        let clip = clipboard.read();
        let selected = !self.inner.state.borrow().selection.is_collapsed();
        if selected
            && let Some(text) = clip.text.as_deref()
            && !text.trim().contains(char::is_whitespace)
            && let Some(address) = safe_link(text)
        {
            return self.run(Command::Link(Some(address)));
        }
        let nodes = crate::clip::pasted(&clip, plain);
        if nodes.is_empty() {
            return true;
        }
        self.run(Command::Paste(nodes))
    }

    /// A toolbar button by its name.
    fn named(&self, name: &str) -> bool {
        let command = match name {
            "bold" => Command::Mark(crate::document::MarkKind::Bold),
            "italic" => Command::Mark(crate::document::MarkKind::Italic),
            "underline" => Command::Mark(crate::document::MarkKind::Underline),
            "strike" => Command::Mark(crate::document::MarkKind::Strike),
            "code" => Command::Mark(crate::document::MarkKind::Code),
            "h1" => Command::Heading(1),
            "h2" => Command::Heading(2),
            "h3" => Command::Heading(3),
            "bulletList" => Command::List(crate::document::Kind::BulletList),
            "orderedList" => Command::List(crate::document::Kind::OrderedList),
            "taskList" => Command::List(crate::document::Kind::TaskList),
            "blockquote" => Command::Quote,
            "codeBlock" => Command::Code,
            "table" => Command::Table,
            "addRow" => Command::AddRow,
            "addColumn" => Command::AddColumn,
            "deleteRow" => Command::DeleteRow,
            "deleteColumn" => Command::DeleteColumn,
            "deleteTable" => Command::DeleteTable,
            "unlink" => Command::Link(None),
            "cut" => return self.copy(true),
            "copy" => return self.copy(false),
            "paste" => return self.paste(false),
            "selectAll" => {
                {
                    let mut state = self.inner.state.borrow_mut();
                    let state = &mut *state;
                    let height = state.height;
                    state
                        .selection
                        .apply(&state.sheet, self.inner.keys, Action::SelectAll, height);
                }
                self.draw_selection(false);
                self.tell(Change::Selected);
                return true;
            }
            "undo" => Command::Undo,
            "redo" => Command::Redo,
            "openLink" => {
                let link = {
                    let state = self.inner.state.borrow();
                    state.editor.as_ref().and_then(|editor| {
                        editor.format(state.sheet.blocks(), state.selection).link
                    })
                };
                return link.is_some_and(|link| self.open_link(&link));
            }
            _ => return false,
        };
        let taken = self.run(command);
        // A format switched for the next text shows at once.
        self.draw_selection(false);
        taken
    }

    /// Puts a link on the selection; `false` when the address is not a safe one.
    fn link(&self, address: &str) -> bool {
        if safe_link(address).is_none() {
            return false;
        }
        if self.inner.state.borrow().selection.is_collapsed() {
            return self.insert_card(address);
        }
        self.run(Command::Link(Some(address.trim().to_owned())));
        true
    }

    /// Opens the link at a page point (Mod and a press).
    fn follow(&self, x: f32, y: f32) {
        let link = {
            let state = self.inner.state.borrow();
            let Some(editor) = state.editor.as_ref() else {
                return;
            };
            crate::caret::point_at(&state.sheet, x, y).and_then(|point| {
                crate::paste::link_at(editor.tree(), state.sheet.block(point.block), point.offset)
            })
        };
        if let Some((href, _)) = link {
            self.open_link(&href);
        }
    }

    /// Hands a safe address to whoever opens links.
    fn open_link(&self, address: &str) -> bool {
        let Some(address) = safe_link(address) else {
            return false;
        };
        let opener = self.inner.opener.borrow().clone();
        match opener {
            Some(open) => {
                open(&address);
                true
            }
            None => false,
        }
    }

    /// Backspace or Delete: over the selection, or what the caret's motion crosses.
    fn delete(&self, forward: bool, motion: crate::caret::Motion) -> bool {
        let to = {
            let state = self.inner.state.borrow();
            if state.sheet.is_empty() {
                return false;
            }
            let mut moved = state.selection;
            let action = Action::Move {
                motion,
                extend: true,
            };
            moved.apply(&state.sheet, self.inner.keys, action, state.height);
            let focus = state.selection.focus;
            (moved.focus.block == focus.block && moved.focus.offset != focus.offset)
                .then_some(moved.focus.offset)
        };
        self.run(Command::Delete { forward, to })
    }

    /// Hands Slint the blocks in sight if they are not the ones it has.
    fn draw_if_moved(&self) {
        let moved = {
            let state = self.inner.state.borrow();
            let needed = state.sheet.visible(state.top, state.height);
            let drawn = &state.drawn;
            (drawn.is_empty() && !needed.is_empty())
                || needed.start < drawn.start
                || needed.end > drawn.end
        };
        if moved {
            self.draw();
        }
    }

    fn draw(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<PageEditor<'_>>();
        self.inner.drawing.set(true);
        {
            let mut state = self.inner.state.borrow_mut();
            // A screen's height more above and below, so a short scroll needs no new pieces.
            let margin = state.height.max(400.0);
            let shown = state
                .sheet
                .visible(state.top - margin, state.height + 2.0 * margin);
            let (pieces, markers, backdrops) = contents(&state.sheet, shown.clone());
            let cards = self.cards_in(&state.sheet, shown.clone());
            model.set_cards(list(cards));
            model.set_pieces(list(pieces));
            model.set_markers(list(markers));
            model.set_blocks(list(backdrops));
            model.set_page_height(state.sheet.height());
            state.drawn = shown;
            self.read_out(&state.sheet);
        }
        self.inner.drawing.set(false);
        self.draw_selection(false);
        self.draw_peers();
        if self.inner.again.replace(false) {
            self.draw();
        }
    }

    /// The cards in `range`, with what has come for them; asks for what has not.
    fn cards_in(&self, sheet: &Sheet, range: Range<usize>) -> Vec<EditorCard> {
        let mut out = Vec::new();
        for index in range {
            let block = sheet.block(index);
            let Some(card) = &block.card else {
                continue;
            };
            let laid = sheet.laid(index);
            let details = card
                .player
                .as_ref()
                .and_then(|_| self.details_of(&card.url))
                .unwrap_or_default();
            let title = details
                .title
                .clone()
                .filter(|title| !title.is_empty())
                .or_else(|| (!card.title.is_empty()).then(|| card.title.clone()))
                .unwrap_or_else(|| card.url.clone());
            let image = details.image.clone().unwrap_or_else(|| card.image.clone());
            let picture = self.picture_of(&image);
            out.push(EditorCard {
                index: i32::try_from(index).unwrap_or(i32::MAX),
                x: laid.left,
                y: sheet.top(index),
                width: (laid.right - laid.left).max(0.0),
                height: laid.height,
                title: SharedString::from(title.as_str()),
                description: SharedString::from(card.description.as_str()),
                source: SharedString::from(card.source().as_str()),
                player: card.player.is_some(),
                opens: !card.url.is_empty(),
                has_picture: picture.is_some(),
                picture: picture.unwrap_or_default(),
            });
        }
        out
    }

    /// A player's details when they have come; asks the first time.
    fn details_of(&self, url: &str) -> Option<Details> {
        if url.is_empty() {
            return None;
        }
        if let Some(known) = self.inner.details.borrow().get(url) {
            return known.clone();
        }
        let source = self.inner.cards.borrow().clone()?;
        self.inner.details.borrow_mut().insert(url.to_owned(), None);
        let view = Rc::downgrade(&self.inner);
        let key = url.to_owned();
        source.preview(
            url,
            Box::new(move |preview| {
                if let Some(inner) = view.upgrade() {
                    let details = preview.map(|preview| crate::cards::details(&preview));
                    inner.details.borrow_mut().insert(key, details);
                    Self { inner }.redraw();
                }
            }),
        );
        self.inner.details.borrow().get(url).cloned().flatten()
    }

    /// A picture when it has come; asks the first time.
    fn picture_of(&self, url: &str) -> Option<slint::Image> {
        if url.is_empty() {
            return None;
        }
        if let Some(known) = self.inner.pictures.borrow().get(url) {
            return known.clone();
        }
        let source = self.inner.cards.borrow().clone()?;
        self.inner
            .pictures
            .borrow_mut()
            .insert(url.to_owned(), None);
        let view = Rc::downgrade(&self.inner);
        let key = url.to_owned();
        source.picture(
            url,
            Box::new(move |picture| {
                if let Some(inner) = view.upgrade() {
                    let image = picture.map(|picture| {
                        let buffer =
                            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                                &picture.rgba,
                                picture.width,
                                picture.height,
                            );
                        slint::Image::from_rgba8(buffer)
                    });
                    inner.pictures.borrow_mut().insert(key, image);
                    Self { inner }.redraw();
                }
            }),
        );
        self.inner.pictures.borrow().get(url).cloned().flatten()
    }

    /// Draws again for what came for a card; when it came while drawing, once that is over.
    fn redraw(&self) {
        if self.inner.drawing.get() {
            self.inner.again.set(true);
        } else {
            self.draw();
        }
    }

    /// Hands the screen reader every block, drawn or not (`UX1`, T8.6.12). Only rows that
    /// changed are set, so Slint keeps the others as they are.
    fn read_out(&self, sheet: &Sheet) {
        let lines = &self.inner.lines;
        let details = self.inner.details.borrow();
        for index in 0..sheet.len() {
            let line = line(sheet, index, &details);
            if index < lines.row_count() {
                if lines.row_data(index).as_ref() != Some(&line) {
                    lines.set_row_data(index, line);
                }
            } else {
                lines.push(line);
            }
        }
        while lines.row_count() > sheet.len() {
            lines.remove(lines.row_count() - 1);
        }
    }

    /// The screen reader moved to block `index`, or pressed it: the caret goes to the block's
    /// start, which brings it into sight; a press ticks a to-do item or opens a card.
    fn reach(&self, index: usize, press: bool) {
        let (task, card) = {
            let state = self.inner.state.borrow();
            if index >= state.sheet.len() {
                return;
            }
            let block = state.sheet.block(index);
            (
                matches!(block.marker, Marker::Task { .. }),
                block.card.is_some(),
            )
        };
        if press && card {
            self.open_card(index);
            return;
        }
        if press && task {
            self.run(Command::Task(index));
        }
        {
            let mut state = self.inner.state.borrow_mut();
            let state = &mut *state;
            if index >= state.sheet.len() || !state.sheet.block(index).is_text() {
                return;
            }
            if state.selection.focus.block == index && !press {
                return;
            }
            state.selection = Selection::caret(Point::new(index, 0));
            if let Some(editor) = state.editor.as_mut() {
                editor.moved();
            }
            state.reveal += 1;
        }
        self.update_menu(false);
        self.draw_selection(true);
        self.tell(Change::Selected);
    }

    /// Opens the card of block `index`.
    fn open_card(&self, index: usize) {
        let url = {
            let state = self.inner.state.borrow();
            if index >= state.sheet.len() {
                return;
            }
            state
                .sheet
                .block(index)
                .card
                .as_ref()
                .map(|card| card.url.clone())
        };
        if let Some(url) = url {
            self.open_link(&url);
        }
    }

    /// The link field with nothing selected: the link's card goes after the caret, as the
    /// server previews it.
    fn insert_card(&self, address: &str) -> bool {
        let Some(address) = safe_link(address) else {
            return false;
        };
        let Some(source) = self.inner.cards.borrow().clone() else {
            return false;
        };
        let view = Rc::downgrade(&self.inner);
        source.preview(
            &address,
            Box::new(move |preview| {
                let node = preview.and_then(|preview| crate::cards::node_of(&preview));
                if let (Some(inner), Some(node)) = (view.upgrade(), node) {
                    Self { inner }.run(Command::Card(node));
                }
            }),
        );
        true
    }

    /// Whether the page is used with a finger and the phone's keyboard.
    fn touch(&self) -> bool {
        self.inner
            .window
            .upgrade()
            .is_some_and(|window| window.global::<PageEditor<'_>>().get_touch())
    }

    /// On a phone the platform's own clipboard is used, through Slint; it holds plain text.
    fn phone_clipboard_or(
        &self,
        clipboard: Option<Rc<dyn Clipboard>>,
    ) -> Option<Rc<dyn Clipboard>> {
        if self.touch() { None } else { clipboard }
    }

    /// Whether the selection reaches past the focused block, which the field does not hold.
    fn beyond_field(&self) -> bool {
        let state = self.inner.state.borrow();
        let selection = state.selection;
        selection.anchor.block != selection.focus.block
            || (!state.sheet.is_empty() && !state.sheet.block(selection.focus.block).is_text())
    }

    /// The hidden field changed: typing, a suggestion, autocorrect, the keyboard's own cursor.
    fn field(&self, text: &str, composed: &str, anchor: i32, cursor: i32) {
        let new = Mirror::read(text, composed, anchor, cursor);
        let old = self.inner.field.replace(new.clone());
        let was = self.inner.composing.replace(composed.len());
        match field_edit(&old, &new) {
            FieldEdit::None => {
                if was != composed.len() {
                    self.draw_selection(false);
                }
            }
            FieldEdit::Select { anchor, cursor } => {
                {
                    let mut state = self.inner.state.borrow_mut();
                    let state = &mut *state;
                    if state.sheet.is_empty() {
                        return;
                    }
                    let focus = state.selection.focus;
                    let block = &state.sheet.block(focus.block).text;
                    let at = |by: isize| Point::new(focus.block, shifted(block, focus.offset, by));
                    state.selection = Selection::new(at(anchor), at(cursor));
                    if let Some(editor) = state.editor.as_mut() {
                        editor.moved();
                    }
                }
                self.update_menu(false);
                self.draw_selection(true);
                self.tell(Change::Selected);
            }
            FieldEdit::Replace { from, to, with } => {
                let spans = self.beyond_field();
                if !spans {
                    let mut state = self.inner.state.borrow_mut();
                    let state = &mut *state;
                    if state.sheet.is_empty() {
                        return;
                    }
                    let focus = state.selection.focus;
                    let block = &state.sheet.block(focus.block).text;
                    let (start, end) = (
                        shifted(block, focus.offset, from),
                        shifted(block, focus.offset, to),
                    );
                    state.selection = Selection::new(
                        Point::new(focus.block, start),
                        Point::new(focus.block, end),
                    );
                }
                self.replace_with(&with);
            }
        }
    }

    /// Puts `with` in place of the selection: lines split the block, as Return does.
    fn replace_with(&self, with: &str) {
        if with.is_empty() {
            if !self.inner.state.borrow().selection.is_collapsed() {
                self.run(Command::Delete {
                    forward: false,
                    to: None,
                });
            } else {
                self.draw_selection(true);
            }
            return;
        }
        for (index, line) in with.split('\n').enumerate() {
            if index > 0 {
                self.run(Command::Enter);
            }
            if !line.is_empty() {
                self.run(Command::Insert(line.to_owned()));
            }
        }
    }

    /// What the hidden field should hold now: the focused block, its selection within it.
    fn mirror(&self) -> Option<Mirror> {
        let state = self.inner.state.borrow();
        if state.sheet.is_empty() {
            return None;
        }
        let selection = state.selection;
        let block = state.sheet.block(selection.focus.block);
        let anchor = if selection.anchor.block == selection.focus.block {
            selection.anchor.offset
        } else {
            selection.focus.offset
        };
        Some(Mirror {
            text: block.text.clone(),
            anchor,
            cursor: selection.focus.offset,
        })
    }

    /// Writes the focused block into the hidden field, unless the keyboard is composing.
    fn push_field(&self, model: &PageEditor<'_>) {
        if !model.get_touch() || self.inner.composing.get() > 0 {
            return;
        }
        let Some(mirror) = self.mirror() else {
            return;
        };
        if *self.inner.field.borrow() == mirror {
            return;
        }
        let number = |offset: usize| i32::try_from(offset).unwrap_or(i32::MAX);
        model.set_field_text(SharedString::from(mirror.text.as_str()));
        model.set_field_anchor(number(mirror.anchor));
        model.set_field_cursor(number(mirror.cursor));
        model.set_field_version(model.get_field_version().wrapping_add(1));
        *self.inner.field.borrow_mut() = mirror;
    }

    /// A finger took one end of the selection: the other end stays put while it moves.
    fn grab_end(&self, start: bool) {
        let mut state = self.inner.state.borrow_mut();
        let (first, last) = state.selection.ordered();
        state.selection = if start {
            Selection::new(last, first)
        } else {
            Selection::new(first, last)
        };
    }

    /// Text pasted through the hidden field (phones).
    fn pasted(&self, text: &str) {
        let plain = self.inner.pasting.replace(false);
        let clip = Clip {
            text: Some(text.to_owned()),
            html: None,
        };
        let nodes = crate::clip::pasted(&clip, plain);
        if !nodes.is_empty() {
            self.run(Command::Paste(nodes));
        }
    }

    fn draw_peers(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<PageEditor<'_>>();
        let state = self.inner.state.borrow();
        let (mut carets, mut boxes) = (Vec::new(), Vec::new());
        for peer in &state.peers {
            let Some((anchor, head)) = peer.selection else {
                continue;
            };
            let fits = |point: Point| {
                point.block < state.sheet.len()
                    && state
                        .sheet
                        .block(point.block)
                        .text
                        .is_char_boundary(point.offset)
            };
            if !fits(anchor) || !fits(head) {
                continue;
            }
            let color = color(&peer.color);
            let caret = rect(
                state.sheet.laid(head.block).caret(head.offset),
                state.sheet.top(head.block),
            );
            carets.push(EditorPeer {
                x: caret.x,
                y: caret.y,
                height: caret.height,
                color,
                name: SharedString::from(peer.name.as_str()),
            });
            let selection = Selection::new(anchor, head);
            boxes.extend(
                selection_boxes(&state.sheet, &selection)
                    .into_iter()
                    .map(|b| EditorPeerBox {
                        x: b.x,
                        y: b.y,
                        width: b.width,
                        height: b.height,
                        color,
                    }),
            );
        }
        model.set_peers(list(carets));
        model.set_peer_selection(list(boxes));
    }

    fn draw_selection(&self, reveal: bool) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let model = window.global::<PageEditor<'_>>();
        let state = self.inner.state.borrow();
        if state.sheet.is_empty() {
            model.set_selection(list(Vec::new()));
            return;
        }
        model.set_selection(list(selection_boxes(&state.sheet, &state.selection)));
        if let Some(editor) = state.editor.as_ref() {
            model.set_format(format_of(
                &editor.format(state.sheet.blocks(), state.selection),
            ));
        }
        let focus = state.selection.focus;
        model.set_caret(rect(
            state.sheet.laid(focus.block).caret(focus.offset),
            state.sheet.top(focus.block),
        ));
        let (first, last) = state.selection.ordered();
        let at = |point: Point| {
            rect(
                state.sheet.laid(point.block).caret(point.offset),
                state.sheet.top(point.block),
            )
        };
        model.set_ends(EditorEnds {
            some: !state.selection.is_collapsed(),
            start: at(first),
            end: at(last),
        });
        let composing = self.inner.composing.get();
        model.set_composing(
            if composing > 0 && state.sheet.block(focus.block).is_text() {
                let laid = state.sheet.laid(focus.block);
                let from = laid.caret(focus.offset.saturating_sub(composing));
                let to = laid.caret(focus.offset);
                EditorBox {
                    x: from.x,
                    y: state.sheet.top(focus.block) + to.y + to.height - 2.0,
                    width: (to.x - from.x).max(0.0),
                    height: 1.0,
                }
            } else {
                EditorBox::default()
            },
        );
        if reveal {
            model.set_reveal(state.reveal);
        }
        drop(state);
        self.push_field(&model);
    }
}

fn format_of(format: &crate::format::Format) -> EditorFormat {
    use crate::document::Kind;
    EditorFormat {
        bold: format.bold,
        italic: format.italic,
        underline: format.underline,
        strike: format.strike,
        code: format.code,
        link: SharedString::from(format.link.as_deref().unwrap_or_default()),
        heading: i32::from(format.heading),
        code_block: format.code_block,
        bullet_list: format.list == Some(Kind::BulletList),
        ordered_list: format.list == Some(Kind::OrderedList),
        task_list: format.list == Some(Kind::TaskList),
        quote: format.quote,
        table: format.table,
    }
}

/// `#rrggbb` as a Slint colour.
fn color(hex: &str) -> slint::Color {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x25_63eb);
    slint::Color::from_rgb_u8((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

fn list<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(rows)))
}

fn rect(rect: Rect, top: f32) -> EditorBox {
    EditorBox {
        x: rect.x,
        y: top + rect.y,
        width: rect.width,
        height: rect.height,
    }
}

/// The selection's boxes in every block it covers; an empty block it crosses gets a narrow one.
fn selection_boxes(sheet: &Sheet, selection: &Selection) -> Vec<EditorBox> {
    let (start, end) = selection.ordered();
    let mut out = Vec::new();
    if selection.is_collapsed() {
        return out;
    }
    for block in start.block..=end.block.min(sheet.len() - 1) {
        let Some(range) = selection.range_in(sheet, block) else {
            continue;
        };
        let laid = sheet.laid(block);
        let top = sheet.top(block);
        let boxes = laid.selection(range.clone());
        if boxes.is_empty() && block != end.block {
            let caret = laid.caret(range.start);
            out.push(rect(
                Rect {
                    width: 6.0,
                    ..caret
                },
                top,
            ));
        }
        out.extend(boxes.into_iter().map(|b| rect(b, top)));
    }
    out
}

/// What the blocks in `range` draw: their pieces, list markers and backdrops.
fn contents(
    sheet: &Sheet,
    range: Range<usize>,
) -> (Vec<EditorPiece>, Vec<EditorMarker>, Vec<EditorBlock>) {
    let (mut pieces, mut markers, mut backdrops) = (Vec::new(), Vec::new(), Vec::new());
    for index in range.clone() {
        let (block, laid, top) = (sheet.block(index), sheet.laid(index), sheet.top(index));
        let faded = block.marker == Marker::Task { checked: true };
        pieces.extend(laid.pieces.iter().map(|piece| EditorPiece {
            x: piece.x,
            y: top + piece.y,
            width: piece.width,
            height: piece.height,
            baseline: piece.baseline,
            line_factor: piece.line_factor,
            text: SharedString::from(piece.text.as_str()),
            family: SharedString::from(piece.family),
            size: piece.size,
            weight: piece.weight as i32,
            italic: piece.ink.italic,
            underline: piece.ink.underline,
            strike: piece.ink.strike,
            link: piece.ink.link,
            code: piece.ink.code,
            faded,
        }));
        if let Some(marker) = marker(block, laid, top) {
            markers.push(marker);
        }
        backdrops.extend(backdrop(sheet, index, block, laid, top));
    }
    // Table cells are drawn under their blocks, before anything else.
    let mut cells = Vec::new();
    if !range.is_empty() {
        for band in sheet.band_of(range.start)..=sheet.band_of(range.end - 1) {
            cells.extend(sheet.cells(band).into_iter().map(|cell| EditorBlock {
                x: cell.x,
                y: cell.y,
                // One pixel more, so neighbouring cells share their border line.
                width: cell.width + 1.0,
                height: cell.height + 1.0,
                kind: if cell.header {
                    EditorBackdrop::Header
                } else {
                    EditorBackdrop::Cell
                },
            }));
        }
    }
    cells.extend(backdrops);
    (pieces, markers, cells)
}

/// Block `index` for the screen reader. A card's title is its player's when that has come.
fn line(sheet: &Sheet, index: usize, details: &HashMap<String, Option<Details>>) -> EditorLine {
    let block = sheet.block(index);
    let mut line = EditorLine {
        index: i32::try_from(index).unwrap_or(i32::MAX),
        y: sheet.top(index),
        height: sheet.laid(index).height,
        kind: EditorLineKind::Paragraph,
        text: SharedString::from(block.text.as_str()),
        level: 0,
        number: 0,
        checked: false,
        quoted: block.quoted,
        row: 0,
        column: 0,
        header: false,
    };
    if let Some(card) = &block.card {
        let title = details
            .get(&card.url)
            .cloned()
            .flatten()
            .and_then(|details| details.title)
            .filter(|title| !title.is_empty())
            .or_else(|| (!card.title.is_empty()).then(|| card.title.clone()))
            .unwrap_or_else(|| card.url.clone());
        line.kind = EditorLineKind::Card;
        line.text = SharedString::from(format!("{title} · {}", card.source()));
        return line;
    }
    line.kind = match (&block.shape, &block.marker) {
        (Shape::Other(_), _) => EditorLineKind::Other,
        (_, Marker::Task { checked }) => {
            line.checked = *checked;
            EditorLineKind::Task
        }
        (_, Marker::Bullet) => EditorLineKind::Item,
        (_, Marker::Number(number)) => {
            line.number = i32::try_from(*number).unwrap_or(i32::MAX);
            EditorLineKind::Item
        }
        (Shape::Heading(level), _) => {
            line.level = i32::from(*level);
            EditorLineKind::Heading
        }
        (Shape::Code, _) => EditorLineKind::Code,
        (Shape::Paragraph, _) if block.cell.is_some() => EditorLineKind::Cell,
        (Shape::Paragraph, _) => EditorLineKind::Paragraph,
    };
    if let Some(cell) = &block.cell {
        line.row = i32::try_from(cell.row + 1).unwrap_or(i32::MAX);
        line.column = i32::from(cell.column) + 1;
        line.header = cell.header;
    }
    line
}

fn marker(block: &Block, laid: &Laid, top: f32) -> Option<EditorMarker> {
    let caret = laid.caret(0);
    let size = laid.kind.size;
    let (x, text, task, checked) = match &block.marker {
        Marker::None => return None,
        Marker::Bullet => (laid.left - 17.0, "•".to_owned(), false, false),
        Marker::Number(number) => (laid.left - 25.0, format!("{number}."), false, false),
        Marker::Task { checked } => (laid.left - 24.0, String::new(), true, *checked),
    };
    // A text is placed like the block's own first piece; a box sits in the first line's middle.
    let y = if task {
        top + caret.y + (caret.height - 16.0) / 2.0
    } else {
        top + caret.y
    };
    let (height, line_factor) = laid.pieces.first().map_or((caret.height, 1.0), |piece| {
        (piece.height, piece.line_factor)
    });
    Some(EditorMarker {
        x,
        y,
        height,
        line_factor,
        size,
        text: SharedString::from(text),
        task,
        checked,
    })
}

fn backdrop(sheet: &Sheet, index: usize, block: &Block, laid: &Laid, top: f32) -> Vec<EditorBlock> {
    let mut out = Vec::new();
    if block.quoted {
        // The bar runs through the gap above when the block above is quoted too.
        let above = index
            .checked_sub(1)
            .filter(|above| sheet.block(*above).quoted && sheet.block(*above).same_cell(block))
            .map_or(top, |above| sheet.top(above) + sheet.laid(above).height);
        let code = if block.shape == Shape::Code {
            CODE_PADDING.0
        } else {
            0.0
        };
        out.push(EditorBlock {
            x: (laid.left - code - QUOTE_INDENT).max(0.0),
            y: above,
            width: 3.0,
            height: top + laid.height - above,
            kind: EditorBackdrop::Quote,
        });
    }
    let kind = match block.shape {
        Shape::Code => EditorBackdrop::Code,
        Shape::Other(_) if block.card.is_some() => return out,
        Shape::Other(_) => EditorBackdrop::Other,
        Shape::Paragraph | Shape::Heading(_) => return out,
    };
    let x = if kind == EditorBackdrop::Code {
        laid.left - CODE_PADDING.0
    } else {
        laid.left
    };
    out.push(EditorBlock {
        x,
        y: top,
        width: laid.right - x,
        height: laid.height,
        kind,
    });
    out
}

/// A Slint key event as a caret key. Slint reports ⌘ as `control` on macOS and Ctrl as `meta`.
fn press(keys: Keys, event: &slint::language::KeyEvent) -> Option<Press> {
    let first = event.text.chars().next()?;
    let key = [
        (SlintKey::LeftArrow, Key::Left),
        (SlintKey::RightArrow, Key::Right),
        (SlintKey::UpArrow, Key::Up),
        (SlintKey::DownArrow, Key::Down),
        (SlintKey::Home, Key::Home),
        (SlintKey::End, Key::End),
        (SlintKey::PageUp, Key::PageUp),
        (SlintKey::PageDown, Key::PageDown),
        (SlintKey::Backspace, Key::Backspace),
        (SlintKey::Delete, Key::Delete),
        (SlintKey::Return, Key::Enter),
        (SlintKey::Tab, Key::Tab),
        (SlintKey::Backtab, Key::Tab),
    ]
    .into_iter()
    .find(|(slint, _)| char::from(*slint) == first)
    .map_or(Key::Char(first), |(_, key)| key);
    let modifiers = event.modifiers;
    let (control, meta) = match keys {
        Keys::Apple => (modifiers.meta, modifiers.control),
        Keys::Other => (modifiers.control, modifiers.meta),
    };
    let backtab = first == char::from(SlintKey::Backtab);
    Some(Press {
        key,
        shift: modifiers.shift || backtab,
        alt: modifiers.alt,
        control,
        meta,
    })
}
