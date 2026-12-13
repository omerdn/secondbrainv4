//! Days and times. A day in numbers follows the account's date format (PRD `UX9`), both when shown
//! and when typed; a day in words follows the language.

use chrono::{DateTime, Datelike, Months, NaiveDate, NaiveTime, TimeDelta, TimeZone, Timelike};
use contracts::identity::DateFormat;

use super::{Language, Locale};
use crate::key;

#[derive(Clone, Copy)]
enum Part {
    Day,
    Month,
    Year,
}

impl Part {
    fn digits(self) -> usize {
        match self {
            Self::Day | Self::Month => 2,
            Self::Year => 4,
        }
    }
}

/// The order of the parts and what stands between them.
fn layout(format: DateFormat) -> ([Part; 3], char) {
    use Part::{Day, Month, Year};
    match format {
        DateFormat::DayMonthYear => ([Day, Month, Year], '.'),
        DateFormat::YearMonthDayDots => ([Year, Month, Day], '.'),
        DateFormat::MonthDayYear => ([Month, Day, Year], '/'),
        DateFormat::Iso => ([Year, Month, Day], '-'),
    }
}

/// Each format and its name in the profile, which a `.slint` file hands back.
const TAGS: [(DateFormat, &str); 4] = [
    (DateFormat::DayMonthYear, "dd.mm.yyyy"),
    (DateFormat::YearMonthDayDots, "yyyy.mm.dd"),
    (DateFormat::MonthDayYear, "mm/dd/yyyy"),
    (DateFormat::Iso, "yyyy-mm-dd"),
];

/// The years a date field can hold: four digits.
const FIRST: NaiveDate = NaiveDate::from_ymd_opt(1, 1, 1).unwrap();
const LAST: NaiveDate = NaiveDate::from_ymd_opt(9999, 12, 31).unwrap();

/// Short names (`Ara`, `Paz`) or long ones (`Aralık`, `Pazar`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    /// `Ara`
    Short,
    /// `Aralık`
    Long,
}

/// Which parts [`Language::day_in_words`] writes besides the day and the month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayStyle {
    /// The day of the week, if wanted.
    pub weekday: Option<Width>,
    /// The month's name.
    pub month: Width,
    /// Whether the year is written.
    pub year: bool,
}

impl Language {
    /// The name of a month, 1 to 12.
    pub fn month(self, month: u32, width: Width) -> &'static str {
        let names = self.list(match width {
            Width::Short => key!("board.monthsShort"),
            Width::Long => key!("today.months"),
        });
        let index = month.checked_sub(1).map(|index| index as usize);
        index
            .and_then(|index| names.get(index))
            .copied()
            .unwrap_or_default()
    }

    /// The name of a day of the week.
    pub fn weekday(self, weekday: chrono::Weekday, width: Width) -> &'static str {
        let names = self.list(match width {
            Width::Short => key!("trackers.page.weekdaysShort"),
            Width::Long => key!("today.weekdays"),
        });
        let index = weekday.num_days_from_sunday() as usize;
        names.get(index).copied().unwrap_or_default()
    }

    /// The heads of a calendar's columns: `Pzt` to `Paz`.
    pub fn weekdays_from_monday(self) -> [&'static str; 7] {
        use chrono::Weekday::{Fri, Mon, Sat, Sun, Thu, Tue, Wed};
        [Mon, Tue, Wed, Thu, Fri, Sat, Sun].map(|day| self.weekday(day, Width::Short))
    }

    /// The heading of a month: `Aralık 2026`.
    pub fn month_and_year(self, day: NaiveDate) -> String {
        format!("{} {}", self.month(day.month(), Width::Long), day.year())
    }

    /// A day with the names of the language: `6 Aralık 2026 Pazar`, `Sunday, December 6, 2026`.
    pub fn day_in_words(self, day: NaiveDate, style: DayStyle) -> String {
        let month = self.month(day.month(), style.month);
        let weekday = style
            .weekday
            .map(|width| self.weekday(day.weekday(), width));
        let (number, year) = (day.day(), day.year());
        match self {
            Self::Turkish => {
                let mut text = format!("{number} {month}");
                if style.year {
                    text += &format!(" {year}");
                }
                if let Some(weekday) = weekday {
                    text += &format!(" {weekday}");
                }
                text
            }
            Self::English => {
                let mut text = weekday.map_or_else(String::new, |weekday| format!("{weekday}, "));
                text += &format!("{month} {number}");
                if style.year {
                    text += &format!(", {year}");
                }
                text
            }
        }
    }

    /// A time of day: `21:05`, in English `09:05 PM`.
    pub fn time(self, time: NaiveTime) -> String {
        match self {
            Self::Turkish => format!("{:02}:{:02}", time.hour(), time.minute()),
            Self::English => {
                let (afternoon, hour) = time.hour12();
                let half = if afternoon { "PM" } else { "AM" };
                format!("{hour:02}:{:02} {half}", time.minute())
            }
        }
    }
}

