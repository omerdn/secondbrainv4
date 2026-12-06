//! Usernames (PRD AK6, T7.7.12): the rules, the key that makes them unique, and the name made
//! for an account that did not choose one. Pure functions.
//!
//! A username has 3–30 characters: ASCII letters and digits, the Turkish letters
//! `ç ğ ı ö ş ü Ç Ğ İ Ö Ş Ü`, `.` and `_`; no spaces. It is shown as written. Uniqueness is on
//! [`key`], which ignores letter case and folds the Turkish letters onto their plain forms, so
//! `Ali`, `ALİ` and `alı` (or `Çağrı` and `cagri`) are the same name. The migration
//! `20261207000200_usernames.sql` folds the same way in SQL; keep the two in step.

use kernel::{FieldError, FieldErrorCode};

pub const MIN_USERNAME_CHARS: usize = 3;
pub const MAX_USERNAME_CHARS: usize = 30;

/// Name used when nothing usable is left of a display name or e-mail.
const FALLBACK: &str = "user";

const TURKISH: &str = "çğıöşüÇĞİÖŞÜ";

/// Whether `c` may appear in a username.
#[must_use]
pub fn is_allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '_' || TURKISH.contains(c)
}

/// The uniqueness key of a name: Turkish letters folded, then lower case.
#[must_use]
pub fn key(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' => 'i',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' => 'u',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

/// Checks a username the user typed (already trimmed).
pub fn check(field: &str, name: &str) -> Result<(), FieldError> {
    if name.is_empty() {
        return Err(FieldError::new(
            field,
            FieldErrorCode::Required,
            "must not be blank",
        ));
    }
    if !name.chars().all(is_allowed) {
        return Err(FieldError::new(
            field,
            FieldErrorCode::Invalid,
            "may contain only letters, digits, '.' and '_'",
        ));
    }
    let count = name.chars().count();
    if count < MIN_USERNAME_CHARS {
        return Err(FieldError::new(
            field,
            FieldErrorCode::TooShort,
            format!("must be at least {MIN_USERNAME_CHARS} characters"),
        ));
    }
    if count > MAX_USERNAME_CHARS {
        return Err(FieldError::new(
            field,
            FieldErrorCode::TooLong,
            format!("must be at most {MAX_USERNAME_CHARS} characters"),
        ));
    }
    Ok(())
}

/// A valid username made from any text (a display name, an e-mail's local part): the allowed
/// characters kept, padded with `_` to the minimum, cut to the maximum; [`FALLBACK`] when
/// nothing is left.
#[must_use]
pub fn base_from(raw: &str) -> String {
    let mut name: String = raw
        .chars()
        .filter(|&c| is_allowed(c))
        .take(MAX_USERNAME_CHARS)
        .collect();
    if name.is_empty() {
        name = FALLBACK.to_owned();
    }
    while name.chars().count() < MIN_USERNAME_CHARS {
        name.push('_');
    }
    name
}

/// The `attempt`-th name tried for `base`: the base itself first, then the base with a number
/// (2, 3…) cut short enough to stay within the maximum.
#[must_use]
pub fn candidate(base: &str, attempt: u32) -> String {
    if attempt <= 1 {
        return base.to_owned();
    }
    let suffix = attempt.to_string();
    let keep = MAX_USERNAME_CHARS - suffix.len();
    let mut name: String = base.chars().take(keep).collect();
    name.push_str(&suffix);
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn ak6_case_and_turkish_letters_make_the_same_name() {
        for same in ["Ali", "ALİ", "alı", "ALI", "ali"] {
            assert_eq!(key(same), "ali", "{same}");
        }
        assert_eq!(key("Çağrı"), key("cagri"));
        assert_eq!(key("ÖZGÜR_şen"), "ozgur_sen");
        assert_ne!(key("ali.veli"), key("ali_veli"));
    }

    #[test]
    fn ak6_only_letters_digits_dot_and_underscore_3_to_30() {
        assert!(check("username", "çağrı.42_").is_ok());
        assert!(check("username", "abc").is_ok());
        assert!(check("username", &"a".repeat(30)).is_ok());
        let code = |name: &str| check("username", name).unwrap_err().code;
        assert_eq!(code(""), FieldErrorCode::Required);
        assert_eq!(code("ali veli"), FieldErrorCode::Invalid);
        assert_eq!(code("ali-veli"), FieldErrorCode::Invalid);
        assert_eq!(code("josé"), FieldErrorCode::Invalid);
        assert_eq!(code("ab"), FieldErrorCode::TooShort);
        assert_eq!(code(&"ğ".repeat(31)), FieldErrorCode::TooLong);
    }

    #[test]
    fn ak6_a_name_is_made_from_a_display_name() {
        assert_eq!(base_from("Ada Lovelace"), "AdaLovelace");
        assert_eq!(base_from("  Çağrı Öz! "), "ÇağrıÖz");
        assert_eq!(base_from("Al"), "Al_");
        assert_eq!(base_from("李"), "user");
        assert_eq!(base_from(&"x".repeat(40)).chars().count(), 30);
    }

    #[test]
    fn ak6_a_taken_name_gets_a_number() {
        assert_eq!(candidate("ali", 1), "ali");
        assert_eq!(candidate("ali", 2), "ali2");
        let long = "ğ".repeat(30);
        let tenth = candidate(&long, 10);
        assert_eq!(tenth.chars().count(), 30);
        assert!(tenth.ends_with("10"));
    }

    proptest! {
        #[test]
        fn ak6_a_made_name_always_passes_the_rules(raw in "\\PC{0,60}", attempt in 1u32..100_000) {
            let name = candidate(&base_from(&raw), attempt);
            prop_assert!(check("username", &name).is_ok(), "{name:?}");
        }

        #[test]
        fn ak6_the_key_ignores_case_and_turkish_letters(name in "[a-zA-ZçğıöşüÇĞİÖŞÜ0-9._]{3,30}") {
            let shouted: String = name.chars().map(|c| match c {
                'i' => 'İ', 'ı' => 'I', other => other.to_uppercase().next().unwrap_or(other),
            }).collect();
            prop_assert_eq!(key(&name), key(&shouted));
            prop_assert!(key(&name).chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_'));
        }
    }
}
