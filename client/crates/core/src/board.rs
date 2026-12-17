//! The personal task board (T8.5.1, PRD `G3`, `G3a`, `G6`, `G6a`, `G7`, ADR-0014, ADR-0036).
//!
//! Where a dragged card lands and what the server hears about it, the column moves, the quick
//! filters and what a card's due chip says. No Slint here: the board's screen calls these.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};
use uuid::Uuid;

use crate::contracts::tasks::{Board, BoardCard, MoveBoardTaskRequest, TaskView};
use crate::state::{Query, Topic};

/// The user's board. Any change to an object may change it: a task's title, its steps, its
/// dates, or a task that was shared or taken away.
pub fn board() -> Query<Board> {
    // Moves and columns on another device come as `board.changed`; task changes as items.
    Query::new("/board").about(Topic::Items).about(Topic::Board)
}

/// A task with its steps, for completing all of them (`G3a`).
pub fn task(id: Uuid) -> Query<TaskView> {
    Query::new(format!("/tasks/{id}")).about(Topic::Item(id))
}

/// The steps of `task` that are still open: what the ring completes (`G3a`).
pub fn open_steps(task: &TaskView) -> Vec<Uuid> {
    task.subtasks
        .iter()
        .filter(|step| step.done_at.is_none())
        .map(|step| step.id)
        .collect()
}

/// The sizes the board is drawn with, in logical pixels; `ui/slint/features/tasks` uses the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    /// The height of a card's place, gap included.
    pub card: f32,
    /// The width of a column's place, gap included.
    pub column: f32,
    /// From the board's left edge to the first column.
    pub left: f32,
    /// From the board's top to the first card of a column.
    pub top: f32,
}

/// A place on the board: a column and a row in it.
pub type Place = (usize, usize);

/// The gap under the pointer at `x`, `y` in the board: the column, and the row the card would
/// take there (`0..=cards`). `across` is how far the board is scrolled sideways, `scrolls` how far
/// each column is scrolled down.
pub fn drop_target(
    metrics: Metrics,
    (x, y): (f32, f32),
    across: f32,
    scrolls: &[f32],
    counts: &[usize],
) -> Option<Place> {
    let last = counts.len().checked_sub(1)?;
    let column = whole((x + across - metrics.left) / metrics.column).min(last);
    let scroll = scrolls.get(column).copied().unwrap_or_default();
    let row = whole(((y - metrics.top + scroll) / metrics.card).round());
    Some((column, row.min(counts[column])))
}

/// A non-negative whole number of places.
fn whole(places: f32) -> usize {
    if places.is_finite() && places > 0.0 {
        // Saturates: no board is that large.
        places.floor() as usize
    } else {
        0
    }
}

/// The row a card has after moving from `from` to the gap `to`, or `None` when it stays put.
pub fn landing(from: Place, to: Place) -> Option<usize> {
    if from.0 != to.0 {
        return Some(to.1);
    }
    let row = if to.1 > from.1 { to.1 - 1 } else { to.1 };
    (row != from.1).then_some(row)
}

/// The card at `from` dropped in the gap `to` of `shown`, the board as it is drawn (perhaps
/// filtered): which task moves and what the server is told. The card lands after the card above
/// the gap, so moving on a filtered board leaves the hidden cards where they are.
pub fn drop_request(shown: &Board, from: Place, to: Place) -> Option<(Uuid, MoveBoardTaskRequest)> {
    let row = landing(from, to)?;
    let card = shown.columns.get(from.0)?.cards.get(from.1)?.task_id;
    let column = shown.columns.get(to.0)?;
    let mut ids: Vec<Uuid> = column
        .cards
        .iter()
        .map(|card| card.task_id)
        .filter(|id| *id != card)
        .collect();
    let row = row.min(ids.len());
    ids.insert(row, card);
    let after = row.checked_sub(1).map(|above| ids[above]);
    Some((
        card,
        MoveBoardTaskRequest {
            column_id: column.id,
            after_task_id: after,
        },
    ))
}

/// The request that moves a card to the top of `column`, as the "move to column" menu does.
pub fn to_column(column: Uuid) -> MoveBoardTaskRequest {
    MoveBoardTaskRequest {
        column_id: column,
        after_task_id: None,
    }
}

