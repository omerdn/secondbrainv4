//! Measuring blocks with `parley` (ADR-0034): line breaks, the place of every piece of text, the
//! caret and selection boxes, and which offset a point falls on.
//!
//! `parley` uses the font collection Slint draws with, so a piece laid out here is shown by an
//! ordinary Slint `Text` at the place given and comes out the same. That holds for the embedded
//! fonts; characters they lack, such as emoji, come from the system on both sides.
//!
//! The sizes are the old web editor's (`editorCss.ts`): the body in Newsreader 19/1.7, headings in
//! Bricolage Grotesque, code in JetBrains Mono.

use std::ops::Range;

use parley::editing::{Cursor, Selection};
use parley::fontique::{Blob, Collection};
use parley::{
    Affinity, Alignment, AlignmentOptions, FontContext, FontFamily, FontStyle, FontWeight, Layout,
    LayoutContext, LineHeight, OverflowWrap, PositionedLayoutItem, StyleProperty,
};

use crate::blocks::{Block, Cell, Ink, Shape};

/// The writing font of the page body.
pub const BODY_FONT: &str = "Newsreader";
pub const HEADING_FONT: &str = "Bricolage Grotesque";
pub const CODE_FONT: &str = "JetBrains Mono";

/// How far a list moves its items in, per level.
pub const LIST_INDENT: f32 = 27.0;
/// How far a quote moves its text in; its bar is in that space.
pub const QUOTE_INDENT: f32 = 15.0;
/// The inner space of a code block, sideways and above and below.
pub const CODE_PADDING: (f32, f32) = (12.0, 10.0);
/// The height of a block that is not text yet.
pub const OTHER_HEIGHT: f32 = 52.0;
/// A player's or link's card (T8.6.7): its picture is as high.
pub const CARD_HEIGHT: f32 = 88.0;
/// The caret's width.
pub const CARET_WIDTH: f32 = 2.0;
/// The inner space of a table cell, sideways and above and below.
pub const CELL_PADDING: (f32, f32) = (8.0, 4.0);
/// The space above and below a table.
pub const TABLE_SPACE: f32 = 8.0;

/// Where a table cell is, from the page's left, and how wide it is, on a page `width` wide.
/// The columns share the width equally, so a table never runs past the page (`Y4`).
#[must_use]
pub fn cell_box(cell: &Cell, width: f32) -> (f32, f32) {
    let mut left = f32::from(cell.depth) * LIST_INDENT;
    if cell.quoted {
        left += QUOTE_INDENT;
    }
    let column = (width - left).max(0.0) / f32::from(cell.columns.max(1));
    let span = cell
        .span
        .min(cell.columns.saturating_sub(cell.column))
        .max(1);
    (
        left + column * f32::from(cell.column),
        column * f32::from(span),
    )
}

/// The type of a block: what it is written in and the space around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub family: &'static str,
    pub size: f32,
    /// The line height as a factor of the size.
    pub leading: f32,
    /// The weight of plain text and of bold text.
    pub weight: (f32, f32),
    /// Space above and below; between two blocks the larger one applies.
    pub space: (f32, f32),
}

impl Type {
    /// The type of a block, in a table cell or not: tables are written smaller, and header cells
    /// in bold, as in the web editor.
    #[must_use]
    pub fn of_block(block: &Block) -> Self {
        let mut kind = Self::of(&block.shape);
        if let Some(cell) = &block.cell
            && block.shape == Shape::Paragraph
        {
            kind.size = 16.0;
            kind.leading = 1.5;
            if cell.header {
                kind.weight = (600.0, 700.0);
            }
        }
        kind
    }

    #[must_use]
    pub fn of(shape: &Shape) -> Self {
        let heading = |size, space| Self {
            family: HEADING_FONT,
            size,
            leading: 1.3,
            weight: (600.0, 700.0),
            space,
        };
        match shape {
            Shape::Heading(1) => heading(28.0, (24.0, 8.0)),
            Shape::Heading(2) => heading(22.0, (20.0, 8.0)),
            Shape::Heading(_) => heading(19.0, (16.0, 6.0)),
            Shape::Code => Self {
                family: CODE_FONT,
                size: 15.0,
                leading: 1.6,
                weight: (400.0, 700.0),
                space: (0.0, 8.0),
            },
            Shape::Paragraph | Shape::Other(_) => Self {
                family: BODY_FONT,
                size: 19.0,
                leading: 1.7,
                weight: (400.0, 600.0),
                space: (0.0, 8.0),
            },
        }
    }
}

