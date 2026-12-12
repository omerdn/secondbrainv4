//! Numbers: the decimal mark and the thousands of the language.

use super::Language;

/// What the user typed, as a decimal text the server accepts: up to 16 digits and 4 decimals. The
/// decimal mark may be a comma or a dot in every language.
pub fn parse_decimal(typed: &str) -> Option<String> {
    let value = typed.trim().replacen(',', ".", 1);
    let digits = value.strip_prefix('-').unwrap_or(&value);
    let (whole, decimals) = match digits.split_once('.') {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (digits, None),
    };
    let fits = |part: &str, most| {
        (1..=most).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    (fits(whole, 16) && decimals.is_none_or(|part| fits(part, 4))).then_some(value)
}

impl Language {
    /// [`parse_decimal`] for money: in Turkish a dot groups thousands, as people write prices
    /// (`2.500` and `1.250,50`).
    pub fn parse_money(self, typed: &str) -> Option<String> {
        let typed = typed.trim();
        if self == Self::Turkish && has_grouped_thousands(typed) {
            return parse_decimal(&typed.replace('.', ""));
        }
        parse_decimal(typed)
    }

    /// A decimal text from the server with the language's decimal mark. Never rounds.
    pub fn amount(self, value: &str) -> String {
        match self {
            Self::Turkish => value.replacen('.', ",", 1),
            Self::English => value.to_owned(),
        }
    }

    /// A calculated number with grouped thousands and at most two decimals: `1.234,5`.
    pub fn number(self, value: f64) -> String {
        let (group, mark) = match self {
            Self::Turkish => ('.', ','),
            Self::English => (',', '.'),
        };
        let text = format!("{:.2}", (value.abs() * 100.0).round() / 100.0);
        let (whole, decimals) = text.split_once('.').unwrap_or((&text, ""));
        let decimals = decimals.trim_end_matches('0');
        let mut out = String::new();
        if value < 0.0 && (whole != "0" || !decimals.is_empty()) {
            out.push('-');
        }
        for (index, digit) in whole.chars().enumerate() {
            if index > 0 && (whole.len() - index).is_multiple_of(3) {
                out.push(group);
            }
            out.push(digit);
        }
        if !decimals.is_empty() {
            out.push(mark);
            out.push_str(decimals);
        }
        out
    }
}

/// `1.234`, `12.345.678,90`.
fn has_grouped_thousands(text: &str) -> bool {
    let whole = match text.split_once(',') {
        Some((_, "")) => return false,
        Some((whole, _)) => whole,
        None => text,
    };
    let mut groups = whole.split('.');
    let first = groups.next().unwrap_or_default();
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let mut rest = 0;
    for group in groups {
        if group.len() != 3 || !digits(group) {
            return false;
        }
        rest += 1;
    }
    rest > 0 && (1..=3).contains(&first.len()) && digits(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_numbers_are_read() {
        for (typed, read) in [
            ("12,5", Some("12.5")),
            (" 12.5 ", Some("12.5")),
            ("-3", Some("-3")),
            ("0,1234", Some("0.1234")),
            ("0,12345", None),
            ("1,2,3", None),
            ("12,", None),
            (",5", None),
            ("", None),
            ("-", None),
            ("1e3", None),
            ("12345678901234567", None),
        ] {
            assert_eq!(parse_decimal(typed).as_deref(), read, "{typed:?}");
        }
    }

    #[test]
    fn money_may_have_turkish_thousands() {
        for (typed, turkish, english) in [
            ("2.500", "2500", "2.500"),
            ("12.500", "12500", "12.500"),
            ("12.5", "12.5", "12.5"),
            ("12,5", "12.5", "12.5"),
        ] {
            let read = |language: Language| language.parse_money(typed);
            assert_eq!(read(Language::Turkish).as_deref(), Some(turkish));
            assert_eq!(read(Language::English).as_deref(), Some(english));
        }
        let tr = Language::Turkish;
        assert_eq!(tr.parse_money("1.250,50").as_deref(), Some("1250.50"));
        assert_eq!(tr.parse_money("1.234.567").as_deref(), Some("1234567"));
        assert_eq!(tr.parse_money("1.250,"), None);
        assert_eq!(tr.parse_money("1.25.500"), None);
    }

    #[test]
    fn numbers_are_written_in_the_language() {
        let (tr, en) = (Language::Turkish, Language::English);
        assert_eq!(tr.amount("1250.50"), "1250,50");
        assert_eq!(en.amount("1250.50"), "1250.50");
        for (value, turkish, english) in [
            (1_234_567.891, "1.234.567,89", "1,234,567.89"),
            (1234.5, "1.234,5", "1,234.5"),
            (999.999, "1.000", "1,000"),
            (12.0, "12", "12"),
            (-1234.0, "-1.234", "-1,234"),
            (-0.001, "0", "0"),
        ] {
            assert_eq!(tr.number(value), turkish);
            assert_eq!(en.number(value), english);
        }
    }
}