impl Locale {
    /// The date format's name in the profile: `dd.mm.yyyy`.
    pub fn date_format_tag(&self) -> &'static str {
        let found = TAGS.iter().find(|(format, _)| *format == self.date_format);
        found.map_or(TAGS[0].1, |(_, tag)| tag)
    }

    /// The same language with the date format of that name, or with the default one.
    #[must_use]
    pub fn with_date_format_tag(self, tag: &str) -> Self {
        let found = TAGS.iter().find(|(_, name)| *name == tag);
        Self {
            date_format: found.map(|(format, _)| *format).unwrap_or_default(),
            ..self
        }
    }

    /// What an empty date field shows: `GG.AA.YYYY`.
    pub fn day_pattern(&self) -> &'static str {
        self.language.text(match self.date_format {
            DateFormat::DayMonthYear => key!("dates.pattern.dd.mm.yyyy"),
            DateFormat::YearMonthDayDots => key!("dates.pattern.yyyy.mm.dd"),
            DateFormat::MonthDayYear => key!("dates.pattern.mm/dd/yyyy"),
            DateFormat::Iso => key!("dates.pattern.yyyy-mm-dd"),
        })
    }

    /// A day in numbers: `06.12.2026`.
    pub fn day(&self, day: NaiveDate) -> String {
        let (order, separator) = layout(self.date_format);
        let parts = order.map(|part| match part {
            Part::Day => format!("{:02}", day.day()),
            Part::Month => format!("{:02}", day.month()),
            Part::Year => format!("{:04}", day.year()),
        });
        parts.join(separator.encode_utf8(&mut [0; 4]))
    }

    /// A day in numbers after its name: `Paz 06.12.2026`.
    pub fn day_with_weekday(&self, day: NaiveDate) -> String {
        let weekday = self.language.weekday(day.weekday(), Width::Short);
        format!("{weekday} {}", self.day(day))
    }

    /// An instant in its own time zone: `06.12.2026 09:30`. Convert to the zone to show first, such
    /// as [`chrono::Local`].
    pub fn moment<Zone: TimeZone>(&self, at: &DateTime<Zone>) -> String {
        let at = at.naive_local();
        format!("{} {}", self.day(at.date()), self.language.time(at.time()))
    }

    /// The day the user typed; `None` while it is unfinished or if there is no such day. Anything but
    /// a digit separates, so `6.12.2026` is read too, and so are eight digits without separators.
    pub fn parse_day(&self, typed: &str) -> Option<NaiveDate> {
        let (order, _) = layout(self.date_format);
        let mut groups: Vec<&str> = typed
            .split(|c: char| !c.is_ascii_digit())
            .filter(|group| !group.is_empty())
            .collect();
        if let [digits] = groups[..]
            && digits.len() == 8
        {
            let (first, rest) = digits.split_at(order[0].digits());
            let (second, third) = rest.split_at(order[1].digits());
            groups = vec![first, second, third];
        }
        if groups.len() != 3 {
            return None;
        }
        let (mut day, mut month, mut year) = (0, 0, 0);
        for (part, group) in order.into_iter().zip(groups) {
            let number: u32 = group.parse().ok()?;
            match part {
                Part::Day if group.len() <= 2 => day = number,
                Part::Month if group.len() <= 2 => month = number,
                Part::Year if group.len() == 4 && number > 0 => {
                    year = i32::try_from(number).ok()?
                }
                _ => return None,
            }
        }
        NaiveDate::from_ymd_opt(year, month, day)
    }

    /// What a date field shows while the user types: at most eight digits, with the separators put in
    /// as soon as the next part starts. A pasted `2026-12-06` is rewritten in the format.
    pub fn mask_day(&self, typed: &str) -> String {
        let typed = typed.trim();
        if let Some(day) = pasted_iso(typed) {
            return self.day(day);
        }
        let digits: String = typed.chars().filter(char::is_ascii_digit).take(8).collect();
        let (order, separator) = layout(self.date_format);
        let mut out = String::new();
        let mut rest = digits.as_str();
        for part in order {
            if rest.is_empty() {
                break;
            }
            if !out.is_empty() {
                out.push(separator);
            }
            let (now, later) = rest.split_at(part.digits().min(rest.len()));
            out.push_str(now);
            rest = later;
        }
        out
    }
}

