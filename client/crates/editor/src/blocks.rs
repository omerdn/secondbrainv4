//! The page tree read as the flat list of blocks the screen shows, top to bottom (ADR-0034).
//!
//! A text block is a paragraph, a heading or a code block wherever it sits: inside lists, to-do
//! lists and quotes it carries its depth, its list marker and whether it is quoted. Everything
//! else at block level (tables, rules, embedded content, unknown nodes) is one [`Shape::Other`]
//! block the caret steps over; those get their own blocks in later tasks (T8.6.5, T8.6.7).
//!
//! The text is UTF-8, as `parley` measures it. A line break is `\n`; any other inline node is
//! U+FFFC, one character, so offsets stay in step with the document. [`Block::utf16`] turns a
//! byte offset into the UTF-16 offset Yjs counts in.

use std::ops::Range;

use crate::document::{Insert, Kind, MarkKind, Node};

/// The character an inline node other than a line break stands as.
pub const OBJECT: char = '\u{fffc}';

/// What a text block is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Paragraph,
    /// With its level, 1–6.
    Heading(u8),
    Code,
    /// A block that is not text yet, with its node type's tag.
    Other(String),
}

/// What is drawn before a list item's first block.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Marker {
    None,
    Bullet,
    Number(i64),
    Task { checked: bool },
}

/// How a piece of text is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ink {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
}

/// Text with one [`Ink`], as a byte range of [`Block::text`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub range: Range<usize>,
    pub ink: Ink,
}

/// One block of the screen.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Block {
    /// Child indices from the page root to the block's element.
    pub path: Vec<usize>,
    pub shape: Shape,
    /// How many lists it is inside.
    pub depth: u16,
    pub marker: Marker,
    pub quoted: bool,
    pub text: String,
    /// Only pieces whose ink is not plain.
    pub spans: Vec<Span>,
}

impl Block {
    /// Whether the caret can stand in it.
    #[must_use]
    pub fn is_text(&self) -> bool {
        !matches!(self.shape, Shape::Other(_))
    }

    /// The UTF-16 offset of a byte offset; the end when past it.
    #[must_use]
    pub fn utf16(&self, offset: usize) -> u32 {
        let end = self.text.floor_char_boundary(offset);
        self.text[..end].encode_utf16().count() as u32
    }

    /// The byte offset of a UTF-16 offset; the end when past it, the character's start when
    /// inside a surrogate pair.
    #[must_use]
    pub fn byte(&self, utf16: u32) -> usize {
        let mut units = 0;
        for (index, character) in self.text.char_indices() {
            units += character.len_utf16() as u32;
            if units > utf16 {
                return index;
            }
        }
        self.text.len()
    }
}

/// The blocks of a page tree, in screen order.
#[must_use]
pub fn blocks(root: &[Node]) -> Vec<Block> {
    let mut out = Vec::new();
    let place = Place {
        depth: 0,
        marker: Marker::None,
        quoted: false,
    };
    walk(root, &mut Vec::new(), place, &mut out);
    out
}

#[derive(Clone)]
struct Place {
    depth: u16,
    marker: Marker,
    quoted: bool,
}

fn walk(children: &[Node], path: &mut Vec<usize>, mut place: Place, out: &mut Vec<Block>) {
    for (index, child) in children.iter().enumerate() {
        let Node::Element(element) = child else {
            continue;
        };
        path.push(index);
        let shape = match &element.kind {
            Kind::Paragraph => Some(Shape::Paragraph),
            Kind::Heading => Some(Shape::Heading(element.level())),
            Kind::CodeBlock => Some(Shape::Code),
            _ => None,
        };
        // Only the first block of a list item carries its marker.
        let marker = std::mem::replace(&mut place.marker, Marker::None);
        match &element.kind {
            _ if shape.is_some() => {
                let (text, spans) = content(&element.children, shape == Some(Shape::Code));
                out.push(Block {
                    path: path.clone(),
                    shape: shape.unwrap_or(Shape::Paragraph),
                    depth: place.depth,
                    marker,
                    quoted: place.quoted,
                    text,
                    spans,
                });
            }
            Kind::BulletList | Kind::OrderedList | Kind::TaskList => {
                let mut number = element.start();
                for (item_index, item) in element.children.iter().enumerate() {
                    let Node::Element(item) = item else {
                        continue;
                    };
                    let marker = match element.kind {
                        Kind::BulletList => Marker::Bullet,
                        Kind::OrderedList => {
                            number += 1;
                            Marker::Number(number - 1)
                        }
                        _ => Marker::Task {
                            checked: item.checked(),
                        },
                    };
                    path.push(item_index);
                    let inner = Place {
                        depth: place.depth + 1,
                        marker,
                        quoted: place.quoted,
                    };
                    walk(&item.children, path, inner, out);
                    path.pop();
                }
            }
            Kind::Blockquote => {
                let inner = Place {
                    quoted: true,
                    ..place.clone()
                };
                walk(&element.children, path, inner, out);
            }
            kind => out.push(Block {
                path: path.clone(),
                shape: Shape::Other(kind.tag().to_owned()),
                depth: place.depth,
                marker,
                quoted: place.quoted,
                text: String::new(),
                spans: Vec::new(),
            }),
        }
        path.pop();
    }
}

/// The text of a block's inline content and the spans of its marks.
fn content(children: &[Node], code: bool) -> (String, Vec<Span>) {
    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut push = |text: &mut String, piece: &str, ink: Ink| {
        let start = text.len();
        text.push_str(piece);
        if ink == Ink::default() || piece.is_empty() {
            return;
        }
        match spans.last_mut() {
            Some(last) if last.ink == ink && last.range.end == start => last.range.end = text.len(),
            _ => spans.push(Span {
                range: start..text.len(),
                ink,
            }),
        }
    };
    for child in children {
        match child {
            Node::Text(piece) => {
                for run in &piece.runs {
                    let mut ink = Ink {
                        code,
                        ..Ink::default()
                    };
                    for mark in run.mark_kinds() {
                        match mark {
                            MarkKind::Bold => ink.bold = true,
                            MarkKind::Italic => ink.italic = true,
                            MarkKind::Underline => ink.underline = true,
                            MarkKind::Strike => ink.strike = true,
                            MarkKind::Code => ink.code = true,
                            MarkKind::Link => ink.link = true,
                            MarkKind::Unknown(_) => {}
                        }
                    }
                    match &run.insert {
                        Insert::Text(value) => push(&mut text, value, ink),
                        Insert::Embed(_) => push(&mut text, OBJECT.encode_utf8(&mut [0; 4]), ink),
                    }
                }
            }
            Node::Element(element) if element.kind == Kind::HardBreak => {
                push(&mut text, "\n", Ink::default());
            }
            Node::Element(_) => push(&mut text, OBJECT.encode_utf8(&mut [0; 4]), Ink::default()),
        }
    }
    (text, spans)
}

#[cfg(test)]
mod tests;
