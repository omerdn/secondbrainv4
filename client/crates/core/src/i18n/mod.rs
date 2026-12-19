//! Language and formats (T8.2.7; PRD `UX9`, `UX15`).
//!
//! The account decides: its language and its date format. Signed out, the device's language and the
//! default format apply. A screen that shows texts or dates built in Rust follows
//! [`Localization::subscribe`] and builds them again; texts written in `.slint` follow by themselves.

mod casing;
mod dates;
mod numbers;
mod texts;
mod times;

use std::sync::Arc;

use contracts::identity::{CurrentUser, DateFormat};
use tokio::sync::watch;

pub use casing::{contains, same};
pub use dates::{DayStyle, Width, is_complete_day, month_grid, shift_day};
pub use numbers::parse_decimal;
pub use texts::Key;
pub use times::{hour_digits, minute_digits, step as step_time, time_of};

/// A language the interface is written in, in the order of the tables in `texts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Language {
    /// The default.
    #[default]
    Turkish,
    /// The second language.
    English,
}

impl Language {
    /// Every language, as the settings list them.
    pub const ALL: [Self; 2] = [Self::Turkish, Self::English];

    /// The tag saved in the profile.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Turkish => "tr",
            Self::English => "en",
        }
    }

    /// The language of a BCP 47 tag (`en-US` is English), if the interface has it.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let base = tag.trim().split(['-', '_']).next()?;
        Self::ALL
            .into_iter()
            .find(|language| language.tag().eq_ignore_ascii_case(base))
    }
}

/// How everything is written right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Locale {
    /// The language of the texts.
    pub language: Language,
    /// How a calendar day is written and read (`UX9`).
    pub date_format: DateFormat,
}

/// Shared handle to the current [`Locale`]; clones refer to the same one.
#[derive(Debug, Clone)]
pub struct Localization(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    device: Language,
    current: watch::Sender<Locale>,
}

impl Localization {
    /// For nobody signed in. `device_languages` are BCP 47 tags, the preferred one first.
    pub fn new(device_languages: &[String]) -> Self {
        let device = device_languages
            .iter()
            .find_map(|tag| Language::from_tag(tag))
            .unwrap_or_default();
        Self(Arc::new(Inner {
            device,
            current: watch::Sender::new(Locale {
                language: device,
                ..Locale::default()
            }),
        }))
    }

    /// Takes over the preferences of the account, or the device's when nobody is signed in. To be
    /// called whenever the account is loaded or changed and when the session is over.
    pub fn follow(&self, user: Option<&CurrentUser>) {
        let next = Locale {
            language: user
                .and_then(|user| Language::from_tag(&user.locale))
                .unwrap_or(self.0.device),
            date_format: user.map(|user| user.date_format).unwrap_or_default(),
        };
        self.0.current.send_if_modified(|current| {
            let changed = *current != next;
            *current = next;
            changed
        });
    }

    /// The preferences now.
    pub fn current(&self) -> Locale {
        *self.0.current.borrow()
    }

    /// Follows changes.
    pub fn subscribe(&self) -> watch::Receiver<Locale> {
        self.0.current.subscribe()
    }
}
