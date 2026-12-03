//! Books and courses (PRD M3, T6.3.2). A book is an item of kind `module:books` whose tracker
//! counts up to its page count; a course is a `module:books-course` up to its lesson count. Each
//! entry is the page or lesson someone reached; the tracker keeps the furthest (see
//! [`crate::progress`]). Shared with friends, each person's progress shows side by side (AK5).
//! Progress is entered through the tracker routes (`/trackers/{id}/entries`); renaming, sharing
//! and deleting through the item routes.

use items::{ModuleManifest, TeamPlacementRequest};
use kernel::AppError;
use kernel::validation::{FieldError, FieldErrorCode, ValidationErrors};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tracking::{TrackerSummary, TrackerView};
use ts_rs::TS;
use uuid::Uuid;

use crate::progress::{NewProgress, ProgressItems};

/// A book's item kind.
pub const BOOK_KIND: &str = "module:books";

/// A course's item kind.
pub const COURSE_KIND: &str = "module:books-course";

/// The books module's manifest (M1).
pub const BOOKS: ModuleManifest = ModuleManifest {
    key: "books",
    item_kinds: &[BOOK_KIND, COURSE_KIND],
};

/// The most pages or lessons one book or course can have.
pub const MAX_PARTS: u32 = 100_000;

/// Whether it is a book or a course.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum BookKind {
    Book,
    Course,
}

/// `POST /books` body.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateBookRequest {
    pub name: String,
    pub kind: BookKind,
    /// The page count of a book or the lesson count of a course (1–100,000).
    pub total: u32,
    /// A team's book; personal when absent (V12).
    #[serde(default)]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// A book or course with everyone's progress (AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Book {
    pub kind: BookKind,
    pub tracker: TrackerView,
    pub progress: TrackerSummary,
}

fn check(request: &CreateBookRequest) -> Result<Decimal, AppError> {
    let mut errors = ValidationErrors::new();
    if !(1..=MAX_PARTS).contains(&request.total) {
        errors.push(FieldError::new(
            "total",
            FieldErrorCode::OutOfRange,
            format!("1 to {MAX_PARTS}"),
        ));
    }
    errors.into_result().map(|()| Decimal::from(request.total))
}

fn kind_of(view: &TrackerView) -> BookKind {
    if view.item.kind == COURSE_KIND {
        BookKind::Course
    } else {
        BookKind::Book
    }
}

/// The books module's service. Cheap to clone.
#[derive(Clone)]
pub struct Books(pub ProgressItems);

impl Books {
    /// Adds a book (up to its page count) or a course (up to its lesson count).
    ///
    /// # Errors
    /// [`AppError::Validation`] for a bad name or total, or while the module is off for the
    /// owner; team placement errors as for any team item; [`AppError::Internal`].
    pub async fn create(&self, actor: Uuid, request: CreateBookRequest) -> Result<Book, AppError> {
        let total = check(&request)?;
        let (kind, unit) = match request.kind {
            BookKind::Book => (BOOK_KIND, ("sayfa", "pages")),
            BookKind::Course => (COURSE_KIND, ("ders", "lessons")),
        };
        let (tracker, progress) = self
            .0
            .create(
                actor,
                NewProgress {
                    kind,
                    name: request.name,
                    unit,
                    total,
                    team: request.team,
                },
            )
            .await?;
        Ok(Book {
            kind: request.kind,
            tracker,
            progress,
        })
    }

    /// The books and courses the caller can see: unfinished ones first, then by name.
    ///
    /// # Errors
    /// [`AppError::Internal`].
    pub async fn list(&self, actor: Uuid) -> Result<Vec<Book>, AppError> {
        Ok(self
            .0
            .list(actor, &[BOOK_KIND, COURSE_KIND])
            .await?
            .into_iter()
            .map(|(tracker, progress)| Book {
                kind: kind_of(&tracker),
                tracker,
                progress,
            })
            .collect())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_book_or_course_has_1_to_100000_parts() {
        let request = |total| CreateBookRequest {
            name: "Kitap".into(),
            kind: BookKind::Book,
            total,
            team: None,
        };
        assert_eq!(check(&request(320)).unwrap(), Decimal::from(320));
        assert_eq!(
            check(&request(MAX_PARTS)).unwrap(),
            Decimal::from(MAX_PARTS)
        );
        for bad in [0, MAX_PARTS + 1] {
            assert!(matches!(check(&request(bad)), Err(AppError::Validation(_))));
        }
    }
}
