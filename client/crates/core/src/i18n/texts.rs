//! The texts of the interface: `locales/*.json`, built into the program by `build.rs`.
//!
//! Plurals are written as `<key>_one` and `<key>_other` and used without the ending.

use std::cmp::Ordering;

use super::Language;

enum Entry {
    Plain(&'static str),
    Plural {
        one: &'static str,
        other: &'static str,
    },
    List(&'static [&'static str]),
}

// KEYS (sorted) and TEXTS (per language, in the order of KEYS).
include!(concat!(env!("OUT_DIR"), "/texts.rs"));

/// A text that exists in every language. Write [`key!`](crate::key) for one known in advance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(usize);

/// The [`Key`](crate::i18n::Key) with this name; a name that does not exist is a compile error.
///
/// ```
/// # use client_core::{i18n::Language, key};
/// assert_eq!(Language::English.text(key!("nav.today")), "Today");
/// ```
///
/// ```compile_fail
/// client_core::key!("nav.tody");
/// ```
#[macro_export]
macro_rules! key {
    ($name:literal) => {
        const { $crate::i18n::Key::named($name) }
    };
}

impl Key {
    /// The key called `name`, if there is one: for names put together at run time, such as
    /// `items.kinds.<kind>`.
    pub const fn find(name: &str) -> Option<Self> {
        let (mut low, mut high) = (0, KEYS.len());
        while low < high {
            let middle = low + (high - low) / 2;
            match compare(KEYS[middle].as_bytes(), name.as_bytes()) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Some(Self(middle)),
            }
        }
        None
    }

    /// For [`key!`](crate::key).
    #[doc(hidden)]
    pub const fn named(name: &str) -> Self {
        match Self::find(name) {
            Some(key) => key,
            None => panic!("there is no text with this key in locales/*.json"),
        }
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        KEYS[self.0]
    }

    /// Whether it has a form for one and a form for many, so it needs [`Language::count`].
    pub fn is_plural(self) -> bool {
        matches!(TEXTS[0][self.0], Entry::Plural { .. })
    }
}

/// `Ord` is not available in constants.
const fn compare(a: &[u8], b: &[u8]) -> Ordering {
    let mut at = 0;
    while at < a.len() && at < b.len() {
        if a[at] < b[at] {
            return Ordering::Less;
        }
        if a[at] > b[at] {
            return Ordering::Greater;
        }
        at += 1;
    }
    if a.len() < b.len() {
        Ordering::Less
    } else if a.len() > b.len() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

impl Language {
    /// A text without placeholders.
    pub fn text(self, key: Key) -> &'static str {
        match self.entry(key) {
            Entry::Plain(text) => text,
            Entry::Plural { other, .. } => other,
            Entry::List(_) => {
                debug_assert!(false, "`{}` is a list", key.name());
                ""
            }
        }
    }

    /// The texts of a list, such as the names of the months.
    pub fn list(self, key: Key) -> &'static [&'static str] {
        match self.entry(key) {
            Entry::List(items) => items,
            _ => {
                debug_assert!(false, "`{}` is not a list", key.name());
                &[]
            }
        }
    }

    /// A text with its `{{name}}` placeholders filled in.
    pub fn fill(self, key: Key, values: &[(&str, &str)]) -> String {
        fill(key, self.text(key), values)
    }

    /// The form of a plural text for `count`, with `{{count}}` and the other placeholders filled in.
    pub fn count(self, key: Key, count: i64, values: &[(&str, &str)]) -> String {
        let text = match self.entry(key) {
            Entry::Plural { one, .. } if count == 1 => one,
            _ => self.text(key),
        };
        let number = count.to_string();
        let mut all = vec![("count", number.as_str())];
        all.extend_from_slice(values);
        fill(key, text, &all)
    }

    fn entry(self, key: Key) -> &'static Entry {
        &TEXTS[self as usize][key.0]
    }
}

/// One pass, so a value that looks like a placeholder itself stays as it is.
fn fill(key: Key, text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{") {
        out.push_str(before);
        let Some((name, after)) = after.split_once("}}") else {
            break;
        };
        match values.iter().find(|(given, _)| *given == name) {
            Some((_, value)) => out.push_str(value),
            None => debug_assert!(false, "`{}` needs `{name}`", key.name()),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_found_and_has_texts() {
        assert!(KEYS.len() > 1500, "{}", KEYS.len());
        for (index, name) in KEYS.iter().enumerate() {
            assert_eq!(Key::find(name), Some(Key(index)), "{name}");
        }
        assert_eq!(Key::find("nav"), None);
        assert_eq!(Key::find(""), None);
        assert_eq!(Key::find("zzz"), None);
    }

    #[test]
    fn plurals_follow_the_number() {
        let key = crate::key!("auth.errors.rateLimitedSeconds");
        assert!(key.is_plural());
        let text = |language: Language, count| language.count(key, count, &[]);
        assert!(text(Language::English, 1).contains("1 second."));
        assert!(text(Language::English, 30).contains("30 seconds."));
        assert!(text(Language::Turkish, 30).contains("30 saniye"));
        // `UX15`: one day late is told without a number.
        let late = crate::key!("tasks.wasDue");
        assert_eq!(Language::Turkish.count(late, 1, &[]), "Dün bitecekti");
        assert!(Language::Turkish.count(late, 3, &[]).contains('3'));
    }

    #[test]
    fn placeholders_are_filled_once() {
        let key = crate::key!("desktopUpdate.downloading");
        assert_eq!(
            Language::Turkish.fill(key, &[("version", "{{version}}")]),
            "Routune güncelleniyor ({{version}})"
        );
    }
}
