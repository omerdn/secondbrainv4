//! Search and the command palette (T8.4.9, PRD `AR1`, `AR2`).
//!
//! What is typed is searched on the server, which answers only with objects the user can see.
//! The palette also offers commands; `>` first asks for commands only. It suggests tags for the
//! app-wide filter too (`E6`); `#` first asks for tags only.

use crate::contracts::search::SearchHit;
use crate::i18n::{Key, Language, contains};
use crate::key;
use crate::lifestyle;
use crate::route::Screen;
use crate::shortcuts::Shortcut;
use crate::state::{Query, Topic};
use crate::tags::Shown;

/// What the palette looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Objects and commands.
    All,
    /// Only commands: what is typed starts with `>`.
    Commands,
    /// Only tags: what is typed starts with `#`.
    Tags,
}

/// What is typed, split into the mode and the words to look for.
pub fn parse(typed: &str) -> (Mode, &str) {
    let trimmed = typed.trim();
    if let Some(rest) = trimmed.strip_prefix('>') {
        (Mode::Commands, rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix('#') {
        (Mode::Tags, rest.trim())
    } else {
        (Mode::All, trimmed)
    }
}

/// After `#`, whether no tag the user sees has a name like what is typed, chosen ones included;
/// then the box says there is no such tag (`E6`).
pub fn no_such_tag(tags: &[Shown], typed: &str) -> bool {
    let (mode, term) = parse(typed);
    mode == Mode::Tags && !tags.iter().any(|tag| contains(&tag.name, term))
}

/// The most tags suggested at once.
pub const MOST_TAGS: usize = 8;

/// The tags to suggest for what is typed (`E6`): those whose name contains it and that are not
/// selected yet. `#` alone suggests the first ones; nothing typed suggests none. `tags` are only
/// those the user sees (`E2`, `E3`).
pub fn suggested_tags(tags: &[Shown], typed: &str) -> Vec<Shown> {
    let (mode, term) = parse(typed);
    let wanted = match mode {
        Mode::Commands => false,
        Mode::Tags => true,
        Mode::All => !term.is_empty(),
    };
    if !wanted {
        return Vec::new();
    }
    tags.iter()
        .filter(|tag| !tag.selected && contains(&tag.name, term))
        .take(MOST_TAGS)
        .cloned()
        .collect()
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
    /// Every command while the modules `on` are on, the suggested ones first. The screen of a
    /// module that is off is not offered (`M1`).
    pub fn all(on: &[String]) -> Vec<Self> {
        let mut all = vec![Self::Session, Self::Theme];
        all.extend(
            Screen::ALL
                .into_iter()
                .filter(|screen| screen.shown_with(on))
                .map(Self::GoTo),
        );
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
    if mode == Mode::Tags {
        return Vec::new();
    }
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
        // A budget category is a tracker: its history is the tracker's (ADR-0025).
        crate::budget::CATEGORY_KIND => Some(Screen::Trackers),
        crate::budget::SUBSCRIPTION_KIND => Some(Screen::Budget),
        // Series, books and calorie limits are trackers too; a belonging has its own screen (`M3`).
        lifestyle::CALORIES_KIND
        | lifestyle::SERIES_KIND
        | lifestyle::FILM_KIND
        | lifestyle::BOOK_KIND
        | lifestyle::COURSE_KIND => Some(Screen::Trackers),
        lifestyle::BELONGING_KIND => Some(Screen::Belongings),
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
        assert_eq!(parse(" #oku "), (Mode::Tags, "oku"));
    }

    fn tag(n: u128, name: &str, selected: bool) -> Shown {
        Shown {
            id: uuid::Uuid::from_u128(n),
            name: name.to_owned(),
            team: None,
            team_name: String::new(),
            code: String::new(),
            selected,
        }
    }

    #[test]
    fn e6_tags_that_match_and_are_not_selected_are_suggested() {
        let tags = [
            tag(1, "Okuma", false),
            tag(2, "İş", false),
            tag(3, "okul", true),
        ];
        let names = |typed: &str| -> Vec<String> {
            suggested_tags(&tags, typed)
                .into_iter()
                .map(|tag| tag.name)
                .collect()
        };
        // A part of the name, in any case; a selected tag is not suggested again.
        assert_eq!(names("oku"), ["Okuma"]);
        assert_eq!(names("iş"), ["İş"]);
        // `#` alone offers the tags; nothing typed and `>` offer none.
        assert_eq!(names("#"), ["Okuma", "İş"]);
        assert!(names("").is_empty());
        assert!(names(">oku").is_empty());
        // At most a handful.
        let many: Vec<Shown> = (0..20).map(|n| tag(n, "etiket", false)).collect();
        assert_eq!(suggested_tags(&many, "#").len(), MOST_TAGS);
    }

    #[test]
    fn e6_a_chosen_tag_is_not_a_missing_one() {
        let tags = [tag(1, "Okuma", true)];
        // Nothing left to suggest, but the tag exists: it is in the filter already.
        assert!(suggested_tags(&tags, "#oku").is_empty());
        assert!(!no_such_tag(&tags, "#oku"));
        assert!(no_such_tag(&tags, "#zzz"));
        assert!(!no_such_tag(&tags, "zzz"));
    }

    #[test]
    fn m1_the_screen_of_a_module_that_is_off_is_not_offered() {
        let label = |command: Command| command.label(Language::Turkish, false);
        let budget = [Command::GoTo(Screen::Budget)];
        assert!(matching(&Command::all(&[]), "git bütçe", label).is_empty());
        assert_eq!(
            matching(&Command::all(&["budget".into()]), "git bütçe", label),
            budget
        );
    }

    #[test]
    fn a_hash_asks_for_tags_and_no_commands() {
        let label = |command: Command| command.label(Language::Turkish, false);
        assert!(matching(&Command::all(&[]), "#", label).is_empty());
        assert!(matching(&Command::all(&[]), "#akş", label).is_empty());
    }

    #[test]
    fn commands_match_the_start_of_their_words_in_turkish() {
        let all = Command::all(&[]);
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
        assert_eq!(screen_of("module:budget"), Some(Screen::Trackers));
        assert_eq!(
            screen_of("module:budget-subscription"),
            Some(Screen::Budget)
        );
        assert_eq!(screen_of("module:series-film"), Some(Screen::Trackers));
        assert_eq!(screen_of("module:books-course"), Some(Screen::Trackers));
        assert_eq!(screen_of("module:calories"), Some(Screen::Trackers));
        assert_eq!(screen_of("module:belongings"), Some(Screen::Belongings));
        assert_eq!(screen_of("module:garden"), None);
    }
}
