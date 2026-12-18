//! The page document (ADR-0005, ADR-0034): the ProseMirror tree the web editor keeps in a Yjs
//! XML fragment, read into typed Rust values and written back.
//!
//! The node and mark types are those of the web editor's schema (`apps/client/src/lib/editor/
//! schema.ts`; [`Kind::ALL`] and [`MarkKind::ALL`] list them with their attributes). Nothing is
//! dropped on the way: attributes are kept as they are, typed or not (`blockId` and `date` on
//! process page lines, T3), and a node, attribute or mark this client does not know is carried
//! along unchanged (`Kind::Unknown`, `MarkKind::Unknown`), so a page written by a newer editor
//! survives being opened here.
//!
//! The model knows nothing about the interface; layout and input are built on top of it.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use yrs::types::Attrs;
use yrs::types::text::YChange;
use yrs::updates::decoder::Decode;
use yrs::{
    Any, Doc, OffsetKind, Options, Out, ReadTxn, StateVector, Text as _, Transact, TransactionMut,
    Update, Xml, XmlElementPrelim, XmlFragment, XmlFragmentRef, XmlOut, XmlTextPrelim,
};

/// The root holding the page body, as the web editor and the server name it.
pub const PAGE_FIELD: &str = "default";

/// The paragraph attributes the server writes on process page lines (T3). They tie a line to
/// its entry and must never be lost.
pub const SERVER_LINE_ATTRIBUTES: [&str; 2] = ["blockId", "date"];

/// An attribute or mark value, exactly as Yjs stores it.
pub type Value = Any;

/// A node's attributes. Ordered by name, so two trees compare and print the same way.
pub type Attributes = BTreeMap<String, Value>;

/// The marks on a piece of text, by name; the value holds the mark's attributes.
pub type Marks = BTreeMap<String, Value>;

/// One node of the page tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Element(Element),
    Text(Text),
}

/// A block or inline node: a paragraph, a list, a table cell, a line break…
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub kind: Kind,
    pub attributes: Attributes,
    pub children: Vec<Node>,
}

/// A run of text inside a block, split where its marks change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    pub runs: Vec<Run>,
    /// Attributes of the text node itself. The web editor writes none; kept in case another
    /// writer did.
    pub attributes: Attributes,
}

/// Content with one set of marks.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub insert: Insert,
    pub marks: Marks,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Insert {
    Text(String),
    /// A value embedded in the text. The web editor writes none (its inline nodes are elements);
    /// kept in case another writer did.
    Embed(Value),
}

/// A node type of the page schema.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Paragraph,
    Heading,
    Blockquote,
    BulletList,
    OrderedList,
    ListItem,
    TaskList,
    TaskItem,
    CodeBlock,
    HorizontalRule,
    HardBreak,
    Table,
    TableRow,
    TableHeader,
    TableCell,
    /// A player from an allowed provider (`Y4`).
    Embed,
    /// A card for any other link (`Y4`).
    LinkPreview,
    /// A node this client does not know, with its tag.
    Unknown(String),
}

impl Kind {
    /// The known node types.
    pub const ALL: [Self; 17] = [
        Self::Paragraph,
        Self::Heading,
        Self::Blockquote,
        Self::BulletList,
        Self::OrderedList,
        Self::ListItem,
        Self::TaskList,
        Self::TaskItem,
        Self::CodeBlock,
        Self::HorizontalRule,
        Self::HardBreak,
        Self::Table,
        Self::TableRow,
        Self::TableHeader,
        Self::TableCell,
        Self::Embed,
        Self::LinkPreview,
    ];

    #[must_use]
    pub fn from_tag(tag: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.tag() == tag)
            .unwrap_or_else(|| Self::Unknown(tag.to_owned()))
    }

    /// The element's name in the Yjs document.
    #[must_use]
    pub fn tag(&self) -> &str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Heading => "heading",
            Self::Blockquote => "blockquote",
            Self::BulletList => "bulletList",
            Self::OrderedList => "orderedList",
            Self::ListItem => "listItem",
            Self::TaskList => "taskList",
            Self::TaskItem => "taskItem",
            Self::CodeBlock => "codeBlock",
            Self::HorizontalRule => "horizontalRule",
            Self::HardBreak => "hardBreak",
            Self::Table => "table",
            Self::TableRow => "tableRow",
            Self::TableHeader => "tableHeader",
            Self::TableCell => "tableCell",
            Self::Embed => "embed",
            Self::LinkPreview => "linkPreview",
            Self::Unknown(tag) => tag,
        }
    }

    /// The attributes the schema gives this type, sorted.
    #[must_use]
    pub fn attribute_names(&self) -> &'static [&'static str] {
        match self {
            Self::Paragraph => &SERVER_LINE_ATTRIBUTES,
            Self::Heading => &["level"],
            Self::OrderedList => &["start", "type"],
            Self::TaskItem => &["checked"],
            Self::CodeBlock => &["language"],
            Self::TableHeader | Self::TableCell => &["align", "colspan", "colwidth", "rowspan"],
            Self::Embed => &["provider", "src", "url"],
            Self::LinkPreview => &["description", "image", "site", "title", "url"],
            _ => &[],
        }
    }

    /// Whether it sits among the letters of a block rather than being a block itself.
    #[must_use]
    pub fn is_inline(&self) -> bool {
        matches!(self, Self::HardBreak)
    }
}

