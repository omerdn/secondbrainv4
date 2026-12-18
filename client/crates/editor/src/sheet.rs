//! The measured page: every block's place from the top, and which blocks a view shows.
//!
//! Only blocks whose look changed are measured again (ADR-0034): a measurement is kept by what
//! the block looks like, not by its place, so a block that moved keeps its own. A new width
//! measures every block.
//!
//! The page is a column of bands: a block outside tables is a band of its own, and a table row
//! is one band whose cells stand side by side, each holding its blocks one under the other. The
//! row is as high as its highest cell.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use crate::blocks::{Block, Cell};
use crate::layout::{CELL_PADDING, Laid, TABLE_SPACE, Typesetter, cell_box};

/// A strip of the page across its width: one block, or a table row.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    /// Its blocks, in page order.
    pub blocks: Range<usize>,
    /// From the page's top.
    pub top: f32,
    pub height: f32,
}

/// A table cell as drawn: its box from the page's top left.
#[derive(Clone, Debug, PartialEq)]
pub struct CellBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub header: bool,
    /// Its blocks.
    pub blocks: Range<usize>,
}

pub struct Sheet {
    typesetter: Typesetter,
    width: f32,
    blocks: Vec<Block>,
    laid: Vec<Rc<Laid>>,
    tops: Vec<f32>,
    bands: Vec<Band>,
    /// The band each block is in.
    band_of: Vec<usize>,
    height: f32,
    measured: usize,
}

impl Sheet {
    #[must_use]
    pub fn new(typesetter: Typesetter, width: f32) -> Self {
        Self {
            typesetter,
            width,
            blocks: Vec::new(),
            laid: Vec::new(),
            tops: Vec::new(),
            bands: Vec::new(),
            band_of: Vec::new(),
            height: 0.0,
            measured: 0,
        }
    }

    /// Shows these blocks; measures those that look different from every block shown before.
    pub fn set_blocks(&mut self, blocks: Vec<Block>) {
        let mut kept: HashMap<u64, Vec<usize>> = HashMap::new();
        for (index, block) in self.blocks.iter().enumerate() {
            kept.entry(look(block)).or_default().push(index);
        }
        let mut laid = Vec::with_capacity(blocks.len());
        for block in &blocks {
            let same = kept.get_mut(&look(block)).and_then(|indices| {
                let found = indices
                    .iter()
                    .position(|index| same_look(&self.blocks[*index], block))?;
                Some(indices.swap_remove(found))
            });
            match same {
                Some(index) => laid.push(self.laid[index].clone()),
                None => {
                    self.measured += 1;
                    laid.push(Rc::new(self.typesetter.lay(block, self.width)));
                }
            }
        }
        self.blocks = blocks;
        self.laid = laid;
        self.place();
    }

    /// Lays every block out again when the page width changed.
    pub fn set_width(&mut self, width: f32) {
        if (width - self.width).abs() < 0.5 {
            return;
        }
        self.width = width;
        self.laid = self
            .blocks
            .iter()
            .map(|block| Rc::new(self.typesetter.lay(block, width)))
            .collect();
        self.measured += self.blocks.len();
        self.place();
    }

    fn place(&mut self) {
        self.tops = vec![0.0; self.blocks.len()];
        self.bands.clear();
        self.band_of = vec![0; self.blocks.len()];
        let mut y = 0.0_f32;
        let mut below = None::<f32>;
        let mut index = 0;
        while index < self.blocks.len() {
            let Some(cell) = self.blocks[index].cell.clone() else {
                let laid = &self.laid[index];
                if let Some(below) = below {
                    y += below.max(laid.kind.space.0);
                }
                self.tops[index] = y;
                self.band_of[index] = self.bands.len();
                self.bands.push(Band {
                    blocks: index..index + 1,
                    top: y,
                    height: laid.height,
                });
                y += laid.height;
                below = Some(laid.kind.space.1);
                index += 1;
                continue;
            };
            let end = self.row_end(index, &cell);
            // The rows of a table touch; the table has space around it.
            let first_row = index == 0
                || self.blocks[index - 1]
                    .cell
                    .as_ref()
                    .is_none_or(|above| above.table != cell.table);
            if first_row && let Some(below) = below {
                y += below.max(TABLE_SPACE);
            }
            let top = y;
            let mut height = 0.0_f32;
            let mut start = index;
            while start < end {
                let stop = self.cell_end(start);
                let mut inner = top + CELL_PADDING.1;
                let mut gap = None::<f32>;
                for block in start..stop {
                    let laid = &self.laid[block];
                    if let Some(gap) = gap {
                        inner += gap.max(laid.kind.space.0);
                    }
                    self.tops[block] = inner;
                    inner += laid.height;
                    gap = Some(laid.kind.space.1);
                }
                height = height.max(inner + CELL_PADDING.1 - top);
                start = stop;
            }
            for block in index..end {
                self.band_of[block] = self.bands.len();
            }
            self.bands.push(Band {
                blocks: index..end,
                top,
                height,
            });
            y = top + height;
            below = Some(TABLE_SPACE);
            index = end;
        }
        self.height = y;
    }

