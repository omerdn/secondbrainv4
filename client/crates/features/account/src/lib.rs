//! Signing up and in, a forgotten password, the links of the account e-mails and the legal texts
//! (PRD `HS1`, `HS5`, `AK6`, T8.4.2). The pages are in `ui/slint/features/account`; the rules in
//! `client_core::account`.
//!
//! Requests run on the tokio runtime given to [`Accounts::attach`]; the window only waits for their
//! answers. A finished sign-in is handed to the shell, which keeps the session.

use std::cell::RefCell;
use std::rc::Rc;

use client_core::account::{self, Field, Form, Link, Notice, Problem, Refusal};
use client_core::api::{Api, ApiError, Change, Nothing, Submission};
use client_core::contracts::identity::{
    AuthResponse, ClientKind, ConsentRequest, ForgotPasswordRequest, LegalAcceptance,
    LegalDocument, LegalDocumentSummary, LegalKind, LoginRequest, RegisterRequest,
    ResetPasswordRequest, VerifyEmailRequest,
};
use client_ui::account::{Account, AccountNotice, AccountPage, AccountProblem, LegalText};
use slint::{ComponentHandle, Global, ModelRc, SharedString, VecModel, Weak};
use tokio::runtime::Handle;

/// A finished sign-in, for the shell.
pub type SignedIn = Rc<dyn Fn(AuthResponse)>;

/// The account pages of a window. Use it on the interface thread.
pub struct Accounts<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for Accounts<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    api: Api,
    runtime: Handle,
    device: String,
    signed_in: SignedIn,
    /// Where "continue" goes after an e-mail link: the app when signed in.
    home: Rc<dyn Fn() -> AccountPage>,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    /// The texts in force, with their versions.
    legal: Vec<LegalDocumentSummary>,
    /// With [`AccountPage::Consent`].
    ticket: Option<String>,
    /// With [`AccountPage::Reset`].
    token: String,
    /// One per form; kept while the form is.
    submission: Submission,
}

fn problem(problem: Problem) -> AccountProblem {
    match problem {
        Problem::Required => AccountProblem::Required,
        Problem::Email => AccountProblem::Email,
        Problem::PasswordShort => AccountProblem::PasswordShort,
        Problem::PasswordLong => AccountProblem::PasswordLong,
        Problem::TooLong => AccountProblem::TooLong,
        Problem::Mismatch => AccountProblem::Mismatch,
        Problem::Invalid => AccountProblem::Invalid,
        Problem::UsernameChars => AccountProblem::UsernameChars,
        Problem::UsernameShort => AccountProblem::UsernameShort,
        Problem::UsernameLong => AccountProblem::UsernameLong,
        Problem::UsernameTaken => AccountProblem::UsernameTaken,
        Problem::EmailTaken => AccountProblem::EmailTaken,
    }
}

fn notice(notice: Notice) -> (AccountNotice, i32) {
    match notice {
        Notice::BadCredentials => (AccountNotice::BadCredentials, 0),
        Notice::RateLimited(wait) => (
            AccountNotice::RateLimited,
            wait.and_then(|wait| i32::try_from(wait).ok()).unwrap_or(0),
        ),
        Notice::Network => (AccountNotice::Network, 0),
        Notice::LinkInvalid => (AccountNotice::LinkInvalid, 0),
        Notice::Generic => (AccountNotice::Generic, 0),
    }
}

fn kind_key(kind: LegalKind) -> &'static str {
    match kind {
        LegalKind::Privacy => "privacy",
        LegalKind::Kvkk => "kvkk",
        LegalKind::Terms => "terms",
    }
}