/// The request that moves `task` one place up (`-1`) or down (`1`) in its column of `shown`;
/// `None` at an end.
pub fn step_request(shown: &Board, task: Uuid, by: i32) -> Option<MoveBoardTaskRequest> {
    let (column, row) = place_of(shown, task)?;
    let to = if by < 0 { row.checked_sub(1)? } else { row + 2 };
    if to > shown.columns[column].cards.len() {
        return None;
    }
    drop_request(shown, (column, row), (column, to)).map(|(_, request)| request)
}

/// Where `task` is on `board`.
pub fn place_of(board: &Board, task: Uuid) -> Option<Place> {
    board
        .columns
        .iter()
        .enumerate()
        .find_map(|(column, cards)| {
            cards
                .cards
                .iter()
                .position(|card| card.task_id == task)
                .map(|row| (column, row))
        })
}

/// The board as it will be once the server has done `request`, shown until it answers.
pub fn moved(board: &mut Board, task: Uuid, request: &MoveBoardTaskRequest) {
    let Some((column, row)) = place_of(board, task) else {
        return;
    };
    let card = board.columns[column].cards.remove(row);
    let Some(target) = board
        .columns
        .iter_mut()
        .find(|column| column.id == request.column_id)
    else {
        board.columns[column].cards.insert(row, card);
        return;
    };
    let at = request.after_task_id.map_or(0, |after| {
        target
            .cards
            .iter()
            .position(|card| card.task_id == after)
            .map_or(0, |above| above + 1)
    });
    target.cards.insert(at, card);
}

/// The column to put column `index` after when it moves one place left (`-1`) or right (`1`).
/// The inbox stays first, so `None` means the move is not possible (`G6a`).
pub fn column_step(columns: &[Uuid], index: usize, by: i32) -> Option<Uuid> {
    if index < 1 || index >= columns.len() {
        return None;
    }
    let after = if by < 0 {
        index.checked_sub(2)?
    } else {
        index + 1
    };
    columns.get(after).copied()
}

/// The board's quick filters (design: Görevler).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quick {
    #[default]
    All,
    /// Due today.
    Today,
    /// Due from today to Sunday.
    Week,
    /// Past due with a step still open.
    Late,
}

impl Quick {
    pub const ALL: [Self; 4] = [Self::All, Self::Today, Self::Week, Self::Late];

    /// Its text: `tasks.filters.<key>`.
    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Today => "today",
            Self::Week => "week",
            Self::Late => "late",
        }
    }

    /// Whether `card` passes it on `today`.
    pub fn keeps(self, card: &BoardCard, today: NaiveDate) -> bool {
        match (self, card.due_date) {
            (Self::All, _) => true,
            (Self::Late, _) => is_late(card, today),
            (_, None) => false,
            (Self::Today, Some(due)) => due == today,
            (Self::Week, Some(due)) => due >= today && due <= end_of_week(today),
        }
    }
}

/// Every step is done.
pub fn is_done(card: &BoardCard) -> bool {
    card.subtasks_total > 0 && card.subtasks_done >= card.subtasks_total
}

/// Its due day has passed and a step is still open.
pub fn is_late(card: &BoardCard, today: NaiveDate) -> bool {
    card.due_date.is_some_and(|due| due < today) && card.subtasks_done < card.subtasks_total
}

/// The Sunday that ends the week of `day`; weeks run Monday to Sunday.
pub fn end_of_week(day: NaiveDate) -> NaiveDate {
    let left = 6 - day.weekday().num_days_from_monday();
    day + chrono::Days::new(u64::from(left))
}

/// `board` with only the cards that pass the tag filter (`E6`) and the quick filter. Columns stay,
/// so a drop still lands where it should.
pub fn shown(board: &Board, kept: Option<&HashSet<Uuid>>, quick: Quick, today: NaiveDate) -> Board {
    let mut shown = board.clone();
    for column in &mut shown.columns {
        column.cards.retain(|card| {
            kept.is_none_or(|kept| kept.contains(&card.task_id)) && quick.keeps(card, today)
        });
    }
    shown
}

/// How many tasks `board` holds and how many of them are late (the page's subtitle).
pub fn summary(board: &Board, today: NaiveDate) -> (usize, usize) {
    let cards = board.columns.iter().flat_map(|column| &column.cards);
    let late = cards.clone().filter(|card| is_late(card, today)).count();
    (cards.count(), late)
}