/// A piece of text on one line with one ink: one Slint `Text`.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The top left corner, from the block's top left.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    /// The line's height; the text sits in it as Slint lays it out with [`Piece::line_factor`].
    pub height: f32,
    /// From the piece's top.
    pub baseline: f32,
    /// Slint's `line-height-factor` that gives the line's height.
    pub line_factor: f32,
    pub text: String,
    pub ink: Ink,
    pub family: &'static str,
    pub size: f32,
    pub weight: f32,
}

/// A box, from the block's top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A measured block.
pub struct Laid {
    layout: Layout<Ink>,
    /// The length of the block's text; the layout may hold a stand-in for an empty block.
    len: usize,
    /// Where the text starts, from the page's left: lists, quotes, table cells, the code block's
    /// padding.
    pub left: f32,
    /// Where the block's room ends, from the page's left: the page's or its table cell's edge.
    pub right: f32,
    /// Where the text starts, from the block's top.
    pub top: f32,
    pub height: f32,
    pub kind: Type,
    pub pieces: Vec<Piece>,
}

/// Measures blocks; holds the fonts and `parley`'s working memory.
pub struct Typesetter {
    fonts: FontContext,
    context: LayoutContext<Ink>,
}

impl Typesetter {
    /// With the collection Slint draws with (`slint::fontique_012::shared_collection`).
    #[must_use]
    pub fn new(collection: Collection) -> Self {
        Self {
            fonts: FontContext {
                collection,
                source_cache: Default::default(),
            },
            context: LayoutContext::new(),
        }
    }

    /// With the system's fonts and the ones given; for tests and tools without a window.
    #[must_use]
    pub fn with_fonts(fonts: &[&'static [u8]]) -> Self {
        let mut context = FontContext::new();
        for font in fonts {
            context
                .collection
                .register_fonts(Blob::new(std::sync::Arc::new(*font)), None);
        }
        Self {
            fonts: context,
            context: LayoutContext::new(),
        }
    }

    /// Measures a block for a page `width` wide.
    pub fn lay(&mut self, block: &Block, width: f32) -> Laid {
        let kind = Type::of_block(block);
        let (mut left, edge) = match &block.cell {
            Some(cell) => {
                let (x, cell_width) = cell_box(cell, width);
                (x + CELL_PADDING.0, x + cell_width - CELL_PADDING.0)
            }
            None => (0.0, width),
        };
        let cell_left = left;
        left += f32::from(block.depth) * LIST_INDENT;
        if block.quoted {
            left += QUOTE_INDENT;
        }
        let mut top = 0.0;
        let mut bottom = 0.0;
        if block.shape == Shape::Code {
            left += CODE_PADDING.0;
            top = CODE_PADDING.1;
            bottom = CODE_PADDING.1;
        }
        if !block.is_text() {
            return Laid {
                layout: Layout::new(),
                len: 0,
                left,
                right: edge,
                top: 0.0,
                height: if block.card.is_some() {
                    CARD_HEIGHT
                } else {
                    OTHER_HEIGHT
                },
                kind,
                pieces: Vec::new(),
            };
        }
        let right = if block.shape == Shape::Code {
            CODE_PADDING.0
        } else {
            0.0
        };
        // An empty block still has a line to put the caret on.
        let shown = if block.text.is_empty() {
            "\u{200b}"
        } else {
            &block.text
        };
        let mut builder = self
            .context
            .ranged_builder(&mut self.fonts, shown, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(FontFamily::named(kind.family)));
        builder.push_default(StyleProperty::FontSize(kind.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(kind.weight.0)));
        builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
            kind.leading,
        )));
        if block.cell.is_some() {
            // A long word or link breaks anywhere rather than run out of its cell (`Y4`).
            builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        }
        builder.push_default(StyleProperty::Brush(Ink {
            code: block.shape == Shape::Code,
            ..Ink::default()
        }));
        for span in block
            .spans
            .iter()
            .filter(|span| span.range.end <= shown.len())
        {
            let range = span.range.clone();
            builder.push(StyleProperty::Brush(span.ink), range.clone());
            if span.ink.bold {
                builder.push(
                    StyleProperty::FontWeight(FontWeight::new(kind.weight.1)),
                    range.clone(),
                );
            }
            if span.ink.italic {
                builder.push(StyleProperty::FontStyle(FontStyle::Italic), range.clone());
            }
            if span.ink.code && block.shape != Shape::Code {
                builder.push(
                    StyleProperty::FontFamily(FontFamily::named(CODE_FONT)),
                    range.clone(),
                );
                builder.push(StyleProperty::FontSize(kind.size * 0.85), range);
            }
        }
        let mut layout = builder.build(shown);
        let room = edge - left - right;
        let least = if block.cell.is_some() {
            // The narrowest a cell's text gets; past that it is the page that is too narrow.
            (edge - cell_left).clamp(1.0, 24.0)
        } else {
            60.0
        };
        layout.break_all_lines(Some(room.max(least)));
        layout.align(Alignment::Start, AlignmentOptions::default());
        let pieces = if block.text.is_empty() {
            Vec::new()
        } else {
            pieces(&layout, &block.text, kind, (left, top))
        };
        Laid {
            height: top + layout.height() + bottom,
            len: block.text.len(),
            layout,
            left,
            right: edge,
            top,
            kind,
            pieces,
        }
    }
}

