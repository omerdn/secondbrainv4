//! Who is signed in (T8.4.2): the stored session, the account pages before it, and what starts
//! with it — the user's language, their live channel and the unread count.

use std::cell::RefCell;
use std::rc::Rc;

use client_core::account::Link;
use std::time::Duration;

use client_core::api::{Api, Failure, Platform};
use client_core::connection::{Channel, Connection, ConnectionState, Timing, Watch};
use client_core::contracts::identity::{AuthResponse, CurrentUser};
use client_core::i18n::Localization;
use client_core::session::{Session, SessionState, Token};
use client_core::state::Store;
use client_platform::session::TokenStore;
use client_ui::account::AccountPage;
use client_ui::shell::AppWindow;
use feature_account::Accounts;
use slint::ComponentHandle;
use tokio::runtime::Runtime;

use crate::navigation::Navigator;

/// The API of this build: `ROUTUNE_API_URL` when it was built, otherwise the local server for a
/// debug build and production for a release.
pub fn server() -> &'static str {
    match option_env!("ROUTUNE_API_URL") {
        Some(origin) => origin,
        None if cfg!(debug_assertions) => "http://localhost:8080",
        None => "https://api.routune.dev",
    }
}

/// The wait before asking again who is signed in, when the connection seems up.
const RETRY_ME: Duration = Duration::from_secs(5);

/// What a signed-in window has, for as long as the app runs.
pub struct Signing {
    pub accounts: Accounts<AppWindow>,
    pub session: Session,
    pub store: Store,
    pub api: Api,
    pub connection: Connection,
    pub localization: Localization,
    shared: Rc<Shared>,
}

impl Signing {
    /// Runs `start` with every user who signs in, and now if someone already has.
    pub fn when_entered(&self, start: impl Fn(&CurrentUser) + 'static) {
        if let Some(user) = self.shared.user.borrow().as_ref() {
            start(user);
        }
        self.shared.entered.borrow_mut().push(Box::new(start));
    }
}

/// What starts with a user, besides what is here.
type Starter = Box<dyn Fn(&CurrentUser)>;

struct Shared {
    window: slint::Weak<AppWindow>,
    localization: Localization,
    connection: Connection,
    store: Store,
    /// The user's own live channel while signed in.
    watch: RefCell<Option<Watch>>,
    /// The last user who signed in.
    user: RefCell<Option<CurrentUser>>,
    entered: RefCell<Vec<Starter>>,
}

impl Shared {
    /// Everything that starts with a known user.
    fn entered(&self, user: &CurrentUser) {
        self.localization.follow(Some(user));
        if let Some(window) = self.window.upgrade() {
            window
                .global::<client_ui::shell::Navigation<'_>>()
                .set_user_name(user.username.as_str().into());
        }
        *self.watch.borrow_mut() = Some(self.connection.watch(Channel::User(user.id)));
        if let Some(window) = self.window.upgrade() {
            // The store forgets everything when the session changes, so it is asked again.
            if let Err(error) = crate::navigation::follow_unread(&window, &self.store) {
                tracing::error!(%error, "the unread count cannot be followed");
            }
        }
        *self.user.borrow_mut() = Some(user.clone());
        for start in self.entered.borrow().iter() {
            start(user);
        }
    }
}

/// Connects the account pages and the session to `window`, then reads the stored session. Until it
/// is known the window shows a wait; then the app or the sign-in page.
pub fn start(
    window: &AppWindow,
    navigator: &Navigator,
    localization: &Localization,
    runtime: &Runtime,
    platform: Platform,
    origin: &str,
    tokens: Option<TokenStore>,
) -> Result<Signing, slint::PlatformError> {
    window
        .global::<client_ui::account::Account<'_>>()
        .set_page(AccountPage::Starting);
    let session = Session::new();
    let api = Api::new(origin, platform, session.clone())
        .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
    let (connection, store) = {
        let _inside = runtime.enter();
        let connection = Connection::start(api.clone(), Timing::default());
        let store = Store::start(api.clone(), &connection);
        (connection, store)
    };
    let shared = Rc::new(Shared {
        window: window.as_weak(),
        localization: localization.clone(),
        connection: connection.clone(),
        store: store.clone(),
        watch: RefCell::default(),
        user: RefCell::default(),
        entered: RefCell::default(),
    });
    let kept = Rc::clone(&shared);

    let home_session = session.clone();
    let signed_in = {
        let session = session.clone();
        let shared = Rc::clone(&shared);
        move |answer: AuthResponse| {
            if let Some(token) = answer.token {
                session.sign_in(Token::new(token));
                shared.entered(&answer.user);
            }
        }
    };
    let accounts = Accounts::attach(
        window,
        api.clone(),
        runtime.handle().clone(),
        format!("Routune ({})", platform.as_str()),
        move || {
            if home_session.token().is_some() {
                AccountPage::None
            } else {
                AccountPage::Login
            }
        },
        signed_in,
    );

    // Back to the sign-in page when the session ends, here or on the server.
    let mut changes = session.subscribe();
    let ended = {
        let accounts = accounts.clone();
        let shared = Rc::clone(&shared);
        let navigator = navigator.clone();
        async move {
            while changes.changed().await.is_ok() {
                let state = *changes.borrow_and_update();
                if state != SessionState::SignedIn {
                    shared.watch.borrow_mut().take();
                    navigator.open(client_core::route::Screen::Today);
                    accounts.go(AccountPage::Login);
                }
            }
        }
    };
    slint::spawn_local(ended).map_err(|error| slint::PlatformError::Other(error.to_string()))?;

    // The stored session; without storage (tests) nobody is signed in.
    let stored = {
        let session = session.clone();
        runtime.spawn(async move {
            if let Some(tokens) = tokens {
                client_platform::session::keep(session, tokens).await;
            }
        })
    };
    let resumed = {
        let accounts = accounts.clone();
        let session = session.clone();
        let runtime = runtime.handle().clone();
        let api = api.clone();
        let mut online = connection.state();
        async move {
            let _ = stored.await;
            if session.token().is_none() {
                // A link may have opened a page meanwhile.
                if accounts.page() == AccountPage::Starting {
                    accounts.go(AccountPage::Login);
                }
                return;
            }
            if accounts.page() == AccountPage::Starting {
                accounts.go(AccountPage::None);
            }
            // Without a connection the user is asked again once it is there (`BP1`).
            loop {
                let asking = api.clone();
                let me = runtime.spawn(async move { asking.get::<CurrentUser>("/me", &[]).await });
                match me.await {
                    Ok(Ok(user)) => {
                        shared.entered(&user);
                        return;
                    }
                    Ok(Err(error)) if error.failure == Failure::Network => {
                        let was_online = *online.borrow_and_update() == ConnectionState::Online;
                        if was_online {
                            // Not proof yet that the connection is gone: a little later.
                            let _ = runtime.spawn(tokio::time::sleep(RETRY_ME)).await;
                        }
                        if online
                            .wait_for(|state| *state == ConnectionState::Online)
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }
                    _ => return,
                }
                if session.token().is_none() {
                    return;
                }
            }
        }
    };
    slint::spawn_local(resumed).map_err(|error| slint::PlatformError::Other(error.to_string()))?;

    Ok(Signing {
        accounts,
        session,
        store,
        api,
        connection,
        localization: localization.clone(),
        shared: kept,
    })
}

/// Opens a `routune://` address: an account link, or a screen or object of the app.
pub fn open_address(signing: &Signing, navigator: &Navigator, address: &str) -> bool {
    if let Some(link) = Link::parse(address) {
        signing.accounts.follow(link);
        return true;
    }
    navigator.follow(address)
}