    /// The end of the row block `start` (in a cell) begins.
    fn row_end(&self, start: usize, cell: &Cell) -> usize {
        start
            + self.blocks[start..]
                .iter()
                .take_while(|block| block.cell.as_ref().is_some_and(|c| c.same_row(cell)))
                .count()
    }

    /// The end of the cell block `start` is in; the block's own end outside tables.
    fn cell_end(&self, start: usize) -> usize {
        let block = &self.blocks[start];
        start
            + 1
            + self.blocks[start + 1..]
                .iter()
                .take_while(|other| block.cell.is_some() && block.same_cell(other))
                .count()
    }

    /// The blocks of the cell block `index` is in; only itself outside tables.
    #[must_use]
    pub fn cell_blocks(&self, index: usize) -> Range<usize> {
        let block = &self.blocks[index];
        let start = index
            - self.blocks[..index]
                .iter()
                .rev()
                .take_while(|other| block.cell.is_some() && block.same_cell(other))
                .count();
        start..self.cell_end(start)
    }

    /// The bands, top to bottom.
    #[must_use]
    pub fn bands(&self) -> &[Band] {
        &self.bands
    }

    /// The band block `index` is in.
    #[must_use]
    pub fn band_of(&self, index: usize) -> usize {
        self.band_of[index]
    }

    /// The cells of a band, left to right; none when it is not a table row.
    #[must_use]
    pub fn cells(&self, band: usize) -> Vec<CellBox> {
        let band = &self.bands[band];
        let mut out = Vec::new();
        let mut start = band.blocks.start;
        while start < band.blocks.end {
            let stop = self.cell_end(start);
            let Some(cell) = &self.blocks[start].cell else {
                return out;
            };
            let (x, width) = cell_box(cell, self.width);
            out.push(CellBox {
                x,
                y: band.top,
                width,
                height: band.height,
                header: cell.header,
                blocks: start..stop,
            });
            start = stop;
        }
        out
    }

    /// The blocks of the cell in a band nearest to `x`: the band's block outside tables.
    #[must_use]
    pub fn cell_at(&self, band: usize, x: f32) -> Range<usize> {
        let cells = self.cells(band);
        let distance = |cell: &CellBox| {
            if x < cell.x {
                cell.x - x
            } else {
                (x - cell.x - cell.width).max(0.0)
            }
        };
        cells
            .into_iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .map_or_else(|| self.bands[band].blocks.clone(), |cell| cell.blocks)
    }

    #[must_use]
    pub fn width(&self) -> f32 {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> f32 {
        self.height
    }

    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    #[must_use]
    pub fn block(&self, index: usize) -> &Block {
        &self.blocks[index]
    }

    #[must_use]
    pub fn laid(&self, index: usize) -> &Laid {
        &self.laid[index]
    }

    /// The block's top, from the page's top.
    #[must_use]
    pub fn top(&self, index: usize) -> f32 {
        self.tops[index]
    }

    /// How many blocks were measured since the sheet was made.
    #[must_use]
    pub fn measured(&self) -> usize {
        self.measured
    }

    /// The blocks a view from `top`, `height` high, shows at least partly.
    #[must_use]
    pub fn visible(&self, top: f32, height: f32) -> Range<usize> {
        let start = self
            .bands
            .partition_point(|band| band.top + band.height < top);
        let end = start + self.bands[start..].partition_point(|band| band.top <= top + height);
        if start >= end {
            let at = self
                .bands
                .get(start)
                .map_or(self.blocks.len(), |band| band.blocks.start);
            return at..at;
        }
        self.bands[start].blocks.start..self.bands[end - 1].blocks.end
    }

    /// The block nearest to a page point: the one it is in, or the one above the gap it is in;
    /// in a table row, in the cell nearest to `x`.
    #[must_use]
    pub fn block_at(&self, x: f32, y: f32) -> usize {
        if self.bands.is_empty() {
            return 0;
        }
        let band = self
            .bands
            .partition_point(|band| band.top <= y)
            .saturating_sub(1);
        let cell = self.cell_at(band, x);
        let inside = self.tops[cell.clone()].partition_point(|top| *top <= y);
        cell.start + inside.saturating_sub(1)
    }
}

/// A key for what a block's measurement depends on: not its place in the tree, nor its list
/// marker, which is drawn beside the text and renumbers when an item is added above.
fn look(block: &Block) -> u64 {
    let mut hasher = DefaultHasher::new();
    block.shape.hash(&mut hasher);
    block.depth.hash(&mut hasher);
    block.quoted.hash(&mut hasher);
    block.text.hash(&mut hasher);
    block.spans.hash(&mut hasher);
    cell_look(block).hash(&mut hasher);
    hasher.finish()
}

/// What a cell changes in a block's measurement: its column, not its row.
fn cell_look(block: &Block) -> Option<(u16, u16, u16, bool, u16, bool)> {
    block.cell.as_ref().map(|cell| {
        (
            cell.column,
            cell.span,
            cell.columns,
            cell.header,
            cell.depth,
            cell.quoted,
        )
    })
}

fn same_look(a: &Block, b: &Block) -> bool {
    a.shape == b.shape
        && a.depth == b.depth
        && a.quoted == b.quoted
        && a.text == b.text
        && a.spans == b.spans
        && cell_look(a) == cell_look(b)
}

#[cfg(test)]
mod tests;
