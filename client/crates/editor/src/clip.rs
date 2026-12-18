//! What goes through the clipboard (`Y4`, T8.6.6): the selection as plain text and as HTML, and
//! pasted HTML, Markdown or plain text as page blocks.
//!
//! Pasted HTML is cleaned: only what the page schema has is kept (paragraphs, headings, lists,
//! to-do lists, quotes, code, tables, rules, and the bold, italic, underline, strike, code and
//! link formats); scripts, styles, pictures, frames and every attribute but a safe link's address
//! are dropped. The blocks built follow the web editor's schema, as commands' trees do.

use std::collections::HashMap;
use std::sync::Arc;

use crate::blocks::{Block, OBJECT};
use crate::caret::Selection;
use crate::document::{Element, Insert, Kind, MarkKind, Marks, Node, Value};
use crate::tree::{concat_inline, empty, is_item, is_list, is_textblock, plain_mark, text_piece};

/// What the clipboard holds or gets: plain text, HTML, or both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clip {
    pub text: Option<String>,
    pub html: Option<String>,
}

/// The system clipboard, as the platform gives it.
pub trait Clipboard {
    fn read(&self) -> Clip;
    fn write(&self, clip: &Clip);
}

/// A link address that may be opened and written into the page: `http` and `https` only, as in
/// the web editor. Anything else (`javascript:`, `file:`, `data:`…) is refused.
#[must_use]
pub fn safe_link(address: &str) -> Option<String> {
    let address = address.trim();
    let (scheme, rest) = address.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    let host_follows = rest.starts_with("//") && rest.len() > 2;
    let printable = !address.chars().any(|c| c.is_control() || c.is_whitespace());
    ((scheme == "http" || scheme == "https") && host_follows && printable)
        .then(|| format!("{scheme}:{rest}"))
}

/// A link mark's value, with the attributes the web editor writes.
#[must_use]
pub fn link_mark(href: &str) -> Value {
    let mut map = HashMap::new();
    map.insert("href".to_owned(), Value::from(href));
    map.insert("target".to_owned(), Value::from("_blank"));
    map.insert(
        "rel".to_owned(),
        Value::from("noopener noreferrer nofollow"),
    );
    Value::Map(Arc::new(map))
}

/// The address of a link mark.
#[must_use]
pub fn link_of(marks: &Marks) -> Option<String> {
    match marks.get(MarkKind::Link.name())? {
        Value::Map(map) => match map.get("href")? {
            Value::String(href) => Some(href.to_string()),
            _ => None,
        },
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Copying.

/// The selected text, one line per block; inline objects are left out.
#[must_use]
pub fn selected_text(blocks: &[Block], selection: Selection) -> String {
    let (start, end) = selection.ordered();
    let mut lines = Vec::new();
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
        let piece = block.text.get(from..to).unwrap_or_default();
        lines.push(piece.replace(OBJECT, ""));
    }
    lines.join("\n")
}

/// The part of the tree the selection covers, with the blocks around it kept as they are.
#[must_use]
pub fn selected_tree(tree: &[Node], blocks: &[Block], selection: Selection) -> Vec<Node> {
    let (start, end) = selection.ordered();
    let (Some(first), Some(last)) = (blocks.get(start.block), blocks.get(end.block)) else {
        return Vec::new();
    };
    cut(
        tree,
        Some((&first.path, start.offset)),
        Some((&last.path, end.offset)),
    )
}

type Edge<'a> = Option<(&'a [usize], usize)>;

