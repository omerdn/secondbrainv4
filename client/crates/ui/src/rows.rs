//! Lists for `.slint` files that change row by row (T8.2.5, ARCHITECTURE §10.3).

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;

use slint::{Model, ModelRc, VecModel};

/// The rows of one list, each with a key such as the id of its object.
///
/// [`set`](Self::set) takes the whole new list and tells Slint only the differences, so rows that
/// stay keep their elements, and with them focus, scroll position and what is being typed. Slint
/// has no "move": a row that changes its place is removed and inserted again, all others stay.
pub struct Rows<K, R> {
    keys: RefCell<Vec<K>>,
    model: Rc<VecModel<R>>,
}

impl<K, R: Clone + 'static> Default for Rows<K, R> {
    fn default() -> Self {
        Self {
            keys: RefCell::default(),
            model: Rc::default(),
        }
    }
}

impl<K: Clone + Eq + Hash, R: Clone + PartialEq + 'static> Rows<K, R> {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// For the property of the screen. Set it once; it follows every [`set`](Self::set).
    pub fn model(&self) -> ModelRc<R> {
        ModelRc::from(Rc::clone(&self.model))
    }

    /// Makes the list equal to `rows`.
    pub fn set(&self, rows: impl IntoIterator<Item = (K, R)>) {
        let (keys, rows): (Vec<K>, Vec<R>) = rows.into_iter().unzip();
        let old = self.keys.replace(keys.clone());
        // Where each new row was, if it was there. Used up, so that a repeated key is a new row.
        let mut places: HashMap<&K, usize> = old.iter().zip(0..).collect();
        let before: Vec<Option<usize>> = keys.iter().map(|key| places.remove(key)).collect();
        let stays = in_order(&before);

        let mut kept = vec![false; old.len()];
        for (place, _) in before.iter().zip(&stays).filter(|(_, stays)| **stays) {
            if let Some(place) = place {
                kept[*place] = true;
            }
        }
        if !kept.contains(&true) {
            if !(old.is_empty() && rows.is_empty()) {
                self.model.set_vec(rows);
            }
            return;
        }
        for index in (0..old.len()).rev().filter(|index| !kept[*index]) {
            self.model.remove(index);
        }
        for (index, (row, stays)) in rows.into_iter().zip(stays).enumerate() {
            if !stays {
                self.model.insert(index, row);
            } else if self.model.row_data(index).as_ref() != Some(&row) {
                self.model.set_row_data(index, row);
            }
        }
    }
}

/// Marks the largest set of rows that are still in the same order, so that as few as possible move
/// (longest increasing subsequence).
fn in_order(places: &[Option<usize>]) -> Vec<bool> {
    // `ends[n]`: the row that ends the best sequence of n + 1 rows found so far.
    let mut ends: Vec<(usize, usize)> = Vec::new();
    let mut previous = vec![None; places.len()];
    for (index, place) in places.iter().enumerate() {
        let Some(place) = *place else { continue };
        let length = ends.partition_point(|(end, _)| *end < place);
        previous[index] = length.checked_sub(1).map(|it| ends[it].1);
        if length == ends.len() {
            ends.push((place, index));
        } else {
            ends[length] = (place, index);
        }
    }
    let mut stays = vec![false; places.len()];
    let mut next = ends.last().map(|(_, index)| *index);
    while let Some(index) = next {
        stays[index] = true;
        next = previous[index];
    }
    stays
}

#[cfg(test)]
mod tests;
