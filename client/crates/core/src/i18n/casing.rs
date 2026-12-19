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

    /// Initials of the first and the last word, for a person without a picture; `?` for nobody.
    pub fn initials(self, name: &str) -> String {
        let mut words = name.split_whitespace();
        let letters: String = [words.next(), words.next_back()]
            .into_iter()
            .flatten()
            .filter_map(|word| word.chars().next())
            .collect();
        if letters.is_empty() {
            "?".to_owned()
        } else {
            self.uppercase(&letters)
        }
    }
}

/// Whether `text` contains what the user typed, ignoring case. Titles mix languages, so all four
/// letters `i`, `ı`, `İ` and `I` count as the same.
pub fn contains(text: &str, typed: &str) -> bool {
    fold(text).contains(&fold(typed.trim()))
}

/// Whether the user typed exactly `word`, ignoring case and the spaces around it, as in a typed
/// confirmation.
pub fn same(word: &str, typed: &str) -> bool {
    fold(word.trim()) == fold(typed.trim())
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
    fn a_person_has_up_to_two_initials() {
        let tr = Language::Turkish;
        assert_eq!(tr.initials("ilker şahin"), "İŞ");
        assert_eq!(tr.initials(" Ada  Augusta Lovelace "), "AL");
        assert_eq!(tr.initials("ömer"), "Ö");
        assert_eq!(tr.initials("  "), "?");
        assert_eq!(Language::English.initials("ian"), "I");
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
