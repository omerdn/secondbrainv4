//! Where a dragged card lands, and what the server has to hear about it. No Slint in the rules.
use std::{cell::RefCell, rc::Rc};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use crate::{App, CardView, ColumnView, net::Session};

/// The sizes in `ui/board.slint` (`Metrics`).
const CARD: f32 = 76.0;
const COLUMN: f32 = 292.0;
const LEFT: f32 = 16.0;
const TOP: f32 = 12.0 + 48.0;

/// The gap under the pointer: column, and the row the card would take (0..=cards).
pub fn drop_target(x: f32, y: f32, across: f32, scrolls: &[f32], counts: &[usize]) -> Option<(usize, usize)> {
    if counts.is_empty() { return None; }
    let column = (((x + across - LEFT) / COLUMN).floor().max(0.0) as usize).min(counts.len() - 1);
    let row = ((y - TOP + scrolls[column]) / CARD).round().max(0.0) as usize;
    Some((column, row.min(counts[column])))
}
/// The row a card has after the move, or `None` when it would stay where it is.
pub fn landing(from: (usize, usize), to: (usize, usize)) -> Option<usize> {
    if from.0 != to.0 { return Some(to.1); }
    let row = if to.1 > from.1 { to.1 - 1 } else { to.1 };
    (row != from.1).then_some(row)
}

type Column = (ColumnView, Rc<VecModel<CardView>>);
#[derive(Default)]
struct Board { columns: Vec<Column>, views: Rc<VecModel<ColumnView>>, scrolls: Vec<f32>, across: f32, target: Option<(usize, usize)> }

impl Board {
    fn counts(&self) -> Vec<usize> { self.columns.iter().map(|c| c.1.row_count()).collect() }
    fn load(&mut self, value: &serde_json::Value) {
        self.columns = value["columns"].as_array().into_iter().flatten().map(|c| {
            let cards: Vec<CardView> = c["cards"].as_array().into_iter().flatten().map(|t| CardView {
                id: t["task_id"].as_str().unwrap_or_default().into(), title: t["title"].as_str().unwrap_or_default().into(),
                meta: format!("{}/{} alt adım", t["subtasks_done"].as_i64().unwrap_or(0), t["subtasks_total"].as_i64().unwrap_or(0)).into() }).collect();
            let model = Rc::new(VecModel::from(cards));
            (ColumnView { id: c["id"].as_str().unwrap_or_default().into(), name: c["name"].as_str().unwrap_or_default().into(), count: model.row_count() as i32, cards: ModelRc::from(model.clone()) }, model)
        }).collect();
        self.scrolls.resize(self.columns.len(), 0.0);
        self.views.set_vec(self.columns.iter().map(|c| c.0.clone()).collect::<Vec<_>>());
    }
    /// Moves the card in the models; answers with the request body for the server.
    fn apply(&mut self, from: (usize, usize), to: (usize, usize)) -> Option<(String, serde_json::Value)> {
        let row = landing(from, to)?;
        let card = self.columns[from.0].1.row_data(from.1)?;
        self.columns[from.0].1.remove(from.1);
        let target = &self.columns[to.0];
        let row = row.min(target.1.row_count());
        target.1.insert(row, card.clone());
        let after = row.checked_sub(1).and_then(|r| target.1.row_data(r)).map(|c| c.id.to_string());
        let body = serde_json::json!({ "column_id": target.0.id.as_str(), "after_task_id": after });
        for i in [from.0, to.0] {
            self.columns[i].0.count = self.columns[i].1.row_count() as i32;
            self.views.set_row_data(i, self.columns[i].0.clone());
        }
        Some((card.id.into(), body))
    }
}

thread_local! { static BOARD: RefCell<Board> = RefCell::default(); }

pub fn show(app: &App, value: &serde_json::Value) {
    BOARD.with_borrow_mut(|b| b.load(value));
    app.set_board(ModelRc::from(BOARD.with_borrow(|b| b.views.clone())));
}

