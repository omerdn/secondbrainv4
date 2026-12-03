//! `lifestyle`: the package of the later add-on modules (PRD M1, M3, ARCHITECTURE §13,
//! ADR-0025). Each module has its own key, so it is switched on and off on its own, and each is
//! a specialised tracker (PRD T4) or, for belongings, a plain item, working through the `tracking` and `items` services, with no
//! tables of its own.
//!
//! - [`series`]: series and films, with friends' progress side by side (AK5, T6.3.1).
//! - [`books`]: books by page and courses by lesson, shared the same way (T6.3.2).
//! - [`belongings`]: where things are at home, each place kept in the item (T6.3.4).
//! - [`calories`]: a daily calorie limit, summed by the day (K2, T6.3.3).
//! - [`progress`]: what series and books share, the furthest point each person reached.

pub mod belongings;
pub mod books;
pub mod calories;
pub mod http;
pub mod progress;
pub mod series;

pub use belongings::{BELONGING_KIND, BELONGINGS, Belonging, Belongings, CreateBelongingRequest};
pub use books::{BOOK_KIND, BOOKS, Book, BookKind, Books, COURSE_KIND, CreateBookRequest};
pub use calories::{CALORIES, CALORIES_KIND, CalorieLimit, Calories, CreateCalorieLimitRequest};
pub use progress::ProgressItems;
pub use series::{CreateShowRequest, FILM_KIND, SERIES, SERIES_KIND, Series, Show, ShowKind};
