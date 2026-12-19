//! Moves between screens (PRD `UX3`, `UX6`, T8.4.1): keeps the history of `client_core::route` and
//! shows it through `Navigation` of the window.

use std::cell::RefCell;
use std::rc::Rc;

use client_core::contracts::notifications::NotificationList;
use client_core::route::{Group, History, Route, Screen};
use client_core::state::{Query, Store, Topic};
use client_ui::shell::{AppWindow, Navigation};
use slint::{ComponentHandle, ModelRc, SharedString, Weak};
use uuid::Uuid;

/// The navigation of a window. Clones share it; use it on the interface thread.
#[derive(Clone)]
pub struct Navigator(Rc<Inner>);

/// Told of a route shown.
type Listener = Rc<dyn Fn(&Route)>;

struct Inner {
    window: Weak<AppWindow>,
    history: RefCell<History>,
    /// Told of every route shown.
    listeners: RefCell<Vec<Listener>>,
    /// The extra modules the user may use; the screens of the others are not offered (`M1`).
    modules: RefCell<Vec<String>>,
}

/// The keys of the screens `keep` keeps, in the sidebar's order.
fn keys(keep: impl Fn(Screen) -> bool) -> ModelRc<SharedString> {
    let keys: Vec<SharedString> = Screen::ALL
        .into_iter()
        .filter(|screen| keep(*screen))
        .map(|screen| screen.key().into())
        .collect();
    ModelRc::from(keys.as_slice())
}

impl Navigator {
    /// Fills the sidebar and the tabs and starts at Bugün.
    pub fn new(window: &AppWindow) -> Self {
        let navigation = window.global::<Navigation<'_>>();
        let navigator = Self(Rc::new(Inner {
            window: window.as_weak(),
            history: RefCell::new(History::default()),
            listeners: RefCell::default(),
            modules: RefCell::default(),
        }));
        navigator.fill();
        // The window keeps the navigator; the navigator only knows the window weakly.
        let this = navigator.clone();
        navigation.on_open(move |key| {
            if let Some(screen) = Screen::from_key(&key) {
                this.open(screen);
            }
        });
        let this = navigator.clone();
        navigation.on_back(move || {
            this.back();
        });
        let this = navigator.clone();
        navigation.on_close_detail(move || this.close_detail());
        navigator.show();
        navigator
    }

    /// The sidebar and the tabs, with the screens of the modules that are on.
    fn fill(&self) {
        let Some(window) = self.0.window.upgrade() else {
            return;
        };
        let navigation = window.global::<Navigation<'_>>();
        let on = self.0.modules.borrow().clone();
        let in_group = |group| {
            let on = on.clone();
            keys(move |screen| screen.group() == group && screen.shown_with(&on))
        };
        navigation.set_focus(in_group(Group::Focus));
        navigation.set_track(in_group(Group::Track));
        navigation.set_organize(in_group(Group::Organize));
        navigation.set_bottom(in_group(Group::Bottom));
        navigation.set_tabs(keys(Screen::has_tab));
    }

    /// The extra modules the user may use now (`M1`): their screens come and go in the sidebar.
    pub fn set_modules(&self, on: Vec<String>) {
        if *self.0.modules.borrow() == on {
            return;
        }
        *self.0.modules.borrow_mut() = on;
        self.fill();
    }

    /// The extra modules the user may use now.
    pub fn modules(&self) -> Vec<String> {
        self.0.modules.borrow().clone()
    }

    /// Runs `told` with every route shown from now on, and with the current one now.
    pub fn when_shown(&self, told: impl Fn(&Route) + 'static) {
        let told: Listener = Rc::new(told);
        self.0.listeners.borrow_mut().push(Rc::clone(&told));
        told(&self.current());
    }

    /// Where the user is.
    pub fn current(&self) -> Route {
        self.0.history.borrow().current()
    }

    /// The address of where the user is, to share.
    pub fn address(&self) -> String {
        self.current().address()
    }

    /// A screen, from the sidebar, the tabs or the top bar.
    pub fn open(&self, screen: Screen) {
        self.0.history.borrow_mut().open(screen);
        self.show();
    }

    /// An object over the screen at hand.
    pub fn show_detail(&self, id: Uuid) {
        self.0.history.borrow_mut().show(id);
        self.show();
    }

    /// Closes the object at hand.
    pub fn close_detail(&self) {
        self.0.history.borrow_mut().close_detail();
        self.show();
    }

    /// One step back; `false` when there is none, and the system may leave the app.
    pub fn back(&self) -> bool {
        let moved = self.0.history.borrow_mut().back();
        self.show();
        moved
    }

    /// Opens a `routune://` address, as a link from outside does (T8.8.1, T8.8.6 hand them over).
    /// `false` if it is not one of the app's.
    pub fn follow(&self, address: &str) -> bool {
        let followed = self.0.history.borrow_mut().follow(address);
        self.show();
        followed
    }

    fn show(&self) {
        let Some(window) = self.0.window.upgrade() else {
            return;
        };
        let history = self.0.history.borrow();
        let route = history.current();
        let navigation = window.global::<Navigation<'_>>();
        navigation.set_screen(route.screen.key().into());
        navigation.set_on_tab(route.screen.has_tab());
        navigation.set_detail(
            route
                .detail
                .map(|id| id.to_string())
                .unwrap_or_default()
                .into(),
        );
        navigation.set_can_go_back(history.can_go_back());
        drop(history);
        // A listener may move on again: each is told of the route as it was.
        let listeners: Vec<_> = self.0.listeners.borrow().clone();
        for told in listeners {
            told(&route);
        }
    }
}

/// Keeps the unread count on the navigation current (PRD `BL1`): `notification.new` and
/// `notification.updated` make the store ask again. Runs until the window is gone. Needs an event
/// loop.
pub fn follow_unread(window: &AppWindow, store: &Store) -> Result<(), slint::PlatformError> {
    let query: Query<NotificationList> = Query::new("/notifications")
        .param("read", "false")
        .about(Topic::Notifications);
    let mut observer = store.observe(&query);
    let window = window.as_weak();
    slint::spawn_local(async move {
        while observer.changed().await {
            let Some(window) = window.upgrade() else {
                return;
            };
            if let Some(list) = observer.snapshot().data {
                let unread = i32::try_from(list.unread).unwrap_or(i32::MAX);
                window.global::<Navigation<'_>>().set_unread(unread);
            }
        }
    })
    .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
    Ok(())
}