impl Locale {
    /// [`Self::mask_day`] and where the cursor belongs then: after the same digit as in `typed`,
    /// where it was before the byte `cursor`.
    pub fn mask_day_at(&self, typed: &str, cursor: usize) -> (String, usize) {
        let shown = self.mask_day(typed);
        let end = shown.len();
        if pasted_iso(typed.trim()).is_some() {
            return (shown, end);
        }
        let digits = |text: &str| text.chars().filter(char::is_ascii_digit).count();
        let before = typed
            .char_indices()
            .filter(|(at, c)| *at < cursor && c.is_ascii_digit())
            .count();
        let at = if before == 0 {
            0
        } else if before >= digits(&shown) {
            end
        } else {
            let nth = shown
                .char_indices()
                .filter(|(_, c)| c.is_ascii_digit())
                .nth(before - 1);
            nth.map_or(end, |(at, c)| at + c.len_utf8())
        };
        (shown, at)
    }
}

/// Six weeks around the month of `day`, from Monday on. So every month is equally high; the first and
/// the last days belong to its neighbours. `None` is outside the years a field can hold.
pub fn month_grid(day: NaiveDate) -> [Option<NaiveDate>; 42] {
    let first = day.with_day(1).unwrap_or(day);
    let lead = i64::from(first.weekday().num_days_from_monday());
    std::array::from_fn(|index| {
        let offset = i64::try_from(index).ok()? - lead;
        let cell = first.checked_add_signed(TimeDelta::days(offset))?;
        (FIRST..=LAST).contains(&cell).then_some(cell)
    })
}

/// `day` moved by months and then by days; the 31st becomes the last day of a shorter month. Stays in
/// the years a field can hold.
pub fn shift_day(day: NaiveDate, months: i32, days: i32) -> NaiveDate {
    let by = Months::new(months.unsigned_abs());
    let moved = if months < 0 {
        day.checked_sub_months(by)
    } else {
        day.checked_add_months(by)
    };
    let moved = moved.and_then(|day| day.checked_add_signed(TimeDelta::days(days.into())));
    moved.unwrap_or(day).clamp(FIRST, LAST)
}

/// Whether all eight digits are there: then a day that cannot be read is wrong, not unfinished.
pub fn is_complete_day(typed: &str) -> bool {
    typed.chars().filter(char::is_ascii_digit).count() >= 8
}

fn pasted_iso(text: &str) -> Option<NaiveDate> {
    let shaped = text.len() == 10
        && text.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    let iso = Locale {
        date_format: DateFormat::Iso,
        ..Locale::default()
    };
    shaped.then(|| iso.parse_day(text)).flatten()
}

#[cfg(test)]
mod tests {
    use chrono::FixedOffset;
    use proptest::prelude::*;

    use super::*;

    const FORMATS: [DateFormat; 4] = [
        DateFormat::DayMonthYear,
        DateFormat::YearMonthDayDots,
        DateFormat::MonthDayYear,
        DateFormat::Iso,
    ];
    const TR: Language = Language::Turkish;
    const EN: Language = Language::English;

    fn with(date_format: DateFormat) -> Locale {
        Locale {
            date_format,
            ..Locale::default()
        }
    }

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn ux9_a_day_is_written_in_each_of_the_four_formats() {
        assert_eq!(
            FORMATS.map(|format| with(format).day(day(2026, 12, 31))),
            ["31.12.2026", "2026.12.31", "12/31/2026", "2026-12-31"]
        );
        assert_eq!(Locale::default().day(day(2026, 1, 5)), "05.01.2026");
        assert_eq!(
            Locale::default().day_with_weekday(day(2026, 11, 23)),
            "Pzt 23.11.2026"
        );
    }

