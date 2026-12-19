//! Where the user is: the screen, the object open over it, its `routune://` address and the way back
//! (PRD `UX3`, `UX6`, T8.4.1). The shell in `client-app` shows it; nothing here knows Slint.

use uuid::Uuid;

/// The scheme of every address; the operating system hands such links to the app (T8.8.1, T8.8.6).
pub const SCHEME: &str = "routune://";

/// How many steps back are kept.
const MOST: usize = 50;

/// Where a screen is reached from (PRD `UX6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Odak: the sidebar's first group.
    Focus,
    /// Takip.
    Track,
    /// Düzen.
    Organize,
    /// Quietly at the bottom of the sidebar.
    Bottom,
    /// The top bar on a wide screen.
    Top,
}

/// A screen of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Screen {
    Today,
    Tasks,
    Routines,
    Goals,
    Trackers,
    Session,
    Notebooks,
    /// The budget module (`M2`): shown only while the module is on for the user.
    Budget,
    /// The lifestyle modules (`M3`), likewise.
    Calories,
    Series,
    Books,
    Belongings,
    Teams,
    Friends,
    Templates,
    Tags,
    Views,
    Archive,
    Trash,
    Calendar,
    Notifications,
}

impl Screen {
    /// In the order the sidebar shows them.
    pub const ALL: [Self; 21] = [
        Self::Today,
        Self::Tasks,
        Self::Routines,
        Self::Goals,
        Self::Trackers,
        Self::Session,
        Self::Notebooks,
        Self::Budget,
        Self::Calories,
        Self::Series,
        Self::Books,
        Self::Belongings,
        Self::Teams,
        Self::Friends,
        Self::Templates,
        Self::Tags,
        Self::Views,
        Self::Archive,
        Self::Trash,
        Self::Calendar,
        Self::Notifications,
    ];

    /// Its name in addresses and its text, `nav.<key>`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::Tasks => "tasks",
            Self::Routines => "routines",
            Self::Goals => "goals",
            Self::Trackers => "trackers",
            Self::Session => "session",
            Self::Notebooks => "notebooks",
            Self::Budget => "budget",
            Self::Calories => "calories",
            Self::Series => "series",
            Self::Books => "books",
            Self::Belongings => "belongings",
            Self::Teams => "teams",
            Self::Friends => "friends",
            Self::Templates => "templates",
            Self::Tags => "tags",
            Self::Views => "views",
            Self::Archive => "archive",
            Self::Trash => "trash",
            Self::Calendar => "calendar",
            Self::Notifications => "notifications",
        }
    }

    /// The screen with this key.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|screen| screen.key() == key)
    }

    /// Where it is reached from.
    pub fn group(self) -> Group {
        match self {
            Self::Today | Self::Tasks | Self::Routines | Self::Goals => Group::Focus,
            Self::Trackers
            | Self::Session
            | Self::Notebooks
            | Self::Budget
            | Self::Calories
            | Self::Series
            | Self::Books
            | Self::Belongings => Group::Track,
            Self::Teams | Self::Friends | Self::Templates | Self::Tags | Self::Views => {
                Group::Organize
            }
            Self::Archive | Self::Trash => Group::Bottom,
            Self::Calendar | Self::Notifications => Group::Top,
        }
    }

    /// The module it belongs to (`M1`); the screen is shown only while the module is on. The
    /// core screens belong to none.
    pub fn module(self) -> Option<&'static str> {
        match self {
            Self::Budget => Some("budget"),
            Self::Calories => Some("calories"),
            Self::Series => Some("series"),
            Self::Books => Some("books"),
            Self::Belongings => Some("belongings"),
            _ => None,
        }
    }

    /// Whether it is shown while the modules `on` are on for the user (`M1`).
    pub fn shown_with(self, on: &[String]) -> bool {
        self.module()
            .is_none_or(|module| on.iter().any(|key| key == module))
    }

    /// It has a bottom tab of its own on a phone; the others are in the drawer ("Daha fazla").
    pub fn has_tab(self) -> bool {
        matches!(self, Self::Today | Self::Tasks | Self::Routines)
    }

    /// Whether something can be opened over it by its id: a task over Görevler, a page over
    /// Defterler. The others are lists of what lives elsewhere.
    pub fn has_details(self) -> bool {
        matches!(
            self,
            Self::Tasks
                | Self::Routines
                | Self::Goals
                | Self::Trackers
                | Self::Notebooks
                | Self::Teams
        )
    }
}

