//! Wrapped cards on Bugün (T8.7.9, PRD `OZ2`–`OZ6`) against a fake server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::support::{sign_in, start};
use client_ui::today::WrappedCards;
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};

const MINE: &str = "0198f0a0-0000-7000-8000-0000000000d1";
const THEIRS: &str = "0198f0a0-0000-7000-8000-0000000000d2";

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn wrapped() {
    if !crate::support::own_process() {
        return;
    }
    oz2_oz4_a_finished_week_is_shown_and_saved_without_others_titles();
}

fn period(kind: &str, start: &str, end: &str, empty: bool) -> Value {
    json!({
        "period": kind, "start": start, "end": end,
        "tasks_completed": 4, "routine_days_done": 5, "routine_days_scheduled": 7,
        "longest_streak": 5, "longest_streak_routine": THEIRS,
        "summary": {
            "week_start": start, "week_end": end,
            "routines": [
                { "routine_id": THEIRS, "title": "Mert'in koşusu", "done_days": 5, "scheduled_days": 7, "streak": 5 },
                { "routine_id": MINE, "title": "Kitap oku", "done_days": 2, "scheduled_days": 7, "streak": 2 }
            ],
            "goals": [], "sessions": [], "work_minutes": 50, "forgotten": []
        },
        "own": [MINE], "empty": empty
    })
}

fn oz2_oz4_a_finished_week_is_shown_and_saved_without_others_titles() {
    let trial = start();
    trial.backend.set(
        "GET /wrapped?period=week",
        period("week", "2026-12-07", "2026-12-13", false),
    );
    // A month with nothing in it has no card; the year is not answered.
    trial.backend.set(
        "GET /wrapped?period=month",
        period("month", "2026-11-01", "2026-11-30", true),
    );
    sign_in(&trial);
    trial.until(|trial| {
        trial
            .window
            .global::<WrappedCards<'_>>()
            .get_cards()
            .row_count()
            == 1
    });
    let cards = trial.window.global::<WrappedCards<'_>>();
    assert!(cards.get_saves(), "the desktop saves the image");
    let card = cards.get_cards().row_data(0).unwrap();
    assert_eq!(card.title, "Geçen haftan");
    assert_eq!(card.range, "7 Ara – 13 Ara");
    assert_eq!(card.stats.row_data(0).unwrap().value, "4");
    // The card in the app names what the user can see (`OZ4`).
    assert_eq!(
        card.lines.row_data(0).unwrap().as_str(),
        "Öne çıkan rutin: Mert'in koşusu"
    );

    cards.invoke_share(0);
    trial.until(|trial| {
        let card = trial
            .window
            .global::<WrappedCards<'_>>()
            .get_cards()
            .row_data(0)
            .unwrap();
        !card.busy && !card.outcome.is_empty()
    });
    let card = cards.get_cards().row_data(0).unwrap();
    assert_eq!(
        card.outcome,
        "Görsel İndirilenler klasörüne kaydedildi: routune-week-2026-12-07.png"
    );
    assert!(!card.failed);
    let images = trial.images.borrow();
    let (svg, name) = &images[0];
    assert_eq!(name, "routune-week-2026-12-07");
    // The image names only what the user owns (`OZ4`); it went to the device's share hook and
    // the server was not asked again (`OZ6`).
    assert!(svg.contains("Kitap oku") && !svg.contains("Mert"));
    assert_eq!(trial.backend.asked("GET /wrapped?period=week"), 1);
}