/// What a card's due chip says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    None,
    Yesterday,
    Today,
    Tomorrow,
    /// This many days ago, two or more.
    Late(i64),
    /// A day and a month (1–12).
    On(u32, u32),
}

/// The chip for a card due on `due`, seen on `today`.
pub fn due(due: Option<NaiveDate>, today: NaiveDate) -> Due {
    let Some(due) = due else {
        return Due::None;
    };
    match (due - today).num_days() {
        -1 => Due::Yesterday,
        days if days < -1 => Due::Late(-days),
        0 => Due::Today,
        1 => Due::Tomorrow,
        _ => Due::On(due.day(), due.month()),
    }
}

#[cfg(test)]
mod tests {
    use crate::contracts::tasks::BoardColumn;

    use super::*;

    const METRICS: Metrics = Metrics {
        card: 76.0,
        column: 292.0,
        left: 16.0,
        top: 60.0,
    };

    fn day(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    fn card(id: u128) -> BoardCard {
        BoardCard {
            task_id: Uuid::from_u128(id),
            title: format!("t{id}"),
            start_date: None,
            due_date: None,
            subtasks_done: 0,
            subtasks_total: 1,
        }
    }

    fn board(sizes: &[usize]) -> Board {
        let mut next = 0;
        Board {
            columns: sizes
                .iter()
                .enumerate()
                .map(|(index, size)| BoardColumn {
                    id: Uuid::from_u128(1000 + index as u128),
                    name: format!("c{index}"),
                    is_inbox: index == 0,
                    color: None,
                    cards: (0..*size)
                        .map(|_| {
                            next += 1;
                            card(next)
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    fn ids(board: &Board) -> Vec<Vec<Uuid>> {
        board
            .columns
            .iter()
            .map(|column| column.cards.iter().map(|card| card.task_id).collect())
            .collect()
    }

    #[test]
    fn the_target_follows_the_scroll_and_stays_on_the_board() {
        let counts = [10, 0, 3];
        let at = |x: f32, y: f32, across: f32, scrolls: [f32; 3]| {
            drop_target(METRICS, (x, y), across, &scrolls, &counts).unwrap()
        };
        let (left, top, card, column) = (METRICS.left, METRICS.top, METRICS.card, METRICS.column);
        assert_eq!(at(left + 5.0, top + 1.0, 0.0, [0.0; 3]), (0, 0));
        assert_eq!(at(left + 5.0, top + card * 0.6, 0.0, [0.0; 3]), (0, 1));
        assert_eq!(at(left + 5.0, top, 0.0, [card * 4.0, 0.0, 0.0]), (0, 4));
        assert_eq!(at(left + 5.0, top, column * 2.0, [0.0; 3]), (2, 0));
        assert_eq!(at(left + column, 5000.0, 0.0, [0.0; 3]), (1, 0));
        assert_eq!(at(9000.0, 5000.0, 0.0, [0.0; 3]), (2, 3));
        assert_eq!(at(-50.0, -50.0, 0.0, [0.0; 3]), (0, 0));
        assert_eq!(drop_target(METRICS, (0.0, 0.0), 0.0, &[], &[]), None);
    }

    #[test]
    fn adr_0036_random_drops_never_lose_a_card_and_name_the_right_neighbour() {
        let mut board = board(&[2, 7, 12]);
        let total: usize = board.columns.iter().map(|column| column.cards.len()).sum();
        let mut state = 88_172_645_463_325_252_u64;
        let mut random = move |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n as u64) as usize
        };
        for _ in 0..500 {
            let from_column = random(3);
            let count = board.columns[from_column].cards.len();
            if count == 0 {
                continue;
            }
            let from = (from_column, random(count));
            let to_column = random(3);
            let to = (to_column, random(board.columns[to_column].cards.len() + 1));
            let before = ids(&board);
            let card = before[from.0][from.1];
            match drop_request(&board, from, to) {
                None => assert!(landing(from, to).is_none()),
                Some((moved_card, request)) => {
                    assert_eq!(moved_card, card);
                    // The server's rule, done plainly: out, then behind `after` or on top.
                    let mut expected = before.clone();
                    expected[from.0].retain(|id| *id != card);
                    let at = request.after_task_id.map_or(0, |after| {
                        expected[to.0].iter().position(|id| *id == after).unwrap() + 1
                    });
                    expected[to.0].insert(at, card);
                    moved(&mut board, card, &request);
                    assert_eq!(ids(&board), expected);
                    let row = landing(from, to).unwrap();
                    assert_eq!(place_of(&board, card), Some((to.0, row)));
                }
            }
            let now: usize = board.columns.iter().map(|column| column.cards.len()).sum();
            assert_eq!(now, total);
        }
    }

    #[test]
    fn a_drop_on_a_filtered_board_lands_after_the_shown_card_above() {
        let full = board(&[4, 0]);
        // Cards 2 and 4 are hidden.
        let kept: HashSet<Uuid> = [1, 3].into_iter().map(Uuid::from_u128).collect();
        let shown = shown(&full, Some(&kept), Quick::All, day("2026-12-17"));
        assert_eq!(ids(&shown)[0], [Uuid::from_u128(1), Uuid::from_u128(3)]);
        // Card 1 dropped below card 3.
        let (card, request) = drop_request(&shown, (0, 0), (0, 2)).unwrap();
        assert_eq!(card, Uuid::from_u128(1));
        assert_eq!(request.after_task_id, Some(Uuid::from_u128(3)));
        let mut after = full.clone();
        moved(&mut after, card, &request);
        let order: Vec<u128> = after.columns[0]
            .cards
            .iter()
            .map(|card| card.task_id.as_u128())
            .collect();
        assert_eq!(order, [2, 3, 1, 4]);
    }

    #[test]
    fn a_card_steps_within_its_column() {
        let board = board(&[3]);
        let middle = Uuid::from_u128(2);
        assert_eq!(
            step_request(&board, middle, -1).unwrap().after_task_id,
            None
        );
        assert_eq!(
            step_request(&board, middle, 1).unwrap().after_task_id,
            Some(Uuid::from_u128(3))
        );
        assert!(step_request(&board, Uuid::from_u128(1), -1).is_none());
        assert!(step_request(&board, Uuid::from_u128(3), 1).is_none());
        assert_eq!(to_column(Uuid::from_u128(9)).column_id, Uuid::from_u128(9));
    }

    #[test]
    fn g6a_the_inbox_stays_first() {
        let columns: Vec<Uuid> = (0..4).map(Uuid::from_u128).collect();
        // The inbox and the column next to it cannot go left of each other.
        assert_eq!(column_step(&columns, 0, 1), None);
        assert_eq!(column_step(&columns, 1, -1), None);
        assert_eq!(column_step(&columns, 2, -1), Some(columns[0]));
        assert_eq!(column_step(&columns, 1, 1), Some(columns[2]));
        assert_eq!(column_step(&columns, 3, 1), None);
    }

    #[test]
    fn quick_filters_and_the_chip_follow_the_day() {
        let today = day("2026-12-17");
        assert_eq!(end_of_week(today).weekday(), chrono::Weekday::Sun);
        assert_eq!(end_of_week(day("2026-12-20")), day("2026-12-20"));
        let due = |date: &str, done: i32| BoardCard {
            due_date: Some(day(date)),
            subtasks_done: done,
            subtasks_total: 2,
            ..card(1)
        };
        assert!(Quick::Today.keeps(&due("2026-12-17", 0), today));
        assert!(Quick::Week.keeps(&due("2026-12-20", 0), today));
        assert!(!Quick::Week.keeps(&due("2026-12-21", 0), today));
        assert!(Quick::Late.keeps(&due("2026-12-16", 1), today));
        assert!(!Quick::Late.keeps(&due("2026-12-16", 2), today));
        assert!(!Quick::Today.keeps(&card(1), today));
        assert!(Quick::All.keeps(&card(1), today));
        assert_eq!(super::due(None, today), Due::None);
        assert_eq!(super::due(Some(day("2026-12-16")), today), Due::Yesterday);
        assert_eq!(super::due(Some(day("2026-12-14")), today), Due::Late(3));
        assert_eq!(super::due(Some(today), today), Due::Today);
        assert_eq!(super::due(Some(day("2026-12-18")), today), Due::Tomorrow);
        assert_eq!(super::due(Some(day("2027-01-02")), today), Due::On(2, 1));
        let mut board = board(&[2]);
        board.columns[0].cards[0] = due("2026-12-10", 0);
        assert_eq!(summary(&board, today), (2, 1));
    }
}
