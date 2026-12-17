//! Search and the command palette (T8.4.9, PRD `AR1`, `AR2`).
//!
//! What is typed is searched on the server, which answers only with objects the user can see.
//! The palette also offers commands; `>` first asks for commands only.

use crate::contracts::search::SearchHit;
use crate::i18n::{Key, Language, contains};
use crate::key;
use crate::route::Screen;
use crate::shortcuts::Shortcut;
use crate::state::{Query, Topic};

/// What the palette looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Objects and commands.
    All,
    /// Only commands: what is typed starts with `>`.
    Commands,
}

/// What is typed, split into the mode and the words to look for.
pub fn parse(typed: &str) -> (Mode, &str) {
    let trimmed = typed.trim();
    match trimmed.strip_prefix('>') {
        Some(rest) => (Mode::Commands, rest.trim()),
        None => (Mode::All, trimmed),
    }
}

/// The objects the user sees that match `term` (`AR2`). The server takes at most this many letters.
pub fn results(term: &str) -> Query<Vec<SearchHit>> {
    Query::new("/search").param("q", term).about(Topic::Items)
}

/// The longest search the server takes.
pub const LONGEST: usize = 200;

/// Something the palette does besides opening an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Session,
    Theme,
    Settings,
    GoTo(Screen),
}

impl Command {
    /// Every command, the suggested ones first.
    pub fn all() -> Vec<Self> {
        let mut all = vec![Self::Session, Self::Theme];
        all.extend(Screen::ALL.into_iter().map(Self::GoTo));
        all.push(Self::Settings);
        all
    }

    /// Offered before anything is typed; the rest only when they match.
    pub fn suggested(self) -> bool {
        matches!(self, Self::Session | Self::Theme)
    }

    /// The shortcut that does the same, shown on its row.
    pub fn shortcut(self) -> Option<Shortcut> {
        match self {
            Self::Session => Some(Shortcut::Session),
            Self::Theme => Some(Shortcut::Theme),
            Self::Settings | Self::GoTo(_) => None,
        }
    }

    /// Its text; `evening` is the look now, so the theme command says where it goes.
    pub fn label(self, language: Language, evening: bool) -> String {
        match self {
            Self::Session => language.text(key!("palette.session")).to_owned(),
            Self::Theme if evening => language.text(key!("palette.toDay")).to_owned(),
            Self::Theme => language.text(key!("palette.toEvening")).to_owned(),
            Self::Settings => go_to(language, language.text(key!("settings.title"))),
            Self::GoTo(screen) => {
                let name = Key::find(&format!("nav.{}", screen.key()))
                    .map_or(screen.key(), |key| language.text(key));
                go_to(language, name)
            }
        }
    }
}

fn go_to(language: Language, name: &str) -> String {
    language.fill(key!("palette.goTo"), &[("name", name)])
}

/// The commands for what is typed: each word must start a word of the label.
pub fn matching(
    commands: &[Command],
    typed: &str,
    label: impl Fn(Command) -> String,
) -> Vec<Command> {
    let (mode, term) = parse(typed);
    if term.is_empty() {
        return commands
            .iter()
            .copied()
            .filter(|command| mode == Mode::Commands || command.suggested())
            .collect();
    }
    commands
        .iter()
        .copied()
        .filter(|command| {
            let label = label(*command);
            let words: Vec<&str> = label.split_whitespace().collect();
            term.split_whitespace()
                .all(|typed| words.iter().any(|word| starts(word, typed)))
        })
        .collect()
}

/// Whether `word` starts with `typed`, ignoring case and the four Turkish `i`s.
fn starts(word: &str, typed: &str) -> bool {
    let word: String = word.chars().take(typed.chars().count()).collect();
    word.chars().count() == typed.chars().count() && contains(&word, typed)
}

/// Where an object of `kind` is opened (`UX3`); `None` for kinds without a screen here yet.
pub fn screen_of(kind: &str) -> Option<Screen> {
    match kind {
        "task" => Some(Screen::Tasks),
        "routine" => Some(Screen::Routines),
        "goal" => Some(Screen::Goals),
        "tracker" => Some(Screen::Trackers),
        "notebook" | "page" => Some(Screen::Notebooks),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_greater_than_sign_asks_for_commands_only() {
        assert_eq!(parse("  > tema "), (Mode::Commands, "tema"));
        assert_eq!(parse(" kitap "), (Mode::All, "kitap"));
    }

    #[test]
    fn commands_match_the_start_of_their_words_in_turkish() {
        let all = Command::all();
        let label = |command: Command| command.label(Language::Turkish, false);
        assert_eq!(
            matching(&all, "", label),
            [Command::Session, Command::Theme]
        );
        assert_eq!(matching(&all, ">", label).len(), all.len());
        assert_eq!(matching(&all, "akş", label), [Command::Theme]);
        // "İ" and "i" are the same letter to the one who types.
        assert_eq!(
            matching(&all, "git görev", label),
            [Command::GoTo(Screen::Tasks)]
        );
        assert_eq!(
            matching(&all, "GİT ETİKET", label),
            [Command::GoTo(Screen::Tags)]
        );
        assert!(matching(&all, "zzz", label).is_empty());
    }

    #[test]
    fn the_theme_command_says_where_it_goes() {
        assert_eq!(
            Command::Theme.label(Language::Turkish, false),
            "Akşam temasına geç"
        );
        assert_eq!(
            Command::Theme.label(Language::Turkish, true),
            "Gündüz temasına geç"
        );
        assert_eq!(
            Command::GoTo(Screen::Today).label(Language::English, false),
            Language::English.fill(key!("palette.goTo"), &[("name", "Today")])
        );
    }

    #[test]
    fn objects_open_on_their_screen() {
        assert_eq!(screen_of("task"), Some(Screen::Tasks));
        assert_eq!(screen_of("page"), Some(Screen::Notebooks));
        assert_eq!(screen_of("module:budget"), None);
    }
}
