//! What is typed into the two fields of a time of day, hour (00–23) and minute (00–59) (PRD `UX9`).

use chrono::NaiveTime;

/// At most two digits of what was typed, for a minute.
pub fn minute_digits(typed: &str) -> String {
    digits(typed).take(2).collect()
}

/// What was typed into the hour: at most two digits, and the rest when someone typed on (`0730`), which
/// belongs to the minute.
pub fn hour_digits(typed: &str) -> (String, Option<String>) {
    let hour = digits(typed).take(2).collect();
    let rest: String = digits(typed).skip(2).take(2).collect();
    (hour, (!rest.is_empty()).then_some(rest))
}

/// An hour (`largest` 23) or a minute (59) moved by `by`, in two digits. After the largest comes 00; an
/// empty field counts as 00.
pub fn step(typed: &str, by: i32, largest: u32) -> String {
    let now = digits(typed).collect::<String>().parse().unwrap_or(0);
    let now = i64::from(largest.min(now));
    let next = (now + i64::from(by)).rem_euclid(i64::from(largest) + 1);
    format!("{next:02}")
}

/// The time in the two fields, if there is one. Without a minute it is the full hour.
pub fn time_of(hour: &str, minute: &str) -> Option<NaiveTime> {
    let minute = if minute.is_empty() { "0" } else { minute };
    NaiveTime::from_hms_opt(hour.parse().ok()?, minute.parse().ok()?, 0)
}

fn digits(typed: &str) -> impl Iterator<Item = char> + '_ {
    typed.chars().filter(char::is_ascii_digit)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn ux9_typing_on_in_the_hour_fills_the_minute() {
        let typed = |text| hour_digits(text);
        assert_eq!(typed("7"), ("7".into(), None));
        assert_eq!(typed("0730"), ("07".into(), Some("30".into())));
        assert_eq!(typed("07:3"), ("07".into(), Some("3".into())));
        assert_eq!(typed("x"), (String::new(), None));
        assert_eq!(minute_digits("305"), "30");
    }

    #[test]
    fn ux9_the_arrows_go_around() {
        assert_eq!(step("23", 1, 23), "00");
        assert_eq!(step("", -1, 59), "59");
        assert_eq!(step("7", 1, 23), "08");
        assert_eq!(step("99", 1, 59), "00");
    }

    #[test]
    fn ux9_two_fields_make_a_time() {
        let at = |hour, minute| NaiveTime::from_hms_opt(hour, minute, 0);
        assert_eq!(time_of("7", ""), at(7, 0));
        assert_eq!(time_of("21", "05"), at(21, 5));
        for (hour, minute) in [("", "30"), ("24", "00"), ("7", "60")] {
            assert_eq!(time_of(hour, minute), None, "{hour}:{minute}");
        }
    }

    proptest! {
        #[test]
        fn a_step_is_always_a_time(typed in ".{0,12}", by in any::<i32>()) {
            prop_assert!(time_of(&step(&typed, by, 23), &step(&typed, by, 59)).is_some());
        }
    }
}
