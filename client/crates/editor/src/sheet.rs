//! The measured page: every block's place from the top, and which blocks a view shows.
//!
//! Only blocks whose look changed are measured again (ADR-0034): a measurement is kept by what
//! the block looks like, not by its place, so a block that moved keeps its own. A new width
//! measures every block.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use crate::blocks::Block;
use crate::layout::{Laid, Typesetter};

pub struct Sheet {
    typesetter: Typesetter,
    width: f32,
    blocks: Vec<Block>,
    laid: Vec<Rc<Laid>>,
    tops: Vec<f32>,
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
        self.tops.clear();
        let mut y = 0.0_f32;
        let mut below = None::<f32>;
        for laid in &self.laid {
            if let Some(below) = below {
                y += below.max(laid.kind.space.0);
            }
            self.tops.push(y);
            y += laid.height;
            below = Some(laid.kind.space.1);
        }
        self.height = y;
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
            .tops
            .iter()
            .zip(&self.laid)
            .position(|(block_top, laid)| block_top + laid.height >= top)
            .unwrap_or(self.blocks.len());
        let end =
            start + self.tops[start..].partition_point(|block_top| *block_top <= top + height);
        start..end
    }

    /// The block nearest to `y`: the one it is in, or the one above the gap it is in.
    #[must_use]
    pub fn block_at(&self, y: f32) -> usize {
        self.tops
            .partition_point(|top| *top <= y)
            .saturating_sub(1)
            .min(self.blocks.len().saturating_sub(1))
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
    hasher.finish()
}

fn same_look(a: &Block, b: &Block) -> bool {
    a.shape == b.shape
        && a.depth == b.depth
        && a.quoted == b.quoted
        && a.text == b.text
        && a.spans == b.spans
}

#[cfg(test)]
mod tests;
