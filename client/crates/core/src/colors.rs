//! The colors offered for tags, board columns (PRD `G6a`) and teams, with their names. The server takes
//! any `#rrggbb`, so others can come from elsewhere.

use crate::i18n::{Key, Language};
use crate::key;

/// For a personal tag and a board column.
pub const TAG_COLORS: [&str; 8] = [
    "#ef4444", "#f97316", "#eab308", "#22c55e", "#06b6d4", "#3b82f6", "#8b5cf6", "#ec4899",
];

/// For a team.
pub const TEAM_COLORS: [&str; 6] = [
    "#4f46e5", "#16a34a", "#0ea5e9", "#f97316", "#db2777", "#a855f7",
];

/// What can be chosen: the offered colors, and `chosen` at the end when it is another one. It keeps the
/// spelling of `chosen`, so the two can be compared.
pub fn with_chosen(mut offered: Vec<String>, chosen: &str) -> Vec<String> {
    if let Some(same) = offered
        .iter_mut()
        .find(|it| it.eq_ignore_ascii_case(chosen))
    {
        chosen.clone_into(same);
    } else if channels(chosen).is_some() {
        offered.push(chosen.to_owned());
    }
    offered
}

/// The color in words, for screen readers; one that is not offered keeps its code.
pub fn name(color: &str, language: Language) -> String {
    match key_of(&color.to_ascii_lowercase()) {
        Some(key) => language.text(key).to_owned(),
        None => language.fill(key!("tags.colorOption"), &[("color", color)]),
    }
}

/// Red, green and blue of `#rrggbb`.
pub fn channels(color: &str) -> Option<[u8; 3]> {
    let digits = color.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([red, green, blue])
}

fn key_of(color: &str) -> Option<Key> {
    Some(match color {
        "#ef4444" => key!("tags.colorNames.red"),
        "#f97316" => key!("tags.colorNames.orange"),
        "#eab308" => key!("tags.colorNames.yellow"),
        "#22c55e" | "#16a34a" => key!("tags.colorNames.green"),
        "#06b6d4" => key!("tags.colorNames.cyan"),
        "#3b82f6" => key!("tags.colorNames.blue"),
        "#8b5cf6" | "#a855f7" => key!("tags.colorNames.violet"),
        "#ec4899" | "#db2777" => key!("tags.colorNames.pink"),
        "#4f46e5" => key!("tags.colorNames.indigo"),
        "#0ea5e9" => key!("tags.colorNames.sky"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g6a_every_offered_color_has_its_own_name() {
        for language in Language::ALL {
            for offered in [&TAG_COLORS[..], &TEAM_COLORS[..]] {
                let mut names: Vec<_> = offered.iter().map(|it| name(it, language)).collect();
                names.sort();
                names.dedup();
                assert_eq!(names.len(), offered.len());
                assert!(names.iter().all(|name| !name.contains('#')));
                assert!(offered.iter().all(|it| channels(it).is_some()));
            }
        }
        assert_eq!(name("#EF4444", Language::Turkish), "Kırmızı");
        assert_eq!(name("#123456", Language::Turkish), "Renk #123456");
    }

    #[test]
    fn a_chosen_color_is_there_also_when_it_is_not_offered() {
        let offered = || vec!["#ef4444".to_owned()];
        assert_eq!(with_chosen(offered(), "#EF4444"), ["#EF4444"]);
        assert_eq!(with_chosen(offered(), ""), offered());
        assert_eq!(with_chosen(offered(), "#123456"), ["#ef4444", "#123456"]);
    }

    #[test]
    fn only_whole_codes_are_read() {
        assert_eq!(channels("#ff8000"), Some([255, 128, 0]));
        for wrong in ["ff8000", "#ff80", "#ff80zz", "#+f8000", "", "#ğğğ"] {
            assert_eq!(channels(wrong), None, "{wrong}");
        }
    }
}