/// A mark type of the page schema.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MarkKind {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Link,
    /// A mark this client does not know, with its name.
    Unknown(String),
}

impl MarkKind {
    /// The known mark types.
    pub const ALL: [Self; 6] = [
        Self::Bold,
        Self::Italic,
        Self::Underline,
        Self::Strike,
        Self::Code,
        Self::Link,
    ];

    #[must_use]
    pub fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .unwrap_or_else(|| Self::Unknown(name.to_owned()))
    }

    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::Underline => "underline",
            Self::Strike => "strike",
            Self::Code => "code",
            Self::Link => "link",
            Self::Unknown(name) => name,
        }
    }

    /// The attributes the schema gives this mark, sorted.
    #[must_use]
    pub fn attribute_names(&self) -> &'static [&'static str] {
        match self {
            Self::Link => &["class", "href", "rel", "target", "title"],
            _ => &[],
        }
    }
}

impl Element {
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            attributes: Attributes::new(),
            children: Vec::new(),
        }
    }

    /// A string attribute.
    #[must_use]
    pub fn text_attribute(&self, name: &str) -> Option<&str> {
        match self.attributes.get(name)? {
            Any::String(value) => Some(value),
            _ => None,
        }
    }

    /// A number attribute; Yjs may hold a number written as text.
    #[must_use]
    pub fn number_attribute(&self, name: &str) -> Option<f64> {
        match self.attributes.get(name)? {
            Any::Number(number) => number.as_f64(),
            Any::String(value) => value.parse().ok(),
            _ => None,
        }
    }

    /// A heading's level, 1–6; 1 when missing or out of range.
    #[must_use]
    pub fn level(&self) -> u8 {
        match self.number_attribute("level") {
            Some(level) if (1.0..=6.0).contains(&level) => level as u8,
            _ => 1,
        }
    }

    /// A numbered list's first number; 1 when missing.
    #[must_use]
    pub fn start(&self) -> i64 {
        self.number_attribute("start")
            .filter(|start| start.is_finite())
            .map_or(1, |start| start as i64)
    }

    /// Whether a to-do item is ticked.
    #[must_use]
    pub fn checked(&self) -> bool {
        matches!(self.attributes.get("checked"), Some(Any::Bool(true)))
    }

    /// The entry a process page line belongs to (T3).
    #[must_use]
    pub fn block_id(&self) -> Option<&str> {
        self.text_attribute("blockId")
    }

    /// The day of a process page line (T3).
    #[must_use]
    pub fn date(&self) -> Option<&str> {
        self.text_attribute("date")
    }
}

impl Run {
    #[must_use]
    pub fn text(text: &str) -> Self {
        Self {
            insert: Insert::Text(text.to_owned()),
            marks: Marks::new(),
        }
    }

    /// The marks by type.
    pub fn mark_kinds(&self) -> impl Iterator<Item = MarkKind> + '_ {
        self.marks.keys().map(|name| MarkKind::from_name(name))
    }
}

/// The update bytes were not a Yjs update.
#[derive(Debug)]
pub struct Unreadable(String);

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the page cannot be read: {}", self.0)
    }
}

impl std::error::Error for Unreadable {}

/// A page: its Yjs document and the tree in it.
pub struct Page {
    doc: Doc,
    root: XmlFragmentRef,
}

impl Default for Page {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Page").finish_non_exhaustive()
    }
}

/// The origin of changes that came from elsewhere: they are not sent back, nor undone here.
pub const REMOTE: &str = "remote";

impl Page {
    /// An empty page. Offsets count UTF-16 units, as Yjs does in the web editor; otherwise the
    /// same position would mean different letters on the two sides.
    #[must_use]
    pub fn new() -> Self {
        let doc = Doc::with_options(Options {
            offset_kind: OffsetKind::Utf16,
            ..Options::default()
        });
        let root = doc.get_or_insert_xml_fragment(PAGE_FIELD);
        Self { doc, root }
    }