fn cut(children: &[Node], start: Edge<'_>, end: Edge<'_>) -> Vec<Node> {
    if children.is_empty() {
        return Vec::new();
    }
    let from = start
        .and_then(|(path, _)| path.first().copied())
        .unwrap_or(0);
    let to = end
        .and_then(|(path, _)| path.first().copied())
        .unwrap_or(children.len() - 1)
        .min(children.len() - 1);
    let mut out = Vec::new();
    for (index, child) in children.iter().enumerate().take(to + 1).skip(from) {
        let inner = |edge: Edge<'_>, at: usize| -> Option<(Vec<usize>, usize)> {
            let (path, offset) = edge?;
            (path.first() == Some(&at)).then(|| (path[1..].to_vec(), offset))
        };
        let (from_here, to_here) = (inner(start, index), inner(end, index));
        let Node::Element(element) = child else {
            out.push(child.clone());
            continue;
        };
        let mut copy = element.clone();
        if is_textblock(&element.kind) {
            let begin = from_here.as_ref().map_or(0, |(_, offset)| *offset);
            let finish = to_here.as_ref().map_or(usize::MAX, |(_, offset)| *offset);
            let (_, rest) = crate::tree::split_inline(element.children.clone(), begin);
            let (middle, _) = crate::tree::split_inline(rest, finish.saturating_sub(begin));
            copy.children = middle;
        } else {
            copy.children = cut(
                &element.children,
                from_here
                    .as_ref()
                    .map(|(path, offset)| (path.as_slice(), *offset)),
                to_here
                    .as_ref()
                    .map(|(path, offset)| (path.as_slice(), *offset)),
            );
        }
        out.push(Node::Element(copy));
    }
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Page blocks as HTML, the way the web editor writes them, so other apps and the web editor
/// keep the formats.
#[must_use]
pub fn to_html(nodes: &[Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        html_node(node, &mut out);
    }
    out
}

fn html_node(node: &Node, out: &mut String) {
    let Node::Element(element) = node else {
        return;
    };
    let inner = |out: &mut String| {
        for child in &element.children {
            html_node(child, out);
        }
    };
    let wrap = |tag: &str, attributes: &str, out: &mut String| {
        out.push_str(&format!("<{tag}{attributes}>"));
        inner(out);
        out.push_str(&format!("</{tag}>"));
    };
    match &element.kind {
        Kind::Paragraph => {
            out.push_str("<p>");
            html_inline(&element.children, out);
            out.push_str("</p>");
        }
        Kind::Heading => {
            let level = element.level();
            out.push_str(&format!("<h{level}>"));
            html_inline(&element.children, out);
            out.push_str(&format!("</h{level}>"));
        }
        Kind::CodeBlock => {
            out.push_str("<pre><code>");
            out.push_str(&escape(&crate::tree::plain(&element.children)));
            out.push_str("</code></pre>");
        }
        Kind::BulletList => wrap("ul", "", out),
        Kind::OrderedList => {
            let start = element.start();
            let attributes = if start == 1 {
                String::new()
            } else {
                format!(" start=\"{start}\"")
            };
            wrap("ol", &attributes, out);
        }
        Kind::TaskList => wrap("ul", " data-type=\"taskList\"", out),
        Kind::ListItem => wrap("li", "", out),
        Kind::TaskItem => {
            let checked = element.checked();
            wrap(
                "li",
                &format!(" data-type=\"taskItem\" data-checked=\"{checked}\""),
                out,
            );
        }
        Kind::Blockquote => wrap("blockquote", "", out),
        Kind::HorizontalRule => out.push_str("<hr>"),
        Kind::Table => wrap("table", "", out),
        Kind::TableRow => wrap("tr", "", out),
        Kind::TableHeader => wrap("th", "", out),
        Kind::TableCell => wrap("td", "", out),
        _ => inner(out),
    }
}