impl<W> Accounts<W>
where
    W: ComponentHandle + 'static,
    for<'a> Account<'a>: Global<'a, W>,
{
    /// Connects the pages of `window`. `device` names this device in the list of sessions; `home`
    /// is the page after a link when there is nothing else to do: none (the app) when signed in.
    pub fn attach(
        window: &W,
        api: Api,
        runtime: Handle,
        device: String,
        home: impl Fn() -> AccountPage + 'static,
        signed_in: impl Fn(AuthResponse) + 'static,
    ) -> Self {
        let accounts = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                api,
                runtime,
                device,
                signed_in: Rc::new(signed_in),
                home: Rc::new(home),
                state: RefCell::default(),
            }),
        };
        let model = window.global::<Account<'_>>();
        let weak = Rc::downgrade(&accounts.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let on = with.clone();
        model.on_go(move |page| on(&|accounts| accounts.go(page)));
        let on = with.clone();
        model.on_login(move |email, password| on(&|accounts| accounts.login(&email, &password)));
        let on = with.clone();
        model.on_register(move |username, email, password, accepted| {
            on(&|accounts| accounts.register(&username, &email, &password, accepted));
        });
        let on = with.clone();
        model.on_forgot(move |email| on(&|accounts| accounts.forgot(&email)));
        let on = with.clone();
        model
            .on_reset(move |password, confirm| on(&|accounts| accounts.reset(&password, &confirm)));
        let on = with.clone();
        model.on_consent(move |accepted| on(&|accounts| accounts.consent(accepted)));
        let on = with.clone();
        model.on_username_edited(move |text| on(&|accounts| accounts.username_edited(&text)));
        let on = with.clone();
        model.on_read(move |kind| on(&|accounts| accounts.read(&kind)));
        let on = with;
        model.on_stop_reading(move || {
            on(&|accounts| {
                accounts.show(|model| {
                    model.set_reading_title(SharedString::new());
                    model.set_reading_body(SharedString::new());
                });
            });
        });
        accounts
    }

    fn show(&self, set: impl FnOnce(&Account<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            set(&window.global::<Account<'_>>());
        }
    }

    /// The page at hand.
    pub fn page(&self) -> AccountPage {
        self.inner
            .window
            .upgrade()
            .map_or(AccountPage::None, |window| {
                window.global::<Account<'_>>().get_page()
            })
    }

    fn clear(model: &Account<'_>) {
        model.set_busy(false);
        model.set_notice(AccountNotice::None);
        model.set_wait(0);
        for set in [
            Account::set_username_problem,
            Account::set_email_problem,
            Account::set_password_problem,
            Account::set_confirm_problem,
        ] {
            set(model, AccountProblem::None);
        }
    }

    /// Opens `page` with nothing wrong on it.
    pub fn go(&self, page: AccountPage) {
        let page = if page == AccountPage::None {
            (self.inner.home)()
        } else {
            page
        };
        self.inner.state.borrow_mut().submission = Submission::new();
        if page != AccountPage::Consent {
            self.inner.state.borrow_mut().ticket = None;
        }
        self.show(|model| {
            Self::clear(model);
            model.set_page(page);
        });
        if matches!(page, AccountPage::Register | AccountPage::Consent) {
            self.load_legal();
        }
    }

    /// A link from an e-mail (`routune://verify-email?token=…`, `routune://reset-password?token=…`).
    pub fn follow(&self, link: Link) {
        match link {
            Link::ResetPassword(token) => {
                self.go(AccountPage::Reset);
                if token.is_empty() {
                    self.show(|model| model.set_notice(AccountNotice::LinkMissing));
                }
                self.inner.state.borrow_mut().token = token;
            }
            Link::VerifyEmail(token) => {
                self.go(AccountPage::Verify);
                if token.is_empty() {
                    self.show(|model| model.set_notice(AccountNotice::LinkMissing));
                    return;
                }
                self.show(|model| {
                    model.set_busy(true);
                    model.set_notice(AccountNotice::Verifying);
                });
                let change = Change::post("/auth/email/verify").json(&VerifyEmailRequest { token });
                self.send::<Nothing>(change, move |accounts, result| {
                    accounts.show(|model| model.set_busy(false));
                    match result {
                        Ok(_) => accounts.show(|model| model.set_notice(AccountNotice::Verified)),
                        Err(error) => accounts.refused(&error, Form::Link),
                    }
                });
            }
        }
    }

    fn set_problems(&self, found: &[(Field, Problem)]) {
        self.show(|model| {
            Self::clear(model);
            for (field, found) in found {
                let found = problem(*found);
                match field {
                    Field::Username => model.set_username_problem(found),
                    Field::Email => model.set_email_problem(found),
                    Field::Password => model.set_password_problem(found),
                    Field::Confirm => model.set_confirm_problem(found),
                }
            }
        });
    }

    fn refused(&self, error: &ApiError, form: Form) {
        match account::explain(error, form) {
            Refusal::Fields(found) => self.set_problems(&found),
            Refusal::Form(found) => {
                let (found, wait) = notice(found);
                self.show(|model| {
                    Self::clear(model);
                    model.set_notice(found);
                    model.set_wait(wait);
                });
            }
            Refusal::Consent(ticket) => {
                self.go(AccountPage::Consent);
                self.inner.state.borrow_mut().ticket = Some(ticket);
            }
        }
    }

    /// Sends `change` through the form's submission and hands the answer to `then` on the
    /// interface thread.
    fn send<T>(&self, change: Change, then: impl FnOnce(&Self, Result<T, ApiError>) + 'static)
    where
        T: serde::de::DeserializeOwned + Send + 'static,
    {
        let api = self.inner.api.clone();
        let mut submission = std::mem::take(&mut self.inner.state.borrow_mut().submission);
        let task = self.inner.runtime.spawn(async move {
            let result = api.submit::<T>(&mut submission, change).await;
            (submission, result)
        });
        let weak = Rc::downgrade(&self.inner);
        let spawned = slint::spawn_local(async move {
            let Ok((submission, result)) = task.await else {
                return;
            };
            if let Some(inner) = weak.upgrade() {
                let accounts = Self { inner };
                accounts.inner.state.borrow_mut().submission = submission;
                then(&accounts, result);
            }
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "an account request could not wait for its answer");
        }
    }

    fn read_from<T>(&self, path: String, then: impl FnOnce(&Self, Result<T, ApiError>) + 'static)
    where
        T: serde::de::DeserializeOwned + Send + 'static,
    {
        let api = self.inner.api.clone();
        let task = self
            .inner
            .runtime
            .spawn(async move { api.get::<T>(&path, &[]).await });
        let weak = Rc::downgrade(&self.inner);
        let spawned = slint::spawn_local(async move {
            let Ok(result) = task.await else {
                return;
            };
            if let Some(inner) = weak.upgrade() {
                then(&Self { inner }, result);
            }
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "an account request could not wait for its answer");
        }
    }

    fn signed_in(&self, result: Result<AuthResponse, ApiError>, form: Form) {
        match result {
            Ok(answer) if answer.token.is_some() => {
                self.show(|model| {
                    Self::clear(model);
                    model.set_page(AccountPage::None);
                });
                (self.inner.signed_in)(answer);
            }
            // A web answer: the token is in a cookie, which this client does not keep.
            Ok(_) => self.refused_with(Notice::Generic),
            Err(error) => self.refused(&error, form),
        }
    }

    fn busy(&self) -> bool {
        self.inner
            .window
            .upgrade()
            .is_some_and(|window| window.global::<Account<'_>>().get_busy())
    }

    fn start(&self) {
        self.show(|model| {
            Self::clear(model);
            model.set_busy(true);
        });
    }

    fn login(&self, email: &str, password: &str) {
        if self.busy() {
            return;
        }
        let found = account::check_login(email, password);
        if !found.is_empty() {
            return self.set_problems(&found);
        }
        self.start();
        let change = Change::post("/auth/login").json(&LoginRequest {
            email: email.trim().to_owned(),
            password: password.to_owned(),
            client: ClientKind::Native,
            device: Some(self.inner.device.clone()),
        });
        self.send(change, |accounts, result| {
            accounts.signed_in(result, Form::Login);
        });
    }

    fn acceptance(&self) -> Vec<LegalAcceptance> {
        self.inner
            .state
            .borrow()
            .legal
            .iter()
            .map(|text| LegalAcceptance {
                kind: text.kind,
                version: text.version,
            })
            .collect()
    }

    fn register(&self, username: &str, email: &str, password: &str, accepted: bool) {
        if self.busy() {
            return;
        }
        let found = account::check_register(username, email, password);
        if !found.is_empty() {
            return self.set_problems(&found);
        }
        let accepted_legal = self.acceptance();
        if !accepted || accepted_legal.is_empty() {
            let shown = if accepted {
                AccountNotice::Generic
            } else {
                AccountNotice::LegalRequired
            };
            self.show(|model| {
                Self::clear(model);
                model.set_notice(shown);
            });
            if accepted {
                self.load_legal();
            }
            return;
        }
        self.start();
        let change = Change::post("/auth/register").json(&RegisterRequest {
            email: email.trim().to_owned(),
            password: password.to_owned(),
            username: Some(username.trim().to_owned()),
            display_name: None,
            client: ClientKind::Native,
            device: Some(self.inner.device.clone()),
            accepted_legal,
        });
        self.send(change, |accounts, result| {
            accounts.signed_in(result, Form::Register);
        });
    }

    fn consent(&self, accepted: bool) {
        if self.busy() {
            return;
        }
        let ticket = self.inner.state.borrow().ticket.clone();
        let accepted_legal = self.acceptance();
        let Some(ticket) = ticket else {
            return self.show(|model| model.set_notice(AccountNotice::ConsentExpired));
        };
        if !accepted || accepted_legal.is_empty() {
            return self.show(|model| {
                Self::clear(model);
                model.set_notice(if accepted {
                    AccountNotice::Generic
                } else {
                    AccountNotice::LegalRequired
                });
            });
        }
        self.start();
        let change = Change::post("/auth/consent").json(&ConsentRequest {
            ticket,
            accepted: accepted_legal,
            client: ClientKind::Native,
        });
        self.send(
            change,
            |accounts, result: Result<AuthResponse, ApiError>| {
                match &result {
                    // Network trouble or waiting are said as they are; anything else means the
                    // ticket is gone, and only signing in again helps.
                    Err(error)
                        if !matches!(
                            account::explain(error, Form::Other),
                            Refusal::Form(Notice::Network | Notice::RateLimited(_))
                        ) =>
                    {
                        accounts.show(|model| {
                            Self::clear(model);
                            model.set_notice(AccountNotice::ConsentExpired);
                        });
                    }
                    _ => accounts.signed_in(result, Form::Other),
                }
            },
        );
    }

    fn forgot(&self, email: &str) {
        if self.busy() {
            return;
        }
        let found = account::check_forgot(email);
        if !found.is_empty() {
            return self.set_problems(&found);
        }
        self.start();
        let change = Change::post("/auth/password/forgot").json(&ForgotPasswordRequest {
            email: email.trim().to_owned(),
        });
        self.send::<Nothing>(change, |accounts, result| match result {
            // The same page whether or not there is an account.
            Ok(_) => accounts.go(AccountPage::ForgotSent),
            Err(error) => match account::explain(&error, Form::Other) {
                Refusal::Form(found @ (Notice::Network | Notice::RateLimited(_))) => {
                    accounts.refused_with(found);
                }
                Refusal::Fields(found) => accounts.set_problems(&found),
                _ => accounts.go(AccountPage::ForgotSent),
            },
        });
    }

    fn refused_with(&self, found: Notice) {
        let (found, wait) = notice(found);
        self.show(|model| {
            Self::clear(model);
            model.set_notice(found);
            model.set_wait(wait);
        });
    }

    fn reset(&self, password: &str, confirm: &str) {
        if self.busy() {
            return;
        }
        let found = account::check_reset(password, confirm);
        if !found.is_empty() {
            return self.set_problems(&found);
        }
        let token = self.inner.state.borrow().token.clone();
        self.start();
        let change = Change::post("/auth/password/reset").json(&ResetPasswordRequest {
            token,
            password: password.to_owned(),
        });
        self.send::<Nothing>(change, |accounts, result| match result {
            Ok(_) => accounts.go(AccountPage::ResetDone),
            Err(error) => accounts.refused(&error, Form::Link),
        });
    }

    fn username_edited(&self, text: &str) {
        // Only what is already wrong; an empty field is not scolded while typing.
        let found = account::check_username(text).filter(|found| *found != Problem::Required);
        self.show(|model| model.set_username_problem(found.map_or(AccountProblem::None, problem)));
    }

    fn load_legal(&self) {
        if !self.inner.state.borrow().legal.is_empty() {
            return self.show_legal();
        }
        self.read_from::<Vec<LegalDocumentSummary>>("/legal".into(), |accounts, result| {
            if let Ok(legal) = result {
                accounts.inner.state.borrow_mut().legal = legal;
                accounts.show_legal();
            }
        });
    }

    fn show_legal(&self) {
        let texts: Vec<LegalText> = self
            .inner
            .state
            .borrow()
            .legal
            .iter()
            .map(|text| LegalText {
                kind: kind_key(text.kind).into(),
                title: text.title.as_str().into(),
            })
            .collect();
        self.show(|model| model.set_legal(ModelRc::new(VecModel::from(texts))));
    }

    fn read(&self, kind: &str) {
        let known = [LegalKind::Privacy, LegalKind::Kvkk, LegalKind::Terms]
            .into_iter()
            .find(|known| kind_key(*known) == kind);
        let Some(kind) = known else {
            return;
        };
        let path = format!("/legal/{}", kind_key(kind));
        self.read_from::<LegalDocument>(path, |accounts, result| match result {
            Ok(text) => accounts.show(|model| {
                model.set_reading_body(readable(&text.body, &text.title).into());
                model.set_reading_title(text.title.as_str().into());
            }),
            Err(error) => accounts.refused(&error, Form::Other),
        });
    }
}

/// The text without its first heading, which the dialog already shows as its title. The texts are
/// Markdown; until there is a reader for it, headings lose their marks.
fn readable(body: &str, title: &str) -> String {
    let mut lines: Vec<&str> = body.lines().collect();
    if lines
        .first()
        .is_some_and(|first| first.trim_start_matches('#').trim() == title.trim())
    {
        lines.remove(0);
    }
    lines
        .iter()
        .map(|line| line.trim_start_matches('#').trim_start())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_title_is_not_said_twice() {
        assert_eq!(
            super::readable("# KVKK\n\n## Kapsam\nMetin", "KVKK"),
            "Kapsam\nMetin"
        );
        assert_eq!(super::readable("Metin", "KVKK"), "Metin");
    }
}
