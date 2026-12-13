#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::pin::Pin;

use i_slint_core::model::{ModelChangeListener, ModelChangeListenerContainer};
use proptest::prelude::*;

use super::*;

#[derive(Debug, Clone, PartialEq)]
enum Told {
    Changed(usize),
    Added(usize, usize),
    Removed(usize, usize),
    Reset,
}

/// Hears what Slint would hear.
#[derive(Default)]
struct Ear(RefCell<Vec<Told>>);

impl ModelChangeListener for Ear {
    fn row_changed(self: Pin<&Self>, row: usize) {
        self.0.borrow_mut().push(Told::Changed(row));
    }
    fn row_added(self: Pin<&Self>, index: usize, count: usize) {
        self.0.borrow_mut().push(Told::Added(index, count));
    }
    fn row_removed(self: Pin<&Self>, index: usize, count: usize) {
        self.0.borrow_mut().push(Told::Removed(index, count));
    }
    fn reset(self: Pin<&Self>) {
        self.0.borrow_mut().push(Told::Reset);
    }
}

type List = Vec<(u8, u8)>;

/// Shows `from`, then `to`. Returns what was told about the second.
fn told(from: &List, to: &List) -> Vec<Told> {
    let rows = Rows::new();
    rows.set(from.clone());
    let ear = Box::pin(ModelChangeListenerContainer::<Ear>::default());
    let model = rows.model();
    model.model_tracker().attach_peer(ear.as_ref().model_peer());
    rows.set(to.clone());
    let shown: Vec<_> = model.iter().collect();
    let expected: Vec<_> = to.iter().map(|(_, row)| *row).collect();
    assert_eq!(shown, expected);
    ear.as_ref().get().0.borrow().clone()
}

#[test]
fn only_what_is_different_is_told() {
    let list: List = vec![(1, 10), (2, 20), (3, 30), (4, 40)];
    let with = |change: fn(&mut List)| {
        let mut new = list.clone();
        change(&mut new);
        told(&list, &new)
    };
    assert_eq!(with(|_| {}), []);
    assert_eq!(with(|it| it[2].1 = 33), [Told::Changed(2)]);
    assert_eq!(with(|it| it.insert(1, (9, 90))), [Told::Added(1, 1)]);
    assert_eq!(with(|it| it.truncate(3)), [Told::Removed(3, 1)]);
    // One row moves to the end: the others are left alone.
    assert_eq!(
        with(|it| it.rotate_left(1)),
        [Told::Removed(0, 1), Told::Added(3, 1)]
    );
    assert_eq!(with(Vec::clear), [Told::Reset]);
    assert_eq!(told(&Vec::new(), &list), [Told::Reset]);
    assert_eq!(told(&Vec::new(), &Vec::new()), []);
}

fn list() -> impl Strategy<Value = List> {
    prop::collection::vec((0..12_u8, 0..3_u8), 0..14)
}

proptest! {
    /// Also with repeated keys, which a list should not have.
    #[test]
    fn the_result_is_the_new_list(from in list(), to in list()) {
        told(&from, &to);
    }

    #[test]
    fn rows_that_stay_in_order_are_not_touched(from in list(), keep in prop::collection::vec(any::<bool>(), 14)) {
        let mut from = from;
        from.sort();
        from.dedup_by_key(|(key, _)| *key);
        let to: List = from.iter().zip(keep).filter(|(_, keep)| *keep).map(|(row, _)| *row).collect();
        let told = told(&from, &to);
        if to.is_empty() {
            prop_assert!(told.len() <= 1);
        } else {
            prop_assert_eq!(told.len(), from.len() - to.len());
            prop_assert!(told.iter().all(|it| matches!(it, Told::Removed(_, 1))), "{:?}", told);
        }
    }
}
