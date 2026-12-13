//! Notebook and page DTOs (PRD Y1, Y2, Y5).

pub use contracts::notebooks::{
    CreateNotebookRequest, CreatePageRequest, CreateTeamNotebookRequest, MovePageRequest, Notebook,
    NotebookSummary, Page, PageVersion, PageVersionContent, VersionsQuery,
};

/// Most editors plus viewers a team notebook is created with.
pub const TEAM_NOTEBOOK_MAX_PEOPLE: usize = 50;

/// Longest preview of a version in the list.
pub(crate) const PREVIEW_MAX_CHARS: usize = 120;

/// The first line of `plain_text`, shortened.
#[must_use]
pub(crate) fn preview(plain_text: &str) -> String {
    plain_text
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(PREVIEW_MAX_CHARS)
        .collect()
}

/// Title of the automatic notebook in the user's language.
#[must_use]
pub fn default_title(locale: &str) -> &'static str {
    if locale.starts_with("tr") {
        "Defterim"
    } else {
        "My notebook"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_notebook_is_named_in_the_users_language() {
        assert_eq!(default_title("tr"), "Defterim");
        assert_eq!(default_title("tr-TR"), "Defterim");
        assert_eq!(default_title("en"), "My notebook");
    }

    #[test]
    fn a_preview_is_the_first_line_shortened() {
        assert_eq!(preview("Başlık\nikinci"), "Başlık");
        assert_eq!(preview(""), "");
        assert_eq!(preview(&"ş".repeat(500)).chars().count(), PREVIEW_MAX_CHARS);
    }
}
