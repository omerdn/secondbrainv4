//! `Y4`: the "/" menu opens at a line's start or after a space, not in code, and narrows by
//! name in either language, without minding Turkish letters.

use super::*;
use crate::blocks::blocks;
use crate::fixtures::{code, p, table, td, tr};

#[test]
fn a_slash_opens_at_a_lines_start_or_after_a_space() {
    let page = blocks(&[p("/"), p("not /bas"), p("a/b"), p("/baş lık"), code("/x")]);
    assert_eq!(typed(&page[0], 1), Some((0, String::new())));
    assert_eq!(typed(&page[1], 8), Some((4, "bas".to_owned())));
    assert_eq!(typed(&page[2], 3), None);
    assert_eq!(typed(&page[3], "/baş lık".len()), None);
    assert_eq!(typed(&page[3], "/baş".len()), Some((0, "baş".to_owned())));
    assert_eq!(typed(&page[4], 2), None);
}

#[test]
fn the_list_narrows_without_minding_turkish_letters() {
    assert_eq!(entries("", false), Entry::ALL);
    // "Başlık" and "Alt başlık".
    assert_eq!(entries("basl", false), [Entry::Heading1, Entry::Heading2]);
    assert_eq!(entries("BAŞL", false), [Entry::Heading1, Entry::Heading2]);
    assert_eq!(entries("alt", false), [Entry::Heading2]);
    assert_eq!(entries("alinti", false), [Entry::Quote]);
    assert_eq!(entries("yapilacak", false), [Entry::Tasks]);
    assert_eq!(entries("tab", false), [Entry::Table]);
    assert_eq!(entries("quote", false), [Entry::Quote]);
    assert_eq!(entries("zzz", false), []);
}

#[test]
fn no_table_is_offered_in_a_table() {
    let page = blocks(&[table(vec![tr(vec![td(vec![p("/")])])])]);
    assert!(page[0].cell.is_some());
    assert!(!entries("", true).contains(&Entry::Table));
    assert_eq!(entries("tab", true), []);
}

#[test]
fn every_entry_has_a_title_and_runs_a_command() {
    for entry in Entry::ALL {
        for language in Language::ALL {
            assert!(!entry.title(language).is_empty());
        }
        let _ = entry.command();
    }
}