    #[test]
    fn ux9_a_typed_day_is_read_in_the_format() {
        let [dmy, _, mdy, iso] = FORMATS.map(with);
        assert_eq!(dmy.parse_day("6.1.2026"), Some(day(2026, 1, 6)));
        assert_eq!(dmy.parse_day("06012026"), Some(day(2026, 1, 6)));
        assert_eq!(mdy.parse_day("01/06/2026"), Some(day(2026, 1, 6)));
        for wrong in [
            "31.02.2026",
            "29.02.2025",
            "06.12",
            "2026.12.06",
            "",
            "1.1.0000",
            "001.1.2026",
        ] {
            assert_eq!(dmy.parse_day(wrong), None, "{wrong:?}");
        }
        assert_eq!(mdy.parse_day("13/01/2026"), None);
        assert_eq!(iso.parse_day("2026-13-01"), None);
    }

    #[test]
    fn ux9_separators_appear_while_typing() {
        let [dmy, dots, mdy, iso] = FORMATS.map(with);
        for (locale, typed, shown) in [
            (dmy, "0", "0"),
            (dmy, "06", "06"),
            (dmy, "061", "06.1"),
            (dmy, "06122026", "06.12.2026"),
            (dmy, "061220269", "06.12.2026"),
            (dots, "20261", "2026.1"),
            (mdy, "123", "12/3"),
            (iso, "2026-12", "2026-12"),
            (dmy, "2026-12-06", "06.12.2026"),
            (dmy, "ğ", ""),
        ] {
            assert_eq!(locale.mask_day(typed), shown, "{typed:?}");
        }
        assert!(is_complete_day("06.12.2026"));
        assert!(!is_complete_day("06.12.202"));
    }

    #[test]
    fn ux9_the_cursor_stays_after_the_same_digit() {
        let locale = with(DateFormat::DayMonthYear);
        for (typed, cursor, shown, after) in [
            // The separator comes with the third digit, and the cursor goes past it.
            ("061", 3, "06.1", 4),
            // Deleting the only digit of a part takes the separator along.
            ("06.", 3, "06", 2),
            // Deleting a separator moves the cursor before it; the next deletion takes a digit.
            ("0612.2026", 2, "06.12.2026", 2),
            // Correcting the month.
            ("06.1.2026", 4, "06.12.026", 4),
            ("ğ06", 4, "06", 2),
            ("x1", 1, "1", 0),
            ("2026-12-06", 3, "06.12.2026", 10),
            ("", 0, "", 0),
        ] {
            let expected = (shown.to_owned(), after);
            assert_eq!(locale.mask_day_at(typed, cursor), expected, "{typed:?}");
        }
    }

    #[test]
    fn ux9_a_format_is_found_by_its_name_in_the_profile() {
        for format in FORMATS {
            let locale = with(format);
            let tag = locale.date_format_tag();
            assert_eq!(serde_json::to_value(format).unwrap(), tag);
            assert_eq!(Locale::default().with_date_format_tag(tag), locale);
            assert_eq!(locale.day_pattern().len(), 10);
        }
        let unknown = with(DateFormat::Iso).with_date_format_tag("?");
        assert_eq!(unknown, Locale::default());
        assert_eq!(Locale::default().day_pattern(), "GG.AA.YYYY");
    }

    #[test]
    fn a_month_is_shown_in_six_weeks_from_monday() {
        assert_eq!(
            Language::Turkish.weekdays_from_monday(),
            ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"]
        );
        // 1 December 2026 is a Tuesday.
        let cells = month_grid(day(2026, 12, 14));
        assert_eq!(cells[0], Some(day(2026, 11, 30)));
        assert_eq!(cells[1], Some(day(2026, 12, 1)));
        assert_eq!(cells[41], Some(day(2027, 1, 10)));
        // 1 January of the year 1 is a Monday; after the last day there is nothing.
        assert_eq!(month_grid(FIRST)[0], Some(FIRST));
        assert_eq!(month_grid(LAST)[41], None);
    }

