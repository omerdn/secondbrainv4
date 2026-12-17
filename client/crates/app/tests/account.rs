//! Signing up and in against a server (T8.4.2, PRD `HS1`, `HS5`, `AK6`): the pages, their
//! refusals, the e-mail links and the legal texts.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::rc::Rc;
use std::time::{Duration, Instant};

use client_app::Navigator;
use client_app::account::{self, Signing};
use client_core::api::Platform;
use client_core::i18n::Localization;
use client_core::session::SessionState;
use client_testing::backend::Backend;
use client_ui::account::{Account, AccountPage};
use client_ui::shell::AppWindow;
use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use serde_json::{Value, json};
use slint::ComponentHandle;
use tokio::runtime::Runtime;

// The window's event loop belongs to one thread for the whole run, so the cases run one after the
// other in one test, each with its own window and server.
#[test]
fn account_pages() {
    i_slint_backend_testing::init_integration_test_with_system_time();
    a_sign_in_opens_the_app_and_signing_out_returns();
    a_refused_sign_in_does_not_say_whether_the_account_exists();
    hs5_new_texts_are_accepted_before_the_app_opens();
    hs5_an_old_consent_ticket_sends_back_to_signing_in();
    ak6_the_username_rules_are_beside_the_field();
    hs1_signing_up_needs_the_texts_and_says_what_is_taken();
    a_legal_text_can_be_read_before_accepting();
    a_forgotten_password_always_gets_the_same_answer();
    a_reset_link_opens_its_page_in_the_app();
    a_verification_link_confirms_the_address();
}

struct Trial {
    window: AppWindow,
    navigator: Navigator,
    signing: Signing,
    backend: Backend,
    // Kept for the requests.
    _runtime: Runtime,
}

fn user() -> Value {
    json!({
        "id": "0198f0a0-0000-7000-8000-000000000001", "email": "ada@example.com",
        "username": "ada", "display_name": "ada", "avatar_url": null,
        "timezone": "Europe/Istanbul", "locale": "tr", "date_format": "dd.mm.yyyy",
        "created_at": "2026-12-01T00:00:00Z", "email_verified": true
    })
}

fn signed_in() -> Value {
    json!({ "user": user(), "token": "tok", "csrf_token": null, "expires_at": "2027-01-01T00:00:00Z" })
}

fn start() -> Rc<Trial> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let backend = runtime.block_on(Backend::start());
    backend.set(
        "GET /legal",
        json!([
            { "kind": "privacy", "version": 2, "title": "Gizlilik Politikası" },
            { "kind": "kvkk", "version": 1, "title": "KVKK Aydınlatma Metni" },
            { "kind": "terms", "version": 3, "title": "Kullanım Koşulları" }
        ]),
    );
    let localization = Localization::new(&["tr-TR".to_owned()]);
    let (window, navigator) = client_app::shell(localization.current()).unwrap();
    window
        .window()
        .set_size(slint::LogicalSize::new(900.0, 1400.0));
    let signing = account::start(
        &window,
        &navigator,
        &localization,
        &runtime,
        Platform::MacOs,
        backend.origin(),
        None,
    )
    .unwrap();
    window.show().unwrap();
    let trial = Rc::new(Trial {
        window,
        navigator,
        signing,
        backend,
        _runtime: runtime,
    });
    trial.until(|trial| trial.page() == AccountPage::Login);
    trial
}

impl Trial {
    fn page(&self) -> AccountPage {
        self.window.global::<Account<'_>>().get_page()
    }

    /// Runs the window until `done`, at most 10 seconds.
    #[track_caller]
    fn until(self: &Rc<Self>, done: impl Fn(&Self) -> bool + 'static) {
        let done = Rc::new(done);
        let started = Instant::now();
        while !done(self) {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the window did not get there"
            );
            // One short turn of the event loop; a quit left over from an earlier turn only makes
            // it shorter.
            let turn = slint::Timer::default();
            let check = {
                let (done, trial) = (Rc::clone(&done), Rc::clone(self));
                move || {
                    if done(&trial) {
                        let _ = slint::quit_event_loop();
                    }
                }
            };
            turn.start(slint::TimerMode::Repeated, Duration::from_millis(10), check);
            let stop = slint::Timer::default();
            stop.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(200),
                || {
                    let _ = slint::quit_event_loop();
                },
            );
            slint::run_event_loop_until_quit().unwrap();
        }
    }

    fn says(&self, text: &str) -> bool {
        ElementHandle::find_by_accessible_label(&self.window, text)
            .any(|element| element.accessible_role() != Some(AccessibleRole::None))
    }

    fn field(&self, label: &str) -> ElementHandle {
        ElementHandle::find_by_accessible_label(&self.window, label)
            .find(|element| element.accessible_role() == Some(AccessibleRole::TextInput))
            .unwrap_or_else(|| panic!("no field {label}"))
    }

    fn fill(&self, label: &str, value: &str) {
        self.field(label).set_accessible_value(value);
    }

    fn press(&self, label: &str) {
        let found = ElementHandle::find_by_accessible_label(&self.window, label)
            .find(|element| {
                matches!(
                    element.accessible_role(),
                    Some(AccessibleRole::Button | AccessibleRole::Checkbox)
                )
            })
            .unwrap_or_else(|| panic!("no button {label}"));
        found.invoke_accessible_default_action();
    }

    fn problem(&self, label: &str) -> String {
        self.field(label)
            .accessible_description()
            .unwrap_or_default()
            .to_string()
    }
}