fn html_inline(children: &[Node], out: &mut String) {
    for node in children {
        match node {
            Node::Text(text) => {
                for run in &text.runs {
                    let Insert::Text(value) = &run.insert else {
                        continue;
                    };
                    let mut open = String::new();
                    let mut close = String::new();
                    for (tag, kind) in [
                        ("strong", MarkKind::Bold),
                        ("em", MarkKind::Italic),
                        ("u", MarkKind::Underline),
                        ("s", MarkKind::Strike),
                        ("code", MarkKind::Code),
                    ] {
                        if run.marks.contains_key(kind.name()) {
                            open.push_str(&format!("<{tag}>"));
                            close.insert_str(0, &format!("</{tag}>"));
                        }
                    }
                    if let Some(href) = link_of(&run.marks).and_then(|href| safe_link(&href)) {
                        open.insert_str(0, &format!("<a href=\"{}\">", escape(&href)));
                        close.push_str("</a>");
                    }
                    out.push_str(&open);
                    out.push_str(&escape(value));
                    out.push_str(&close);
                }
            }
            Node::Element(element) if element.kind == Kind::HardBreak => out.push_str("<br>"),
            Node::Element(_) => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pasting.

/// What pasting `clip` puts in: its HTML cleaned, else its text read as Markdown when it looks
/// like Markdown, else as plain lines. `plain` takes only the text, as Shift+Mod+V does.
#[must_use]
pub fn pasted(clip: &Clip, plain: bool) -> Vec<Node> {
    if !plain && let Some(html) = clip.html.as_deref().filter(|html| !html.trim().is_empty()) {
        let nodes = from_html(html);
        if !nodes.is_empty() {
            return nodes;
        }
    }
    let Some(text) = clip.text.as_deref() else {
        return Vec::new();
    };
    if !plain && looks_like_markdown(text) {
        from_markdown(text)
    } else {
        from_text(text)
    }
}

/// Plain text: every line a paragraph.
#[must_use]
pub fn from_text(text: &str) -> Vec<Node> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    text.split('\n')
        .map(|line| paragraph(text_piece(line, Marks::new())))
        .collect()
}

/// Whether text is likely written in Markdown: a block marker at a line's start, or a pair of
/// inline marks. Ordinary text with a star or a dash in it stays plain.
#[must_use]
pub fn looks_like_markdown(text: &str) -> bool {
    let block = text.lines().any(|line| {
        let line = line.trim_start();
        let numbered = line.split_once(". ").is_some_and(|(number, _)| {
            !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
        });
        [
            "# ", "## ", "### ", "- ", "* ", "+ ", "> ", "```", "|", "- [ ] ", "- [x] ",
        ]
        .iter()
        .any(|start| line.starts_with(start))
            || numbered
    });
    let inline = ["**", "__", "~~", "`", "]("]
        .iter()
        .any(|mark| text.matches(mark).count() >= if *mark == "](" { 1 } else { 2 });
    block || inline
}

fn paragraph(children: Vec<Node>) -> Node {
    Node::Element(Element {
        children,
        ..Element::new(Kind::Paragraph)
    })
}

/// Builds page blocks from a stream of opening and closing structure and text, keeping to the
/// schema: lists hold items, items start with a paragraph, tables hold rows of cells, nothing
/// is left empty, and no table goes inside a table.
#[derive(Default)]
struct Builder {
    out: Vec<Node>,
    frames: Vec<Element>,
    /// The text block being filled: its element, and the code text when it is a code block.
    open: Option<Element>,
    code: Option<String>,
    marks: Vec<(MarkKind, Option<String>)>,
    /// Tables inside a table are read as their cells' blocks.
    tables: usize,
    /// Whether the open row is a header row (Markdown's).
    header_row: bool,
    /// The depths of lists made for an item that had none; such a list ends with its item.
    made_lists: Vec<usize>,
}

impl Builder {
    fn current_marks(&self) -> Marks {
        let mut marks = Marks::new();
        for (kind, href) in &self.marks {
            match kind {
                MarkKind::Link => {
                    if let Some(href) = href {
                        marks.insert(kind.name().to_owned(), link_mark(href));
                    }
                }
                // Code keeps every other mark away, as in the web editor.
                MarkKind::Code => {
                    marks.clear();
                    marks.insert(kind.name().to_owned(), plain_mark());
                    return marks;
                }
                _ => {
                    marks.insert(kind.name().to_owned(), plain_mark());
                }
            }
        }
        marks
    }

    fn text(&mut self, value: &str, collapse: bool) {
        if let Some(code) = &mut self.code {
            code.push_str(value);
            return;
        }
        let value = if collapse {
            let mut collapsed = String::new();
            let mut space = false;
            // Only HTML's white space folds; a no-break space stays.
            for character in value.chars() {
                if character.is_ascii_whitespace() {
                    space = true;
                } else {
                    if space {
                        collapsed.push(' ');
                    }
                    space = false;
                    collapsed.push(character);
                }
            }
            if space {
                collapsed.push(' ');
            }
            let starting = self
                .open
                .as_ref()
                .is_none_or(|open| open.children.is_empty() || ends_with_break(&open.children));
            if starting {
                collapsed.trim_start_matches(' ').to_owned()
            } else {
                collapsed
            }
        } else {
            value.to_owned()
        };
        if value.is_empty() {
            return;
        }
        let marks = self.current_marks();
        let open = self.textblock();
        open.children = concat_inline(
            std::mem::take(&mut open.children),
            text_piece(&value, marks),
        );
    }

    fn hard_break(&mut self) {
        if let Some(code) = &mut self.code {
            code.push('\n');
            return;
        }
        let open = self.textblock();
        open.children.push(empty(Kind::HardBreak));
    }

    /// The open text block, a new paragraph when there is none.
    fn textblock(&mut self) -> &mut Element {
        self.open
            .get_or_insert_with(|| Element::new(Kind::Paragraph))
    }

    /// Starts a heading or a code block.
    fn start_textblock(&mut self, element: Element) {
        self.flush();
        if element.kind == Kind::CodeBlock {
            self.code = Some(String::new());
        }
        self.open = Some(element);
    }

    /// Puts the open text block into the page; spaces at its end go.
    fn flush(&mut self) {
        let Some(mut element) = self.open.take() else {
            return;
        };
        if let Some(code) = self.code.take() {
            let code = code.trim_end_matches('\n');
            element.children = text_piece(code, Marks::new());
        } else {
            trim_end(&mut element.children);
            if element.children.is_empty() && element.kind == Kind::Paragraph {
                return;
            }
        }
        self.push(Node::Element(element));
    }

    /// Puts a block where it can go: into an item of an open list, a cell of an open table.
    fn push(&mut self, node: Node) {
        let kind = match &node {
            Node::Element(element) => Some(element.kind.clone()),
            Node::Text(_) => None,
        };
        while let Some(top) = self.frames.last() {
            let fits = match &kind {
                Some(kind) if is_item(kind) => is_list(&top.kind),
                Some(Kind::TableRow) => top.kind == Kind::Table,
                Some(Kind::TableCell | Kind::TableHeader) => top.kind == Kind::TableRow,
                _ => false,
            };
            if fits {
                break;
            }
            let missing = if is_list(&top.kind) {
                Some(crate::tree::item_of(&top.kind))
            } else if top.kind == Kind::Table {
                Some(Kind::TableRow)
            } else if top.kind == Kind::TableRow {
                Some(if self.header_row {
                    Kind::TableHeader
                } else {
                    Kind::TableCell
                })
            } else {
                None
            };
            match missing {
                Some(kind) => self.frames.push(crate::commands::fresh(kind)),
                None => break,
            }
        }
        match self.frames.last_mut() {
            Some(top) => top.children.push(node),
            None => self.out.push(node),
        }
    }

    fn has(&self, test: impl Fn(&Kind) -> bool) -> bool {
        self.frames.iter().any(|frame| test(&frame.kind))
    }

    /// Closes frames until the innermost one is accepted by `test`; it must be open.
    fn pop_to(&mut self, test: impl Fn(&Kind) -> bool) {
        while self.frames.last().is_some_and(|top| !test(&top.kind)) {
            self.pop();
        }
    }

    /// Closes frames down to and with the innermost one `test` accepts, if one is open.
    fn pop_through(&mut self, test: impl Fn(&Kind) -> bool) {
        if !self.has(&test) {
            return;
        }
        self.pop_to(&test);
        self.pop();
    }

    fn open_frame(&mut self, mut kind: Kind) {
        self.flush();
        let cell = matches!(kind, Kind::TableCell | Kind::TableHeader);
        match &kind {
            Kind::Table => {
                self.tables += 1;
                if self.tables > 1 {
                    return;
                }
            }
            Kind::TableRow | Kind::TableCell | Kind::TableHeader => {
                if self.tables != 1 || !self.has(|frame| *frame == Kind::Table) {
                    return;
                }
                if kind == Kind::TableRow {
                    self.pop_to(|frame| *frame == Kind::Table);
                } else {
                    self.pop_to(|frame| matches!(frame, Kind::Table | Kind::TableRow));
                    if self
                        .frames
                        .last()
                        .is_some_and(|top| top.kind == Kind::Table)
                    {
                        self.frames.push(Element::new(Kind::TableRow));
                    }
                }
            }
            // An item ends the one before it in its list; outside a list it makes one.
            item if is_item(item) => {
                if self.has(is_list) {
                    self.pop_to(is_list);
                    // An item is of its list's kind.
                    if let Some(list) = self.frames.last() {
                        kind = crate::tree::item_of(&list.kind);
                    }
                } else {
                    self.made_lists.push(self.frames.len());
                    self.frames
                        .push(crate::commands::fresh(if *item == Kind::TaskItem {
                            Kind::TaskList
                        } else {
                            Kind::BulletList
                        }));
                }
            }
            _ => {}
        }
        let mut element = crate::commands::fresh(kind);
        if cell {
            element
                .attributes
                .insert("colspan".to_owned(), crate::commands::number(1));
            element
                .attributes
                .insert("rowspan".to_owned(), crate::commands::number(1));
        }
        self.frames.push(element);
    }

    fn close_frame(&mut self, kind: &Kind) {
        self.flush();
        match kind {
            Kind::Table => {
                self.tables = self.tables.saturating_sub(1);
                if self.tables > 0 {
                    return;
                }
            }
            Kind::TableRow | Kind::TableCell | Kind::TableHeader if self.tables > 1 => return,
            _ => {}
        }
        let item = is_item(kind);
        let kind = kind.clone();
        self.pop_through(move |frame| match &kind {
            kind if is_list(kind) => is_list(frame),
            kind if is_item(kind) => is_item(frame),
            Kind::TableCell | Kind::TableHeader => {
                matches!(frame, Kind::TableCell | Kind::TableHeader)
            }
            kind => frame == kind,
        });
        if item && self.made_lists.last() == Some(&(self.frames.len().wrapping_sub(1))) {
            self.pop();
        }
    }

    /// Closes the innermost frame, fitting it to the schema; an empty one goes.
    fn pop(&mut self) {
        let Some(mut element) = self.frames.pop() else {
            return;
        };
        if self.made_lists.last() == Some(&self.frames.len()) {
            self.made_lists.pop();
        }
        let keep = match &element.kind {
            kind if is_item(kind) => {
                let starts = matches!(element.children.first(), Some(Node::Element(first)) if first.kind == Kind::Paragraph);
                if !starts {
                    element.children.insert(0, empty(Kind::Paragraph));
                }
                true
            }
            Kind::TableCell | Kind::TableHeader => {
                if element.children.is_empty() {
                    element.children.push(empty(Kind::Paragraph));
                }
                true
            }
            _ => !element.children.is_empty(),
        };
        if element.kind == Kind::TableRow {
            self.header_row = false;
        }
        if keep {
            self.push(Node::Element(element));
        }
    }

    fn finish(mut self) -> Vec<Node> {
        self.flush();
        while !self.frames.is_empty() {
            self.pop();
        }
        self.out
    }
}

fn ends_with_break(children: &[Node]) -> bool {
    matches!(children.last(), Some(Node::Element(e)) if e.kind == Kind::HardBreak)
}

/// Takes the spaces off the end of inline content.
fn trim_end(children: &mut Vec<Node>) {
    while let Some(Node::Text(text)) = children.last_mut() {
        let Some(run) = text.runs.last_mut() else {
            children.pop();
            continue;
        };
        if let Insert::Text(value) = &mut run.insert {
            let trimmed = value
                .trim_end_matches(|c: char| c.is_ascii_whitespace())
                .len();
            value.truncate(trimmed);
            if value.is_empty() {
                text.runs.pop();
                if text.runs.is_empty() {
                    children.pop();
                }
                continue;
            }
        }
        break;
    }
}

// --- HTML -------------------------------------------------------------------------------------

/// Cleaned HTML as page blocks.
#[must_use]
pub fn from_html(html: &str) -> Vec<Node> {
    let mut builder = Builder::default();
    let mut tags: Vec<String> = Vec::new();
    let mut pre = 0_usize;
    for token in tokens(html) {
        match token {
            Token::Text(text) => builder.text(&text, pre == 0),
            Token::Open(tag, attributes) => {
                let mark = mark_of(&tag, &attributes);
                if let Some(mark) = mark {
                    builder.marks.push(mark);
                    tags.push(tag.clone());
                }
                open_html(&mut builder, &tag, &attributes, &mut pre);
            }
            Token::Close(tag) => {
                if let Some(at) = tags.iter().rposition(|open| *open == tag) {
                    tags.remove(at);
                    builder.marks.remove(at);
                }
                close_html(&mut builder, &tag, &mut pre);
            }
        }
    }
    builder.finish()
}

fn style_of(attributes: &[(String, String)]) -> &str {
    attributes
        .iter()
        .find(|(name, _)| name == "style")
        .map_or("", |(_, value)| value.as_str())
}

fn attribute<'a>(attributes: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

/// The format an inline tag gives; Google Docs and Word write theirs in `style`.
fn mark_of(tag: &str, attributes: &[(String, String)]) -> Option<(MarkKind, Option<String>)> {
    let style = style_of(attributes).replace(' ', "").to_ascii_lowercase();
    let kind = match tag {
        "strong" if !style.contains("font-weight:normal") => MarkKind::Bold,
        "b" if !style.contains("font-weight:normal") && !style.contains("font-weight:400") => {
            MarkKind::Bold
        }
        "em" | "i" => MarkKind::Italic,
        "u" | "ins" => MarkKind::Underline,
        "s" | "strike" | "del" => MarkKind::Strike,
        "code" | "kbd" | "samp" => MarkKind::Code,
        "a" => {
            let href = attribute(attributes, "href").and_then(safe_link)?;
            return Some((MarkKind::Link, Some(href)));
        }
        "span" => {
            if style.contains("font-weight:bold")
                || style.contains("font-weight:700")
                || style.contains("font-weight:600")
            {
                MarkKind::Bold
            } else if style.contains("font-style:italic") {
                MarkKind::Italic
            } else if style.contains("line-through") {
                MarkKind::Strike
            } else if style.contains("text-decoration:underline") {
                MarkKind::Underline
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some((kind, None))
}

fn open_html(builder: &mut Builder, tag: &str, attributes: &[(String, String)], pre: &mut usize) {
    match tag {
        "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "nav"
        | "figure" | "figcaption" | "dt" | "dd" | "address" => builder.flush(),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let level = i64::from(tag.as_bytes()[1] - b'0');
            let mut heading = Element::new(Kind::Heading);
            heading
                .attributes
                .insert("level".to_owned(), crate::commands::number(level));
            builder.start_textblock(heading);
        }
        "pre" => {
            *pre += 1;
            if *pre == 1 {
                builder.start_textblock(Element::new(Kind::CodeBlock));
            }
        }
        "br" => builder.hard_break(),
        "hr" => {
            builder.flush();
            builder.push(empty(Kind::HorizontalRule));
        }
        "ul" if attribute(attributes, "data-type") == Some("taskList") => {
            builder.open_frame(Kind::TaskList);
        }
        "ul" | "menu" => builder.open_frame(Kind::BulletList),
        "ol" => {
            builder.open_frame(Kind::OrderedList);
            let start = attribute(attributes, "start")
                .and_then(|start| start.trim().parse::<i64>().ok())
                .unwrap_or(1);
            if let Some(list) = builder.frames.last_mut() {
                list.attributes
                    .insert("start".to_owned(), crate::commands::number(start));
            }
        }
        "li" => {
            let task = builder
                .frames
                .last()
                .is_some_and(|top| top.kind == Kind::TaskList)
                || attribute(attributes, "data-type") == Some("taskItem");
            builder.open_frame(if task { Kind::TaskItem } else { Kind::ListItem });
            if let Some(item) = builder.frames.last_mut()
                && item.kind == Kind::TaskItem
            {
                let checked = attribute(attributes, "data-checked") == Some("true");
                item.attributes
                    .insert("checked".to_owned(), Value::Bool(checked));
            }
        }
        "input" if attribute(attributes, "type") == Some("checkbox") => {
            // A to-do written as a checkbox in an item (GitHub's).
            let checked = attributes.iter().any(|(name, _)| name == "checked");
            make_task(builder, checked);
        }
        "blockquote" => builder.open_frame(Kind::Blockquote),
        "table" => builder.open_frame(Kind::Table),
        "tr" => builder.open_frame(Kind::TableRow),
        "td" => builder.open_frame(Kind::TableCell),
        "th" => builder.open_frame(Kind::TableHeader),
        _ => {}
    }
}

fn close_html(builder: &mut Builder, tag: &str, pre: &mut usize) {
    match tag {
        "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "nav"
        | "figure" | "figcaption" | "dt" | "dd" | "address" | "h1" | "h2" | "h3" | "h4" | "h5"
        | "h6" => builder.flush(),
        "pre" => {
            *pre = pre.saturating_sub(1);
            if *pre == 0 {
                builder.flush();
            }
        }
        "ul" | "ol" | "menu" => builder.close_frame(&Kind::BulletList),
        "li" => builder.close_frame(&Kind::ListItem),
        "blockquote" => builder.close_frame(&Kind::Blockquote),
        "table" => builder.close_frame(&Kind::Table),
        "tr" => builder.close_frame(&Kind::TableRow),
        "td" | "th" => builder.close_frame(&Kind::TableCell),
        _ => {}
    }
}

/// Turns the open item and its list into a to-do item and list.
fn make_task(builder: &mut Builder, checked: bool) {
    let count = builder.frames.len();
    if count < 2 || !is_item(&builder.frames[count - 1].kind) {
        return;
    }
    let item = &mut builder.frames[count - 1];
    item.kind = Kind::TaskItem;
    item.attributes
        .insert("checked".to_owned(), Value::Bool(checked));
    let list = &mut builder.frames[count - 2];
    if list.kind != Kind::TaskList {
        list.kind = Kind::TaskList;
        list.attributes.clear();
        for item in &mut list.children {
            if let Node::Element(item) = item {
                item.kind = Kind::TaskItem;
                item.attributes
                    .insert("checked".to_owned(), Value::Bool(false));
            }
        }
    }
}

enum Token {
    Text(String),
    Open(String, Vec<(String, String)>),
    Close(String),
}

/// The contents of these elements are not text of the page.
const SKIPPED: [&str; 9] = [
    "script", "style", "head", "title", "template", "svg", "math", "noscript", "iframe",
];

/// A forgiving HTML reader: tags with their attributes, text with its character references.
fn tokens(html: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut rest = html;
    let mut skipping: Option<String> = None;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            if skipping.is_none() {
                out.push(Token::Text(decode(rest)));
            }
            break;
        };
        if at > 0 && skipping.is_none() {
            out.push(Token::Text(decode(&rest[..at])));
        }
        rest = &rest[at..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(end) = tag_end(rest) else {
            if skipping.is_none() {
                out.push(Token::Text(decode(rest)));
            }
            break;
        };
        let inside = &rest[1..end];
        rest = &rest[end + 1..];
        if inside.starts_with('!') || inside.starts_with('?') {
            continue;
        }
        let closing = inside.starts_with('/');
        let inside = inside.trim_start_matches('/');
        let name_end = inside
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(inside.len());
        let name = inside[..name_end].to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        if let Some(skipped) = &skipping {
            if closing && name == *skipped {
                skipping = None;
            }
            continue;
        }
        if closing {
            out.push(Token::Close(name));
        } else if SKIPPED.contains(&name.as_str()) {
            if !inside.trim_end().ends_with('/') {
                skipping = Some(name);
            }
        } else {
            out.push(Token::Open(name, attributes(&inside[name_end..])));
        }
    }
    out
}

/// Where the tag that starts `text` ends, past quoted attribute values.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (index, character) in text.char_indices().skip(1) {
        match (quote, character) {
            (Some(open), c) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(character),
            (None, '>') => return Some(index),
            _ => {}
        }
    }
    None
}

fn attributes(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text.trim_start_matches('/');
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            break;
        }
        let name_end = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '/')
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let mut value = String::new();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            if let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') {
                let body = &after[1..];
                let end = body.find(quote).unwrap_or(body.len());
                value = decode(&body[..end]);
                rest = body.get(end + 1..).unwrap_or("");
            } else {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                value = decode(&after[..end]);
                rest = &after[end..];
            }
        }
        if name.is_empty() {
            break;
        }
        out.push((name, value));
    }
    out
}