    /// A page saved as a Yjs update (`GET /pages/{id}`, `/collab`).
    ///
    /// # Errors
    /// When the bytes are not a Yjs update.
    pub fn open(update: &[u8]) -> Result<Self, Unreadable> {
        let page = Self::new();
        page.apply(update)?;
        Ok(page)
    }

    /// Takes in an update from elsewhere.
    ///
    /// # Errors
    /// When the bytes are not a Yjs update.
    pub fn apply(&self, update: &[u8]) -> Result<(), Unreadable> {
        let update = Update::decode_v1(update).map_err(|error| Unreadable(error.to_string()))?;
        self.doc
            .transact_mut_with(yrs::Origin::from(REMOTE))
            .apply_update(update)
            .map_err(|error| Unreadable(error.to_string()))
    }

    /// The whole page as one Yjs update.
    #[must_use]
    pub fn save(&self) -> Vec<u8> {
        self.doc
            .transact()
            .encode_state_as_update_v1(&StateVector::default())
    }

    /// The Yjs document, for edits and the collaboration connection.
    #[must_use]
    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    /// The body as a tree.
    #[must_use]
    pub fn read(&self) -> Vec<Node> {
        let txn = self.doc.transact();
        read_children(&txn, self.root.children(&txn))
    }

    /// Adds `nodes` at the end of the body.
    pub fn append(&self, nodes: &[Node]) {
        let mut txn = self.doc.transact_mut();
        for node in nodes {
            let at = self.root.len(&txn);
            write_at(&mut txn, &self.root, at, node);
        }
    }

    /// The fragment holding the body.
    pub(crate) fn root(&self) -> &XmlFragmentRef {
        &self.root
    }
}

fn read_children<T: ReadTxn>(txn: &T, children: impl Iterator<Item = XmlOut>) -> Vec<Node> {
    children.filter_map(|child| read_node(txn, child)).collect()
}

fn read_node<T: ReadTxn>(txn: &T, node: XmlOut) -> Option<Node> {
    match node {
        XmlOut::Element(element) => Some(Node::Element(Element {
            kind: Kind::from_tag(element.tag()),
            attributes: read_attributes(element.attributes(txn)),
            children: read_children(txn, element.children(txn)),
        })),
        XmlOut::Text(text) => {
            let mut runs: Vec<Run> = Vec::new();
            for diff in text.diff(txn, YChange::identity) {
                let marks = diff
                    .attributes
                    .map(|marks| sorted(*marks))
                    .unwrap_or_default();
                let insert = match diff.insert {
                    Out::Any(Any::String(text)) => Insert::Text(text.to_string()),
                    Out::Any(value) => Insert::Embed(value),
                    // A shared type inside text: ProseMirror never writes one.
                    _ => continue,
                };
                runs.push(Run { insert, marks });
            }
            Some(Node::Text(Text {
                runs,
                attributes: read_attributes(text.attributes(txn)),
            }))
        }
        // A fragment inside the tree: ProseMirror never writes one.
        XmlOut::Fragment(_) => None,
    }
}

fn read_attributes<'a>(attributes: impl Iterator<Item = (&'a str, Out)>) -> Attributes {
    attributes
        .filter_map(|(name, value)| match value {
            Out::Any(value) => Some((name.to_owned(), value)),
            // A shared type as an attribute: ProseMirror never writes one.
            _ => None,
        })
        .collect()
}

fn sorted(marks: Attrs) -> Marks {
    marks
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

/// Writes `node` as the `index`th child of `parent`.
pub(crate) fn write_at(
    txn: &mut TransactionMut<'_>,
    parent: &impl XmlFragment,
    index: u32,
    node: &Node,
) {
    match node {
        Node::Element(element) => {
            let written = parent.insert(txn, index, XmlElementPrelim::empty(element.kind.tag()));
            for (name, value) in &element.attributes {
                written.insert_attribute(txn, name.as_str(), value.clone());
            }
            for (at, child) in element.children.iter().enumerate() {
                write_at(txn, &written, at as u32, child);
            }
        }
        Node::Text(text) => {
            let written = parent.insert(txn, index, XmlTextPrelim::new(""));
            for (name, value) in &text.attributes {
                written.insert_attribute(txn, name.as_str(), value.clone());
            }
            for run in &text.runs {
                let at = written.len(txn);
                // Always with explicit marks: plain text written after a bold run is not bold.
                let marks: Attrs = run
                    .marks
                    .iter()
                    .map(|(name, value)| (Arc::from(name.as_str()), value.clone()))
                    .collect();
                match &run.insert {
                    Insert::Text(chunk) => {
                        written.insert_with_attributes(txn, at, chunk, marks);
                    }
                    Insert::Embed(value) => {
                        written.insert_embed_with_attributes(txn, at, value.clone(), marks);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
