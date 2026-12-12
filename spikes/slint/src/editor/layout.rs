//! Text layout: parley measures and breaks lines with the same font collection Slint draws with,
//! so each styled run can be shown by an ordinary Slint `Text` at the place parley gave it.
use super::doc::{Block, Kind, Marker};
use parley::editing::{Cursor, Selection};
use parley::{Affinity, Alignment, AlignmentOptions, FontContext, FontFamily, FontStyle, FontWeight, GenericFamily, Layout, LayoutContext, LineHeight, PositionedLayoutItem, StyleProperty};
use std::ops::Range;
use std::rc::Rc;

/// What a run looks like; parley carries it through as the "brush".
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Ink { pub link: bool, pub mono: bool, pub underline: bool, pub strike: bool, pub bold: bool, pub italic: bool }

pub struct Run { pub x: f32, pub y: f32, pub text: String, pub ink: Ink, pub size: f32, pub width: f32 }

pub struct Laid { pub layout: Layout<Ink>, pub height: f32, pub indent: f32, pub above: f32, pub size: f32, pub runs: Vec<Run> }

pub struct Typesetter { fonts: FontContext, context: LayoutContext<Ink> }

pub const INDENT: f32 = 26.0;

impl Typesetter {
    pub fn new(fonts: FontContext) -> Self { Self { fonts, context: LayoutContext::new() } }

    pub fn lay(&mut self, block: &Block, width: f32) -> Rc<Laid> {
        let indent = block.depth as f32 * INDENT + if block.quote { 16.0 } else { 0.0 };
        let (size, above, heavy) = match block.kind {
            Kind::Heading(1) => (30.0, 22.0, true),
            Kind::Heading(2) => (24.0, 18.0, true),
            Kind::Heading(_) => (19.0, 14.0, true),
            _ => (16.0, if matches!(block.marker, Marker::None) { 8.0 } else { 4.0 }, false),
        };
        if let Kind::Foreign(_) = block.kind {
            return Rc::new(Laid { layout: Layout::new(), height: 52.0, indent, above: 10.0, size, runs: vec![] });
        }
        // Without characters there is no line to put the caret on.
        let shown = if block.text.is_empty() { "\u{200b}" } else { &block.text };
        let mut builder = self.context.ranged_builder(&mut self.fonts, shown, 1.0, false);
        // Bundled fonts only: with the system font, parley and Slint pick different optical sizes.
        let family = if block.kind == Kind::Code { FontFamily::from(GenericFamily::Monospace) } else { FontFamily::named("Figtree") };
        builder.push_default(StyleProperty::FontFamily(family));
        builder.push_default(StyleProperty::FontSize(size));
        builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(if heavy { 1.3 } else { 1.55 })));
        let base = Ink { bold: heavy, mono: block.kind == Kind::Code, ..Ink::default() };
        builder.push_default(StyleProperty::Brush(base));
        if heavy { builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD)); }
        for span in &block.spans {
            let on = |mark: &str| span.marks.contains_key(mark);
            let ink = Ink { link: on("link"), mono: on("code") || base.mono, underline: on("underline") || on("link"), strike: on("strike"), bold: heavy || on("bold"), italic: on("italic") };
            if ink == base { continue; }
            let range = span.range.clone();
            builder.push(StyleProperty::Brush(ink), range.clone());
            if ink.bold { builder.push(StyleProperty::FontWeight(FontWeight::BOLD), range.clone()); }
            if ink.italic { builder.push(StyleProperty::FontStyle(FontStyle::Italic), range.clone()); }
            if ink.mono { builder.push(StyleProperty::FontFamily(FontFamily::from(GenericFamily::Monospace)), range); }
        }
        let mut layout = builder.build(shown);
        layout.break_all_lines(Some((width - indent).max(60.0)));
        layout.align(Alignment::Start, AlignmentOptions::default());
        let mut runs = Vec::new();
        if !block.text.is_empty() {
            for line in layout.lines() {
                for item in line.items() {
                    let PositionedLayoutItem::GlyphRun(glyphs) = item else { continue };
                    let run = glyphs.run();
                    let range = run.text_range();
                    let range = range.start.max(line.text_range().start)..range.end.min(line.text_range().end);
                    let text = block.text[range].trim_end_matches('\n').replace('\u{fffc}', "▢");
                    if text.is_empty() { continue; }
                    runs.push(Run { x: glyphs.offset(), y: glyphs.baseline() - run.font_metrics().ascent, text, ink: glyphs.style().brush, size, width: glyphs.advance() });
                }
            }
        }
        Rc::new(Laid { height: layout.height(), layout, indent, above, size, runs })
    }
}

impl Laid {
    pub fn caret(&self, offset: usize) -> (f32, f32, f32) {
        let b = Cursor::from_byte_index(&self.layout, offset, Affinity::Downstream).geometry(&self.layout, 2.0);
        (b.x0 as f32, b.y0 as f32, (b.y1 - b.y0) as f32)
    }
    pub fn hit(&self, x: f32, y: f32, len: usize) -> usize { Cursor::from_point(&self.layout, x, y).index().min(len) }
    pub fn word(&self, x: f32, y: f32, len: usize) -> Range<usize> {
        let r = Selection::word_from_point(&self.layout, x, y).text_range();
        r.start.min(len)..r.end.min(len)
    }
    pub fn selection(&self, range: Range<usize>) -> Vec<(f32, f32, f32, f32)> {
        let at = |i| Cursor::from_byte_index(&self.layout, i, Affinity::Downstream);
        Selection::new(at(range.start), at(range.end)).geometry(&self.layout).into_iter()
            .map(|(b, _)| (b.x0 as f32, b.y0 as f32, (b.x1 - b.x0) as f32, (b.y1 - b.y0) as f32)).collect()
    }
    /// Moves by one step inside the block; `None` when the caret would leave it.
    pub fn step(&self, offset: usize, len: usize, motion: Motion) -> Option<usize> {
        let cursor = Cursor::from_byte_index(&self.layout, offset, Affinity::Downstream);
        let next = match motion {
            Motion::Left => if offset == 0 { return None } else { cursor.previous_visual(&self.layout).index() },
            Motion::Right => if offset >= len { return None } else { cursor.next_visual(&self.layout).index() },
            Motion::WordLeft => if offset == 0 { return None } else { cursor.previous_visual_word(&self.layout).index() },
            Motion::WordRight => if offset >= len { return None } else { cursor.next_visual_word(&self.layout).index() },
            Motion::LineStart => Selection::from(cursor).line_start(&self.layout, false).focus().index(),
            Motion::LineEnd => Selection::from(cursor).line_end(&self.layout, false).focus().index(),
        };
        Some(next.min(len))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion { Left, Right, WordLeft, WordRight, LineStart, LineEnd }
