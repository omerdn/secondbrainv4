//! `lifestyle`: the package of the later add-on modules (PRD M1, M3, ARCHITECTURE §13,
//! ADR-0025). Each module has its own key, so it is switched on and off on its own, and each is
//! a specialised tracker (PRD T4) working through the `tracking` and `items` services, with no
//! tables of its own.
//!
//! - [`series`]: series and films, with friends' progress side by side (AK5, T6.3.1).

pub mod http;
pub mod series;

pub use series::{CreateShowRequest, FILM_KIND, SERIES, SERIES_KIND, Series, Show, ShowKind};