fn a_sign_in_opens_the_app_and_signing_out_returns() {
    let trial = start();
    trial.backend.set("POST /auth/login", signed_in());
    trial.fill("E-posta", " ada@example.com ");
    trial.fill("Şifre", "secret");
    trial.press("Giriş yap");
    trial.until(|trial| trial.page() == AccountPage::None);
    assert_eq!(trial.signing.session.state(), SessionState::SignedIn);
    // Signing out comes back to the page.
    trial.signing.session.sign_out();
    trial.until(|trial| trial.page() == AccountPage::Login);
}

fn a_refused_sign_in_does_not_say_whether_the_account_exists() {
    let trial = start();
    trial.press("Giriş yap");
    assert_eq!(trial.problem("E-posta"), "Bu alan zorunlu.");
    assert_eq!(trial.problem("Şifre"), "Bu alan zorunlu.");
    assert_eq!(trial.backend.asked("POST /auth/login"), 0);
    trial
        .backend
        .refuse("POST /auth/login", 401, "unauthenticated");
    trial.fill("E-posta", "ada@example.com");
    trial.fill("Şifre", "wrong");
    trial.press("Giriş yap");
    trial.until(|trial| trial.says("E-posta veya şifre hatalı."));
    trial.backend.reply(
        "POST /auth/login",
        429,
        json!({ "error": { "code": "rate_limited", "message": "m" } }),
    );
    trial.press("Giriş yap");
    trial.until(|trial| trial.says("Çok fazla deneme yaptın. Biraz sonra tekrar dene."));
}

fn hs5_new_texts_are_accepted_before_the_app_opens() {
    let trial = start();
    trial.backend.reply(
        "POST /auth/login",
        403,
        json!({ "error": { "code": "consent_required", "message": "m", "consent_ticket": "t1" } }),
    );
    trial.fill("E-posta", "ada@example.com");
    trial.fill("Şifre", "secret");
    trial.press("Giriş yap");
    trial.until(|trial| trial.page() == AccountPage::Consent);
    trial.until(|trial| trial.says("Kullanım Koşulları"));
    trial.press("Kabul et ve devam et");
    trial.until(|trial| trial.says("Devam etmek için metinleri kabul etmelisin."));
    assert_eq!(trial.backend.asked("POST /auth/consent"), 0);
    trial.backend.set("POST /auth/consent", signed_in());
    trial.press("Gizlilik Politikası, KVKK Aydınlatma Metni ve Kullanım Koşulları'nı okudum, kabul ediyorum.");
    trial.press("Kabul et ve devam et");
    trial.until(|trial| trial.page() == AccountPage::None);
    assert_eq!(trial.signing.session.state(), SessionState::SignedIn);
}

fn hs5_an_old_consent_ticket_sends_back_to_signing_in() {
    let trial = start();
    trial.backend.reply(
        "POST /auth/login",
        403,
        json!({ "error": { "code": "consent_required", "message": "m", "consent_ticket": "t1" } }),
    );
    trial
        .backend
        .refuse("POST /auth/consent", 401, "unauthenticated");
    trial.fill("E-posta", "ada@example.com");
    trial.fill("Şifre", "secret");
    trial.press("Giriş yap");
    trial.until(|trial| trial.says("Kullanım Koşulları"));
    trial.press("Gizlilik Politikası, KVKK Aydınlatma Metni ve Kullanım Koşulları'nı okudum, kabul ediyorum.");
    trial.press("Kabul et ve devam et");
    trial.until(|trial| trial.says("Bu onay ekranının süresi doldu. Tekrar giriş yap."));
}

fn ak6_the_username_rules_are_beside_the_field() {
    let trial = start();
    trial.press("Kayıt ol");
    trial.until(|trial| trial.page() == AccountPage::Register);
    let rules = "3–30 karakter: harf, rakam, . ve _. Boşluk olmaz.";
    assert_eq!(trial.problem("Kullanıcı adı"), rules);
    let field = trial.field("Kullanıcı adı");
    field.set_accessible_value("ada lovelace");
    trial.until(|trial| {
        trial.problem("Kullanıcı adı")
            == "Yalnız harf, rakam, . ve _ kullanabilirsin; boşluk olmaz."
    });
    field.set_accessible_value("ada");
    trial.until(move |trial| trial.problem("Kullanıcı adı") == rules);
}