pub fn bind(app: &App, runtime: tokio::runtime::Handle, session: impl Fn() -> Option<Session> + Clone + 'static) {
    app.on_board_pointer({ let weak = app.as_weak(); move |x, y, across| {
        let Some(app) = weak.upgrade() else { return };
        let (target, scroll) = BOARD.with_borrow_mut(|b| {
            b.across = across;
            b.target = drop_target(x, y, across, &b.scrolls, &b.counts());
            (b.target, b.target.map_or(0.0, |t| b.scrolls[t.0]))
        });
        let (column, row) = target.map_or((-1, -1), |(c, r)| (c as i32, r as i32));
        app.set_drop_column(column); app.set_drop_row(row);
        app.set_landing_y(TOP + row as f32 * CARD - scroll);
    }});
    app.on_board_scrolled(|i, y| BOARD.with_borrow_mut(|b| if let Some(s) = b.scrolls.get_mut(i as usize) { *s = y; }));
    let send = { let weak = app.as_weak(); move |id: String, body: serde_json::Value| {
        let (Some(session), weak) = (session(), weak.clone()) else { return };
        runtime.spawn(async move {
            // The card has moved already; only a failure changes the screen again, to the server's order.
            let Err(error) = session.put(&format!("/board/tasks/{id}"), &body).await else { return };
            let board = session.get("/board").await.ok();
            let _ = weak.upgrade_in_event_loop(move |app| { app.set_board_note(format!("Taşınamadı: {error}").into()); if let Some(b) = board { show(&app, &b); } });
        });
    }};
    app.on_board_commit({ let (weak, send) = (app.as_weak(), send.clone()); move |column, row| {
        let from = (column as usize, row as usize);
        let Some((to, moved, scroll)) = BOARD.with_borrow_mut(|b| { let to = b.target?; let m = b.apply(from, to); Some((to, m, b.scrolls[to.0])) }) else { return false };
        if let Some(app) = weak.upgrade() {
            let row = landing(from, to).unwrap_or(from.1);
            app.set_landing_y(TOP + row as f32 * CARD - scroll);
        }
        if let Some((id, body)) = moved { send(id, body); return true; }
        false
    }});
    app.on_board_move_to(move |column, row, to| {
        if let Some((id, body)) = BOARD.with_borrow_mut(|b| b.apply((column as usize, row as usize), (to as usize, 0))) { send(id, body); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_follows_scroll_and_stays_in_bounds() {
        let counts = [10, 0, 3];
        let at = |x, y, across, s: [f32; 3]| drop_target(x, y, across, &s, &counts).unwrap();
        assert_eq!(at(LEFT + 5.0, TOP + 1.0, 0.0, [0.0; 3]), (0, 0));
        assert_eq!(at(LEFT + 5.0, TOP + CARD * 0.6, 0.0, [0.0; 3]), (0, 1));
        assert_eq!(at(LEFT + 5.0, TOP, 0.0, [CARD * 4.0, 0.0, 0.0]), (0, 4));
        assert_eq!(at(LEFT + 5.0, TOP, COLUMN * 2.0, [0.0; 3]), (2, 0));
        assert_eq!(at(LEFT + COLUMN, 5000.0, 0.0, [0.0; 3]), (1, 0));
        assert_eq!(at(9000.0, 5000.0, 0.0, [0.0; 3]), (2, 3));
        assert_eq!(at(-50.0, -50.0, 0.0, [0.0; 3]), (0, 0));
        assert_eq!(drop_target(0.0, 0.0, 0.0, &[], &[]), None);
    }

    #[test]
    fn random_moves_never_lose_a_card_and_name_the_right_neighbour() {
        let value = serde_json::json!({ "columns": (0..3).map(|c| serde_json::json!({ "id": format!("c{c}"), "name": "x", "cards": (0..c * 5 + 2).map(|t| serde_json::json!({ "task_id": format!("{c}-{t}"), "title": "t" })).collect::<Vec<_>>() })).collect::<Vec<_>>() });
        let mut board = Board::default();
        board.load(&value);
        let ids = |b: &Board| b.columns.iter().map(|c| c.1.iter().map(|t| t.id.to_string()).collect::<Vec<_>>()).collect::<Vec<_>>();
        let total = board.counts().iter().sum::<usize>();
        let mut state = 88172645463325252u64;
        let mut random = move |n: usize| { state ^= state << 13; state ^= state >> 7; state ^= state << 17; (state % n as u64) as usize };
        for _ in 0..500 {
            let counts = board.counts();
            let from = random(3); if counts[from] == 0 { continue; }
            let from = (from, random(counts[from])); let to = random(3); let to = (to, random(counts[to] + 1));
            let before = ids(&board);
            let id = before[from.0][from.1].clone();
            // The server's rule, done naively: take the card out, put it behind `after` or on top.
            match board.apply(from, to) {
                None => assert_eq!(ids(&board), before),
                Some((moved, body)) => {
                    assert_eq!(moved, id);
                    let mut expected = before; expected[from.0].retain(|t| *t != id);
                    let at = body["after_task_id"].as_str().map_or(0, |a| expected[to.0].iter().position(|t| t == a).unwrap() + 1);
                    expected[to.0].insert(at, id);
                    assert_eq!(ids(&board), expected);
                }
            }
            assert_eq!(board.counts().iter().sum::<usize>(), total);
            assert!(board.columns.iter().all(|c| c.0.count as usize == c.1.row_count()));
        }
    }
}
