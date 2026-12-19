use super::*;

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn line(text: &str, date: Option<&str>) -> StatusLine {
    StatusLine {
        text: text.to_owned(),
        date: date.map(day),
    }
}

#[test]
fn s3_an_entry_line_says_how_long_ago() {
    let today = day("2026-12-19");
    let turkish = Language::Turkish;
    assert_eq!(
        line_text(&line("Barre'da kaldım", Some("2026-12-16")), today, turkish),
        "Barre'da kaldım · 3 gün önce"
    );
    assert_eq!(
        line_text(&line("Barre'da kaldım", Some("2026-12-18")), today, turkish),
        "Barre'da kaldım · dün"
    );
    assert_eq!(
        line_text(&line("Barre'da kaldım", Some("2026-12-19")), today, turkish),
        "Barre'da kaldım · bugün"
    );
    // A day ahead of the device is still today.
    assert_eq!(
        line_text(&line("Barre'da kaldım", Some("2026-12-20")), today, turkish),
        "Barre'da kaldım · bugün"
    );
    assert_eq!(
        line_text(
            &line("Stopped at Barre", Some("2026-12-18")),
            today,
            Language::English
        ),
        "Stopped at Barre · yesterday"
    );
}

#[test]
fn s3_a_written_line_is_only_itself() {
    assert_eq!(
        line_text(
            &line("Taslak hazır", None),
            day("2026-12-19"),
            Language::Turkish
        ),
        "Taslak hazır"
    );
}

#[test]
fn s1_only_objects_have_a_process_page() {
    for kind in ["task", "routine", "goal", "tracker"] {
        assert!(has_page(kind), "{kind}");
    }
    for kind in ["page", "notebook", "module", ""] {
        assert!(!has_page(kind), "{kind}");
    }
}

#[test]
fn s3_lines_are_asked_for_in_sorted_batches() {
    let ids: Vec<Uuid> = (0..=MAX_IDS as u128).rev().map(Uuid::from_u128).collect();
    let mut twice = ids.clone();
    twice.push(ids[0]);
    let batches = batches(&twice);
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].len(), MAX_IDS);
    assert_eq!(batches[0][0], Uuid::from_u128(0));
    assert!(batches[0].windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(batches[1], [Uuid::from_u128(MAX_IDS as u128)]);
    assert!(super::batches(&[]).is_empty());
}