/// The pieces of every line, placed from the block's top left.
///
/// A piece is given its whole line, with the line height Slint has to use to get the same line:
/// Slint lays a `Text` out with `parley` too, and puts the baseline where this layout put it.
/// A box only as high as the font would cut off the accents of capitals (`İ`, `Ğ`).
fn pieces(layout: &Layout<Ink>, text: &str, kind: Type, (left, top): (f32, f32)) -> Vec<Piece> {
    let mut out = Vec::new();
    for line in layout.lines() {
        let metrics = line.metrics();
        // How many clusters of each shaping run earlier glyph runs on this line took.
        let mut taken: Vec<(usize, usize)> = Vec::new();
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(glyphs) = item else {
                continue;
            };
            let run = glyphs.run();
            // A shaping run holds several glyph runs when only the ink changes (a link, an
            // underline); each glyph run is the next clusters of one style.
            let skip = taken
                .iter()
                .find(|(index, _)| *index == run.index())
                .map_or(0, |(_, count)| *count);
            let clusters: Vec<_> = run
                .clusters()
                .skip(skip)
                .take_while(|cluster| cluster.style_index() == glyphs.style_index())
                .collect();
            match taken.iter_mut().find(|(index, _)| *index == run.index()) {
                Some((_, count)) => *count += clusters.len(),
                None => taken.push((run.index(), clusters.len())),
            }
            let (Some(first), Some(last)) = (clusters.first(), clusters.last()) else {
                continue;
            };
            let range = first.text_range().start..last.text_range().end;
            let Some(piece) = text.get(range.clone()) else {
                continue;
            };
            // Spaces at a line's end hang past the width; they draw nothing.
            let piece = piece.trim_end();
            if piece.is_empty() {
                continue;
            }
            let hanging: f32 = clusters
                .iter()
                .filter(|cluster| cluster.text_range().start >= range.start + piece.len())
                .map(|cluster| cluster.advance())
                .sum();
            let ink = glyphs.style().brush;
            let font = run.font_metrics();
            let natural = font.ascent + font.descent + font.leading;
            let weight = if ink.bold {
                kind.weight.1
            } else {
                kind.weight.0
            };
            out.push(Piece {
                x: left + glyphs.offset(),
                y: top + metrics.block_min_coord,
                width: glyphs.advance() - hanging,
                height: metrics.line_height,
                baseline: glyphs.baseline() - metrics.block_min_coord,
                line_factor: if natural > 0.0 {
                    metrics.line_height / natural
                } else {
                    1.0
                },
                text: piece.replace('\u{fffc}', "\u{25a2}"),
                ink,
                family: if ink.code { CODE_FONT } else { kind.family },
                size: run.font_size(),
                weight,
            });
        }
    }
    out
}