    #[test]
    fn moving_through_the_calendar_ends_on_a_real_day() {
        assert_eq!(shift_day(day(2026, 1, 31), 1, 0), day(2026, 2, 28));
        assert_eq!(shift_day(day(2026, 1, 31), -2, 0), day(2025, 11, 30));
        assert_eq!(shift_day(day(2026, 12, 31), 0, 1), day(2027, 1, 1));
        assert_eq!(shift_day(FIRST, -1, 0), FIRST);
        assert_eq!(shift_day(LAST, 0, 7), LAST);
    }

    proptest! {
        #[test]
        fn a_month_has_all_its_days_once(number in 400..3_652_000_i32) {
            let any = NaiveDate::from_num_days_from_ce_opt(number).unwrap();
            let cells = month_grid(any).map(Option::unwrap);
            prop_assert_eq!(cells[0].weekday(), chrono::Weekday::Mon);
            prop_assert!(cells.windows(2).all(|two| two[0].succ_opt() == Some(two[1])));
            let own = cells.iter().filter(|it| (it.year(), it.month()) == (any.year(), any.month()));
            prop_assert_eq!(own.count(), usize::from(any.num_days_in_month()));
        }

        #[test]
        fn the_cursor_is_always_inside(typed in ".{0,14}", cursor in 0..40_usize, at in 0..4_usize) {
            let locale = with(FORMATS[at]);
            let (shown, after) = locale.mask_day_at(&typed, cursor);
            prop_assert_eq!(&shown, &locale.mask_day(&typed));
            prop_assert!(shown.is_char_boundary(after));
        }

        #[test]
        fn every_day_survives_being_written_masked_and_read(number in 1..3_652_059_i32, at in 0..4_usize) {
            let day = NaiveDate::from_num_days_from_ce_opt(number).unwrap();
            let locale = with(FORMATS[at]);
            let written = locale.day(day);
            prop_assert_eq!(locale.parse_day(&written), Some(day));
            prop_assert_eq!(locale.parse_day(&locale.mask_day(&written)), Some(day));
        }

        #[test]
        fn any_input_is_handled(typed in ".{0,20}", at in 0..4_usize) {
            let locale = with(FORMATS[at]);
            let _ = locale.parse_day(&typed);
            let shown = locale.mask_day(&typed);
            prop_assert_eq!(locale.mask_day(&shown), shown);
        }
    }

    #[test]
    fn a_day_in_words_follows_the_language() {
        let sunday = day(2026, 12, 6);
        let style = |weekday, month, year| DayStyle {
            weekday,
            month,
            year,
        };
        for (style, turkish, english) in [
            (style(None, Width::Short, false), "6 Ara", "Dec 6"),
            (
                style(Some(Width::Short), Width::Short, false),
                "6 Ara Paz",
                "Sun, Dec 6",
            ),
            (
                style(Some(Width::Long), Width::Long, true),
                "6 Aralık 2026 Pazar",
                "Sunday, December 6, 2026",
            ),
        ] {
            assert_eq!(TR.day_in_words(sunday, style), turkish);
            assert_eq!(EN.day_in_words(sunday, style), english);
        }
        assert_eq!(TR.month_and_year(sunday), "Aralık 2026");
        assert_eq!(EN.month_and_year(sunday), "December 2026");
        for language in Language::ALL {
            for width in [Width::Short, Width::Long] {
                assert!((1..=12).all(|month| !language.month(month, width).is_empty()));
                let week = sunday.iter_days().take(7);
                let names: Vec<_> = week.map(|d| language.weekday(d.weekday(), width)).collect();
                assert!(names.iter().all(|name| !name.is_empty()));
            }
        }
    }

    #[test]
    fn times_follow_the_language() {
        let at = |hour, minute| NaiveTime::from_hms_opt(hour, minute, 59).unwrap();
        assert_eq!(TR.time(at(21, 5)), "21:05");
        assert_eq!(EN.time(at(21, 5)), "09:05 PM");
        assert_eq!(EN.time(at(0, 0)), "12:00 AM");
        assert_eq!(EN.time(at(12, 0)), "12:00 PM");
    }

    #[test]
    fn a_moment_is_written_in_its_time_zone() {
        let istanbul = FixedOffset::east_opt(3 * 3600).unwrap();
        let at = day(2026, 12, 6).and_hms_opt(22, 30, 0).unwrap().and_utc();
        assert_eq!(
            Locale::default().moment(&at.with_timezone(&istanbul)),
            "07.12.2026 01:30"
        );
    }
}