/// A screen, and maybe the object open over it (`UX3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    pub screen: Screen,
    pub detail: Option<Uuid>,
}

impl Route {
    /// The screen alone.
    pub fn screen(screen: Screen) -> Self {
        Self {
            screen,
            detail: None,
        }
    }

    /// `routune://tasks` or `routune://tasks/<id>`.
    pub fn address(&self) -> String {
        match self.detail {
            Some(id) => format!("{SCHEME}{}/{id}", self.screen.key()),
            None => format!("{SCHEME}{}", self.screen.key()),
        }
    }

    /// Reads an address as [`Self::address`] writes it, also with a slash at the end, a query or a
    /// fragment, and with the scheme in capitals. `None` for anything else.
    pub fn parse(address: &str) -> Option<Self> {
        let scheme = address.get(..SCHEME.len())?;
        if !scheme.eq_ignore_ascii_case(SCHEME) {
            return None;
        }
        let rest = &address[SCHEME.len()..];
        let path = rest.split(['?', '#']).next().unwrap_or_default();
        let mut parts = path.trim_end_matches('/').split('/');
        let screen = Screen::from_key(parts.next()?)?;
        let detail = match parts.next() {
            None => None,
            Some(id) if screen.has_details() => Some(Uuid::parse_str(id).ok()?),
            Some(_) => return None,
        };
        parts.next().is_none().then_some(Self { screen, detail })
    }
}

/// Where the user has been, for going back: the system's back, Esc, the back button of the mouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History(Vec<Route>);

impl Default for History {
    fn default() -> Self {
        Self::new(Route::screen(Screen::Today))
    }
}

impl History {
    /// Starting at `first`.
    pub fn new(first: Route) -> Self {
        Self(vec![first])
    }

    /// Where the user is.
    pub fn current(&self) -> Route {
        self.0
            .last()
            .copied()
            .unwrap_or(Route::screen(Screen::Today))
    }

    /// Whether [`Self::back`] has somewhere to go. If not, the system's back leaves the app.
    pub fn can_go_back(&self) -> bool {
        self.0.len() > 1
    }

    fn push(&mut self, route: Route) {
        if self.current() == route {
            return;
        }
        self.0.push(route);
        if self.0.len() > MOST {
            self.0.remove(0);
        }
    }

    /// A screen from the sidebar, the tabs or the top bar; what was open over the screen closes.
    pub fn open(&mut self, screen: Screen) {
        self.push(Route::screen(screen));
    }

    /// An object over the screen at hand. On a screen without details nothing happens.
    pub fn show(&mut self, id: Uuid) {
        let screen = self.current().screen;
        if screen.has_details() {
            self.push(Route {
                screen,
                detail: Some(id),
            });
        }
    }

    /// Follows an address, as a link from outside does: an object opens with its screen behind it,
    /// so going back from the object leaves the user on its screen. `false` if the address is not
    /// one of the app's.
    pub fn follow(&mut self, address: &str) -> bool {
        let Some(route) = Route::parse(address) else {
            return false;
        };
        if route.detail.is_some() {
            self.push(Route::screen(route.screen));
        }
        self.push(route);
        true
    }

    /// One step back; `false` when there is none.
    pub fn back(&mut self) -> bool {
        if !self.can_go_back() {
            return false;
        }
        self.0.pop();
        true
    }

    /// Closes the object at hand, if any, the way back does.
    pub fn close_detail(&mut self) {
        if self.current().detail.is_some() {
            if self.can_go_back() {
                self.0.pop();
            } else {
                let screen = self.current().screen;
                self.0 = vec![Route::screen(screen)];
            }
        }
    }
}

#[cfg(test)]
mod tests;