impl Laid {
    /// The length of the block's text.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn cursor(&self, offset: usize) -> Cursor {
        Cursor::from_byte_index(&self.layout, offset.min(self.len), Affinity::Downstream)
    }

    fn inside(&self, x: f32, y: f32) -> (f32, f32) {
        (x - self.left, y - self.top)
    }

    fn outside(&self, rect: parley::BoundingBox) -> Rect {
        Rect {
            x: rect.x0 as f32 + self.left,
            y: rect.y0 as f32 + self.top,
            width: (rect.x1 - rect.x0) as f32,
            height: (rect.y1 - rect.y0) as f32,
        }
    }

    /// The caret before `offset`.
    #[must_use]
    pub fn caret(&self, offset: usize) -> Rect {
        if self.layout.lines().next().is_none() {
            return Rect {
                x: self.left,
                y: 0.0,
                width: CARET_WIDTH,
                height: self.height,
            };
        }
        self.outside(self.cursor(offset).geometry(&self.layout, CARET_WIDTH))
    }

    /// The offset nearest to a point.
    #[must_use]
    pub fn hit(&self, x: f32, y: f32) -> usize {
        let (x, y) = self.inside(x, y);
        Cursor::from_point(&self.layout, x, y).index().min(self.len)
    }

    /// The word under a point, for a double click.
    #[must_use]
    pub fn word(&self, x: f32, y: f32) -> Range<usize> {
        let (x, y) = self.inside(x, y);
        let range = Selection::word_from_point(&self.layout, x, y).text_range();
        range.start.min(self.len)..range.end.min(self.len)
    }

    /// The boxes that cover `range`, one per line.
    #[must_use]
    pub fn selection(&self, range: Range<usize>) -> Vec<Rect> {
        if self.layout.lines().next().is_none() {
            return Vec::new();
        }
        Selection::new(self.cursor(range.start), self.cursor(range.end))
            .geometry(&self.layout)
            .into_iter()
            .map(|(rect, _)| self.outside(rect))
            .collect()
    }

    /// Which visual line `offset` is on, and how many there are.
    #[must_use]
    pub fn line_of(&self, offset: usize) -> (usize, usize) {
        let lines = self.layout.len();
        let caret = self.cursor(offset).geometry(&self.layout, CARET_WIDTH);
        let line = self
            .layout
            .lines()
            .position(|line| {
                let metrics = line.metrics();
                f64::from(metrics.block_max_coord) > caret.y0
            })
            .unwrap_or(lines.saturating_sub(1));
        (line, lines)
    }

    /// The start and end of the visual line `offset` is on.
    #[must_use]
    pub fn line_ends(&self, offset: usize) -> Range<usize> {
        let selection = Selection::from(self.cursor(offset));
        let start = selection.line_start(&self.layout, false).focus().index();
        let end = selection.line_end(&self.layout, false).focus().index();
        start.min(self.len)..end.min(self.len)
    }

    /// The offset on the line `delta` lines away at `x`, if that line is in this block.
    #[must_use]
    pub fn line_away(&self, offset: usize, delta: isize, x: f32) -> Option<usize> {
        let (line, lines) = self.line_of(offset);
        let target = line
            .checked_add_signed(delta)
            .filter(|line| *line < lines)?;
        let line = self.layout.get(target)?;
        let metrics = line.metrics();
        Some(self.hit(
            x,
            metrics.block_min_coord + metrics.line_height / 2.0 + self.top,
        ))
    }

    /// The offset at `x` on the first or the last line.
    #[must_use]
    pub fn edge_line(&self, last: bool, x: f32) -> usize {
        let Some(line) = (if last {
            self.layout.lines().last()
        } else {
            self.layout.lines().next()
        }) else {
            return 0;
        };
        let metrics = line.metrics();
        self.hit(
            x,
            metrics.block_min_coord + metrics.line_height / 2.0 + self.top,
        )
    }
}

#[cfg(test)]
mod tests;