/// Text with its character references replaced.
fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[..rest.len().min(12)].find(';');
        let Some(end) = end else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let character = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match character {
            Some(character) => {
                out.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

// --- Markdown ---------------------------------------------------------------------------------

/// Markdown (CommonMark with tables, to-do lists and strike) as page blocks. Raw HTML in it is
/// left out, and so are pictures.
#[must_use]
pub fn from_markdown(text: &str) -> Vec<Node> {
    use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

    let options =
        Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    let mut builder = Builder::default();
    let mut pictures = 0_usize;
    for event in Parser::new_ext(text, options) {
        if pictures > 0 {
            match event {
                Event::Start(Tag::Image { .. }) => pictures += 1,
                Event::End(TagEnd::Image) => pictures -= 1,
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => builder.flush(),
                Tag::Heading { level, .. } => {
                    let level = match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        HeadingLevel::H5 => 5,
                        HeadingLevel::H6 => 6,
                    };
                    let mut heading = Element::new(Kind::Heading);
                    heading
                        .attributes
                        .insert("level".to_owned(), crate::commands::number(level));
                    builder.start_textblock(heading);
                }
                Tag::BlockQuote(_) => builder.open_frame(Kind::Blockquote),
                Tag::CodeBlock(kind) => {
                    let mut code = Element::new(Kind::CodeBlock);
                    if let CodeBlockKind::Fenced(language) = kind
                        && !language.trim().is_empty()
                    {
                        code.attributes.insert(
                            "language".to_owned(),
                            Value::from(language.trim().to_owned()),
                        );
                    }
                    builder.start_textblock(code);
                }
                Tag::List(start) => match start {
                    Some(start) => {
                        builder.open_frame(Kind::OrderedList);
                        if let Some(list) = builder.frames.last_mut() {
                            list.attributes.insert(
                                "start".to_owned(),
                                crate::commands::number(i64::try_from(start).unwrap_or(1)),
                            );
                        }
                    }
                    None => builder.open_frame(Kind::BulletList),
                },
                Tag::Item => builder.open_frame(Kind::ListItem),
                Tag::Table(_) => builder.open_frame(Kind::Table),
                Tag::TableHead => {
                    builder.open_frame(Kind::TableRow);
                    builder.header_row = true;
                }
                Tag::TableRow => builder.open_frame(Kind::TableRow),
                Tag::TableCell => {
                    let header = builder.header_row;
                    builder.open_frame(if header {
                        Kind::TableHeader
                    } else {
                        Kind::TableCell
                    });
                }
                Tag::Emphasis => builder.marks.push((MarkKind::Italic, None)),
                Tag::Strong => builder.marks.push((MarkKind::Bold, None)),
                Tag::Strikethrough => builder.marks.push((MarkKind::Strike, None)),
                Tag::Link { dest_url, .. } => {
                    builder.marks.push((MarkKind::Link, safe_link(&dest_url)));
                }
                Tag::Image { .. } => pictures += 1,
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::CodeBlock => builder.flush(),
                TagEnd::BlockQuote(_) => builder.close_frame(&Kind::Blockquote),
                TagEnd::List(_) => builder.close_frame(&Kind::BulletList),
                TagEnd::Item => builder.close_frame(&Kind::ListItem),
                TagEnd::Table => builder.close_frame(&Kind::Table),
                TagEnd::TableHead | TagEnd::TableRow => builder.close_frame(&Kind::TableRow),
                TagEnd::TableCell => builder.close_frame(&Kind::TableCell),
                TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link => {
                    builder.marks.pop();
                }
                _ => {}
            },
            Event::Text(text) => builder.text(&text, false),
            Event::Code(code) => {
                builder.marks.push((MarkKind::Code, None));
                builder.text(&code, false);
                builder.marks.pop();
            }
            Event::SoftBreak => builder.text(" ", false),
            Event::HardBreak => builder.hard_break(),
            Event::Rule => {
                builder.flush();
                builder.push(empty(Kind::HorizontalRule));
            }
            Event::TaskListMarker(checked) => make_task(&mut builder, checked),
            _ => {}
        }
    }
    builder.finish()
}

/// The blocks of `nodes` with every table taken apart into its cells' blocks: what is pasted
/// into a table cell (`Y4`: no table inside a table).
#[must_use]
pub fn without_tables(nodes: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            Node::Element(element) if element.kind == Kind::Table => {
                for row in element.children {
                    if let Node::Element(row) = row {
                        for cell in row.children {
                            if let Node::Element(cell) = cell {
                                out.extend(without_tables(cell.children));
                            }
                        }
                    }
                }
            }
            Node::Element(mut element) if !is_textblock(&element.kind) => {
                element.children = without_tables(element.children);
                out.push(Node::Element(element));
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests;
