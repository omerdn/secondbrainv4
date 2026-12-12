//! Upper and lower case. Turkish pairs `i` with `İ` and `ı` with `I`; Rust's own conversion does not.

use super::Language;

impl Language {
    /// `text` in lower case, for example a kind's name inside a sentence.
    pub fn lowercase(self, text: &str) -> String {
        match self {
            Self::Turkish => text
                .replace("I\u{307}", "i")
                .replace('İ', "i")
                .replace('I', "ı")
                .to_lowercase(),
            Self::English => text.to_lowercase(),
        }
    }

    /// `text` in upper case, for example initials.
    pub fn uppercase(self, text: &str) -> String {
        match self {
            Self::Turkish => text.replace('i', "İ").to_uppercase(),
            Self::English => text.to_uppercase(),
        }
    }
}

/// Whether `text` contains what the user typed, ignoring case. Titles mix languages, so all four
/// letters `i`, `ı`, `İ` and `I` count as the same.
pub fn contains(text: &str, typed: &str) -> bool {
    fold(text).contains(&fold(typed.trim()))
}

fn fold(text: &str) -> String {
    Language::Turkish.lowercase(text).replace('ı', "i")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_has_two_letters_i() {
        let tr = Language::Turkish;
        assert_eq!(tr.lowercase("IĞDIR İZMİR ŞÇÖÜ"), "ığdır izmir şçöü");
        assert_eq!(tr.lowercase("I\u{307}ZMI\u{307}R"), "izmir");
        assert_eq!(tr.uppercase("ığdır izmir şçöü"), "IĞDIR İZMİR ŞÇÖÜ");
        assert_eq!(Language::English.lowercase("IDEA"), "idea");
        assert_eq!(Language::English.uppercase("idea"), "IDEA");
    }

    #[test]
    fn search_ignores_case_in_both_languages() {
        assert!(contains("IĞDIR gezisi", " ığdır "));
        assert!(contains("İzmir", "IZMIR"));
        assert!(contains("izmir", "İZM"));
        assert!(contains("Ideas", "ideas"));
        assert!(contains("anything", ""));
        assert!(!contains("Görev", "gorev"));
    }
}