fn hs1_signing_up_needs_the_texts_and_says_what_is_taken() {
    let trial = start();
    trial.press("Kayıt ol");
    trial.until(|trial| trial.says("Kullanım Koşulları"));
    trial.fill("Kullanıcı adı", "ada");
    trial.fill("E-posta", "ada@example.com");
    trial.fill("Şifre", "12345678");
    trial.press("Kayıt ol");
    trial.until(|trial| trial.says("Devam etmek için metinleri kabul etmelisin."));
    assert_eq!(trial.backend.asked("POST /auth/register"), 0);
    trial.press("Gizlilik Politikası, KVKK Aydınlatma Metni ve Kullanım Koşulları'nı okudum, kabul ediyorum.");
    trial.backend.reply(
        "POST /auth/register",
        422,
        json!({ "error": { "code": "validation_failed", "message": "m",
            "fields": [{ "field": "username", "code": "taken", "message": "m" }] } }),
    );
    trial.press("Kayıt ol");
    trial.until(|trial| trial.problem("Kullanıcı adı") == "Bu kullanıcı adı alınmış.");
    trial.backend.reply("POST /auth/register", 201, signed_in());
    trial.press("Kayıt ol");
    trial.until(|trial| trial.page() == AccountPage::None);
}

fn a_legal_text_can_be_read_before_accepting() {
    let trial = start();
    trial.backend.set(
        "GET /legal/kvkk",
        json!({ "kind": "kvkk", "version": 1, "title": "KVKK Aydınlatma Metni",
            "body": "# KVKK Aydınlatma Metni\n\nVerilerin işlenir." }),
    );
    trial.press("Kayıt ol");
    trial.until(|trial| trial.says("KVKK Aydınlatma Metni"));
    trial.press("KVKK Aydınlatma Metni");
    trial.until(|trial| trial.says("Verilerin işlenir."));
}

fn a_forgotten_password_always_gets_the_same_answer() {
    let trial = start();
    trial.press("Şifremi unuttum");
    trial.until(|trial| trial.page() == AccountPage::Forgot);
    trial.fill("E-posta", "nobody@example.com");
    trial
        .backend
        .reply("POST /auth/password/forgot", 202, json!(null));
    trial.press("Bağlantı gönder");
    trial.until(|trial| trial.page() == AccountPage::ForgotSent);
    assert!(trial.says(
        "Bu adrese kayıtlı bir hesap varsa sıfırlama bağlantısı gönderdik. Gelen kutunu kontrol et."
    ));
}

fn a_reset_link_opens_its_page_in_the_app() {
    let trial = start();
    assert!(account::open_address(
        &trial.signing,
        &trial.navigator,
        "routune://reset-password?token=old"
    ));
    trial.until(|trial| trial.page() == AccountPage::Reset);
    trial.fill("Yeni şifre", "12345678");
    trial.fill("Şifre (tekrar)", "12345679");
    trial.press("Şifreyi değiştir");
    assert_eq!(trial.problem("Şifre (tekrar)"), "Şifreler aynı değil.");
    trial.fill("Şifre (tekrar)", "12345678");
    trial.backend.reply(
        "POST /auth/password/reset",
        422,
        json!({ "error": { "code": "validation_failed", "message": "m",
            "fields": [{ "field": "token", "code": "invalid", "message": "m" }] } }),
    );
    trial.press("Şifreyi değiştir");
    trial.until(|trial| {
        trial.says("Bağlantının süresi dolmuş veya daha önce kullanılmış. Yeni bir bağlantı iste.")
    });

    account::open_address(
        &trial.signing,
        &trial.navigator,
        "routune://reset-password?token=new",
    );
    trial.until(|trial| trial.says("Yeni şifre"));
    trial
        .backend
        .reply("POST /auth/password/reset", 204, json!(null));
    trial.fill("Yeni şifre", "12345678");
    trial.fill("Şifre (tekrar)", "12345678");
    trial.press("Şifreyi değiştir");
    trial.until(|trial| trial.page() == AccountPage::ResetDone);
}

fn a_verification_link_confirms_the_address() {
    let trial = start();
    trial
        .backend
        .reply("POST /auth/email/verify", 204, json!(null));
    account::open_address(
        &trial.signing,
        &trial.navigator,
        "routune://verify-email?token=t",
    );
    trial.until(|trial| trial.says("E-posta adresin doğrulandı."));
    trial.press("Devam et");
    // Nobody is signed in: the sign-in page.
    trial.until(|trial| trial.page() == AccountPage::Login);

    account::open_address(&trial.signing, &trial.navigator, "routune://verify-email");
    trial.until(|trial| trial.says("Bağlantı eksik veya bozuk."));
    // Other addresses are the app's screens.
    assert!(account::open_address(
        &trial.signing,
        &trial.navigator,
        "routune://goals"
    ));
}
