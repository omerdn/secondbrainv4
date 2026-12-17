//! The app's keyboard shortcuts (T8.4.9, PRD `G3a`, `H7`): which action a key press means, and how
//! each is written on this system. Touch screens have none and reach everything by touch.
//!
//! A field that takes text keeps letters for itself, so a letter only reaches the window when no
//! field has the keyboard: shortcuts never fire while typing.

use crate::api::Platform;

/// What a shortcut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// ⌘K / Ctrl+K anywhere, `/` outside a field: search and the command palette.
    Search,
    /// N: quick add or "Yeni görev" (`H7`).
    New,
    /// R: "Yeni rutin".
    Routine,
    /// O: the work session.
    Session,
    /// ⇧T: between Gündüz and Akşam.
    Theme,
    /// J and K: the next and the previous item on the screen.
    Next,
    Previous,
    /// X: completes every subtask of the item in focus (`G3a`).
    Complete,
    /// ⌘Return / Ctrl+Enter in a window: goes on, or finishes.
    Submit,
}

/// A key press as the window hears it. `command` is ⌘ on Apple systems and Ctrl elsewhere.
#[derive(Debug, Clone, Copy, Default)]
pub struct Press<'a> {
    /// The key's text: a letter, `/`, or `\n` for Enter.
    pub key: &'a str,
    pub command: bool,
    pub alt: bool,
    pub shift: bool,
    /// The key is held down: only the first press counts, except while walking a list.
    pub repeat: bool,
    /// A window, panel or menu is open over the page.
    pub covered: bool,
}

/// The action of `press`, if it is a shortcut.
pub fn shortcut(press: &Press<'_>) -> Option<Shortcut> {
    if press.alt {
        return None;
    }
    let key = press.key.to_lowercase();
    if press.command {
        if press.repeat {
            return None;
        }
        return match key.as_str() {
            "k" => Some(Shortcut::Search),
            "\n" | "\r" => Some(Shortcut::Submit),
            _ => None,
        };
    }
    if key == "/" {
        return (!press.repeat).then_some(Shortcut::Search);
    }
    if press.covered {
        return None;
    }
    if press.shift {
        return (key == "t" && !press.repeat).then_some(Shortcut::Theme);
    }
    let action = match key.as_str() {
        "n" => Shortcut::New,
        "r" => Shortcut::Routine,
        "o" => Shortcut::Session,
        "j" => Shortcut::Next,
        "k" => Shortcut::Previous,
        "x" => Shortcut::Complete,
        _ => return None,
    };
    if press.repeat && !matches!(action, Shortcut::Next | Shortcut::Previous) {
        return None;
    }
    Some(action)
}

/// How `shortcut` is written on `platform`; empty on a touch screen.
pub fn keys(shortcut: Shortcut, platform: Platform) -> &'static str {
    let apple = match platform {
        Platform::MacOs => true,
        Platform::Windows => false,
        Platform::Android | Platform::Ios => return "",
    };
    match (shortcut, apple) {
        (Shortcut::Search, true) => "⌘K",
        (Shortcut::Search, false) => "Ctrl+K",
        (Shortcut::Theme, true) => "⇧T",
        (Shortcut::Theme, false) => "Shift+T",
        // The app's letters have no ↵ or ↩, so the key is named as on the keyboard.
        (Shortcut::Submit, true) => "⌘Return",
        (Shortcut::Submit, false) => "Ctrl+Enter",
        (Shortcut::New, _) => "N",
        (Shortcut::Routine, _) => "R",
        (Shortcut::Session, _) => "O",
        (Shortcut::Next, _) => "J",
        (Shortcut::Previous, _) => "K",
        (Shortcut::Complete, _) => "X",
    }
}

/// The name of the Enter key on `platform`.
pub fn enter(platform: Platform) -> &'static str {
    match platform {
        Platform::MacOs | Platform::Ios => "Return",
        Platform::Windows | Platform::Android => "Enter",
    }
}

