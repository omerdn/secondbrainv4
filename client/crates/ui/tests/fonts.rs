//! The fonts inside the program (T8.3.2, ADR-0031): each one the screens ask for is there, with its
//! license, and can write Turkish.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use skrifa::instance::{LocationRef, Size};
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider};

/// Without `₺`: Figtree does not have it, so it comes from the system, like emoji.
const LETTERS: &str = "abcçdefgğhıijklmnoöprsştuüvyzABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZâîûÂÎÛqwxQWX\
    0123456789 .,:;!?'\"’“”…–—·%€()[]{}<>/\\|@#&*+-=_~^`$";

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts")
}

fn fonts() -> Vec<(String, Vec<u8>)> {
    let mut fonts = Vec::new();
    for entry in fs::read_dir(folder()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|it| it == "ttf") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            fonts.push((name, fs::read(path).unwrap()));
        }
    }
    fonts
}

fn family(font: &FontRef<'_>) -> String {
    let name = |id| font.localized_strings(id).english_or_first();
    let name = name(StringId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| name(StringId::FAMILY_NAME));
    name.expect("a family").chars().collect()
}

#[test]
fn every_font_writes_turkish_and_comes_with_its_license() {
    for (name, data) in fonts() {
        let font = FontRef::new(&data).unwrap();
        let letters = font.charmap();
        let missing: String = LETTERS
            .chars()
            .filter(|it| letters.map(*it).is_none())
            .collect();
        assert!(missing.is_empty(), "{name} has no {missing}");
        let license = name.split('-').next().unwrap().to_owned() + "-OFL.txt";
        let license = fs::read_to_string(folder().join(license)).unwrap();
        assert!(license.contains("SIL Open Font License"), "{name}");
    }
}

#[test]
fn the_families_of_the_design_are_in_the_program() {
    let source = include_str!("../slint/components/text.slint");
    let mut families = BTreeSet::new();
    for (name, data) in fonts() {
        assert!(
            source.contains(&format!("import \"../../fonts/{name}\";")),
            "{name}"
        );
        families.insert(family(&FontRef::new(&data).unwrap()));
    }
    let tokens = include_str!("../../../../design/tokens/tokens.css");
    let asked: BTreeSet<_> = tokens
        .lines()
        .filter(|line| line.trim().starts_with("--font-"))
        .map(|line| line.split('"').nth(1).expect("a family").to_owned())
        .collect();
    assert_eq!(asked, families);
}

/// Slint cuts off what is outside the line, so accents need room: Newsreader's own line ends below
/// the dot of its İ.
#[test]
fn the_lines_of_the_design_have_room_for_every_letter() {
    // Font, size and line height, as in `tokens.css`; the last one is the notebook's.
    for (name, size, line) in [
        ("BricolageGrotesque", 40.0, 46.0),
        ("BricolageGrotesque", 32.0, 38.0),
        ("Figtree", 12.0, 16.0),
        ("Figtree", 14.0, 20.0),
        ("Figtree", 15.0, 24.0),
        ("Newsreader", 19.0, 19.0 * 1.7),
    ] {
        for (file, data) in fonts().iter().filter(|it| it.0.starts_with(name)) {
            let font = FontRef::new(data).unwrap();
            let metrics = font.metrics(Size::new(size), LocationRef::default());
            let glyphs = font.glyph_metrics(Size::new(size), LocationRef::default());
            let spare = (line - (metrics.ascent - metrics.descent)) / 2.0;
            for letter in LETTERS.chars().filter(|it| it.is_alphabetic()) {
                let bounds = glyphs.bounds(font.charmap().map(letter).unwrap()).unwrap();
                let above = metrics.ascent + spare - bounds.y_max;
                let below = bounds.y_min - metrics.descent + spare;
                // Less than half a pixel cannot be seen.
                assert!(
                    above.min(below) > -0.5,
                    "{file} {size}px, {letter}: {above}, {below}"
                );
            }
        }
    }
}