/// Where J (`1`) and K (`-1`) go in a list of `count`; from nowhere, to its start or its end.
pub fn step(count: usize, current: Option<usize>, by: i32) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let last = count - 1;
    Some(match current {
        None if by > 0 => 0,
        None => last,
        Some(at) if by > 0 => (at + 1).min(last),
        Some(at) => at.saturating_sub(1).min(last),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str) -> Press<'_> {
        Press {
            key,
            ..Press::default()
        }
    }

    #[test]
    fn search_opens_from_everywhere() {
        let command = Press {
            command: true,
            ..press("k")
        };
        assert_eq!(shortcut(&command), Some(Shortcut::Search));
        assert_eq!(
            shortcut(&Press {
                covered: true,
                ..command
            }),
            Some(Shortcut::Search)
        );
        assert_eq!(shortcut(&press("/")), Some(Shortcut::Search));
        assert_eq!(
            shortcut(&Press {
                repeat: true,
                ..command
            }),
            None
        );
        assert_eq!(
            shortcut(&Press {
                alt: true,
                ..command
            }),
            None
        );
    }

    #[test]
    fn letters_act_only_on_the_page() {
        assert_eq!(shortcut(&press("n")), Some(Shortcut::New));
        assert_eq!(shortcut(&press("O")), Some(Shortcut::Session));
        assert_eq!(shortcut(&press("x")), Some(Shortcut::Complete));
        assert_eq!(shortcut(&press("k")), Some(Shortcut::Previous));
        assert_eq!(shortcut(&press("q")), None);
        assert_eq!(
            shortcut(&Press {
                covered: true,
                ..press("n")
            }),
            None
        );
        // Held down, only walking repeats.
        assert_eq!(
            shortcut(&Press {
                repeat: true,
                ..press("n")
            }),
            None
        );
        assert_eq!(
            shortcut(&Press {
                repeat: true,
                ..press("j")
            }),
            Some(Shortcut::Next)
        );
    }

    #[test]
    fn shift_t_changes_the_theme_and_command_enter_submits() {
        assert_eq!(
            shortcut(&Press {
                shift: true,
                ..press("T")
            }),
            Some(Shortcut::Theme)
        );
        assert_eq!(
            shortcut(&Press {
                shift: true,
                ..press("n")
            }),
            None
        );
        assert_eq!(
            shortcut(&Press {
                command: true,
                covered: true,
                ..press("\n")
            }),
            Some(Shortcut::Submit)
        );
    }

    #[test]
    fn each_system_writes_its_own_keys() {
        assert_eq!(keys(Shortcut::Search, Platform::MacOs), "⌘K");
        assert_eq!(keys(Shortcut::Search, Platform::Windows), "Ctrl+K");
        assert_eq!(keys(Shortcut::Theme, Platform::MacOs), "⇧T");
        assert_eq!(keys(Shortcut::Theme, Platform::Windows), "Shift+T");
        assert_eq!(keys(Shortcut::Submit, Platform::MacOs), "⌘Return");
        assert_eq!(enter(Platform::MacOs), "Return");
        assert_eq!(enter(Platform::Windows), "Enter");
        assert_eq!(keys(Shortcut::Submit, Platform::Windows), "Ctrl+Enter");
        assert_eq!(keys(Shortcut::Session, Platform::Windows), "O");
        assert_eq!(keys(Shortcut::Search, Platform::Android), "");
        assert_eq!(keys(Shortcut::New, Platform::Ios), "");
    }

    #[test]
    fn walking_stops_at_the_ends() {
        assert_eq!(step(0, None, 1), None);
        assert_eq!(step(3, None, 1), Some(0));
        assert_eq!(step(3, None, -1), Some(2));
        assert_eq!(step(3, Some(2), 1), Some(2));
        assert_eq!(step(3, Some(0), -1), Some(0));
        assert_eq!(step(3, Some(1), 1), Some(2));
    }
}
